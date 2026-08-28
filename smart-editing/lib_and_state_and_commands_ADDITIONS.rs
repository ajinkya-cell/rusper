// ═══════════════════════════════════════════════════════════════════════
// 1. Add to src-tauri/src/state.rs — inside the AppState struct + its
//    constructor
// ═══════════════════════════════════════════════════════════════════════

pub struct AppState {
    // ...existing fields...
    pub is_smart_edit_mode: Arc<AtomicBool>,
    pub smart_edit_selection: Arc<Mutex<Option<String>>>,
    pub smart_edit_clipboard_snapshot: Arc<Mutex<Option<String>>>,
}

// in AppState::new() / Default:
//   is_smart_edit_mode: Arc::new(AtomicBool::new(false)),
//   smart_edit_selection: Arc::new(Mutex::new(None)),
//   smart_edit_clipboard_snapshot: Arc::new(Mutex::new(None)),


// ═══════════════════════════════════════════════════════════════════════
// 2. Add to src-tauri/src/commands.rs — persistence + IPC, mirrors the
//    existing register_hotkey / get_saved_hotkey pattern
// ═══════════════════════════════════════════════════════════════════════

const SMART_EDIT_HOTKEY_FILE: &str = "flow_dictate_smart_edit_hotkey.txt";
const DEFAULT_SMART_EDIT_HOTKEY: &str = "Ctrl+Alt+Space";

#[tauri::command]
pub fn get_saved_smart_edit_hotkey() -> String {
    read_config_file(SMART_EDIT_HOTKEY_FILE)
        .unwrap_or_else(|| DEFAULT_SMART_EDIT_HOTKEY.to_string())
}

#[tauri::command]
pub fn save_smart_edit_hotkey(hotkey: String) -> Result<(), String> {
    write_config_file(SMART_EDIT_HOTKEY_FILE, &hotkey)
}

// Remember to add both to the tauri::generate_handler![...] list in lib.rs.


// ═══════════════════════════════════════════════════════════════════════
// 3. Add to src-tauri/src/lib.rs
// ═══════════════════════════════════════════════════════════════════════

// top of file:
mod smart_edit;

// At startup, alongside where the normal dictation shortcut is parsed and
// registered, do the same for the smart-edit hotkey:
//
//   let smart_edit_shortcut = parse_shortcut_str(&commands::get_saved_smart_edit_hotkey());
//   global_shortcut.register(smart_edit_shortcut.clone())?;

// Inside the global shortcut event handler, alongside the existing
// `if shortcut == &dictation_shortcut { ... }` branch, add:

if shortcut == &smart_edit_shortcut {
    match event.state() {
        ShortcutState::Pressed => {
            if state.is_recording.load(Ordering::SeqCst) {
                return; // ignore key-repeat / already mid-flow
            }
            state.is_smart_edit_mode.store(true, Ordering::SeqCst);
            injector::save_active_foreground_window();

            let state_clone = state.inner().clone();
            let app_handle = app.clone();
            tauri::async_runtime::spawn(async move {
                // Context lookup tells us whether to use Ctrl+C or
                // Ctrl+Shift+C (terminals) to grab the selection.
                let ctx = context::get_active_app_context();
                let is_terminal = ctx
                    .as_ref()
                    .map(|c| c.category == "terminal")
                    .unwrap_or(false);

                let capture = smart_edit::capture_selected_text(is_terminal).await;

                *state_clone.smart_edit_selection.lock().unwrap() =
                    capture.selected_text.clone();
                *state_clone.smart_edit_clipboard_snapshot.lock().unwrap() =
                    capture.previous_clipboard;

                let _ = app_handle.emit(
                    "ui-state",
                    serde_json::json!({
                        "state": "recording",
                        "mode": "smart_edit",
                        "hasSelection": capture.selected_text.is_some(),
                        "selectionPreview": capture.selected_text.as_ref()
                            .map(|t| t.chars().take(80).collect::<String>()),
                    }),
                );

                start_recording_stream(&app_handle, &state_clone).await;
            });
        }
        ShortcutState::Released => {
            if !state.is_recording.load(Ordering::SeqCst) {
                return;
            }
            let state_clone = state.inner().clone();
            let app_handle = app.clone();
            tauri::async_runtime::spawn(async move {
                stop_recording_and_process_smart_edit(&app_handle, &state_clone).await;
            });
        }
    }
    return;
}

// New function, alongside the existing stop_recording_and_process():

async fn stop_recording_and_process_smart_edit(app: &AppHandle, state: &AppState) {
    state.is_recording.store(false, Ordering::SeqCst);

    let audio_path = { state.current_audio_path.lock().unwrap().clone() };
    let api_key = { state.custom_api_key.lock().unwrap().clone() };
    let selection = { state.smart_edit_selection.lock().unwrap().clone() };
    let clipboard_snapshot = { state.smart_edit_clipboard_snapshot.lock().unwrap().clone() };

    let (Some(audio_path), Some(api_key)) = (audio_path, api_key) else {
        smart_edit::restore_clipboard(clipboard_snapshot);
        let _ = app.emit("ui-state", serde_json::json!({ "state": "idle" }));
        return;
    };

    let _ = app.emit(
        "ui-state",
        serde_json::json!({ "state": "processing", "mode": "smart_edit" }),
    );

    // Transcribe the spoken instruction exactly like normal dictation.
    let instruction = match groq::transcribe_audio(&audio_path, &api_key, "").await {
        Ok(text) if commands::is_meaningful_speech(&text) => text,
        _ => {
            smart_edit::restore_clipboard(clipboard_snapshot);
            let _ = app.emit("ui-state", serde_json::json!({ "state": "idle" }));
            return;
        }
    };

    let result = match selection {
        // Had a real selection — rewrite just that text per the instruction.
        Some(original) => groq::refine_selection_edit(&original, &instruction, &api_key).await,
        // No selection was detected (e.g. clicked into an app that
        // ignores synthetic Ctrl+C, or nothing was highlighted) — fall
        // back to normal free-form dictation so the hotkey isn't a dead
        // end.
        None => groq::refine_text_with_llm(&instruction, &api_key, None).await,
    };

    match result {
        Ok(final_text) => {
            let _ = app.emit(
                "transcription-result",
                serde_json::json!({ "text": final_text, "mode": "smart_edit" }),
            );
            injector::simulate_paste(&final_text);
        }
        Err(err) => {
            smart_edit::restore_clipboard(clipboard_snapshot);
            let _ = app.emit(
                "ui-state",
                serde_json::json!({ "state": "idle", "error": err }),
            );
            return;
        }
    }

    state.is_smart_edit_mode.store(false, Ordering::SeqCst);
    *state.smart_edit_selection.lock().unwrap() = None;
    *state.smart_edit_clipboard_snapshot.lock().unwrap() = None;
}

// Finally, add get_saved_smart_edit_hotkey and save_smart_edit_hotkey to
// the tauri::generate_handler![...] macro call.
