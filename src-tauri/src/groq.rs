use anyhow::{Context, Result};
use futures_util::StreamExt;
use reqwest::multipart::{Form, Part};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use tokio::fs::File;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::codec::{BytesCodec, FramedRead};

use crate::keys::ApiKeys;

const CHAT_COMPLETIONS_URL: &str = "https://api.groq.com/openai/v1/chat/completions";

/// Streaming only: max wait for a model to respond before falling through to the next one.
/// Generous on purpose so a slow-but-working model is never cut off.
const FIRST_BYTE_TIMEOUT: Duration = Duration::from_secs(15);
/// Streaming only: max gap between two chunks (reasoning chunks count as activity).
const STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(20);

static HTTP_CLIENT: OnceLock<Client> = OnceLock::new();

/// One pooled client for every Groq and Gemini call, so dictations reuse warm TLS connections.
pub fn http_client() -> &'static Client {
    HTTP_CLIENT.get_or_init(|| {
        Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .pool_idle_timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| Client::new())
    })
}

/// Opens (or refreshes) the pooled HTTPS connection to Groq while the user is
/// still speaking, so the Whisper upload after key release skips the TLS handshake.
pub async fn prewarm_connection(api_key: &str) {
    let request = http_client()
        .get("https://api.groq.com/openai/v1/models")
        .bearer_auth(api_key)
        .send();
    if let Ok(Ok(res)) = tokio::time::timeout(Duration::from_secs(4), request).await {
        // Read the (small) body so the connection goes back to the pool cleanly.
        let _ = res.bytes().await;
    }
}

#[derive(Deserialize)]
struct WhisperResponse {
    text: String,
    #[serde(default)]
    segments: Vec<WhisperSegment>,
}

#[derive(Deserialize)]
struct WhisperSegment {
    #[serde(default)]
    avg_logprob: f32,
    #[serde(default)]
    compression_ratio: f32,
}

/// Whisper's own repetition threshold: above this a segment is looping.
const MAX_COMPRESSION_RATIO: f32 = 2.4;
/// Below this average token log-probability Whisper is guessing, not hearing.
const MIN_LIST_AVG_LOGPROB: f32 = -1.0;

/// Whisper fed silence or noise with a vocabulary prompt "transcribes" the
/// prompt back as a comma list of half-words ("Akshay, Atshay, Aijinkya, ...").
/// Groq always reports `no_speech_prob` as 0, so detect it from the shape of
/// the text plus the confidence and repetition Whisper does report. A list the
/// user really dictated, with a voice behind it, passes.
fn looks_like_prompt_echo(text: &str, segments: &[WhisperSegment], had_voice: bool) -> bool {
    if segments.iter().any(|s| s.compression_ratio > MAX_COMPRESSION_RATIO) {
        return true;
    }

    let chunks: Vec<String> = text
        .split(',')
        .map(|c| c.trim().trim_matches(|ch: char| ch.is_ascii_punctuation()).trim().to_lowercase())
        .filter(|c| !c.is_empty())
        .collect();
    let short = chunks.iter().filter(|c| c.split_whitespace().count() <= 2).count();
    if chunks.len() < 4 || short * 4 < chunks.len() * 3 {
        return false;
    }

    let avg_logprob = if segments.is_empty() {
        0.0
    } else {
        segments.iter().map(|s| s.avg_logprob).sum::<f32>() / segments.len() as f32
    };
    let most_repeated = chunks
        .iter()
        .map(|c| chunks.iter().filter(|o| *o == c).count())
        .max()
        .unwrap_or(0);

    !had_voice || avg_logprob < MIN_LIST_AVG_LOGPROB || most_repeated >= 3
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct ChatCompletionRequest<'a> {
    model: &'a str,
    messages: Vec<ChatMessage<'a>>,
    temperature: f32,
    /// Omitted unless true, so non-streaming requests are byte-for-byte the original ones.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    stream: bool,
}

impl<'a> ChatCompletionRequest<'a> {
    fn new(model: &'a str, system_prompt: &'a str, user_payload: &'a str, stream: bool) -> Self {
        Self {
            model,
            messages: vec![
                ChatMessage { role: "system", content: system_prompt },
                ChatMessage { role: "user", content: user_payload },
            ],
            temperature: 0.1,
            stream,
        }
    }
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMessageResponse,
}

#[derive(Deserialize)]
struct ChatMessageResponse {
    content: String,
}

#[derive(Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatChoice>,
}

static BRAND_SPELLING_RE: OnceLock<Option<regex::Regex>> = OnceLock::new();

pub fn normalize_app_spelling(raw: &str) -> String {
    let re = match BRAND_SPELLING_RE
        .get_or_init(|| regex::Regex::new(r"(?i)\b(raspur|raspar|rasper|rosper|russper|rustper|raspu)('s)?\b").ok())
    {
        Some(r) => r,
        None => return raw.to_string(),
    };

    re.replace_all(raw, |caps: &regex::Captures| {
        let full = &caps[0];
        let has_apostrophe_s = caps.get(2).is_some();
        let is_all_caps = full.chars().all(|c| c.is_uppercase() || !c.is_alphabetic());

        if is_all_caps {
            if has_apostrophe_s {
                "RUSPER'S".to_string()
            } else {
                "RUSPER".to_string()
            }
        } else {
            if has_apostrophe_s {
                "Rusper's".to_string()
            } else {
                "Rusper".to_string()
            }
        }
    }).to_string()
}

pub(crate) fn sanitize_refined_text(raw: &str) -> String {
    let mut text = raw.trim().to_string();

    // 1. If reasoning tags exist (<think>...</think>), strip them out
    if text.contains("<think>") {
        if let Some(end_idx) = text.find("</think>") {
            let after = &text[end_idx + 8..];
            text = after.trim().to_string();
        }
    }

    // 2. Normalize unicode whitespace and non-breaking spaces
    text = text
        .replace('\u{00A0}', " ")
        .replace('\u{202F}', " ")
        .replace('\u{2007}', " ")
        .replace('\u{FEFF}', "");

    // 3. Strip surrounding markdown fences or triple quotes if present
    if text.starts_with("```") {
        if let Some(first_nl) = text.find('\n') {
            text = text[first_nl + 1..].to_string();
        }
        if text.ends_with("```") {
            text = text[..text.len() - 3].to_string();
        }
        text = text.trim().to_string();
    }
    if text.starts_with("\"\"\"") && text.ends_with("\"\"\"") && text.len() >= 6 {
        text = text[3..text.len() - 3].trim().to_string();
    }
    if text.starts_with("'''") && text.ends_with("'''") && text.len() >= 6 {
        text = text[3..text.len() - 3].trim().to_string();
    }

    // 4. Trim leading and trailing quotes if the model wrapped output in quotes
    let cleaned = text
        .trim_matches(|c: char| c == '"' || c == '\'' || c == '`')
        .trim()
        .to_string();

    normalize_app_spelling(&cleaned)
}

const FALLBACK_MODELS: &[&str] = &[
    "openai/gpt-oss-120b",
    "openai/gpt-oss-20b",
    "qwen/qwen3.8-27b",
    "llama-3.3-70b-versatile",
    "llama-3.1-8b-instant",
];

pub const SMART_EDIT_SYSTEM_PROMPT: &str = r#"You are a precise text-editing engine embedded inside a voice dictation app.

You will be given two things:
1. SELECTED_TEXT — text the user has highlighted in whatever application they're using.
2. INSTRUCTION — a spoken command describing how to change SELECTED_TEXT.

Your job: apply INSTRUCTION to SELECTED_TEXT and output ONLY the resulting text.

Rules:
- Output the edited text and nothing else. No preamble, no explanation, no quotation marks around the result, no "Here's the edited version:".
- Do not enclose your output in triple quotes ("""), quotation marks, or markdown fences. Output ONLY the raw edited text directly.
- Apply only the change the instruction asks for. Do not rewrite parts of the text the instruction didn't address.
- Preserve the original language, tone, and formatting (code stays code, markdown stays markdown, lists stay lists) unless the instruction explicitly asks to change them.
- Perform translation, summarization, expansion, formalization, simplification, grammar fixes, tense changes, restructuring, etc. directly on SELECTED_TEXT when asked.
- If INSTRUCTION is ambiguous, make the most reasonable interpretation and proceed — never ask a clarifying question, since there is no way for the user to answer one mid-flow.
- Never add commentary about what you changed.
- Brand Spelling: Always spell the app name as 'Rusper'."#;

async fn request_full_completion(
    model_name: &str,
    system_prompt: &str,
    user_payload: &str,
    api_key: &str,
) -> Result<String, String> {
    let chat_req = ChatCompletionRequest::new(model_name, system_prompt, user_payload, false);
    let res = http_client()
        .post(CHAT_COMPLETIONS_URL)
        .bearer_auth(api_key)
        .json(&chat_req)
        .send()
        .await
        .map_err(|e| format!("request error: {:?}", e))?;

    if !res.status().is_success() {
        let status = res.status();
        let err_body = res.text().await.unwrap_or_default();
        return Err(format!("error {}: {}", status, err_body));
    }

    let chat_result = res
        .json::<ChatCompletionResponse>()
        .await
        .map_err(|e| format!("bad response body: {:?}", e))?;
    let first_choice = chat_result
        .choices
        .into_iter()
        .next()
        .ok_or_else(|| "no choices in response".to_string())?;
    Ok(sanitize_refined_text(&first_choice.message.content))
}

/// Gemini Flash-Lite first (if a Google key is set), then the Groq chain.
pub async fn call_llm_with_fallback(
    system_prompt: &str,
    user_payload: &str,
    keys: &ApiKeys,
    vocab_category: Option<&str>,
) -> Result<String, String> {
    let mut refined_text: Option<String> = None;

    if let Some(google_key) = keys.google.as_deref() {
        for model_name in crate::gemini::TEXT_MODELS {
            match crate::gemini::generate_text(model_name, system_prompt, user_payload, google_key).await {
                Ok(candidate) => {
                    let candidate = sanitize_refined_text(&candidate);
                    if !candidate.is_empty() {
                        refined_text = Some(candidate);
                        break;
                    }
                }
                Err(err) => eprintln!("Gemini model '{}' {}", model_name, err),
            }
        }
    }

    if let (None, Some(groq_key)) = (&refined_text, keys.groq.as_deref()) {
        for model_name in FALLBACK_MODELS {
            match request_full_completion(model_name, system_prompt, user_payload, groq_key).await {
                Ok(candidate) if !candidate.is_empty() => {
                    refined_text = Some(candidate);
                    break;
                }
                Ok(_) => {}
                Err(err) => eprintln!("Groq LLM model '{}' {}", model_name, err),
            }
        }
    }

    if let Some(final_text) = refined_text {
        let normalized = normalize_app_spelling(&final_text);
        Ok(crate::vocabulary::apply_vocabulary_replacements(&normalized, vocab_category))
    } else {
        Err("All Gemini and Groq models failed to refine text".to_string())
    }
}

pub async fn refine_selection_edit(
    selected_text: &str,
    instruction: &str,
    keys: &ApiKeys,
    app_context: Option<&crate::context::AppContextInfo>,
) -> Result<String, String> {
    let vocab_category = app_context.map(|c| c.app_category.as_str());
    let (system_instruction, user_payload) = build_smart_edit_messages(selected_text, instruction, app_context);
    call_llm_with_fallback(&system_instruction, &user_payload, keys, vocab_category).await
}

/// Builds the (system, user) messages for a Smart Edit. Shared by the
/// blocking and streaming paths so both send exactly the same prompt.
pub fn build_smart_edit_messages(
    selected_text: &str,
    instruction: &str,
    app_context: Option<&crate::context::AppContextInfo>,
) -> (String, String) {
    let vocab_category = app_context.map(|c| c.app_category.as_str());
    let vocab_list = crate::vocabulary::llm_term_list(&crate::vocabulary::resolve_active_vocabulary(vocab_category));

    let context_block = if let Some(ctx) = app_context {
        format!(
            "\n=== ACTIVE APPLICATION CONTEXT ===\n\
            Target Application: {} ({})\n\
            Window Title: {}\n\
            Environment Category: {}\n\
            Formatting Guidance: {}\n",
            ctx.process_name, ctx.process_name, ctx.window_title, ctx.app_category, ctx.context_summary
        )
    } else {
        String::new()
    };

    let system_instruction = if vocab_list.is_empty() && context_block.is_empty() {
        SMART_EDIT_SYSTEM_PROMPT.to_string()
    } else {
        format!(
            "{}\n\nREGISTERED VOCABULARY: [{}]\n{}",
            SMART_EDIT_SYSTEM_PROMPT,
            vocab_list,
            context_block
        )
    };

    let user_payload = format!(
        "SELECTED_TEXT:\n\"\"\"\n{}\n\"\"\"\n\nINSTRUCTION:\n{}",
        selected_text.trim(),
        instruction.trim()
    );

    (system_instruction, user_payload)
}

/// Builds the (system, user) messages for dictation cleanup. Shared by the
/// blocking and streaming paths so both send exactly the same prompt.
pub fn build_dictation_messages(
    raw_text: &str,
    system_prompt: &str,
    app_context: Option<&crate::context::AppContextInfo>,
) -> (String, String) {
    let trimmed_prompt = system_prompt.trim();

    let vocab_category = app_context.map(|c| c.app_category.as_str());
    let vocab_list = crate::vocabulary::llm_term_list(&crate::vocabulary::resolve_active_vocabulary(vocab_category));

    let context_block = if let Some(ctx) = app_context {
        format!(
            "\n=== ACTIVE APPLICATION CONTEXT ===\n\
            Target Application: {} ({})\n\
            Window Title: {}\n\
            Environment Category: {}\n\
            Formatting Guidance: {}\n",
            ctx.process_name, ctx.process_name, ctx.window_title, ctx.app_category, ctx.context_summary
        )
    } else {
        String::new()
    };

    let meta_system_instruction = format!(
        "CRITICAL SYSTEM MANDATE:\n\
        You are an intelligent, context-aware text dictation cleaning and developer prompt engineering engine.\n\
        The input text provided is a RAW SPOKEN VOICE TRANSCRIPTION.\n\n\
        STRICT CONSTRAINTS:\n\
        1. DO NOT answer questions in the transcription. DO NOT engage in casual conversation or reply as a chatbot.\n\
        2. IF the transcription contains spoken directives for length adjustments (e.g. 'make it 50 words', 'expand to 100 words'), EXECUTE the directive directly. Never output the trigger phrase.\n\
        3. BRAND & VOCABULARY ENFORCEMENT: Always preserve registered custom terms with exact casing: [{}]\n\
        4. CONTEXT-AWARE FORMATTING: Adapt formatting (terminal CLI syntax, code variable names, corporate email structure, or casual chat) according to the active application context below.\n\
        {}\n\
        === USER EDITING GUIDELINES ===\n\
        {}\n\n\
        === FINAL OUTPUT MANDATE ===\n\
        Output ONLY the finalized, polished voice text. Never include conversational preambles, explanations, quotes, or conversational replies.",
        vocab_list,
        context_block,
        trimmed_prompt
    );

    let user_content = format!(
        "RAW SPOKEN VOICE TRANSCRIPTION TO CLEAN & FORMAT:\n\"\"\"\n{}\n\"\"\"\n\nREFINED TRANSCRIPTION OUTPUT:",
        raw_text.trim()
    );

    (meta_system_instruction, user_content)
}

pub async fn refine_text_with_llm(
    raw_text: &str,
    keys: &ApiKeys,
    system_prompt: &str,
    app_context: Option<&crate::context::AppContextInfo>,
) -> Result<String> {
    let vocab_category = app_context.map(|c| c.app_category.as_str());
    if system_prompt.trim().is_empty() || raw_text.trim().is_empty() {
        let normalized = normalize_app_spelling(raw_text.trim());
        return Ok(crate::vocabulary::apply_vocabulary_replacements(&normalized, vocab_category));
    }

    let (meta_system_instruction, user_content) = build_dictation_messages(raw_text, system_prompt, app_context);

    match call_llm_with_fallback(&meta_system_instruction, &user_content, keys, vocab_category).await {
        Ok(res) => Ok(res),
        Err(_) => {
            let normalized = normalize_app_spelling(raw_text.trim());
            Ok(crate::vocabulary::apply_vocabulary_replacements(&normalized, vocab_category))
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum SseEvent {
    Delta(String),
    Done,
    Error(String),
}

#[derive(Deserialize)]
struct StreamChunk {
    #[serde(default)]
    choices: Vec<StreamChoice>,
    error: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct StreamChoice {
    #[serde(default)]
    delta: StreamDelta,
}

#[derive(Deserialize, Default)]
struct StreamDelta {
    content: Option<String>,
}

/// Incremental parser for OpenAI-style `text/event-stream` bodies. Network
/// chunks can split a line (or a UTF-8 character) anywhere, so bytes are
/// buffered until a full line is available.
#[derive(Default)]
pub struct SseParser {
    pending: Vec<u8>,
}

impl SseParser {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<SseEvent> {
        self.pending.extend_from_slice(chunk);
        let mut events = Vec::new();

        while let Some(pos) = self.pending.iter().position(|&b| b == b'\n') {
            let line_bytes: Vec<u8> = self.pending.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line_bytes);
            let Some(data) = line.trim().strip_prefix("data:") else {
                continue;
            };
            let data = data.trim();
            if data == "[DONE]" {
                events.push(SseEvent::Done);
                continue;
            }
            if let Ok(chunk) = serde_json::from_str::<StreamChunk>(data) {
                if let Some(err) = chunk.error {
                    events.push(SseEvent::Error(err.to_string()));
                    continue;
                }
                for choice in chunk.choices {
                    if let Some(content) = choice.delta.content {
                        if !content.is_empty() {
                            events.push(SseEvent::Delta(content));
                        }
                    }
                }
            }
        }

        events
    }
}

/// Streams a completion, forwarding each content delta to `tx` as it arrives.
///
/// Falls through to the next model only while nothing has been forwarded yet;
/// once text is flowing, a mid-stream failure ends with the partial text, since
/// switching models would duplicate what was already typed. Deltas are raw:
/// cleanup (quotes, spelling, vocabulary) is the receiver's job.
/// Returns the full raw text and the model that produced it.
/// Streams the cleanup: Gemini Flash-Lite first, then the Groq chain. Falls
/// through to the next model only while no text has been forwarded.
pub async fn stream_llm_with_fallback(
    system_prompt: &str,
    user_payload: &str,
    keys: &ApiKeys,
    tx: &UnboundedSender<String>,
) -> Result<(String, &'static str), String> {
    if let Some(google_key) = keys.google.as_deref() {
        for &model_name in crate::gemini::TEXT_MODELS {
            match crate::gemini::stream_text(model_name, system_prompt, user_payload, google_key, tx).await {
                Ok(full) => return Ok((full, model_name)),
                Err(err) => {
                    eprintln!("Gemini stream model '{}' failed: {}", model_name, err);
                    crate::latency_mark(&format!("{} unavailable, trying next model", model_name));
                }
            }
        }
    }
    match keys.groq.as_deref() {
        Some(groq_key) => stream_groq_with_fallback(system_prompt, user_payload, groq_key, tx).await,
        None => Err("All Gemini models failed to stream text and no Groq key is set".to_string()),
    }
}

async fn stream_groq_with_fallback(
    system_prompt: &str,
    user_payload: &str,
    api_key: &str,
    tx: &UnboundedSender<String>,
) -> Result<(String, &'static str), String> {
    for &model_name in FALLBACK_MODELS {
        let started = std::time::Instant::now();
        let chat_req = ChatCompletionRequest::new(model_name, system_prompt, user_payload, true);
        let send = tokio::time::timeout(
            FIRST_BYTE_TIMEOUT,
            http_client()
                .post(CHAT_COMPLETIONS_URL)
                .bearer_auth(api_key)
                .json(&chat_req)
                .send(),
        )
        .await;

        let res = match send {
            Ok(Ok(res)) => res,
            Ok(Err(err)) => {
                eprintln!("Groq stream request error for model '{}': {:?}", model_name, err);
                continue;
            }
            Err(_) => {
                eprintln!("Groq stream model '{}' timed out before responding", model_name);
                continue;
            }
        };

        if !res.status().is_success() {
            let status = res.status();
            let err_body = res.text().await.unwrap_or_default();
            eprintln!("Groq stream model '{}' error {}: {}", model_name, status, err_body);
            crate::latency_mark(&format!("{} unavailable ({}), trying next model", model_name, status.as_u16()));
            continue;
        }

        let mut body = res.bytes_stream();
        let mut parser = SseParser::default();
        let mut full = String::new();
        let mut failure: Option<String> = None;

        'read: loop {
            let wait = if full.is_empty() { FIRST_BYTE_TIMEOUT } else { STREAM_IDLE_TIMEOUT };
            match tokio::time::timeout(wait, body.next()).await {
                Ok(Some(Ok(bytes))) => {
                    for event in parser.push(&bytes) {
                        match event {
                            SseEvent::Delta(delta) => {
                                if full.is_empty() {
                                    crate::latency_mark(&format!(
                                        "first AI token from {} ({} ms after request)",
                                        model_name,
                                        started.elapsed().as_millis()
                                    ));
                                }
                                full.push_str(&delta);
                                if tx.send(delta).is_err() {
                                    // Receiver dropped: the session was cancelled.
                                    return Ok((full, model_name));
                                }
                            }
                            SseEvent::Done => break 'read,
                            SseEvent::Error(err) => {
                                failure = Some(err);
                                break 'read;
                            }
                        }
                    }
                }
                Ok(Some(Err(err))) => {
                    failure = Some(format!("{:?}", err));
                    break;
                }
                Ok(None) => break,
                Err(_) => {
                    failure = Some(format!("no data for {:?}", wait));
                    break;
                }
            }
        }

        if !full.is_empty() {
            if let Some(err) = failure {
                eprintln!("Groq stream '{}' ended early, keeping partial text: {}", model_name, err);
            }
            return Ok((full, model_name));
        }

        match failure {
            Some(err) => eprintln!("Groq stream model '{}' failed: {}", model_name, err),
            None => eprintln!("Groq stream model '{}' returned no text", model_name),
        }
    }

    Err("All Groq fallback models failed to stream text".to_string())
}

/// Speech to text, then (if `system_prompt` is set) the cleanup pass.
/// Order: the Gemini live transcript captured while the user spoke, then
/// Gemini 3.5 Transcribe on the WAV, then Groq Whisper.
pub async fn transcribe_audio(
    file_path: PathBuf,
    keys: &ApiKeys,
    system_prompt: Option<&str>,
    app_context: Option<&crate::context::AppContextInfo>,
) -> Result<String> {
    let vocab_category = app_context.map(|c| c.app_category.as_str());
    let had_voice = crate::audio::last_recording_had_voice();
    let mut transcript: Option<String> = None;

    if let Some(google_key) = keys.google.as_deref() {
        match crate::gemini::take_live_result(crate::gemini::LIVE_RESULT_TIMEOUT).await {
            // An empty live result while the mic clearly heard a voice is suspicious: retry on the WAV.
            Some(live) if !(live.trim().is_empty() && had_voice) => transcript = Some(live),
            _ => {
                let vocab = if had_voice { crate::gemini::vocabulary_terms(vocab_category) } else { Vec::new() };
                match crate::gemini::transcribe_file(&file_path, google_key, &vocab).await {
                    Ok(text) => {
                        crate::latency_mark("gemini transcribe (WAV upload) done");
                        transcript = Some(text);
                    }
                    Err(err) => eprintln!("Gemini transcription failed: {}", err),
                }
            }
        }
    }

    let raw_text = match transcript {
        Some(text) => normalize_app_spelling(text.trim()),
        None => match keys.groq.as_deref() {
            Some(groq_key) => transcribe_with_whisper(&file_path, groq_key, vocab_category, had_voice).await?,
            None => anyhow::bail!("Speech-to-text failed and no Groq fallback key is set"),
        },
    };

    // If an in-depth system prompt is active, run the LLM cleanup pass.
    if let Some(prompt) = system_prompt {
        if !prompt.trim().is_empty() && !raw_text.is_empty() {
            return refine_text_with_llm(&raw_text, keys, prompt, app_context).await;
        }
    }

    Ok(crate::vocabulary::apply_vocabulary_replacements(&raw_text, vocab_category))
}

/// Groq Whisper fallback. Returns the brand-normalized raw transcript.
async fn transcribe_with_whisper(
    file_path: &PathBuf,
    api_key: &str,
    vocab_category: Option<&str>,
    had_voice: bool,
) -> Result<String> {
    let client = http_client();
    let file = File::open(&file_path)
        .await
        .with_context(|| format!("Failed to open audio file at {:?}", file_path))?;

    let stream = FramedRead::new(file, BytesCodec::new());
    let file_part = Part::stream(reqwest::Body::wrap_stream(stream))
        .file_name("recording.wav")
        .mime_str("audio/wav")?;

    // With no voice in the recording, a vocabulary prompt is all Whisper has to
    // go on and it echoes it back. Without one, silence comes back as ".".

    let mut form = Form::new()
        .part("file", file_part)
        .text("model", "whisper-large-v3-turbo")
        .text("response_format", "verbose_json")
        .text("language", "en");
    if had_voice {
        let vocab = crate::vocabulary::resolve_active_vocabulary(vocab_category);
        form = form.text("prompt", crate::vocabulary::whisper_prompt(&vocab));
    }

    let response = client
        .post("https://api.groq.com/openai/v1/audio/transcriptions")
        .bearer_auth(api_key)
        .multipart(form)
        .send()
        .await
        .context("Failed to send transcription request to Groq")?;

    if !response.status().is_success() {
        let err_text = response.text().await.unwrap_or_default();
        anyhow::bail!("Groq Whisper API error: {}", err_text);
    }

    let result: WhisperResponse = response
        .json()
        .await
        .context("Failed to parse Groq Whisper API response")?;

    if looks_like_prompt_echo(&result.text, &result.segments, had_voice) {
        eprintln!("Discarding Whisper prompt echo: {:?}", result.text);
        return Ok(String::new());
    }

    Ok(normalize_app_spelling(result.text.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(avg_logprob: f32, compression_ratio: f32) -> Vec<WhisperSegment> {
        vec![WhisperSegment { avg_logprob, compression_ratio }]
    }

    #[test]
    fn prompt_echoes_from_silence_are_detected() {
        // Real outputs from Groq for silent / room-noise audio with the names prompt.
        assert!(looks_like_prompt_echo(" Akshay, Akshay, Akshay, Akshay.", &seg(-0.423, 1.6), true));
        assert!(looks_like_prompt_echo(" Aijinkya, Apshay, Aephyr, Apesvaraew, Apesvaraew, Apshay, Buhya, Kauja,", &seg(-1.873, 1.448), true));
        assert!(looks_like_prompt_echo(" Kote, Atshay, Akshay, Akshay, Akshay, Akshay, Guna", &seg(-0.823, 3.366), true));
        assert!(looks_like_prompt_echo("Aishek, Aitra, Cot.Aasap, Dihna, Ajinkya, Apshay, Aplaf, Aisak", &seg(-0.5, 1.4), false));
    }

    #[test]
    fn real_dictation_is_kept() {
        let ok = &seg(-0.3, 1.2);
        assert!(!looks_like_prompt_echo("Buy eggs, milk, bread, and butter.", ok, true));
        assert!(!looks_like_prompt_echo("Thanks Rahul, I'll send the deck to Priya and Ankit by EOD.", ok, true));
        assert!(!looks_like_prompt_echo("Let's sync tomorrow about the Kubernetes migration.", ok, false));
        assert!(!looks_like_prompt_echo("", &[], false));
    }

    #[test]
    fn test_normalize_app_spelling() {
        assert_eq!(
            normalize_app_spelling("This application is called Raspur."),
            "This application is called Rusper."
        );
        assert_eq!(
            normalize_app_spelling("I love raspar voice dictation"),
            "I love Rusper voice dictation"
        );
        assert_eq!(
            normalize_app_spelling("rasper is blazingly fast"),
            "Rusper is blazingly fast"
        );
        assert_eq!(
            normalize_app_spelling("Check out Raspur's features"),
            "Check out Rusper's features"
        );
        assert_eq!(
            normalize_app_spelling("RASPUR IS FREE"),
            "RUSPER IS FREE"
        );
        // Ensure unrelated words like raspberry or jasper are not affected
        assert_eq!(
            normalize_app_spelling("I like raspberry and jasper stone"),
            "I like raspberry and jasper stone"
        );
    }

    #[test]
    fn test_sanitize_refined_text() {
        let text_with_think = "<think>Let me shorten this text</think>Here is the clean output";
        assert_eq!(sanitize_refined_text(text_with_think), "Here is the clean output");

        let quoted_text = "\"Cleaned phrase without quotes\"";
        assert_eq!(sanitize_refined_text(quoted_text), "Cleaned phrase without quotes");

        let backtick_text = "`Cleaned phrase without backticks`";
        assert_eq!(sanitize_refined_text(backtick_text), "Cleaned phrase without backticks");
    }

    #[test]
    fn test_sse_parser_handles_split_lines_and_done() {
        let mut parser = SseParser::default();
        let first = parser.push(b"data: {\"choices\":[{\"delta\":{\"content\":\"Hel");
        assert!(first.is_empty());
        let second = parser.push(b"lo\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\" world\"}}]}\n\ndata: [DONE]\n\n");
        assert_eq!(
            second,
            vec![
                SseEvent::Delta("Hello".to_string()),
                SseEvent::Delta(" world".to_string()),
                SseEvent::Done,
            ]
        );
    }

    #[test]
    fn test_sse_parser_handles_split_utf8_and_skips_empty_deltas() {
        let mut parser = SseParser::default();
        let line = "data: {\"choices\":[{\"delta\":{\"content\":\"café\"}}]}\n".as_bytes();
        let split_at = line.len() - 8; // inside the multi-byte 'é'
        let mut events = parser.push(&line[..split_at]);
        events.extend(parser.push(&line[split_at..]));
        events.extend(parser.push(b"data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n"));
        assert_eq!(events, vec![SseEvent::Delta("café".to_string())]);
    }

    #[test]
    fn test_sse_parser_reports_stream_errors() {
        let mut parser = SseParser::default();
        let events = parser.push(b"data: {\"error\":{\"message\":\"rate limited\"}}\n");
        assert!(matches!(events.as_slice(), [SseEvent::Error(msg)] if msg.contains("rate limited")));
    }

    #[test]
    fn test_stream_flag_serialization() {
        // Non-streaming requests must match the original body exactly (model, messages, temperature).
        let plain = serde_json::to_value(ChatCompletionRequest::new("openai/gpt-oss-120b", "s", "u", false)).unwrap();
        let mut keys: Vec<&str> = plain.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        keys.sort();
        assert_eq!(keys, vec!["messages", "model", "temperature"]);

        let streaming = serde_json::to_value(ChatCompletionRequest::new("openai/gpt-oss-120b", "s", "u", true)).unwrap();
        assert_eq!(streaming["stream"], true);
        assert!(streaming.get("reasoning_effort").is_none());
    }

    #[test]
    fn test_smart_edit_prompt_contents() {
        assert!(SMART_EDIT_SYSTEM_PROMPT.contains("SELECTED_TEXT"));
        assert!(SMART_EDIT_SYSTEM_PROMPT.contains("INSTRUCTION"));
        assert!(SMART_EDIT_SYSTEM_PROMPT.contains("Rusper"));
    }
}
