//! Google Gemini client: speech-to-text with Gemini 3.5 Transcribe (live while
//! the user speaks, or one-shot on the finished WAV) and text cleanup with
//! Gemini Flash-Lite. Groq (`groq.rs`) is the fallback for every step.

use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;

const API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";
const LIVE_URL: &str =
    "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
/// Revision the Interactions API docs use in their examples (response shape `steps[]`).
const INTERACTIONS_REVISION: &str = "2026-05-20";

pub const TRANSCRIBE_MODEL: &str = "gemini-3.5-transcribe";
pub const TRANSCRIBE_LIVE_MODEL: &str = "gemini-3.5-transcribe-live";
/// Text models, fastest first. Thinking is set to "minimal" on both.
pub const TEXT_MODELS: &[&str] = &["gemini-3.5-flash-lite", "gemini-3.1-flash-lite"];

/// Google's docs: custom vocabulary works best with up to ~100 terms.
const MAX_VOCAB_TERMS: usize = 100;
/// 100 ms of 16 kHz mono audio, the chunk size the Live docs recommend.
const LIVE_CHUNK_SAMPLES: usize = 1_600;
const LIVE_CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
/// After the key is released, how long to wait for the live transcript before
/// falling back to uploading the WAV.
pub const LIVE_RESULT_TIMEOUT: Duration = Duration::from_millis(3_500);
const FIRST_BYTE_TIMEOUT: Duration = Duration::from_secs(10);
const STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(15);
const UNARY_TIMEOUT: Duration = Duration::from_secs(30);

fn http() -> &'static reqwest::Client {
    crate::groq::http_client()
}

/// Opens the pooled HTTPS connection to Google while the user is still speaking.
pub async fn prewarm_connection(api_key: &str) {
    let request = http().get(format!("{}/models?pageSize=1", API_BASE)).header("x-goog-api-key", api_key).send();
    if let Ok(Ok(res)) = tokio::time::timeout(Duration::from_secs(4), request).await {
        let _ = res.bytes().await;
    }
}

/// The active vocabulary (user words first, then packs), as Gemini's
/// `custom_vocabulary` list.
pub fn vocabulary_terms(category: Option<&str>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    crate::vocabulary::resolve_active_vocabulary(category)
        .into_iter()
        .map(|e| e.word.trim().to_string())
        .filter(|w| !w.is_empty() && seen.insert(w.to_lowercase()))
        .take(MAX_VOCAB_TERMS)
        .collect()
}

// ---------------------------------------------------------------------------
// One-shot transcription (Interactions API)
// ---------------------------------------------------------------------------

/// Transcribes a finished recording with Gemini 3.5 Transcribe in smart mode
/// (fillers removed, self-corrections resolved, formatting applied).
pub async fn transcribe_file(audio_path: &Path, api_key: &str, vocabulary: &[String]) -> Result<String, String> {
    let bytes = tokio::fs::read(audio_path).await.map_err(|e| format!("read audio: {}", e))?;
    let audio_b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);

    let mut transcription_config = json!({ "mode": "smart" });
    if !vocabulary.is_empty() {
        transcription_config["custom_vocabulary"] = json!(vocabulary);
    }
    let body = json!({
        "model": TRANSCRIBE_MODEL,
        "input": [{ "type": "audio", "data": audio_b64, "mime_type": "audio/wav" }],
        "generation_config": { "transcription_config": transcription_config },
    });

    let send = http()
        .post(format!("{}/interactions", API_BASE))
        .header("x-goog-api-key", api_key)
        .header("Api-Revision", INTERACTIONS_REVISION)
        .json(&body)
        .send();
    let res = tokio::time::timeout(UNARY_TIMEOUT, send)
        .await
        .map_err(|_| "Gemini transcribe timed out".to_string())?
        .map_err(|e| format!("Gemini transcribe request error: {}", e))?;

    let status = res.status();
    let text = res.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Gemini transcribe error {}: {}", status, text));
    }
    let value: Value = serde_json::from_str(&text).map_err(|e| format!("Gemini transcribe bad JSON: {}", e))?;
    Ok(extract_interaction_text(&value))
}

/// Pulls the text out of an Interactions response. The docs show the text at
/// `steps[type=model_output].content[type=text].text`; one example reads
/// `outputs[type=text].text` instead, so both are accepted.
pub fn extract_interaction_text(value: &Value) -> String {
    fn texts(blocks: &Value, out: &mut String) {
        for block in blocks.as_array().into_iter().flatten() {
            if block.get("type").and_then(Value::as_str) == Some("text") {
                if let Some(t) = block.get("text").and_then(Value::as_str) {
                    out.push_str(t);
                }
            }
        }
    }

    let mut out = String::new();
    for step in value.get("steps").and_then(Value::as_array).into_iter().flatten() {
        if step.get("type").and_then(Value::as_str) == Some("model_output") {
            texts(step.get("content").unwrap_or(&Value::Null), &mut out);
        }
    }
    if out.is_empty() {
        texts(value.get("outputs").unwrap_or(&Value::Null), &mut out);
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------------------
// Live transcription while the user speaks (Live API, WebSocket)
// ---------------------------------------------------------------------------

struct LiveSession {
    id: u64,
    result: oneshot::Receiver<Result<String, String>>,
}

static LIVE_SESSION_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static LIVE_SESSION: Mutex<Option<LiveSession>> = Mutex::new(None);
/// Where the recorder sends 16 kHz mono samples while a live session is open.
static AUDIO_TAP: Mutex<Option<mpsc::UnboundedSender<Vec<i16>>>> = Mutex::new(None);

/// Called from the audio callback with 16 kHz mono samples.
pub fn push_live_audio(samples: Vec<i16>) {
    if samples.is_empty() {
        return;
    }
    if let Ok(guard) = AUDIO_TAP.lock() {
        if let Some(tx) = guard.as_ref() {
            let _ = tx.send(samples);
        }
    }
}

/// Opens a live transcription session. Call before the recorder starts so no
/// audio is missed; audio is queued until the WebSocket is ready.
pub fn begin_live_session(app: tauri::AppHandle, api_key: String, context_aware: bool) {
    let ui_session = crate::current_session_id();
    let id = LIVE_SESSION_ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    let (audio_tx, audio_rx) = mpsc::unbounded_channel();
    let (result_tx, result_rx) = oneshot::channel();

    if let Ok(mut tap) = AUDIO_TAP.lock() {
        *tap = Some(audio_tx);
    }
    if let Ok(mut session) = LIVE_SESSION.lock() {
        *session = Some(LiveSession { id, result: result_rx });
    }

    tauri::async_runtime::spawn(async move {
        // Vocabulary for the app being dictated into (the HUD isn't up yet, so the
        // foreground window is still the target). Done here, off the recorder's path.
        let category = context_aware.then(|| crate::context::get_active_app_context().app_category);
        let vocabulary = vocabulary_terms(category.as_deref());
        let outcome = run_live_session(&api_key, &vocabulary, audio_rx, Some((app, ui_session))).await;
        if let Err(err) = &outcome {
            eprintln!("Gemini live session {} failed: {}", id, err);
        }
        let _ = result_tx.send(outcome);
    });
}

/// The recording stopped: close the audio stream so the server finalizes.
pub fn end_live_audio() {
    if let Ok(mut tap) = AUDIO_TAP.lock() {
        *tap = None;
    }
}

/// Drops the current live session without waiting for its result.
pub fn cancel_live_session() {
    end_live_audio();
    if let Ok(mut session) = LIVE_SESSION.lock() {
        *session = None;
    }
}

/// Waits for the live transcript of the session that just ended. `None` means
/// there was no live session (or it failed / took too long) and the caller
/// should transcribe the WAV instead.
pub async fn take_live_result(timeout: Duration) -> Option<String> {
    end_live_audio();
    let session = LIVE_SESSION.lock().ok().and_then(|mut g| g.take())?;
    match tokio::time::timeout(timeout, session.result).await {
        Ok(Ok(Ok(text))) => {
            crate::latency_mark(&format!("gemini live transcript ready (session {})", session.id));
            Some(text)
        }
        Ok(Ok(Err(_))) | Ok(Err(_)) => None,
        Err(_) => {
            crate::latency_mark("gemini live transcript timed out, uploading WAV instead");
            None
        }
    }
}

fn pcm_chunk_message(samples: &[i16]) -> String {
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for s in samples {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    json!({
        "realtimeInput": {
            "audio": {
                "data": base64::engine::general_purpose::STANDARD.encode(bytes),
                "mimeType": "audio/pcm;rate=16000",
            }
        }
    })
    .to_string()
}

fn live_setup_message(vocabulary: &[String]) -> String {
    let mut transcription = json!({ "mode": "SMART" });
    if !vocabulary.is_empty() {
        transcription["customVocabulary"] = json!(vocabulary);
    }
    json!({
        "setup": {
            "model": format!("models/{}", TRANSCRIBE_LIVE_MODEL),
            "generationConfig": { "responseModalities": ["TEXT"] },
            // Push-to-talk: we say when speech starts and ends.
            "realtimeInputConfig": { "automaticActivityDetection": { "disabled": true } },
            "inputAudioTranscription": transcription,
        }
    })
    .to_string()
}

/// What one server message tells us.
#[derive(Debug, Default, PartialEq)]
pub struct LiveUpdate {
    /// Final transcript. In SMART mode it is cumulative, so it replaces the previous one.
    pub transcript: Option<String>,
    pub interim: Option<String>,
    pub turn_done: bool,
    pub error: Option<String>,
}

pub fn parse_live_message(raw: &str) -> LiveUpdate {
    let mut update = LiveUpdate::default();
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return update;
    };
    if let Some(err) = value.get("error") {
        update.error = Some(err.to_string());
    }
    if let Some(content) = value.get("serverContent") {
        update.transcript = content
            .get("inputTranscription")
            .and_then(|t| t.get("text"))
            .and_then(Value::as_str)
            .map(str::to_string);
        update.interim = content
            .get("interimInputTranscription")
            .and_then(|t| t.get("text"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let flag = |name: &str| content.get(name).and_then(Value::as_bool).unwrap_or(false);
        update.turn_done = flag("turnComplete") || flag("generationComplete");
    }
    update
}

/// Live words for the review card: what's settled so far plus the current guess.
fn live_text(transcript: &str, interim: &str) -> String {
    let joined = match (transcript.trim(), interim.trim()) {
        (t, "") => t.to_string(),
        ("", i) => i.to_string(),
        (t, i) => format!("{} {}", t, i),
    };
    crate::groq::normalize_app_spelling(&joined)
}

/// `show_words`: where to send live words as they arrive (the HUD and its session id).
async fn run_live_session(
    api_key: &str,
    vocabulary: &[String],
    mut audio_rx: mpsc::UnboundedReceiver<Vec<i16>>,
    show_words: Option<(tauri::AppHandle, u64)>,
) -> Result<String, String> {
    use tauri::Emitter;
    let url = format!("{}?key={}", LIVE_URL, api_key);
    let (ws, _) = tokio::time::timeout(LIVE_CONNECT_TIMEOUT, tokio_tungstenite::connect_async(url.as_str()))
        .await
        .map_err(|_| "live connect timed out".to_string())?
        .map_err(|e| format!("live connect failed: {}", e))?;
    let (mut sink, mut stream) = ws.split();

    let send = |text: String| Message::Text(text.into());
    sink.send(send(live_setup_message(vocabulary))).await.map_err(|e| e.to_string())?;
    sink.send(send(json!({ "realtimeInput": { "activityStart": {} } }).to_string()))
        .await
        .map_err(|e| e.to_string())?;

    let mut pending: Vec<i16> = Vec::with_capacity(LIVE_CHUNK_SAMPLES * 2);
    let mut audio_open = true;
    let mut ended_at: Option<Instant> = None;
    let mut transcript = String::new();
    let mut interim = String::new();

    loop {
        tokio::select! {
            samples = audio_rx.recv(), if audio_open => match samples {
                Some(samples) => {
                    pending.extend(samples);
                    while pending.len() >= LIVE_CHUNK_SAMPLES {
                        let chunk: Vec<i16> = pending.drain(..LIVE_CHUNK_SAMPLES).collect();
                        sink.send(send(pcm_chunk_message(&chunk))).await.map_err(|e| e.to_string())?;
                    }
                }
                None => {
                    // Recording stopped: flush the tail and close the turn.
                    if !pending.is_empty() {
                        let tail = std::mem::take(&mut pending);
                        sink.send(send(pcm_chunk_message(&tail))).await.map_err(|e| e.to_string())?;
                    }
                    sink.send(send(json!({ "realtimeInput": { "activityEnd": {} } }).to_string()))
                        .await
                        .map_err(|e| e.to_string())?;
                    audio_open = false;
                    ended_at = Some(Instant::now());
                }
            },
            message = stream.next() => {
                let raw = match message {
                    Some(Ok(Message::Text(t))) => t.to_string(),
                    // The Live API also sends JSON in binary frames.
                    Some(Ok(Message::Binary(b))) => String::from_utf8_lossy(&b).to_string(),
                    Some(Ok(Message::Close(frame))) => {
                        return finish_or_fail(transcript, interim, ended_at, format!("server closed: {:?}", frame));
                    }
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => return finish_or_fail(transcript, interim, ended_at, e.to_string()),
                    None => return finish_or_fail(transcript, interim, ended_at, "stream ended".to_string()),
                };
                let update = parse_live_message(&raw);
                if let Some(err) = update.error {
                    return Err(format!("live API error: {}", err));
                }
                let changed = update.transcript.is_some() || update.interim.is_some();
                if let Some(text) = update.transcript {
                    transcript = text;
                    // The final text now covers what the guess was showing.
                    interim.clear();
                }
                if let Some(text) = update.interim {
                    interim = text;
                }
                if let (true, Some((app, session))) = (changed, show_words.as_ref()) {
                    let _ = app.emit(
                        "live-transcript",
                        json!({ "session": session, "text": live_text(&transcript, &interim) }),
                    );
                }
                if update.turn_done && ended_at.is_some() {
                    let _ = sink.close().await;
                    return Ok(transcript.trim().to_string());
                }
            }
        }
    }
}

/// The socket closed. After the audio ended, a final transcript is good enough;
/// before that (or with nothing final), let the WAV upload take over.
fn finish_or_fail(transcript: String, _interim: String, ended_at: Option<Instant>, reason: String) -> Result<String, String> {
    if ended_at.is_some() && !transcript.trim().is_empty() {
        Ok(transcript.trim().to_string())
    } else {
        Err(reason)
    }
}

// ---------------------------------------------------------------------------
// Text generation (Flash-Lite)
// ---------------------------------------------------------------------------

fn text_request_body(system_prompt: &str, user_payload: &str) -> Value {
    json!({
        "systemInstruction": { "parts": [{ "text": system_prompt }] },
        "contents": [{ "role": "user", "parts": [{ "text": user_payload }] }],
        "generationConfig": { "thinkingConfig": { "thinkingLevel": "minimal" } },
    })
}

/// Text of a `generateContent` response (or one streamed chunk), skipping thought parts.
pub fn extract_candidate_text(value: &Value) -> String {
    let mut out = String::new();
    let parts = value
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    for part in parts {
        if part.get("thought").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if let Some(t) = part.get("text").and_then(Value::as_str) {
            out.push_str(t);
        }
    }
    out
}

pub async fn generate_text(model: &str, system_prompt: &str, user_payload: &str, api_key: &str) -> Result<String, String> {
    let send = http()
        .post(format!("{}/models/{}:generateContent", API_BASE, model))
        .header("x-goog-api-key", api_key)
        .json(&text_request_body(system_prompt, user_payload))
        .send();
    let res = tokio::time::timeout(UNARY_TIMEOUT, send)
        .await
        .map_err(|_| "timed out".to_string())?
        .map_err(|e| format!("request error: {}", e))?;
    let status = res.status();
    let body = res.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("error {}: {}", status, body));
    }
    let value: Value = serde_json::from_str(&body).map_err(|e| format!("bad JSON: {}", e))?;
    Ok(extract_candidate_text(&value))
}

/// Splits a `text/event-stream` body into `data:` payloads. Network chunks can
/// split a line (or a UTF-8 character) anywhere, so bytes are buffered.
#[derive(Default)]
pub struct DataLineParser {
    pending: Vec<u8>,
}

impl DataLineParser {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.pending.extend_from_slice(chunk);
        let mut out = Vec::new();
        while let Some(pos) = self.pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line);
            if let Some(data) = line.trim().strip_prefix("data:") {
                out.push(data.trim().to_string());
            }
        }
        out
    }
}

/// Streams one model's answer into `tx`. Returns the full text, or an error if
/// the model failed before producing any text (so the caller can try the next one).
pub async fn stream_text(
    model: &str,
    system_prompt: &str,
    user_payload: &str,
    api_key: &str,
    tx: &mpsc::UnboundedSender<String>,
) -> Result<String, String> {
    let started = Instant::now();
    let send = http()
        .post(format!("{}/models/{}:streamGenerateContent?alt=sse", API_BASE, model))
        .header("x-goog-api-key", api_key)
        .json(&text_request_body(system_prompt, user_payload))
        .send();
    let res = tokio::time::timeout(FIRST_BYTE_TIMEOUT, send)
        .await
        .map_err(|_| "timed out before responding".to_string())?
        .map_err(|e| format!("request error: {}", e))?;
    if !res.status().is_success() {
        let status = res.status();
        let body = res.text().await.unwrap_or_default();
        return Err(format!("error {}: {}", status, body));
    }

    let mut body = res.bytes_stream();
    let mut parser = DataLineParser::default();
    let mut full = String::new();
    loop {
        let wait = if full.is_empty() { FIRST_BYTE_TIMEOUT } else { STREAM_IDLE_TIMEOUT };
        let next = match tokio::time::timeout(wait, body.next()).await {
            Ok(next) => next,
            Err(_) if full.is_empty() => return Err(format!("no data for {:?}", wait)),
            Err(_) => break,
        };
        let bytes = match next {
            Some(Ok(bytes)) => bytes,
            Some(Err(e)) if full.is_empty() => return Err(e.to_string()),
            Some(Err(_)) | None => break,
        };
        for data in parser.push(&bytes) {
            let Ok(value) = serde_json::from_str::<Value>(&data) else { continue };
            if let Some(err) = value.get("error") {
                if full.is_empty() {
                    return Err(err.to_string());
                }
                break;
            }
            let delta = extract_candidate_text(&value);
            if delta.is_empty() {
                continue;
            }
            if full.is_empty() {
                crate::latency_mark(&format!(
                    "first AI token from {} ({} ms after request)",
                    model,
                    started.elapsed().as_millis()
                ));
            }
            full.push_str(&delta);
            if tx.send(delta).is_err() {
                return Ok(full);
            }
        }
    }
    if full.is_empty() {
        Err("returned no text".to_string())
    } else {
        Ok(full)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interaction_text_from_steps_or_outputs() {
        let steps = json!({
            "status": "completed",
            "steps": [
                { "type": "user_input", "content": [{ "type": "text", "text": "ignored" }] },
                { "type": "model_output", "content": [{ "type": "text", "text": " Meet on Wednesday at 2:00 PM. " }] }
            ]
        });
        assert_eq!(extract_interaction_text(&steps), "Meet on Wednesday at 2:00 PM.");

        let outputs = json!({ "outputs": [{ "type": "text", "text": "Hello there." }] });
        assert_eq!(extract_interaction_text(&outputs), "Hello there.");
        assert_eq!(extract_interaction_text(&json!({})), "");
    }

    #[test]
    fn live_messages_are_parsed() {
        let final_msg = r#"{"serverContent":{"inputTranscription":{"text":"Hello world."},"turnComplete":true}}"#;
        assert_eq!(
            parse_live_message(final_msg),
            LiveUpdate { transcript: Some("Hello world.".into()), interim: None, turn_done: true, error: None }
        );
        let interim = r#"{"serverContent":{"interimInputTranscription":{"text":"Hel"}}}"#;
        assert_eq!(parse_live_message(interim).interim.as_deref(), Some("Hel"));
        assert!(!parse_live_message(interim).turn_done);
        assert!(parse_live_message(r#"{"setupComplete":{}}"#) == LiveUpdate::default());
        assert!(parse_live_message(r#"{"error":{"code":400}}"#).error.is_some());
    }

    #[test]
    fn setup_message_uses_push_to_talk_and_vocabulary() {
        let setup: Value = serde_json::from_str(&live_setup_message(&["Rusper".into()])).unwrap();
        assert_eq!(setup["setup"]["model"], "models/gemini-3.5-transcribe-live");
        assert_eq!(setup["setup"]["realtimeInputConfig"]["automaticActivityDetection"]["disabled"], true);
        assert_eq!(setup["setup"]["inputAudioTranscription"]["mode"], "SMART");
        assert_eq!(setup["setup"]["inputAudioTranscription"]["customVocabulary"][0], "Rusper");
        let no_vocab: Value = serde_json::from_str(&live_setup_message(&[])).unwrap();
        assert!(no_vocab["setup"]["inputAudioTranscription"].get("customVocabulary").is_none());
    }

    #[test]
    fn pcm_chunks_are_little_endian_base64() {
        let msg: Value = serde_json::from_str(&pcm_chunk_message(&[1, -2])).unwrap();
        let data = msg["realtimeInput"]["audio"]["data"].as_str().unwrap();
        let bytes = base64::engine::general_purpose::STANDARD.decode(data).unwrap();
        assert_eq!(bytes, vec![1, 0, 0xFE, 0xFF]);
        assert_eq!(msg["realtimeInput"]["audio"]["mimeType"], "audio/pcm;rate=16000");
    }

    #[test]
    fn live_text_joins_settled_words_and_guess() {
        assert_eq!(live_text("Hello there.", "how are"), "Hello there. how are");
        assert_eq!(live_text("", "raspur is"), "Rusper is");
        assert_eq!(live_text("Done.", ""), "Done.");
        assert_eq!(live_text("", ""), "");
    }

    #[test]
    fn candidate_text_skips_thoughts() {
        let v = json!({ "candidates": [{ "content": { "parts": [
            { "text": "thinking...", "thought": true },
            { "text": "Final " },
            { "text": "answer." }
        ] } }] });
        assert_eq!(extract_candidate_text(&v), "Final answer.");
    }

    /// Speaks `text` with Windows' built-in voice into a 16 kHz mono WAV.
    #[cfg(windows)]
    fn tts_wav(text: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join("rusper_gemini_smoke.wav");
        let script = format!(
            "Add-Type -AssemblyName System.Speech; \
             $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             $f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono); \
             $s.SetOutputToWaveFile('{}', $f); $s.Speak('{}'); $s.Dispose()",
            path.display(),
            text.replace('\'', "''")
        );
        let status = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .status()
            .expect("run powershell");
        assert!(status.success(), "TTS failed");
        path
    }

    /// Live end-to-end check against Google. Needs GEMINI_API_KEY (env or .env):
    /// `cargo test --manifest-path src-tauri/Cargo.toml google_smoke -- --ignored --nocapture`
    #[cfg(windows)]
    #[tokio::test]
    #[ignore]
    async fn google_smoke() {
        let _ = dotenvy::from_path("../.env");
        let key = crate::keys::get_saved_google_key().expect("set GEMINI_API_KEY in .env");
        let wav = tts_wav("Let's meet on Tuesday, um, actually no, Wednesday at two. Rusper should be spelled right.");
        let vocab = vec!["Rusper".to_string()];

        let t = Instant::now();
        let unary = transcribe_file(&wav, &key, &vocab).await;
        println!("[unary transcribe] {} ms: {:?}", t.elapsed().as_millis(), unary);

        let samples: Vec<i16> = hound::WavReader::open(&wav).unwrap().samples::<i16>().map(Result::unwrap).collect();
        let (tx, rx) = mpsc::unbounded_channel();
        let live = tokio::spawn({
            let key = key.clone();
            let vocab = vocab.clone();
            async move { run_live_session(&key, &vocab, rx, None).await }
        });
        // Feed audio at real-time pace, like the microphone does.
        for chunk in samples.chunks(LIVE_CHUNK_SAMPLES) {
            tx.send(chunk.to_vec()).unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let released = Instant::now();
        drop(tx);
        let live = live.await.unwrap();
        println!("[live transcribe] {} ms after release: {:?}", released.elapsed().as_millis(), live);

        for model in TEXT_MODELS {
            let t = Instant::now();
            let out = generate_text(model, "Fix the grammar. Output only the fixed text.", "me and him goes to store", &key).await;
            println!("[{} generate] {} ms: {:?}", model, t.elapsed().as_millis(), out);

            let (stx, mut srx) = mpsc::unbounded_channel();
            let t = Instant::now();
            let streamed = stream_text(model, "Fix the grammar. Output only the fixed text.", "me and him goes to store", &key, &stx).await;
            drop(stx);
            let mut deltas = 0;
            while srx.recv().await.is_some() {
                deltas += 1;
            }
            println!("[{} stream] {} ms, {} chunks: {:?}", model, t.elapsed().as_millis(), deltas, streamed);
        }

        assert!(unary.is_ok() || live.is_ok(), "both Google transcription paths failed");
    }

    #[test]
    fn data_lines_survive_split_chunks() {
        let mut p = DataLineParser::default();
        assert!(p.push(b"data: {\"a\":").is_empty());
        assert_eq!(p.push(b"1}\r\n\r\ndata: {\"b\":2}\n"), vec!["{\"a\":1}".to_string(), "{\"b\":2}".to_string()]);
    }
}
