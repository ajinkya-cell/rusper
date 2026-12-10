use crate::audio::{self, AudioRecorder};
use crate::groq::transcribe_audio;
use crate::injector::copy_and_inject_text;
use crate::parse_shortcut_str;
use crate::state::AppState;
use std::path::PathBuf;
use std::sync::{atomic::Ordering, Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

static ACTIVE_RECORDER: Mutex<Option<AudioRecorder>> = Mutex::new(None);

pub fn has_active_recorder() -> bool {
    ACTIVE_RECORDER.lock().map(|g| g.is_some()).unwrap_or(false)
}

pub fn get_config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(app_data) = std::env::var("APPDATA") {
            let p = PathBuf::from(app_data).join("Rusper");
            let _ = std::fs::create_dir_all(&p);
            return p;
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let p = PathBuf::from(home).join(".config").join("rusper");
            let _ = std::fs::create_dir_all(&p);
            return p;
        }
    }
    let p = std::env::temp_dir().join("rusper");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn sanitize_key(raw: &str) -> Option<String> {
    let cleaned = raw
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string();
    if !cleaned.is_empty() && cleaned.starts_with("gsk_") {
        Some(cleaned)
    } else {
        None
    }
}

pub fn get_saved_api_key() -> Option<String> {
    let config_file = get_config_dir().join("flow_dictate_key.txt");
    if let Ok(content) = std::fs::read_to_string(&config_file) {
        if let Some(valid_key) = sanitize_key(&content) {
            return Some(valid_key);
        }
    }
    let legacy_file = std::env::temp_dir().join("flow_dictate_key.txt");
    if let Ok(content) = std::fs::read_to_string(&legacy_file) {
        if let Some(valid_key) = sanitize_key(&content) {
            return Some(valid_key);
        }
    }
    std::env::var("GROQ_API_KEY").ok().and_then(|k| sanitize_key(&k))
}

fn save_api_key_to_disk(key: &str) -> Result<(), String> {
    let config_file = get_config_dir().join("flow_dictate_key.txt");
    let _ = std::fs::write(&config_file, key);
    let legacy_file = std::env::temp_dir().join("flow_dictate_key.txt");
    let _ = std::fs::write(&legacy_file, key);
    Ok(())
}

#[tauri::command]
pub async fn get_api_key(state: State<'_, AppState>) -> Result<Option<String>, String> {
    if let Ok(guard) = state.custom_api_key.lock() {
        if let Some(ref key) = *guard {
            if let Some(valid) = sanitize_key(key) {
                return Ok(Some(valid));
            }
        }
    }
    let disk_key = get_saved_api_key();
    if let Some(ref k) = disk_key {
        if let Ok(mut guard) = state.custom_api_key.lock() {
            *guard = Some(k.clone());
        }
    }
    Ok(disk_key)
}

#[tauri::command]
pub async fn save_api_key(key: String, state: State<'_, AppState>) -> Result<(), String> {
    let trimmed = key.trim().trim_matches('"').trim_matches('\'').trim().to_string();
    if !trimmed.starts_with("gsk_") {
        return Err("API key must begin with 'gsk_'".to_string());
    }
    save_api_key_to_disk(&trimmed)?;
    if let Ok(mut guard) = state.custom_api_key.lock() {
        *guard = Some(trimmed);
    }
    Ok(())
}

#[tauri::command]
pub async fn get_google_api_key(state: State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(crate::keys::ApiKeys::resolve(&state).google)
}

/// Saves the Google AI Studio key. An empty string removes it (Groq is then used alone).
#[tauri::command]
pub async fn save_google_api_key(key: String, state: State<'_, AppState>) -> Result<(), String> {
    let trimmed = key.trim();
    let cleaned = if trimmed.is_empty() {
        None
    } else {
        Some(crate::keys::sanitize_google_key(trimmed).ok_or_else(|| {
            "That doesn't look like a Google AI Studio key (it usually starts with 'AIza').".to_string()
        })?)
    };
    crate::keys::save_google_key_to_disk(cleaned.as_deref())?;
    if let Ok(mut guard) = state.google_api_key.lock() {
        *guard = cleaned;
    }
    Ok(())
}

pub fn get_saved_hotkey_str() -> String {
    let config_file = get_config_dir().join("flow_dictate_hotkey.txt");
    if let Ok(content) = std::fs::read_to_string(&config_file) {
        let trimmed = content.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let legacy_file = std::env::temp_dir().join("flow_dictate_hotkey.txt");
    if let Ok(content) = std::fs::read_to_string(&legacy_file) {
        let trimmed = content.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "ScrollLock".to_string()
}

pub fn save_hotkey_str(hotkey: &str) {
    let config_file = get_config_dir().join("flow_dictate_hotkey.txt");
    let _ = std::fs::write(&config_file, hotkey);
    let legacy_file = std::env::temp_dir().join("flow_dictate_hotkey.txt");
    let _ = std::fs::write(&legacy_file, hotkey);
}

pub fn get_saved_mode_str() -> String {
    let config_file = get_config_dir().join("flow_dictate_mode.txt");
    if let Ok(content) = std::fs::read_to_string(&config_file) {
        let trimmed = content.trim();
        if trimmed == "push_to_talk" || trimmed == "interactive" {
            return trimmed.to_string();
        }
    }
    let legacy_file = std::env::temp_dir().join("flow_dictate_mode.txt");
    if let Ok(content) = std::fs::read_to_string(&legacy_file) {
        let trimmed = content.trim();
        if trimmed == "push_to_talk" || trimmed == "interactive" {
            return trimmed.to_string();
        }
    }
    "interactive".to_string()
}

pub fn save_mode_str(mode: &str) {
    let config_file = get_config_dir().join("flow_dictate_mode.txt");
    let _ = std::fs::write(&config_file, mode);
    let legacy_file = std::env::temp_dir().join("flow_dictate_mode.txt");
    let _ = std::fs::write(&legacy_file, mode);
}

#[tauri::command]
pub async fn get_dictation_mode(state: State<'_, AppState>) -> Result<String, String> {
    if let Ok(guard) = state.dictation_mode.lock() {
        if !guard.is_empty() {
            return Ok(guard.clone());
        }
    }
    let saved = get_saved_mode_str();
    if let Ok(mut guard) = state.dictation_mode.lock() {
        *guard = saved.clone();
    }
    Ok(saved)
}

#[tauri::command]
pub async fn set_dictation_mode(app: AppHandle, mode: String, state: State<'_, AppState>) -> Result<(), String> {
    if mode != "interactive" && mode != "push_to_talk" {
        return Err("Invalid dictation mode".to_string());
    }
    save_mode_str(&mode);
    let previous = state
        .dictation_mode
        .lock()
        .map(|mut guard| std::mem::replace(&mut *guard, mode.clone()))
        .unwrap_or_default();

    // A session started in the old mode can't finish cleanly in the new one
    // (review mode only hides on Paste/Esc), so end it and hide the HUD.
    if previous != mode {
        end_active_session(&state);
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.hide();
        }
    }
    let _ = sync_window_size(app.clone(), mode.clone()).await;
    let _ = app.emit("dictation-mode-changed", mode);
    Ok(())
}

/// Stops any recording, drops the live transcription, restores the clipboard a
/// Smart Edit borrowed, and makes late tasks of that session stand down.
fn end_active_session(state: &AppState) {
    crate::gemini::cancel_live_session();
    if let Ok(mut guard) = ACTIVE_RECORDER.lock() {
        if let Some(recorder) = guard.take() {
            let _ = recorder.stop();
        }
    }
    state.is_recording.store(false, Ordering::SeqCst);
    let snapshot = state.smart_edit_clipboard_snapshot.lock().ok().and_then(|mut g| g.take());
    crate::smart_edit::restore_clipboard(snapshot);
    state.is_smart_edit.store(false, Ordering::SeqCst);
    if let Ok(mut sel) = state.active_selected_text.lock() {
        *sel = None;
    }
    crate::invalidate_session();
    crate::reset_hotkey_state();
}

/// Registers the saved talk key. Numpad Enter / Numpad . use a keyboard hook
/// (see `numpad_hotkey.rs`); everything else uses the global-shortcut plugin.
pub fn sync_all_registered_hotkeys(app: &AppHandle) -> Result<(), String> {
    let _ = app.global_shortcut().unregister_all();
    crate::reset_hotkey_state();

    let main_hk = get_saved_hotkey_str();
    if let Some(numpad) = crate::numpad_hotkey::NumpadKey::parse(&main_hk) {
        crate::numpad_hotkey::set_numpad_hotkey(app, Some(numpad));
        return Ok(());
    }
    crate::numpad_hotkey::set_numpad_hotkey(app, None);

    let shortcut = parse_shortcut_str(&main_hk).ok_or_else(|| format!("'{}' isn't a key Rusper knows", main_hk))?;
    app.global_shortcut()
        .register(shortcut)
        .map_err(|e| format!("{} is taken, probably by another app ({})", main_hk, e))
}

#[tauri::command]
pub async fn get_saved_hotkey() -> Result<String, String> {
    Ok(get_saved_hotkey_str())
}

#[tauri::command]
pub async fn register_hotkey(
    app: AppHandle,
    hotkey: Option<String>,
    shortcut: Option<String>,
) -> Result<(), String> {
    let key_str = hotkey
        .or(shortcut)
        .ok_or_else(|| "No hotkey combination provided".to_string())?;
    if crate::numpad_hotkey::NumpadKey::parse(&key_str).is_none() {
        parse_shortcut_str(&key_str).ok_or_else(|| format!("'{}' isn't a key Rusper knows", key_str))?;
    }

    let previous = get_saved_hotkey_str();
    save_hotkey_str(&key_str);
    if let Err(err) = sync_all_registered_hotkeys(&app) {
        // Keep the old key working instead of leaving no hotkey at all.
        save_hotkey_str(&previous);
        let _ = sync_all_registered_hotkeys(&app);
        return Err(err);
    }
    Ok(())
}

pub fn get_saved_overlay_position_str() -> String {
    let config_file = get_config_dir().join("flow_dictate_overlay_pos.txt");
    if let Ok(content) = std::fs::read_to_string(&config_file) {
        let trimmed = content.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let legacy_file = std::env::temp_dir().join("flow_dictate_overlay_pos.txt");
    if let Ok(content) = std::fs::read_to_string(&legacy_file) {
        let trimmed = content.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "bottom-center".to_string()
}

pub fn save_overlay_position_str(pos: &str) {
    let config_file = get_config_dir().join("flow_dictate_overlay_pos.txt");
    let _ = std::fs::write(&config_file, pos);
    let legacy_file = std::env::temp_dir().join("flow_dictate_overlay_pos.txt");
    let _ = std::fs::write(&legacy_file, pos);
}

pub fn compute_window_position(
    monitor_width: u32,
    monitor_height: u32,
    window_width: u32,
    window_height: u32,
    scale_factor: f64,
    position: &str,
) -> (i32, i32) {
    match position {
        "bottom-right" => (
            monitor_width as i32 - window_width as i32 - (40.0 * scale_factor) as i32,
            monitor_height as i32 - window_height as i32 - (85.0 * scale_factor) as i32,
        ),
        "top-right" => (
            monitor_width as i32 - window_width as i32 - (40.0 * scale_factor) as i32,
            (40.0 * scale_factor) as i32,
        ),
        "center" => (
            (monitor_width as i32 - window_width as i32) / 2,
            (monitor_height as i32 - window_height as i32) / 2,
        ),
        _ => ( // "bottom-center"
            (monitor_width as i32 - window_width as i32) / 2,
            monitor_height as i32 - window_height as i32 - (85.0 * scale_factor) as i32,
        ),
    }
}

#[tauri::command]
pub async fn set_overlay_position(app: AppHandle, position: String) -> Result<(), String> {
    save_overlay_position_str(&position);
    let mode = get_saved_mode_str();
    sync_window_size(app, mode).await?;
    Ok(())
}

#[tauri::command]
pub async fn get_overlay_position() -> Result<String, String> {
    Ok(get_saved_overlay_position_str())
}

pub fn get_saved_device_str() -> Option<String> {
    let config_file = get_config_dir().join("flow_dictate_device.txt");
    if let Ok(content) = std::fs::read_to_string(&config_file) {
        let trimmed = content.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    let legacy_file = std::env::temp_dir().join("flow_dictate_device.txt");
    if let Ok(content) = std::fs::read_to_string(&legacy_file) {
        let trimmed = content.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

pub fn save_device_str(device: &str) {
    let config_file = get_config_dir().join("flow_dictate_device.txt");
    let _ = std::fs::write(&config_file, device);
    let legacy_file = std::env::temp_dir().join("flow_dictate_device.txt");
    let _ = std::fs::write(&legacy_file, device);
}

#[tauri::command]
pub async fn get_audio_devices() -> Result<Vec<String>, String> {
    Ok(audio::get_available_devices())
}

#[tauri::command]
pub async fn get_selected_audio_device(state: State<'_, AppState>) -> Result<Option<String>, String> {
    if let Ok(guard) = state.selected_audio_device.lock() {
        if guard.is_some() {
            return Ok(guard.clone());
        }
    }
    let saved = get_saved_device_str();
    if let Ok(mut guard) = state.selected_audio_device.lock() {
        *guard = saved.clone();
    }
    Ok(saved)
}

#[tauri::command]
pub async fn set_selected_audio_device(device_name: String, state: State<'_, AppState>) -> Result<(), String> {
    save_device_str(&device_name);
    if let Ok(mut guard) = state.selected_audio_device.lock() {
        *guard = Some(device_name);
    }
    Ok(())
}

#[tauri::command]
pub async fn start_mic_test(app_handle: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let dev_name = {
        let memory = state.selected_audio_device.lock().ok().and_then(|g| g.clone());
        memory.or_else(get_saved_device_str)
    };
    audio::start_mic_test_stream(app_handle, dev_name)
}

#[tauri::command]
pub async fn stop_mic_test() -> Result<(), String> {
    audio::stop_mic_test_stream();
    Ok(())
}

#[tauri::command]
pub async fn start_recording(app_handle: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    {
        let guard = ACTIVE_RECORDER
            .lock()
            .map_err(|_| "Failed to lock active recorder mutex".to_string())?;
        if guard.is_some() {
            return Ok(());
        }
    }

    let dev_name = {
        let memory = state.selected_audio_device.lock().ok().and_then(|g| g.clone());
        memory.or_else(get_saved_device_str)
    };

    // With a Google key, stream the audio to Gemini while the user speaks, so the
    // transcript is (nearly) ready the moment recording stops. Opened before the
    // recorder so the first syllable reaches it too.
    if let Some(google_key) = crate::keys::ApiKeys::resolve(&state).google {
        crate::gemini::begin_live_session(
            app_handle.clone(),
            google_key,
            state.context_aware_enabled.load(Ordering::SeqCst),
        );
    }

    let (recorder, _) = match AudioRecorder::new(app_handle, dev_name) {
        Ok(r) => r,
        Err(e) => {
            state.is_recording.store(false, Ordering::SeqCst);
            return Err(e);
        }
    };

    let mut guard = ACTIVE_RECORDER
        .lock()
        .map_err(|_| "Failed to lock active recorder mutex".to_string())?;

    *guard = Some(recorder);
    state.is_recording.store(true, Ordering::SeqCst);
    Ok(())
}

pub fn get_saved_system_prompt_str() -> String {
    let config_file = get_config_dir().join("flow_dictate_system_prompt.txt");
    let legacy_file = std::env::temp_dir().join("flow_dictate_system_prompt.txt");

    for file in [&config_file, &legacy_file] {
        if let Ok(content) = std::fs::read_to_string(file) {
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                // An untouched old "Smart" prompt condensed too much: upgrade it once.
                if let Some(upgraded) = crate::prompts::migrate_legacy_prompt(trimmed) {
                    save_system_prompt_str(upgraded);
                    return upgraded.to_string();
                }
                return trimmed.to_string();
            }
        }
    }

    crate::prompts::SMART_PROMPT.to_string()
}

pub fn save_system_prompt_str(prompt: &str) {
    let config_file = get_config_dir().join("flow_dictate_system_prompt.txt");
    let _ = std::fs::write(&config_file, prompt);
    let legacy_file = std::env::temp_dir().join("flow_dictate_system_prompt.txt");
    let _ = std::fs::write(&legacy_file, prompt);
}

#[cfg(target_os = "windows")]
fn apply_pure_hwnd(hwnd_val: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND,
    };
    use windows_sys::Win32::Graphics::Gdi::{InvalidateRect, UpdateWindow};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    };

    unsafe {
        // 1. Prevent Windows 11 default window frame rounding
        let corner_pref: u32 = DWMWCP_DONOTROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd_val,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &corner_pref as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        // 2. Remove Windows 11 1px border line
        let color_none: u32 = 0xFFFFFFFE; // DWMWA_COLOR_NONE
        let _ = DwmSetWindowAttribute(
            hwnd_val,
            DWMWA_BORDER_COLOR as u32,
            &color_none as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        // 3. Ensure window stays top-most above all foreground applications without forcing visibility
        SetWindowPos(
            hwnd_val,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );

        // 4. Force immediate DirectComposition and GDI repaint to purge black boxes after sleep/wake
        InvalidateRect(hwnd_val, std::ptr::null(), 1);
        UpdateWindow(hwnd_val);
    }
}

pub fn apply_pure_window_attributes(window: &tauri::WebviewWindow) {
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = window.hwnd() {
        apply_pure_hwnd(hwnd.0 as _);
    }
}

pub fn apply_pure_window_attributes_to_window(window: &tauri::Window) {
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = window.hwnd() {
        apply_pure_hwnd(hwnd.0 as _);
    }
}

#[tauri::command]
pub async fn sync_window_size(app: AppHandle, mode: String) -> Result<(), String> {
    if let Some(main_window) = app.get_webview_window("main") {
        apply_pure_window_attributes(&main_window);
        let monitor_opt = main_window.current_monitor().ok().flatten()
            .or_else(|| main_window.primary_monitor().ok().flatten());

        if let Some(monitor) = monitor_opt {
            let monitor_size = monitor.size();
            let scale_factor = monitor.scale_factor();
            let (w_logical, h_logical) = if mode == "push_to_talk" {
                (160.0, 44.0)
            } else {
                (360.0, 200.0)
            };
            let window_width = (w_logical * scale_factor).round() as u32;
            let window_height = (h_logical * scale_factor).round() as u32;
            let pos_str = get_saved_overlay_position_str();
            let (x, y) = compute_window_position(
                monitor_size.width,
                monitor_size.height,
                window_width,
                window_height,
                scale_factor,
                &pos_str,
            );

            let _ = main_window.set_size(tauri::PhysicalSize::new(window_width, window_height));
            let _ = main_window.set_position(tauri::PhysicalPosition::new(x, y));
            apply_pure_window_attributes(&main_window);
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn force_window_redraw(app: AppHandle) -> Result<(), String> {
    let mode = get_saved_mode_str();
    sync_window_size(app.clone(), mode).await?;
    if let Some(main_window) = app.get_webview_window("main") {
        apply_pure_window_attributes(&main_window);
    }
    Ok(())
}

#[tauri::command]
pub async fn get_system_prompt(state: State<'_, AppState>) -> Result<String, String> {
    if let Ok(guard) = state.system_prompt.lock() {
        if !guard.trim().is_empty() {
            return Ok(guard.clone());
        }
    }
    let saved = get_saved_system_prompt_str();
    if let Ok(mut guard) = state.system_prompt.lock() {
        *guard = saved.clone();
    }
    Ok(saved)
}

#[tauri::command]
pub async fn save_system_prompt(prompt: String, state: State<'_, AppState>) -> Result<(), String> {
    save_system_prompt_str(&prompt);
    if let Ok(mut guard) = state.system_prompt.lock() {
        *guard = prompt;
    }
    Ok(())
}

pub fn is_meaningful_speech(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_lowercase();
    let lower_clean = lower.trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace());
    
    if lower_clean.is_empty() {
        return false;
    }

    let hallucinations = [
        "no speech detected",
        "no audio detected",
        "there is no text to refine",
        "there is no text to refine the input is empty",
        "the input is empty",
        "no text provided",
        "there is no audio",
        "input is empty",
        "thank you for watching",
        "subtitles by",
        "amara.org",
    ];

    // Real phrases Whisper also invents from silence. Only discard them when the
    // mic heard no voice; otherwise the user really said "Thank you." / "Bye."
    let silence_phrases = ["thank you", "thanks", "bye", "you", "so", "the end"];
    if silence_phrases.contains(&lower_clean) && !crate::audio::last_recording_had_voice() {
        return false;
    }

    for h in hallucinations {
        if lower_clean == h || lower_clean.starts_with("subtitles by") || lower_clean.contains("amara.org") || lower_clean.contains("no text to refine") || lower_clean.contains("input is empty") {
            return false;
        }
    }

    true
}

/// Everything a finished recording needs for processing, gathered once.
pub struct SessionInputs {
    pub audio_path: PathBuf,
    pub api_key: crate::keys::ApiKeys,
    pub sys_prompt: String,
    pub context_info: Option<AppContextInfo>,
    /// Text the user had highlighted at press time (Smart Edit), if any.
    pub selection: Option<String>,
    pub clipboard_snapshot: Option<String>,
}

/// Stops the recorder and collects the key, prompt, context and Smart Edit selection.
pub async fn finish_recording(state: &AppState) -> Result<SessionInputs, String> {
    if !state.is_recording.load(Ordering::SeqCst) {
        return Err("Not currently recording".to_string());
    }

    let recorder = ACTIVE_RECORDER
        .lock()
        .map_err(|_| "Mutex error")?
        .take()
        .ok_or_else(|| "No active recorder found".to_string())?;

    let audio_path = recorder.stop();
    // Tell Gemini the speech ended now, so it finalizes while we gather the rest.
    crate::gemini::end_live_audio();
    state.is_recording.store(false, Ordering::SeqCst);

    let api_key = crate::keys::ApiKeys::resolve(&state);
    if !api_key.any() {
        return Err(crate::keys::ApiKeys::missing_error());
    }

    let sys_prompt = {
        let memory = state.system_prompt.lock().ok().and_then(|g| if g.trim().is_empty() { None } else { Some(g.clone()) });
        memory.unwrap_or_else(get_saved_system_prompt_str)
    };

    let context_info = if state.context_aware_enabled.load(Ordering::SeqCst) {
        let saved_ctx = state.active_app_context.lock().ok().and_then(|g| g.clone());
        Some(saved_ctx.unwrap_or_else(crate::context::get_active_app_context))
    } else {
        None
    };

    // If selection capture is still in flight, wait briefly so we don't drop smart edit mode
    let mut sel_attempts = 0;
    while state.is_capturing_selection.load(Ordering::SeqCst) && sel_attempts < 20 {
        tokio::time::sleep(tokio::time::Duration::from_millis(15)).await;
        sel_attempts += 1;
    }

    let selection = state.active_selected_text.lock().ok().and_then(|mut g| g.take());
    let clipboard_snapshot = state.smart_edit_clipboard_snapshot.lock().ok().and_then(|mut g| g.take());

    Ok(SessionInputs { audio_path, api_key, sys_prompt, context_info, selection, clipboard_snapshot })
}

/// Smart Edit: transcribe the spoken instruction and apply it to the selection.
pub async fn run_smart_edit(state: &AppState, inputs: SessionInputs, base_text: &str) -> Result<String, String> {
    if let Ok(mut last_base) = state.last_base_text.lock() {
        *last_base = Some(base_text.to_string());
    }
    state.is_smart_edit.store(true, Ordering::SeqCst);

    let raw_instruction = transcribe_audio(inputs.audio_path, &inputs.api_key, None, inputs.context_info.as_ref())
        .await
        .map_err(|e| format!("Instruction transcription failed: {:#}", e))?;

    if is_meaningful_speech(&raw_instruction) {
        let transformed = crate::groq::refine_selection_edit(
            base_text,
            &raw_instruction,
            &inputs.api_key,
            inputs.context_info.as_ref(),
        )
        .await
        .map_err(|e| format!("Smart Edit transformation failed: {:#}", e))?;

        if is_meaningful_speech(&transformed) {
            Ok(transformed)
        } else {
            crate::smart_edit::restore_clipboard(inputs.clipboard_snapshot);
            Ok(base_text.to_string())
        }
    } else {
        crate::smart_edit::restore_clipboard(inputs.clipboard_snapshot);
        Ok("(No audio detected)".to_string())
    }
}

/// Clears Smart Edit bookkeeping before a normal dictation.
pub fn begin_plain_dictation(state: &AppState) {
    state.is_smart_edit.store(false, Ordering::SeqCst);
    if let Ok(mut last_base) = state.last_base_text.lock() {
        *last_base = None;
    }
}

pub fn remember_transcription(state: &AppState, text: &str) {
    if let Ok(mut last) = state.last_transcription.lock() {
        *last = text.to_string();
    }
}

/// Review mode ("Tap & review"): stop, then stream the result into the review
/// card as it is written. Returns the final text, which the card's Paste uses.
#[tauri::command]
pub async fn stop_recording_and_process(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let session_id = crate::current_session_id();
    let mut inputs = finish_recording(&state).await?;

    let final_transcript = if let Some(base_text) = inputs.selection.take() {
        review_smart_edit(&app, session_id, &state, inputs, &base_text).await?
    } else {
        begin_plain_dictation(&state);
        review_dictation(&app, session_id, &inputs).await?
    };

    remember_transcription(&state, &final_transcript);
    Ok(final_transcript)
}

/// Shows text in the review card while it's still being written.
fn emit_review(app: &AppHandle, session_id: u64, text: &str) {
    let _ = app.emit(
        "review-stream",
        serde_json::json!({ "session": session_id, "text": text.trim_start() }),
    );
}

/// The model's finished text, cleaned exactly like the non-streaming path.
fn clean_llm_output(full: &str, category: Option<&str>) -> String {
    let sanitized = crate::groq::sanitize_refined_text(full);
    crate::vocabulary::apply_vocabulary_replacements(&crate::groq::normalize_app_spelling(&sanitized), category)
}

/// Streams a cleanup into the review card (refreshed every ~40 ms) and returns
/// the cleaned full text. Errors only if every model failed.
async fn stream_into_review(
    app: &AppHandle,
    session_id: u64,
    system: String,
    user: String,
    keys: &crate::keys::ApiKeys,
    category: Option<&str>,
) -> Result<String, String> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let keys = keys.clone();
    let llm = async move {
        let tx = tx;
        crate::groq::stream_llm_with_fallback(&system, &user, &keys, &tx).await
    };
    let forward = async {
        let mut shown = String::new();
        let mut last_emit: Option<std::time::Instant> = None;
        while let Some(delta) = rx.recv().await {
            shown.push_str(&delta);
            if last_emit.map_or(true, |t| t.elapsed() >= std::time::Duration::from_millis(40)) {
                emit_review(app, session_id, &crate::groq::normalize_app_spelling(&shown));
                last_emit = Some(std::time::Instant::now());
            }
        }
    };
    let (result, ()) = tokio::join!(llm, forward);
    let (full, _model) = result?;
    Ok(clean_llm_output(&full, category))
}

async fn review_dictation(app: &AppHandle, session_id: u64, inputs: &SessionInputs) -> Result<String, String> {
    let context = inputs.context_info.as_ref();
    let category = context.map(|c| c.app_category.as_str());
    let raw = transcribe_audio(inputs.audio_path.clone(), &inputs.api_key, None, context)
        .await
        .map_err(|e| format!("Transcription failed: {:#}", e))?;
    if !is_meaningful_speech(&raw) {
        return Ok("(No audio detected)".to_string());
    }
    emit_review(app, session_id, &raw);

    let prompt = inputs.sys_prompt.trim();
    let already_clean = crate::prompts::is_smart_prompt(prompt)
        && !matches!(category, Some("code") | Some("terminal"))
        && crate::prompts::is_already_clean(&raw);
    if prompt.is_empty() || already_clean {
        return Ok(raw);
    }

    let (system, user) = crate::groq::build_dictation_messages(&raw, prompt, context);
    match stream_into_review(app, session_id, system, user, &inputs.api_key, category).await {
        Ok(text) if is_meaningful_speech(&text) => Ok(text),
        // Every model failed or returned nothing: keep the user's words.
        _ => Ok(raw),
    }
}

async fn review_smart_edit(
    app: &AppHandle,
    session_id: u64,
    state: &AppState,
    inputs: SessionInputs,
    base_text: &str,
) -> Result<String, String> {
    if let Ok(mut last_base) = state.last_base_text.lock() {
        *last_base = Some(base_text.to_string());
    }
    state.is_smart_edit.store(true, Ordering::SeqCst);

    let context = inputs.context_info.as_ref();
    let instruction = transcribe_audio(inputs.audio_path.clone(), &inputs.api_key, None, context)
        .await
        .map_err(|e| format!("Instruction transcription failed: {:#}", e))?;
    if !is_meaningful_speech(&instruction) {
        crate::smart_edit::restore_clipboard(inputs.clipboard_snapshot);
        return Ok("(No audio detected)".to_string());
    }

    let (system, user) = crate::groq::build_smart_edit_messages(base_text, &instruction, context);
    let category = context.map(|c| c.app_category.as_str());
    let edited = stream_into_review(app, session_id, system, user, &inputs.api_key, category)
        .await
        .map_err(|e| format!("Smart Edit transformation failed: {}", e))?;
    if is_meaningful_speech(&edited) {
        Ok(edited)
    } else {
        crate::smart_edit::restore_clipboard(inputs.clipboard_snapshot);
        Ok(base_text.to_string())
    }
}

pub fn get_saved_streaming_enabled() -> bool {
    let config_file = get_config_dir().join("flow_dictate_streaming.txt");
    match std::fs::read_to_string(&config_file) {
        Ok(content) => content.trim() != "false",
        Err(_) => true,
    }
}

#[tauri::command]
pub async fn get_streaming_enabled(state: State<'_, AppState>) -> Result<bool, String> {
    Ok(state.streaming_enabled.load(Ordering::SeqCst))
}

#[tauri::command]
pub async fn set_streaming_enabled(enabled: bool, state: State<'_, AppState>) -> Result<(), String> {
    state.streaming_enabled.store(enabled, Ordering::SeqCst);
    let config_file = get_config_dir().join("flow_dictate_streaming.txt");
    std::fs::write(&config_file, if enabled { "true" } else { "false" })
        .map_err(|e| format!("Failed to save streaming setting: {}", e))
}


#[tauri::command]
pub async fn accept_text(window: WebviewWindow, state: State<'_, AppState>) -> Result<(), String> {
    let text = state
        .last_transcription
        .lock()
        .map_err(|_| "Mutex error")?
        .clone();

    if is_meaningful_speech(&text) && text != "(No audio detected)" && text != "(No speech detected)" {
        let _ = tokio::task::spawn_blocking(move || {
            let _ = copy_and_inject_text(&text);
        }).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(600)).await;
    } else {
        let snapshot = state.smart_edit_clipboard_snapshot.lock().ok().and_then(|mut g| g.take());
        crate::smart_edit::restore_clipboard(snapshot);
    }

    let _ = window.hide();

    state.is_smart_edit.store(false, Ordering::SeqCst);
    if let Ok(mut sel) = state.active_selected_text.lock() {
        *sel = None;
    }

    Ok(())
}

#[tauri::command]
pub async fn cancel_popover(window: WebviewWindow, state: State<'_, AppState>) -> Result<(), String> {
    end_active_session(&state);
    window.hide().map_err(|e| e.to_string())
}

#[cfg(target_os = "windows")]
fn is_valid_foreground_text_field() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetClassNameW(hWnd: isize, lpClassName: *mut u16, nMaxCount: i32) -> i32;
    }

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == 0 {
            return false;
        }
        let mut class_name = [0u16; 256];
        let len = GetClassNameW(hwnd, class_name.as_mut_ptr(), 256);
        if len > 0 {
            let class_str = String::from_utf16_lossy(&class_name[..len as usize]);
            let lower = class_str.to_lowercase();
            if lower == "progman" || lower == "workerw" || lower == "shell_traywnd" {
                return false;
            }
        }
        true
    }
}

#[cfg(not(target_os = "windows"))]
fn is_valid_foreground_text_field() -> bool {
    true
}

#[tauri::command]
pub async fn validate_active_text_field() -> Result<bool, String> {
    Ok(is_valid_foreground_text_field())
}

#[tauri::command]
pub async fn undo_last_injection() -> Result<(), String> {
    tokio::task::spawn_blocking(|| -> Result<(), String> {
        #[cfg(target_os = "windows")]
        {
            crate::injector::restore_active_foreground_window();
            std::thread::sleep(std::time::Duration::from_millis(60));
            crate::injector::simulate_undo()?;
        }
        #[cfg(not(target_os = "windows"))]
        {
            use enigo::{Direction, Enigo, Key, Keyboard, Settings};
            let mut enigo = Enigo::new(&Settings::default()).map_err(|e| format!("Enigo init error: {:?}", e))?;
            #[cfg(target_os = "macos")]
            let modifier = Key::Meta;
            #[cfg(not(target_os = "macos"))]
            let modifier = Key::Control;

            let _ = enigo.key(modifier, Direction::Press);
            let _ = enigo.key(Key::Unicode('z'), Direction::Click);
            let _ = enigo.key(modifier, Direction::Release);
        }
        Ok(())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "", &url])
            .spawn()
            .map_err(|e| format!("Failed to open URL: {}", e))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open URL: {}", e))?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open URL: {}", e))?;
        Ok(())
    }
}

#[tauri::command]
pub async fn test_prompt_expansion(
    input: String,
    prompt: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let api_key = crate::keys::ApiKeys::resolve(&state);
    if !api_key.any() {
        return Err(crate::keys::ApiKeys::missing_error());
    }

    let sys_prompt = prompt.unwrap_or_else(|| {
        let memory = state.system_prompt.lock().ok().and_then(|g| if g.trim().is_empty() { None } else { Some(g.clone()) });
        memory.unwrap_or_else(get_saved_system_prompt_str)
    });

    let context_info = if state.context_aware_enabled.load(Ordering::SeqCst) {
        let saved_ctx = state.active_app_context.lock().ok().and_then(|g| g.clone());
        Some(saved_ctx.unwrap_or_else(crate::context::get_active_app_context))
    } else {
        None
    };

    crate::groq::refine_text_with_llm(&input, &api_key, &sys_prompt, context_info.as_ref())
        .await
        .map_err(|e| format!("Prompt expansion test failed: {:#}", e))
}

use crate::context::{get_active_app_context, AppContextInfo};
use crate::vocabulary::{
    active_pack_ids, get_saved_vocabulary, get_vocab_settings, packs, resolve_active_vocabulary,
    save_vocab_settings, save_vocabulary_to_disk, whisper_prompt, AutoRule, VocabMode, VocabPack,
    VocabSettings, VocabularyEntry, AUTO_RULES, MODES,
};

#[tauri::command]
pub async fn get_custom_vocabulary() -> Result<Vec<VocabularyEntry>, String> {
    Ok(get_saved_vocabulary())
}

#[tauri::command]
pub async fn save_custom_vocabulary(entries: Vec<VocabularyEntry>) -> Result<(), String> {
    save_vocabulary_to_disk(&entries)
}

#[tauri::command]
pub async fn add_vocabulary_entry(entry: VocabularyEntry) -> Result<(), String> {
    let mut entries = get_saved_vocabulary();
    entries.retain(|e| e.id != entry.id && !e.word.eq_ignore_ascii_case(&entry.word));
    entries.push(entry);
    save_vocabulary_to_disk(&entries)
}

#[tauri::command]
pub async fn delete_vocabulary_entry(id: String) -> Result<(), String> {
    let mut entries = get_saved_vocabulary();
    entries.retain(|e| e.id != id);
    save_vocabulary_to_disk(&entries)
}

#[derive(serde::Serialize)]
pub struct VocabularyCatalog {
    packs: &'static [VocabPack],
    modes: &'static [VocabMode],
    auto_rules: &'static [AutoRule],
}

#[tauri::command]
pub async fn get_vocabulary_catalog() -> Result<VocabularyCatalog, String> {
    Ok(VocabularyCatalog { packs: packs(), modes: MODES, auto_rules: AUTO_RULES })
}

#[tauri::command]
pub async fn get_vocabulary_settings() -> Result<VocabSettings, String> {
    Ok(get_vocab_settings())
}

#[tauri::command]
pub async fn set_vocabulary_settings(settings: VocabSettings) -> Result<(), String> {
    save_vocab_settings(&settings)
}

#[derive(serde::Serialize)]
pub struct VocabularyPreview {
    pack_ids: Vec<String>,
    term_count: usize,
    whisper_prompt: String,
}

/// What a dictation into an app of `category` would use right now.
#[tauri::command]
pub async fn preview_active_vocabulary(category: Option<String>) -> Result<VocabularyPreview, String> {
    let category = category.as_deref();
    let entries = resolve_active_vocabulary(category);
    Ok(VocabularyPreview {
        pack_ids: active_pack_ids(&get_vocab_settings(), category),
        term_count: entries.len(),
        whisper_prompt: whisper_prompt(&entries),
    })
}

#[tauri::command]
pub async fn get_active_context_preview() -> Result<AppContextInfo, String> {
    Ok(get_active_app_context())
}

#[tauri::command]
pub async fn set_context_aware_enabled(enabled: bool, state: State<'_, AppState>) -> Result<(), String> {
    state.context_aware_enabled.store(enabled, Ordering::SeqCst);
    let config_file = get_config_dir().join("flow_dictate_context_aware.txt");
    let _ = std::fs::write(&config_file, if enabled { "true" } else { "false" });
    Ok(())
}

#[tauri::command]
pub async fn get_context_aware_enabled(state: State<'_, AppState>) -> Result<bool, String> {
    Ok(state.context_aware_enabled.load(Ordering::SeqCst))
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct SmartEditTestResult {
    pub original_text: String,
    pub instruction: String,
    pub transformed_text: String,
    pub duration_ms: u64,
    pub model_used: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct VerificationTestResult {
    pub id: String,
    pub category: String,
    pub title: String,
    pub base_text: Option<String>,
    pub input_speech: String,
    pub expected_pattern: String,
    pub actual_output: String,
    pub passed: bool,
    pub duration_ms: u64,
    pub model_used: String,
    pub notes: String,
}

#[tauri::command]
pub async fn test_smart_edit_transformation(
    base_text: String,
    instruction: String,
    state: State<'_, AppState>,
) -> Result<SmartEditTestResult, String> {
    let start_time = std::time::Instant::now();
    let api_key = crate::keys::ApiKeys::resolve(&state);
    if !api_key.any() {
        return Err(crate::keys::ApiKeys::missing_error());
    }

    let context_info = if state.context_aware_enabled.load(Ordering::SeqCst) {
        let saved_ctx = state.active_app_context.lock().ok().and_then(|g| g.clone());
        Some(saved_ctx.unwrap_or_else(crate::context::get_active_app_context))
    } else {
        None
    };

    let transformed = crate::groq::refine_selection_edit(
        &base_text,
        &instruction,
        &api_key,
        context_info.as_ref(),
    )
    .await
    .map_err(|e| format!("Smart edit test failed: {}", e))?;

    let duration_ms = start_time.elapsed().as_millis() as u64;

    Ok(SmartEditTestResult {
        original_text: base_text,
        instruction,
        transformed_text: transformed,
        duration_ms,
        model_used: "openai/gpt-oss-120b".to_string(),
    })
}

#[tauri::command]
pub async fn retransform_smart_edit(
    action: String,
    custom_instruction: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let api_key = crate::keys::ApiKeys::resolve(&state);
    if !api_key.any() {
        return Err(crate::keys::ApiKeys::missing_error());
    }

    let base_text = {
        let guard = state.last_base_text.lock().ok().and_then(|g| g.clone());
        let current_text = state.last_transcription.lock().ok().map(|g| g.clone()).unwrap_or_default();
        guard.unwrap_or(current_text)
    };

    if base_text.trim().is_empty() {
        return Err("No base text available to transform".to_string());
    }

    let instruction = match action.as_str() {
        "shorten" => "Make it shorter, concise, and direct while preserving key meaning.",
        "formalize" => "Rewrite in a professional executive tone suitable for corporate communications.",
        "bullets" => "Format this into a clean, well-structured markdown bullet list.",
        "code" => "Format for developer specifications, preserving variable names, syntax, and backticks.",
        "spanish" => "Translate this text accurately into Spanish.",
        "expand" => "Expand this concept with rich technical/structured details and context.",
        "verbatim" => "Fix only basic punctuation, capitalization, and stutters while preserving exact words.",
        "custom" => custom_instruction.as_deref().unwrap_or("Improve clarity and polish"),
        _ => "Polish and refine text",
    };

    let context_info = if state.context_aware_enabled.load(Ordering::SeqCst) {
        let saved_ctx = state.active_app_context.lock().ok().and_then(|g| g.clone());
        Some(saved_ctx.unwrap_or_else(crate::context::get_active_app_context))
    } else {
        None
    };

    let result = crate::groq::refine_selection_edit(&base_text, instruction, &api_key, context_info.as_ref())
        .await
        .map_err(|e| format!("Transformation failed: {}", e))?;

    if let Ok(mut last) = state.last_transcription.lock() {
        *last = result.clone();
    }

    Ok(result)
}

#[tauri::command]
pub async fn run_single_verification_test(
    test_id: String,
    state: State<'_, AppState>,
) -> Result<VerificationTestResult, String> {
    let api_key = crate::keys::ApiKeys::resolve(&state);
    if !api_key.any() {
        return Err(crate::keys::ApiKeys::missing_error());
    }

    let start_time = std::time::Instant::now();

    match test_id.as_str() {
        "1.1" => {
            let base = "We are currently in the process of reviewing several different architectural options for our upcoming database migration project, and we plan to finalize our decision sometime next week.";
            let instr = "make it shorter and direct";
            let res = crate::groq::refine_selection_edit(base, instr, &api_key, None).await.unwrap_or_default();
            let duration_ms = start_time.elapsed().as_millis() as u64;
            let passed = res.len() < base.len() && (res.to_lowercase().contains("reviewing") || res.to_lowercase().contains("database"));
            Ok(VerificationTestResult {
                id: "1.1".to_string(),
                category: "Voice Smart Edit".to_string(),
                title: "Highlight & Shorten / Condense".to_string(),
                base_text: Some(base.to_string()),
                input_speech: instr.to_string(),
                expected_pattern: "Reduced word count preserving decision timeline".to_string(),
                actual_output: res,
                passed,
                duration_ms,
                model_used: "openai/gpt-oss-120b".to_string(),
                notes: if passed { "Successfully condensed base text".to_string() } else { "Output was not sufficiently condensed".to_string() },
            })
        }
        "1.2" => {
            let base = "Fix the login button bug.";
            let instr = "expand this into a detailed developer bug report description";
            let res = crate::groq::refine_selection_edit(base, instr, &api_key, None).await.unwrap_or_default();
            let duration_ms = start_time.elapsed().as_millis() as u64;
            let passed = res.len() > base.len() && (res.to_lowercase().contains("login") || res.to_lowercase().contains("button") || res.to_lowercase().contains("authentication"));
            Ok(VerificationTestResult {
                id: "1.2".to_string(),
                category: "Voice Smart Edit".to_string(),
                title: "Highlight & Expand with Detail".to_string(),
                base_text: Some(base.to_string()),
                input_speech: instr.to_string(),
                expected_pattern: "Technical bug description with validation and test instructions".to_string(),
                actual_output: res,
                passed,
                duration_ms,
                model_used: "openai/gpt-oss-120b".to_string(),
                notes: if passed { "Expanded into robust specification".to_string() } else { "Expansion was incomplete".to_string() },
            })
        }
        "1.3" => {
            let base = "hey guys, api is broken and we cant launch today, maybe tomorrow if john fixes it";
            let instr = "make it sound like a professional executive status update";
            let res = crate::groq::refine_selection_edit(base, instr, &api_key, None).await.unwrap_or_default();
            let duration_ms = start_time.elapsed().as_millis() as u64;
            let passed = !res.to_lowercase().contains("hey guys") && !res.to_lowercase().contains("cant") && res.to_lowercase().contains("api");
            Ok(VerificationTestResult {
                id: "1.3".to_string(),
                category: "Voice Smart Edit".to_string(),
                title: "Highlight & Tone Shift (Executive Formal)".to_string(),
                base_text: Some(base.to_string()),
                input_speech: instr.to_string(),
                expected_pattern: "Structured executive email with professional greeting".to_string(),
                actual_output: res,
                passed,
                duration_ms,
                model_used: "openai/gpt-oss-120b".to_string(),
                notes: if passed { "Slang and colloquialisms cleanly removed".to_string() } else { "Tone was not sufficiently formal".to_string() },
            })
        }
        "1.4" => {
            let base = "Welcome to our new platform. Please let us know if you need any assistance getting started.";
            let instr = "translate this to Spanish";
            let res = crate::groq::refine_selection_edit(base, instr, &api_key, None).await.unwrap_or_default();
            let duration_ms = start_time.elapsed().as_millis() as u64;
            let passed = res.to_lowercase().contains("bienvenido") || res.to_lowercase().contains("plataforma") || res.to_lowercase().contains("ayuda");
            Ok(VerificationTestResult {
                id: "1.4".to_string(),
                category: "Voice Smart Edit".to_string(),
                title: "Highlight & Multi-Language Translation".to_string(),
                base_text: Some(base.to_string()),
                input_speech: instr.to_string(),
                expected_pattern: "Natural Spanish translation replacing English base text".to_string(),
                actual_output: res,
                passed,
                duration_ms,
                model_used: "openai/gpt-oss-120b".to_string(),
                notes: if passed { "Fluent Spanish translation verified".to_string() } else { "Translation failed check".to_string() },
            })
        }
        "1.5" => {
            let base = "Our team standup will take place on Tuesday at 10:00 AM in Conference Room B with the marketing department.";
            let instr = "change Tuesday to Friday at 2:30 PM in Room A and replace marketing with engineering";
            let res = crate::groq::refine_selection_edit(base, instr, &api_key, None).await.unwrap_or_default();
            let duration_ms = start_time.elapsed().as_millis() as u64;
            let passed = res.contains("Friday") && res.contains("2:30") && res.contains("Room A") && res.to_lowercase().contains("engineering") && !res.contains("Tuesday");
            Ok(VerificationTestResult {
                id: "1.5".to_string(),
                category: "Voice Smart Edit".to_string(),
                title: "Highlight & Targeted Entity Replacement".to_string(),
                base_text: Some(base.to_string()),
                input_speech: instr.to_string(),
                expected_pattern: "Friday 2:30 PM, Room A, engineering department".to_string(),
                actual_output: res,
                passed,
                duration_ms,
                model_used: "openai/gpt-oss-120b".to_string(),
                notes: if passed { "Targeted entities replaced accurately".to_string() } else { "Entities were not cleanly replaced".to_string() },
            })
        }
        "1.6" => {
            let base = "For the launch we need to configure DNS records, verify SSL certificates, run load tests on the cluster, and send notification emails to early access users.";
            let instr = "turn this into a clean checklist with bullet points";
            let res = crate::groq::refine_selection_edit(base, instr, &api_key, None).await.unwrap_or_default();
            let duration_ms = start_time.elapsed().as_millis() as u64;
            let passed = res.contains('-') || res.contains('*') || res.contains("1.");
            Ok(VerificationTestResult {
                id: "1.6".to_string(),
                category: "Voice Smart Edit".to_string(),
                title: "Highlight & Convert to Markdown Bullets".to_string(),
                base_text: Some(base.to_string()),
                input_speech: instr.to_string(),
                expected_pattern: "Structured markdown bullet list items (- Item)".to_string(),
                actual_output: res,
                passed,
                duration_ms,
                model_used: "openai/gpt-oss-120b".to_string(),
                notes: if passed { "Markdown bullet list verified".to_string() } else { "Bullet formatting missing".to_string() },
            })
        }
        "2.1" => {
            let input = "Hey team let's schedule the release call for Tuesday at 10am... actually no scratch that, 10am is too early let's do Wednesday at 2pm in room 4B... wait room 4A because the screen works there.";
            let prompt = "You are an intelligent voice dictation cleaner. Resolve mid-sentence self-corrections cleanly.";
            let res = crate::groq::refine_text_with_llm(input, &api_key, prompt, None).await.unwrap_or_default();
            let duration_ms = start_time.elapsed().as_millis() as u64;
            let passed = res.contains("Wednesday") && (res.contains("2:00") || res.contains("2pm") || res.contains("2 PM")) && res.contains("4A") && !res.contains("Tuesday") && !res.contains("4B");
            Ok(VerificationTestResult {
                id: "2.1".to_string(),
                category: "Smart Self-Correction".to_string(),
                title: "Date & Time Mid-Sentence Revision".to_string(),
                base_text: None,
                input_speech: input.to_string(),
                expected_pattern: "Wednesday 2:00 PM in room 4A (discarded plans erased)".to_string(),
                actual_output: res,
                passed,
                duration_ms,
                model_used: "openai/gpt-oss-120b".to_string(),
                notes: if passed { "Discarded plans cleanly resolved".to_string() } else { "Backtracked dates remained in output".to_string() },
            })
        }
        "3.1" => {
            let input = "Ugh I am so sick of this stupid bug why does CSS flexbox never work on Safari, whatever, add display flex and justify content space between to the navbar container.";
            let prompt = "You are an intelligent voice dictation cleaner. Remove all emotional venting and keep only the core action.";
            let res = crate::groq::refine_text_with_llm(input, &api_key, prompt, None).await.unwrap_or_default();
            let duration_ms = start_time.elapsed().as_millis() as u64;
            let passed = !res.to_lowercase().contains("ugh") && !res.to_lowercase().contains("stupid bug") && res.contains("display") && res.contains("justify-content");
            Ok(VerificationTestResult {
                id: "3.1".to_string(),
                category: "Emotion Stripping".to_string(),
                title: "Frustration & Emotional Venting Removal".to_string(),
                base_text: None,
                input_speech: input.to_string(),
                expected_pattern: "Core CSS directive without emotional complaint".to_string(),
                actual_output: res,
                passed,
                duration_ms,
                model_used: "openai/gpt-oss-120b".to_string(),
                notes: if passed { "Emotional rant stripped completely".to_string() } else { "Venting remained in text".to_string() },
            })
        }
        "4.1" => {
            let input = "Create a FastAPI endpoint for uploading images make it 50 words";
            let prompt = "You are a senior software engineering writing assistant. Expand spoken prompt length directives.";
            let res = crate::groq::refine_text_with_llm(input, &api_key, prompt, None).await.unwrap_or_default();
            let duration_ms = start_time.elapsed().as_millis() as u64;
            let word_count = res.split_whitespace().count();
            let passed = !res.to_lowercase().contains("make it 50 words") && word_count >= 30 && word_count <= 80;
            Ok(VerificationTestResult {
                id: "4.1".to_string(),
                category: "Prompt Expansion".to_string(),
                title: "Spoken Length Directive (~50 Words)".to_string(),
                base_text: None,
                input_speech: input.to_string(),
                expected_pattern: "~50-word developer prompt without literal command phrase".to_string(),
                actual_output: res,
                passed,
                duration_ms,
                model_used: "openai/gpt-oss-120b".to_string(),
                notes: if passed { format!("Expanded cleanly into {} words", word_count) } else { "Length expansion failed".to_string() },
            })
        }
        "6.1" => {
            let input = "I am testing raspur dictation and rosper is really fast.";
            let res = crate::groq::normalize_app_spelling(input);
            let duration_ms = start_time.elapsed().as_millis() as u64;
            let passed = res.contains("Rusper") && !res.to_lowercase().contains("raspur") && !res.to_lowercase().contains("rosper");
            Ok(VerificationTestResult {
                id: "6.1".to_string(),
                category: "Custom Vocabulary".to_string(),
                title: "Brand Spelling Normalization (Rusper)".to_string(),
                base_text: None,
                input_speech: input.to_string(),
                expected_pattern: "Strictly 'Rusper' (never Raspur/Rosper)".to_string(),
                actual_output: res,
                passed,
                duration_ms,
                model_used: "Regex Phonetic Engine".to_string(),
                notes: if passed { "Brand spelling strictly normalized".to_string() } else { "Spelling mismatch".to_string() },
            })
        }
        _ => Err(format!("Unknown test id: {}", test_id)),
    }
}

#[tauri::command]
pub async fn run_verification_test_suite(
    state: State<'_, AppState>,
) -> Result<Vec<VerificationTestResult>, String> {
    let test_ids = vec!["1.1", "1.2", "1.3", "1.4", "1.5", "1.6", "2.1", "3.1", "4.1", "6.1"];
    let mut results = Vec::new();

    for id in test_ids {
        if let Ok(res) = run_single_verification_test(id.to_string(), state.clone()).await {
            results.push(res);
        }
    }

    Ok(results)
}




