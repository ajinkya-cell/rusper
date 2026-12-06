//! API keys for both providers. Google (AI Studio / Gemini) is the primary
//! engine; Groq is the fallback. Either key alone is enough to dictate.

use crate::state::AppState;

#[derive(Clone, Default, Debug)]
pub struct ApiKeys {
    pub google: Option<String>,
    pub groq: Option<String>,
}

impl ApiKeys {
    pub fn any(&self) -> bool {
        self.google.is_some() || self.groq.is_some()
    }

    /// Keys from memory first, then disk, then the environment.
    pub fn resolve(state: &AppState) -> Self {
        let google = state
            .google_api_key
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .and_then(|k| sanitize_google_key(&k))
            .or_else(get_saved_google_key);
        let groq = state
            .custom_api_key
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .and_then(|k| crate::commands::sanitize_key(&k))
            .or_else(crate::commands::get_saved_api_key);
        Self { google, groq }
    }

    /// The error shown when neither provider is configured.
    pub fn missing_error() -> String {
        "No API key found. Add a Google AI Studio key (or a Groq key) in the Dashboard.".to_string()
    }
}

fn strip_quotes(raw: &str) -> String {
    raw.trim().trim_matches('"').trim_matches('\'').trim().to_string()
}

/// AI Studio keys are a single token (usually `AIza...`). Reject anything with
/// whitespace, anything too short to be a key, and Groq keys pasted in the wrong box.
pub fn sanitize_google_key(raw: &str) -> Option<String> {
    let cleaned = strip_quotes(raw);
    let plausible = cleaned.len() >= 20
        && !cleaned.chars().any(char::is_whitespace)
        && !cleaned.starts_with("gsk_");
    plausible.then_some(cleaned)
}

fn google_key_path() -> std::path::PathBuf {
    crate::commands::get_config_dir().join("flow_dictate_google_key.txt")
}

pub fn get_saved_google_key() -> Option<String> {
    if let Ok(content) = std::fs::read_to_string(google_key_path()) {
        if let Some(key) = sanitize_google_key(&content) {
            return Some(key);
        }
    }
    ["GEMINI_API_KEY", "GOOGLE_API_KEY"]
        .iter()
        .find_map(|var| std::env::var(var).ok().and_then(|k| sanitize_google_key(&k)))
}

/// Saves the key, or removes it when `key` is empty.
pub fn save_google_key_to_disk(key: Option<&str>) -> Result<(), String> {
    let path = google_key_path();
    match key {
        Some(k) => std::fs::write(&path, k).map_err(|e| format!("Failed to save Google key: {}", e)),
        None => {
            let _ = std::fs::remove_file(&path);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_key_validation() {
        assert_eq!(
            sanitize_google_key("  \"AIzaSyA1234567890abcdefghijk\" "),
            Some("AIzaSyA1234567890abcdefghijk".to_string())
        );
        assert_eq!(sanitize_google_key("gsk_abcdefghijklmnopqrstuvwxyz"), None);
        assert_eq!(sanitize_google_key("AIza short"), None);
        assert_eq!(sanitize_google_key(""), None);
    }
}
