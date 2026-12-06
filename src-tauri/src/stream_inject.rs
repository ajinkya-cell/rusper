//! Streams LLM dictation output into the focused app phrase by phrase.
//!
//! Raw token deltas → `PhraseBuffer` (cleanup + segmentation) → a blocking
//! injector thread that pastes each phrase as soon as it is ready, using the
//! same `copy_and_inject_text` path as a normal single-paste dictation.
//! Smart Edit never goes through here: it must replace the selection atomically.

use std::sync::mpsc::{Receiver, Sender};

use tauri::AppHandle;
use tokio::sync::mpsc::unbounded_channel;

use crate::injector;
use crate::vocabulary::{self, VocabularyEntry, VocabularyMatcher};

/// Release a phrase after this many words even without punctuation.
const MAX_WORDS_PER_PHRASE: usize = 8;
/// Non-space chars to see before deciding whether the output starts with a wrapper.
const START_GUARD_CHARS: usize = 12;

const WRAPPER_CHARS: &[char] = &['"', '\'', '`'];

/// Collects raw deltas and releases cleaned phrases at natural boundaries.
pub struct PhraseBuffer {
    buf: String,
    started: bool,
    vocab: VocabularyMatcher,
}

/// Same unicode-space cleanup `groq::sanitize_refined_text` applies to full responses
/// (models emit e.g. a narrow no-break space in "2:00 PM").
fn normalize_unicode_spaces(text: &str) -> String {
    text.replace(['\u{00A0}', '\u{202F}', '\u{2007}'], " ").replace('\u{FEFF}', "")
}

impl PhraseBuffer {
    pub fn new(vocab: Vec<VocabularyEntry>) -> Self {
        // Compile the vocabulary regexes once per dictation, not once per phrase.
        Self { buf: String::new(), started: false, vocab: VocabularyMatcher::new(&vocab) }
    }

    pub fn push(&mut self, delta: &str) -> Vec<String> {
        self.buf.push_str(&normalize_unicode_spaces(delta));
        if !self.started && !self.resolve_start(false) {
            return Vec::new();
        }

        let mut phrases = Vec::new();
        while let Some(cut) = find_cut(&self.buf) {
            let phrase: String = self.buf.drain(..cut).collect();
            phrases.push(self.clean(&phrase));
        }
        phrases.retain(|p| !p.is_empty());
        phrases
    }

    /// Flushes what's left once the stream has ended, dropping trailing wrappers.
    pub fn finish(mut self) -> Option<String> {
        if !self.started {
            self.resolve_start(true);
        }
        let mut rest = self.buf.trim_end().to_string();
        loop {
            let before = rest.len();
            if let Some(stripped) = rest.strip_suffix("```") {
                rest = stripped.trim_end().to_string();
            }
            rest = rest.trim_end_matches(WRAPPER_CHARS).trim_end().to_string();
            if rest.len() == before {
                break;
            }
        }
        let cleaned = self.clean(&rest);
        if cleaned.is_empty() {
            None
        } else {
            Some(cleaned)
        }
    }

    /// Strips a leading `<think>…</think>`, code fence line, or quote — the same
    /// wrappers `groq::sanitize_refined_text` removes from complete responses.
    /// Returns false while more text is needed to decide.
    fn resolve_start(&mut self, at_end: bool) -> bool {
        let trimmed = self.buf.trim_start();

        if trimmed.starts_with("<think>") {
            match trimmed.find("</think>") {
                Some(end) => self.buf = trimmed[end + "</think>".len()..].to_string(),
                None if at_end => self.buf.clear(),
                None => return false,
            }
            return self.resolve_start(at_end);
        }

        if trimmed.starts_with("```") {
            match trimmed.find('\n') {
                Some(nl) => self.buf = trimmed[nl + 1..].to_string(),
                None if at_end => self.buf.clear(),
                None => return false,
            }
            return self.resolve_start(at_end);
        }

        let visible = trimmed.chars().filter(|c| !c.is_whitespace()).count();
        if visible < START_GUARD_CHARS && !at_end {
            // A wrapper like "<think>", "```" or '"""' may still be arriving piecewise.
            let maybe_wrapper = trimmed.starts_with('<')
                || trimmed.starts_with('`')
                || trimmed.chars().all(|c| WRAPPER_CHARS.contains(&c));
            if maybe_wrapper || visible < 3 {
                return false;
            }
        }

        self.buf = trimmed.trim_start_matches(WRAPPER_CHARS).trim_start().to_string();
        self.started = true;
        true
    }

    fn clean(&self, phrase: &str) -> String {
        let normalized = crate::groq::normalize_app_spelling(phrase);
        self.vocab.apply(&normalized)
    }
}

/// Byte index just past the first phrase boundary: the whitespace after
/// sentence/clause punctuation, a newline, or the whitespace ending the Nth word.
/// Only ever cuts at whitespace, so words are never split.
fn find_cut(s: &str) -> Option<usize> {
    let mut prev: Option<char> = None;
    let mut words = 0;
    let mut in_word = false;

    for (i, c) in s.char_indices() {
        if c == '\n' {
            return Some(i + 1);
        }
        if c.is_whitespace() {
            if in_word {
                words += 1;
                in_word = false;
                let after_punct = matches!(prev, Some('.' | '!' | '?' | ',' | ';' | ':'));
                if after_punct || words >= MAX_WORDS_PER_PHRASE {
                    return Some(i + c.len_utf8());
                }
            }
        } else {
            in_word = true;
        }
        prev = Some(c);
    }
    None
}

#[derive(Debug, Default)]
pub struct InjectOutcome {
    pub injected_any: bool,
    /// The user switched windows mid-stream; the rest went to the clipboard.
    pub moved_away: bool,
}

pub struct StreamResult {
    /// Cleaned text, exactly as delivered to the app (or clipboard).
    pub text: String,
    pub outcome: InjectOutcome,
    pub model: Option<&'static str>,
}

fn set_clipboard(text: &str) {
    if let Ok(mut clipboard) = arboard::Clipboard::new() {
        let _ = clipboard.set_text(text);
    }
}

/// Blocking consumer: pastes each phrase as it arrives (via the same
/// `copy_and_inject_text` a normal dictation uses) until the channel closes,
/// the session is superseded, or the user switches to another window.
fn inject_loop(phrases: Receiver<String>, session_id: u64, on_first_injection: impl FnOnce()) -> InjectOutcome {
    let mut outcome = InjectOutcome::default();
    let mut on_first = Some(on_first_injection);
    let mut pasted = String::new();
    let mut rest = String::new();
    let mut stopped = false;

    while let Ok(first) = phrases.recv() {
        // Each paste costs ~150 ms, and Groq often delivers the rest of the text
        // while we paste: take everything already queued in one paste.
        let mut phrase = first;
        while let Ok(more) = phrases.try_recv() {
            phrase.push_str(&more);
        }

        if stopped {
            rest.push_str(&phrase);
            continue;
        }
        if !crate::is_current_session(session_id) {
            // A new dictation started: drop the receiver so the LLM stream stops too.
            return outcome;
        }
        if outcome.injected_any && !injector::target_still_foreground() {
            outcome.moved_away = true;
            stopped = true;
            rest.push_str(&phrase);
            continue;
        }

        match injector::copy_and_inject_text(&phrase) {
            Ok(()) => {
                pasted.push_str(&phrase);
                crate::latency_mark(&format!("pasted {} chars", phrase.len()));
                if !outcome.injected_any {
                    outcome.injected_any = true;
                    if let Some(f) = on_first.take() {
                        f();
                    }
                }
            }
            Err(err) => {
                eprintln!("Streaming paste failed: {}", err);
                stopped = true;
                rest.push_str(&phrase);
            }
        }
    }

    if outcome.moved_away {
        if !rest.trim().is_empty() {
            set_clipboard(rest.trim_start());
        }
    } else if outcome.injected_any && !pasted.trim().is_empty() {
        // Leave the whole dictation on the clipboard, like the single-paste flow did.
        set_clipboard(pasted.trim());
    }

    outcome
}

/// Streams the dictation cleanup for `raw_text` straight into the target app.
///
/// `on_first_injection` fires (from the injector thread) the moment the first
/// phrase lands, so the HUD can switch from "Transcribing…" to "Writing…".
/// Returns `Err` only if no model produced any text; the caller then falls back
/// to an atomic paste of the raw transcript.
pub async fn stream_dictation(
    app: &AppHandle,
    session_id: u64,
    raw_text: &str,
    keys: &crate::keys::ApiKeys,
    system_prompt: &str,
    app_context: Option<&crate::context::AppContextInfo>,
) -> Result<StreamResult, String> {
    let (system, user) = crate::groq::build_dictation_messages(raw_text, system_prompt, app_context);
    let vocab: Vec<VocabularyEntry> =
        vocabulary::resolve_active_vocabulary(app_context.map(|c| c.app_category.as_str()));

    let (delta_tx, mut delta_rx) = unbounded_channel::<String>();
    let (phrase_tx, phrase_rx): (Sender<String>, Receiver<String>) = std::sync::mpsc::channel();

    let handle = app.clone();
    let injector_task = tokio::task::spawn_blocking(move || {
        inject_loop(phrase_rx, session_id, move || {
            crate::mark_session_writing(&handle, session_id);
        })
    });

    let keys_owned = keys.clone();
    let llm = async move {
        // delta_tx is dropped when this future completes, which ends the segmenter.
        let tx = delta_tx;
        crate::groq::stream_llm_with_fallback(&system, &user, &keys_owned, &tx).await
    };

    let segmenter = async move {
        let mut buffer = PhraseBuffer::new(vocab);
        let mut delivered = String::new();
        let mut cancelled = false;
        while let Some(delta) = delta_rx.recv().await {
            for phrase in buffer.push(&delta) {
                delivered.push_str(&phrase);
                if phrase_tx.send(phrase).is_err() {
                    cancelled = true;
                }
            }
            if cancelled {
                // Dropping delta_rx makes the LLM stream stop on its next send.
                break;
            }
        }
        drop(delta_rx);
        if !cancelled {
            if let Some(last) = buffer.finish() {
                delivered.push_str(&last);
                let _ = phrase_tx.send(last);
            }
        }
        drop(phrase_tx);
        delivered
    };

    let (llm_result, delivered) = tokio::join!(llm, segmenter);
    let outcome = injector_task.await.unwrap_or_default();

    match llm_result {
        Ok((_, model)) => Ok(StreamResult { text: delivered, outcome, model: Some(model) }),
        Err(err) if delivered.is_empty() => Err(err),
        Err(_) => Ok(StreamResult { text: delivered, outcome, model: None }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(buf: &mut PhraseBuffer, deltas: &[&str]) -> Vec<String> {
        deltas.iter().flat_map(|d| buf.push(d)).collect()
    }

    fn vocab_entry(word: &str, sounds_like: Option<&str>) -> VocabularyEntry {
        VocabularyEntry {
            id: word.to_lowercase(),
            word: word.to_string(),
            category: None,
            sounds_like: sounds_like.map(|s| s.to_string()),
            enabled: true,
            prompt_only: false,
        }
    }

    #[test]
    fn splits_on_punctuation_and_never_mid_word() {
        let mut buf = PhraseBuffer::new(vec![]);
        let phrases = feed(&mut buf, &["Hello there, ", "how are", " you today? I am", " fine."]);
        assert_eq!(phrases, vec!["Hello there, ", "how are you today? "]);
        assert_eq!(buf.finish().as_deref(), Some("I am fine."));
    }

    #[test]
    fn splits_long_runs_by_word_count() {
        let mut buf = PhraseBuffer::new(vec![]);
        let phrases = feed(&mut buf, &["one two three four five six seven eight nine ten"]);
        assert_eq!(phrases, vec!["one two three four five six seven eight "]);
        assert_eq!(buf.finish().as_deref(), Some("nine ten"));
    }

    #[test]
    fn newline_is_a_boundary() {
        let mut buf = PhraseBuffer::new(vec![]);
        let phrases = feed(&mut buf, &["Hi Team,\nQuick update here"]);
        assert_eq!(phrases, vec!["Hi Team,\n"]);
    }

    #[test]
    fn whole_output_concatenates_back() {
        let input = "Schedule the meeting for 2:00 PM in room 4A. Tell John, please, by Friday!";
        let mut buf = PhraseBuffer::new(vec![]);
        let mut out: String = input
            .chars()
            .flat_map(|c| buf.push(&c.to_string()))
            .collect();
        out.push_str(&buf.finish().unwrap_or_default());
        assert_eq!(out, input);
    }

    #[test]
    fn strips_leading_quote_and_trailing_quote() {
        let mut buf = PhraseBuffer::new(vec![]);
        let mut out: String = feed(&mut buf, &["\"Ship the ", "release today.\""]).concat();
        out.push_str(&buf.finish().unwrap_or_default());
        assert_eq!(out, "Ship the release today.");
    }

    #[test]
    fn strips_code_fence_wrapper() {
        let mut buf = PhraseBuffer::new(vec![]);
        let mut out: String = feed(&mut buf, &["``", "`text\nRun the build", " now.\n```"]).concat();
        out.push_str(&buf.finish().unwrap_or_default());
        assert_eq!(out.trim_end(), "Run the build now.");
    }

    #[test]
    fn strips_think_block_streamed_in_pieces() {
        let mut buf = PhraseBuffer::new(vec![]);
        let mut out: String = feed(&mut buf, &["<thi", "nk>plan the answer</th", "ink>Deploy it now."]).concat();
        out.push_str(&buf.finish().unwrap_or_default());
        assert_eq!(out, "Deploy it now.");
    }

    #[test]
    fn applies_brand_spelling_and_vocabulary_per_phrase() {
        let mut buf = PhraseBuffer::new(vec![vocab_entry("TypeScript", Some("type script"))]);
        let mut out: String = feed(&mut buf, &["I love raspur ", "and type script."]).concat();
        out.push_str(&buf.finish().unwrap_or_default());
        assert_eq!(out, "I love Rusper and TypeScript.");
    }

    #[test]
    fn short_output_is_flushed_at_end() {
        let mut buf = PhraseBuffer::new(vec![]);
        assert!(feed(&mut buf, &["Yes."]).is_empty());
        assert_eq!(buf.finish().as_deref(), Some("Yes."));
    }

    #[test]
    fn narrow_no_break_space_is_normalized_like_the_old_path() {
        let mut buf = PhraseBuffer::new(vec![]);
        let deltas = ["Schedule", " the", " call", " for", " Wednesday", " at", " ", "2", ":", "00", "\u{202f}", "PM", "."];
        let mut out: String = feed(&mut buf, &deltas).concat();
        out.push_str(&buf.finish().unwrap_or_default());
        assert_eq!(out, "Schedule the call for Wednesday at 2:00 PM.");
    }

    #[test]
    fn users_example_sentence_survives_streaming_intact() {
        let model_output = "Let's see if Rusper is working fine or not.";
        let mut buf = PhraseBuffer::new(vec![vocab_entry("Rusper", Some("Raspur, Raspar, Rosper, Rasper"))]);
        // Deltas the way an LLM streams them: sub-word tokens.
        let deltas = ["Let", "'s", " see", " if", " Rus", "per", " is", " working", " fine", " or", " not", "."];
        let mut out: String = feed(&mut buf, &deltas).concat();
        out.push_str(&buf.finish().unwrap_or_default());
        assert_eq!(out, model_output);
    }
}
