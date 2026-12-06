pub mod audio;
pub mod commands;
pub mod context;
pub mod gemini;
pub mod groq;
pub mod injector;
pub mod keys;
pub mod prompts;
pub mod smart_edit;
pub mod state;
pub mod stream_inject;
pub mod vocabulary;

use commands::*;
use state::AppState;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager,
};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};

pub use std::sync::atomic::Ordering;
use std::sync::atomic::{AtomicU64, AtomicU8};
use std::sync::Mutex;
use std::time::Instant;
use crate::injector::copy_and_inject_text;

static RECORDING_START_INSTANT: Mutex<Option<Instant>> = Mutex::new(None);
static RECORDING_SESSION_ID: AtomicU64 = AtomicU64::new(0);

/// Phase of the current session. Async tasks check it so a late event can
/// never move the HUD backwards (e.g. "recording" arriving after "processing").
static SESSION_PHASE: AtomicU8 = AtomicU8::new(PHASE_DONE);
const PHASE_RECORDING: u8 = 1;
const PHASE_PROCESSING: u8 = 2;
const PHASE_WRITING: u8 = 3;
const PHASE_DONE: u8 = 4;

static RELEASE_INSTANT: Mutex<Option<Instant>> = Mutex::new(None);

/// Records how long after the hotkey release a pipeline stage happened, to the
/// dev console and `%APPDATA%\Rusper\latency.log`, so delays can be measured
/// from real dictations instead of guessed.
pub fn latency_mark(stage: &str) {
    let elapsed = RELEASE_INSTANT.lock().ok().and_then(|g| *g).map(|t| t.elapsed().as_millis());
    let Some(ms) = elapsed else { return };
    let line = format!("[latency] +{:>5} ms  {}", ms, stage);
    eprintln!("{}", line);
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(commands::get_config_dir().join("latency.log"))
    {
        let _ = writeln!(file, "{}", line);
    }
}

fn start_latency_clock() {
    if let Ok(mut guard) = RELEASE_INSTANT.lock() {
        *guard = Some(Instant::now());
    }
    latency_mark("---- hotkey released ----");
}

pub fn is_current_session(session_id: u64) -> bool {
    RECORDING_SESSION_ID.load(Ordering::SeqCst) == session_id
}

fn begin_session() -> u64 {
    let session_id = RECORDING_SESSION_ID.fetch_add(1, Ordering::SeqCst) + 1;
    SESSION_PHASE.store(PHASE_RECORDING, Ordering::SeqCst);
    session_id
}

/// Emits `ui-state` tagged with the session, so the HUD can ignore stale events.
fn emit_ui(app: &AppHandle, session_id: u64, ui_state: &str, is_smart: bool, extra: Option<serde_json::Value>) {
    let mut payload = serde_json::json!({
        "state": ui_state,
        "mode": if is_smart { "smart_edit" } else { "dictate" },
        "session": session_id,
    });
    if let (Some(serde_json::Value::Object(extra)), Some(obj)) = (extra, payload.as_object_mut()) {
        obj.extend(extra);
    }
    let _ = app.emit("ui-state", payload);
}

/// Warms the Google and Groq HTTPS connections while the user speaks (TLS handshake off the critical path).
fn spawn_connection_prewarm(app: &AppHandle) {
    let keys = keys::ApiKeys::resolve(&app.state::<AppState>());
    if let Some(key) = keys.google {
        tauri::async_runtime::spawn(async move {
            gemini::prewarm_connection(&key).await;
        });
    }
    if let Some(key) = keys.groq {
        tauri::async_runtime::spawn(async move {
            groq::prewarm_connection(&key).await;
        });
    }
}

/// Called by the streaming injector the moment the first phrase lands.
pub fn mark_session_writing(app: &AppHandle, session_id: u64) {
    if is_current_session(session_id) {
        SESSION_PHASE.store(PHASE_WRITING, Ordering::SeqCst);
        emit_ui(app, session_id, "writing", false, None);
    }
}

enum PttOutcome {
    Delivered,
    NoSpeech,
    MovedAway,
    Superseded,
}

fn is_real_text(text: &str) -> bool {
    let text = text.trim();
    commands::is_meaningful_speech(text) && text != "(No audio detected)" && text != "(No speech detected)"
}

async fn paste_atomically(text: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || copy_and_inject_text(&text))
        .await
        .map_err(|e| e.to_string())?
}

/// Push-to-talk after key release: transcribe, then deliver the text.
/// Smart Edit always replaces the selection in one atomic paste; plain
/// dictation streams into the field when streaming is on.
async fn run_ptt_pipeline(app: &AppHandle, session_id: u64) -> Result<PttOutcome, String> {
    let state = app.state::<AppState>();
    let mut inputs = commands::finish_recording(&state).await?;
    latency_mark(&format!(
        "recording stopped ({} KB WAV)",
        std::fs::metadata(&inputs.audio_path).map(|m| m.len() / 1024).unwrap_or(0)
    ));

    if let Some(base_text) = inputs.selection.take() {
        let text = commands::run_smart_edit(&state, inputs, &base_text).await?;
        latency_mark("smart edit result ready");
        commands::remember_transcription(&state, &text);
        if !is_real_text(&text) {
            return Ok(PttOutcome::NoSpeech);
        }
        if !is_current_session(session_id) {
            return Ok(PttOutcome::Superseded);
        }
        paste_atomically(text.trim().to_string()).await?;
        return Ok(PttOutcome::Delivered);
    }

    commands::begin_plain_dictation(&state);
    let streaming = state.streaming_enabled.load(Ordering::SeqCst) && !inputs.sys_prompt.trim().is_empty();

    if !streaming {
        let text = groq::transcribe_audio(inputs.audio_path, &inputs.api_key, Some(&inputs.sys_prompt), inputs.context_info.as_ref())
            .await
            .map_err(|e| format!("Transcription failed: {:#}", e))?;
        commands::remember_transcription(&state, &text);
        if !is_real_text(&text) {
            return Ok(PttOutcome::NoSpeech);
        }
        if !is_current_session(session_id) {
            return Ok(PttOutcome::Superseded);
        }
        paste_atomically(text.trim().to_string()).await?;
        return Ok(PttOutcome::Delivered);
    }

    let raw = groq::transcribe_audio(inputs.audio_path, &inputs.api_key, None, inputs.context_info.as_ref())
        .await
        .map_err(|e| format!("Transcription failed: {:#}", e))?;
    latency_mark(&format!("whisper done ({} chars)", raw.len()));
    if !is_real_text(&raw) {
        commands::remember_transcription(&state, &raw);
        return Ok(PttOutcome::NoSpeech);
    }
    if !is_current_session(session_id) {
        return Ok(PttOutcome::Superseded);
    }

    // Fast path: with the Smart persona, a transcript with no fillers, corrections,
    // stutters or spoken emails/URLs is already what the AI would return. Paste it
    // now instead of waiting ~0.5-1 s for the model. Editors/terminals keep the AI
    // pass for code formatting.
    let category = inputs
        .context_info
        .as_ref()
        .map(|c| c.app_category.as_str())
        .unwrap_or("general");
    if prompts::is_smart_prompt(&inputs.sys_prompt)
        && category != "code"
        && category != "terminal"
        && prompts::is_already_clean(&raw)
    {
        latency_mark("fast path: transcript already clean, skipping AI");
        commands::remember_transcription(&state, &raw);
        paste_atomically(raw.trim().to_string()).await?;
        latency_mark("pasted (fast path)");
        return Ok(PttOutcome::Delivered);
    }

    let streamed = stream_inject::stream_dictation(
        app,
        session_id,
        &raw,
        &inputs.api_key,
        &inputs.sys_prompt,
        inputs.context_info.as_ref(),
    )
    .await;

    match streamed {
        Ok(result) => {
            if let Some(model) = result.model {
                log::info!("Streamed dictation via '{}'", model);
            }
            commands::remember_transcription(&state, &result.text);
            if result.outcome.moved_away {
                return Ok(PttOutcome::MovedAway);
            }
            if result.outcome.injected_any {
                return Ok(PttOutcome::Delivered);
            }
            if !is_current_session(session_id) {
                return Ok(PttOutcome::Superseded);
            }
            // Nothing landed (empty output or typing failed): paste in one go instead.
            let fallback = if result.text.trim().is_empty() { raw } else { result.text };
            commands::remember_transcription(&state, &fallback);
            paste_atomically(fallback.trim().to_string()).await?;
            Ok(PttOutcome::Delivered)
        }
        Err(err) => {
            // Every model failed before producing text: keep the user's words.
            eprintln!("Streaming refine failed, pasting raw transcript: {}", err);
            commands::remember_transcription(&state, &raw);
            paste_atomically(raw.trim().to_string()).await?;
            Ok(PttOutcome::Delivered)
        }
    }
}

/// Drives the HUD for a push-to-talk session from key release until it hides.
async fn process_ptt_session(app: AppHandle, session_id: u64) {
    let state = app.state::<AppState>();

    // Wait briefly if selection capture is still completing
    let mut sel_attempts = 0;
    while state.is_capturing_selection.load(Ordering::SeqCst) && sel_attempts < 20 {
        tokio::time::sleep(tokio::time::Duration::from_millis(15)).await;
        sel_attempts += 1;
    }

    let is_smart = state.is_smart_edit.load(Ordering::SeqCst);
    emit_ui(&app, session_id, "processing", is_smart, None);
    latency_mark("loader shown");

    // Wait briefly if recording stream is still initializing
    let mut attempts = 0;
    while attempts < 15 {
        if commands::has_active_recorder() {
            break;
        }
        tokio::time::sleep(tokio::time::Duration::from_millis(20)).await;
        attempts += 1;
    }

    let outcome = run_ptt_pipeline(&app, session_id).await;
    latency_mark(match &outcome {
        Ok(PttOutcome::Delivered) => "DONE: all text delivered",
        Ok(PttOutcome::NoSpeech) => "DONE: no speech",
        Ok(PttOutcome::MovedAway) => "DONE: user switched window",
        Ok(PttOutcome::Superseded) => "DONE: superseded by new dictation",
        Err(_) => "DONE: error",
    });
    let hold_ms = match outcome {
        Ok(PttOutcome::Delivered) => {
            emit_ui(&app, session_id, "injected", is_smart, None);
            300
        }
        Ok(PttOutcome::NoSpeech) => {
            emit_ui(&app, session_id, "no_speech", is_smart, None);
            700
        }
        Ok(PttOutcome::MovedAway) => {
            emit_ui(&app, session_id, "moved", is_smart, None);
            1400
        }
        Ok(PttOutcome::Superseded) => return,
        Err(err) => {
            eprintln!("Processing error on shortcut release: {}", err);
            500
        }
    };

    tokio::time::sleep(tokio::time::Duration::from_millis(hold_ms)).await;

    // A newer session owns the HUD now; hiding would kill its recording pill.
    if is_current_session(session_id) {
        SESSION_PHASE.store(PHASE_DONE, Ordering::SeqCst);
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.hide();
        }
    }
}

pub fn parse_shortcut_str(s: &str) -> Option<Shortcut> {
    let parts: Vec<&str> = s.split('+').map(|p| p.trim()).collect();
    let mut mods = Modifiers::empty();
    let font_key = parts.last()?;

    for m in &parts[..parts.len() - 1] {
        match m.to_lowercase().as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "alt" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            "super" | "win" | "cmd" => mods |= Modifiers::SUPER,
            "none" | "" => {},
            _ => {}
        }
    }

    let code = match font_key.to_lowercase().as_str() {
        "a" => Code::KeyA,
        "b" => Code::KeyB,
        "c" => Code::KeyC,
        "d" => Code::KeyD,
        "e" => Code::KeyE,
        "f" => Code::KeyF,
        "g" => Code::KeyG,
        "h" => Code::KeyH,
        "i" => Code::KeyI,
        "j" => Code::KeyJ,
        "k" => Code::KeyK,
        "l" => Code::KeyL,
        "m" => Code::KeyM,
        "n" => Code::KeyN,
        "o" => Code::KeyO,
        "p" => Code::KeyP,
        "q" => Code::KeyQ,
        "r" => Code::KeyR,
        "s" => Code::KeyS,
        "t" => Code::KeyT,
        "u" => Code::KeyU,
        "v" => Code::KeyV,
        "w" => Code::KeyW,
        "x" => Code::KeyX,
        "y" => Code::KeyY,
        "z" => Code::KeyZ,
        "0" | "digit0" => Code::Digit0,
        "1" | "digit1" => Code::Digit1,
        "2" | "digit2" => Code::Digit2,
        "3" | "digit3" => Code::Digit3,
        "4" | "digit4" => Code::Digit4,
        "5" | "digit5" => Code::Digit5,
        "6" | "digit6" => Code::Digit6,
        "7" | "digit7" => Code::Digit7,
        "8" | "digit8" => Code::Digit8,
        "9" | "digit9" => Code::Digit9,
        "space" | "spacebar" => Code::Space,
        "f1" => Code::F1,
        "f2" => Code::F2,
        "f3" => Code::F3,
        "f4" => Code::F4,
        "f5" => Code::F5,
        "f6" => Code::F6,
        "f7" => Code::F7,
        "f8" => Code::F8,
        "f9" => Code::F9,
        "f10" => Code::F10,
        "f11" => Code::F11,
        "f12" => Code::F12,
        "scrolllock" | "scroll_lock" => Code::ScrollLock,
        "pause" | "pausebreak" => Code::Pause,
        "insert" => Code::Insert,
        "delete" => Code::Delete,
        "home" => Code::Home,
        "end" => Code::End,
        "pageup" | "page_up" => Code::PageUp,
        "pagedown" | "page_down" => Code::PageDown,
        "capslock" | "caps_lock" => Code::CapsLock,
        "numlock" | "num_lock" => Code::NumLock,
        "printscreen" | "print_screen" => Code::PrintScreen,
        "backquote" | "grave" | "`" | "~" => Code::Backquote,
        _ => Code::KeyD,
    };

    Some(Shortcut::new(if mods.is_empty() { None } else { Some(mods) }, code))
}

pub fn run() {
    std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "0");
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    let state = app.state::<AppState>();
                    let mode = {
                        state.dictation_mode.lock().map(|g| g.clone()).unwrap_or_else(|_| "interactive".to_string())
                    };

                    if event.state() == ShortcutState::Pressed {
                        crate::injector::suppress_alt_menu_activation();

                        // Check if API key is configured
                        let has_api_key = keys::ApiKeys::resolve(&state).any();

                        if !has_api_key {
                            if let Some(dashboard_window) = app.get_webview_window("dashboard") {
                                let _ = dashboard_window.show();
                                let _ = dashboard_window.set_focus();
                            }
                            return;
                        }

                        let is_currently_recording = state.is_recording.load(Ordering::SeqCst);

                        if mode == "push_to_talk" {
                            if is_currently_recording {
                                // Ignore Windows keyboard auto-repeat while key is held down
                                return;
                            }

                            let session_id = begin_session();

                            // Mark recording active immediately to prevent key repeat bursts
                            state.is_recording.store(true, Ordering::SeqCst);
                            if let Ok(mut guard) = RECORDING_START_INSTANT.lock() {
                                *guard = Some(Instant::now());
                            }

                            // 1. Save target window before touching overlay or losing focus
                            crate::injector::save_active_foreground_window();
                            spawn_connection_prewarm(app);

                            // 2. Start audio recording IMMEDIATELY with 0ms delay so not a single syllable is missed
                            let handle_rec = app.clone();
                            tauri::async_runtime::spawn(async move {
                                let state_rec = handle_rec.state::<AppState>();
                                if let Err(e) = start_recording(handle_rec.clone(), state_rec.clone()).await {
                                    eprintln!("Start recording error: {}", e);
                                    state_rec.is_recording.store(false, Ordering::SeqCst);
                                }
                            });

                            // 3. Capture active app context if enabled
                            let ctx = crate::context::get_active_app_context();
                            if state.context_aware_enabled.load(Ordering::SeqCst) {
                                if let Ok(mut guard) = state.active_app_context.lock() {
                                    *guard = Some(ctx.clone());
                                }
                            }
                            let is_terminal = ctx.app_category == "terminal";

                            state.is_capturing_selection.store(true, Ordering::SeqCst);
                            let handle = app.clone();
                            let mode_sz = mode.clone();
                            tauri::async_runtime::spawn(async move {
                                let state = handle.state::<AppState>();

                                // 4. Capture selected text for Smart Edit mode
                                let capture = crate::smart_edit::capture_selected_text(is_terminal).await;
                                let has_selection = capture.selected_text.is_some();

                                if has_selection {
                                    state.is_smart_edit.store(true, Ordering::SeqCst);
                                    if let Ok(mut sel) = state.active_selected_text.lock() {
                                        *sel = capture.selected_text.clone();
                                    }
                                    if let Ok(mut base) = state.last_base_text.lock() {
                                        *base = capture.selected_text.clone();
                                    }
                                    if let Ok(mut snap) = state.smart_edit_clipboard_snapshot.lock() {
                                        *snap = capture.previous_clipboard;
                                    }
                                } else {
                                    state.is_smart_edit.store(false, Ordering::SeqCst);
                                    if let Ok(mut sel) = state.active_selected_text.lock() {
                                        *sel = None;
                                    }
                                    if let Ok(mut snap) = state.smart_edit_clipboard_snapshot.lock() {
                                        *snap = None;
                                    }
                                }
                                state.is_capturing_selection.store(false, Ordering::SeqCst);

                                // 5. Now display overlay HUD ONLY if this session is still active (prevents race condition cancelling processing)
                                if is_current_session(session_id) && SESSION_PHASE.load(Ordering::SeqCst) == PHASE_RECORDING {
                                    if let Some(window) = handle.get_webview_window("main") {
                                        commands::apply_pure_window_attributes(&window);
                                        let _ = commands::sync_window_size(handle.clone(), mode_sz).await;
                                        let _ = window.show();
                                        commands::apply_pure_window_attributes(&window);

                                        let preview = capture.selected_text.as_ref().map(|t| t.chars().take(80).collect::<String>());
                                        emit_ui(&handle, session_id, "recording", has_selection, Some(serde_json::json!({
                                            "hasSelection": has_selection,
                                            "selectionPreview": preview,
                                        })));
                                    }
                                }
                            });
                        } else {
                            // Interactive Mode (Toggle-To-Start / Toggle-To-Stop)
                            if is_currently_recording {
                                // Ignore auto-repeat key burst when pressing hotkey (debounce threshold 400ms)
                                if let Ok(guard) = RECORDING_START_INSTANT.lock() {
                                    if let Some(start_time) = *guard {
                                        if start_time.elapsed() < std::time::Duration::from_millis(400) {
                                            return;
                                        }
                                    }
                                }

                                let is_smart = state.is_smart_edit.load(Ordering::SeqCst);
                                SESSION_PHASE.store(PHASE_PROCESSING, Ordering::SeqCst);
                                emit_ui(app, RECORDING_SESSION_ID.load(Ordering::SeqCst), "processing", is_smart, None);

                                let handle = app.clone();
                                tauri::async_runtime::spawn(async move {
                                    let state = handle.state::<AppState>();
                                    match stop_recording_and_process(state).await {
                                        Ok(transcript) => {
                                            let _ = handle.emit("transcription-result", transcript);
                                        }
                                        Err(e) => {
                                            let _ = handle.emit("transcription-error", e);
                                        }
                                    }
                                });
                                return;
                            }

                            let session_id = begin_session();
                            state.is_recording.store(true, Ordering::SeqCst);
                            if let Ok(mut guard) = RECORDING_START_INSTANT.lock() {
                                *guard = Some(Instant::now());
                            }
                            crate::injector::save_active_foreground_window();
                            spawn_connection_prewarm(app);

                            // Start audio recording immediately
                            let handle_rec = app.clone();
                            tauri::async_runtime::spawn(async move {
                                let state_rec = handle_rec.state::<AppState>();
                                if let Err(e) = start_recording(handle_rec.clone(), state_rec.clone()).await {
                                    eprintln!("Start recording error: {}", e);
                                    state_rec.is_recording.store(false, Ordering::SeqCst);
                                }
                            });

                            let ctx = crate::context::get_active_app_context();
                            if state.context_aware_enabled.load(Ordering::SeqCst) {
                                if let Ok(mut guard) = state.active_app_context.lock() {
                                    *guard = Some(ctx.clone());
                                }
                            }
                            let is_terminal = ctx.app_category == "terminal";

                            state.is_capturing_selection.store(true, Ordering::SeqCst);
                            let handle = app.clone();
                            let mode_sz = mode.clone();
                            tauri::async_runtime::spawn(async move {
                                let state = handle.state::<AppState>();

                                let capture = crate::smart_edit::capture_selected_text(is_terminal).await;
                                let has_selection = capture.selected_text.is_some();

                                if has_selection {
                                    state.is_smart_edit.store(true, Ordering::SeqCst);
                                    if let Ok(mut sel) = state.active_selected_text.lock() {
                                        *sel = capture.selected_text.clone();
                                    }
                                    if let Ok(mut base) = state.last_base_text.lock() {
                                        *base = capture.selected_text.clone();
                                    }
                                    if let Ok(mut snap) = state.smart_edit_clipboard_snapshot.lock() {
                                        *snap = capture.previous_clipboard;
                                    }
                                } else {
                                    state.is_smart_edit.store(false, Ordering::SeqCst);
                                    if let Ok(mut sel) = state.active_selected_text.lock() {
                                        *sel = None;
                                    }
                                    if let Ok(mut snap) = state.smart_edit_clipboard_snapshot.lock() {
                                        *snap = None;
                                    }
                                }
                                state.is_capturing_selection.store(false, Ordering::SeqCst);

                                if is_current_session(session_id) && SESSION_PHASE.load(Ordering::SeqCst) == PHASE_RECORDING {
                                    if let Some(window) = handle.get_webview_window("main") {
                                        commands::apply_pure_window_attributes(&window);
                                        let _ = commands::sync_window_size(handle.clone(), mode_sz).await;
                                        let _ = window.show();
                                        commands::apply_pure_window_attributes(&window);

                                        let preview = capture.selected_text.as_ref().map(|t| t.chars().take(80).collect::<String>());
                                        emit_ui(&handle, session_id, "recording", has_selection, Some(serde_json::json!({
                                            "hasSelection": has_selection,
                                            "selectionPreview": preview,
                                        })));
                                    }
                                }
                            });
                        }
                    } else if event.state() == ShortcutState::Released {
                        if mode == "push_to_talk" {
                            // If auto-stopped by 90s limit or silence timeout while key was physically held, release is a clean no-op
                            if crate::audio::AUTO_STOP_TRIGGERED.swap(false, Ordering::SeqCst) {
                                return;
                            }
                            if state.is_recording.load(Ordering::SeqCst) {
                                // Flip the phase before anything else so a late "recording"
                                // event from the selection-capture task is ignored.
                                SESSION_PHASE.store(PHASE_PROCESSING, Ordering::SeqCst);
                                start_latency_clock();
                                let session_id = RECORDING_SESSION_ID.load(Ordering::SeqCst);
                                tauri::async_runtime::spawn(process_ptt_session(app.clone(), session_id));
                            }
                        }
                    }
                })
                .build(),
        )
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            match event {
                tauri::WindowEvent::ScaleFactorChanged { .. } | tauri::WindowEvent::Resized(_) => {
                    commands::apply_pure_window_attributes_to_window(window);
                }
                tauri::WindowEvent::Focused(focused) if *focused => {
                    commands::apply_pure_window_attributes_to_window(window);
                }
                _ => {}
            }
        })
        .setup(|app| {
            // Load Saved API Key
            if let Some(key) = commands::get_saved_api_key() {
                if let Ok(mut guard) = app.state::<AppState>().custom_api_key.lock() {
                    *guard = Some(key);
                }
            }
            if let Some(key) = keys::get_saved_google_key() {
                if let Ok(mut guard) = app.state::<AppState>().google_api_key.lock() {
                    *guard = Some(key);
                }
            }

            // Load Saved Dictation Mode
            let saved_mode = commands::get_saved_mode_str();
            if let Ok(mut guard) = app.state::<AppState>().dictation_mode.lock() {
                *guard = saved_mode.clone();
            }

            // Load Saved Overlay Position & Synchronize Floating HUD Dimensions
            let saved_pos = commands::get_saved_overlay_position_str();
            commands::save_overlay_position_str(&saved_pos);

            if let Some(main_window) = app.get_webview_window("main") {
                let _ = main_window.hide();
                commands::apply_pure_window_attributes(&main_window);
                let handle = app.handle().clone();
                let mode_clone = saved_mode.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = commands::sync_window_size(handle, mode_clone).await;
                });
            }

            // Load Saved Audio Device
            let saved_dev = commands::get_saved_device_str();
            if let Ok(mut guard) = app.state::<AppState>().selected_audio_device.lock() {
                *guard = saved_dev;
            }

            // Load Saved System Prompt
            let saved_prompt = commands::get_saved_system_prompt_str();
            if let Ok(mut guard) = app.state::<AppState>().system_prompt.lock() {
                *guard = saved_prompt;
            }

            // Load Context Awareness Setting
            let context_file = commands::get_config_dir().join("flow_dictate_context_aware.txt");
            if let Ok(c) = std::fs::read_to_string(&context_file) {
                if c.trim() == "false" {
                    app.state::<AppState>().context_aware_enabled.store(false, Ordering::SeqCst);
                }
            }

            // Load Streaming Setting
            app.state::<AppState>()
                .streaming_enabled
                .store(commands::get_saved_streaming_enabled(), Ordering::SeqCst);

            // Register Saved Global Hotkeys cleanly
            commands::sync_all_registered_hotkeys(&app.handle());

            // Configure Tray Menu
            let dashboard_i = MenuItem::with_id(app, "dashboard", "Open Dashboard", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit Rusper", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&dashboard_i, &quit_i])?;

            let mut tray_builder = TrayIconBuilder::new().menu(&menu);
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            let _tray = tray_builder
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "dashboard" => {
                        if let Some(window) = app.get_webview_window("dashboard") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            start_recording,
            stop_recording_and_process,
            accept_text,
            cancel_popover,
            get_api_key,
            save_api_key,
            get_google_api_key,
            save_google_api_key,
            get_saved_hotkey,
            register_hotkey,
            set_overlay_position,
            get_overlay_position,
            get_dictation_mode,
            set_dictation_mode,
            get_system_prompt,
            save_system_prompt,
            validate_active_text_field,
            undo_last_injection,
            get_audio_devices,
            get_selected_audio_device,
            set_selected_audio_device,
            start_mic_test,
            stop_mic_test,
            sync_window_size,
            force_window_redraw,
            open_external_url,
            test_prompt_expansion,
            get_custom_vocabulary,
            save_custom_vocabulary,
            add_vocabulary_entry,
            delete_vocabulary_entry,
            get_vocabulary_catalog,
            get_vocabulary_settings,
            set_vocabulary_settings,
            preview_active_vocabulary,
            get_active_context_preview,
            set_context_aware_enabled,
            get_context_aware_enabled,
            get_streaming_enabled,
            set_streaming_enabled,
            test_smart_edit_transformation,
            retransform_smart_edit,
            run_single_verification_test,
            run_verification_test_suite
        ])

        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
