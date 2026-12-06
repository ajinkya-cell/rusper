use std::sync::{atomic::AtomicBool, Arc, Mutex};
use crate::context::AppContextInfo;

#[derive(Clone)]
pub struct AppState {
    pub is_recording: Arc<AtomicBool>,
    pub current_audio_path: Arc<Mutex<Option<String>>>,
    pub last_transcription: Arc<Mutex<String>>,
    pub custom_api_key: Arc<Mutex<Option<String>>>,
    /// Google AI Studio key (primary engine). `custom_api_key` is the Groq fallback.
    pub google_api_key: Arc<Mutex<Option<String>>>,
    pub dictation_mode: Arc<Mutex<String>>,
    pub system_prompt: Arc<Mutex<String>>,
    pub selected_audio_device: Arc<Mutex<Option<String>>>,
    pub active_app_context: Arc<Mutex<Option<AppContextInfo>>>,
    pub context_aware_enabled: Arc<AtomicBool>,
    pub active_selected_text: Arc<Mutex<Option<String>>>,
    pub smart_edit_clipboard_snapshot: Arc<Mutex<Option<String>>>,
    pub last_base_text: Arc<Mutex<Option<String>>>,
    pub is_smart_edit: Arc<AtomicBool>,
    pub is_capturing_selection: Arc<AtomicBool>,
    pub streaming_enabled: Arc<AtomicBool>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            is_recording: Arc::new(AtomicBool::new(false)),
            current_audio_path: Arc::new(Mutex::new(None)),
            last_transcription: Arc::new(Mutex::new(String::new())),
            custom_api_key: Arc::new(Mutex::new(None)),
            google_api_key: Arc::new(Mutex::new(None)),
            dictation_mode: Arc::new(Mutex::new("interactive".to_string())),
            system_prompt: Arc::new(Mutex::new(String::new())),
            selected_audio_device: Arc::new(Mutex::new(None)),
            active_app_context: Arc::new(Mutex::new(None)),
            context_aware_enabled: Arc::new(AtomicBool::new(true)),
            active_selected_text: Arc::new(Mutex::new(None)),
            smart_edit_clipboard_snapshot: Arc::new(Mutex::new(None)),
            last_base_text: Arc::new(Mutex::new(None)),
            is_smart_edit: Arc::new(AtomicBool::new(false)),
            is_capturing_selection: Arc::new(AtomicBool::new(false)),
            streaming_enabled: Arc::new(AtomicBool::new(true)),
        }
    }
}

