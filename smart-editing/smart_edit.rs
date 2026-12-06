// src-tauri/src/smart_edit.rs
//
// "Voice Smart Edit" — capture whatever text is currently highlighted in the
// foreground application, then let the user speak a transform instruction
// ("make this more formal", "fix the grammar", "turn this into bullets")
// which is applied to just that text and pasted back in place of it.
//
// There is no cross-app way to read "the current selection" on Windows
// without UI Automation hooks into every possible text control. The
// reliable, universal trick every text control supports is: synthesize a
// copy keystroke and read the clipboard. This module does that safely —
// it snapshots the clipboard first (so we can restore it if the user
// cancels) and uses a sentinel value to distinguish "nothing selected"
// from "selection happens to match what was already on the clipboard".

use arboard::Clipboard;
use std::time::Duration;
use tokio::time::sleep;

use crate::injector;

const COPY_POLL_ATTEMPTS: u32 = 6;
const COPY_POLL_INTERVAL_MS: u64 = 45;
const SENTINEL: &str = "\u{0}__RUSPER_SMART_EDIT_SENTINEL__\u{0}";

#[derive(Debug, Clone)]
pub struct SelectionCapture {
    /// The text that was selected in the foreground app, if any.
    pub selected_text: Option<String>,
    /// Whatever was on the clipboard *before* we touched it, so the caller
    /// can restore it if the smart-edit flow is cancelled or fails.
    pub previous_clipboard: Option<String>,
}

/// Snapshot the clipboard, synthesize the platform-appropriate copy
/// keystroke for the current foreground app, then poll the clipboard to
/// see if it changed.
///
/// `is_terminal` should come from `context::get_active_app_context()` —
/// terminal emulators (Windows Terminal, PowerShell, WezTerm, etc.) bind
/// Ctrl+C to SIGINT/break, so they use Ctrl+Shift+C for copy instead.
pub async fn capture_selected_text(is_terminal: bool) -> SelectionCapture {
    let mut clipboard = match Clipboard::new() {
        Ok(c) => c,
        Err(_) => {
            return SelectionCapture {
                selected_text: None,
                previous_clipboard: None,
            }
        }
    };

    let previous_clipboard = clipboard.get_text().ok();

    // Sentinel first, so an unchanged clipboard after the copy keystroke
    // unambiguously means "there was nothing selected to copy."
    let _ = clipboard.set_text(SENTINEL);
    sleep(Duration::from_millis(15)).await;

    if is_terminal {
        injector::simulate_copy_terminal(); // Ctrl+Shift+C
    } else {
        injector::simulate_copy(); // Ctrl+C
    }

    let mut captured: Option<String> = None;
    for _ in 0..COPY_POLL_ATTEMPTS {
        sleep(Duration::from_millis(COPY_POLL_INTERVAL_MS)).await;
        if let Ok(text) = clipboard.get_text() {
            if text != SENTINEL && !text.is_empty() {
                captured = Some(text);
                break;
            }
        }
    }

    SelectionCapture {
        selected_text: captured,
        previous_clipboard,
    }
}

/// Restore whatever was on the clipboard before capture_selected_text()
/// ran. Call this whenever a smart-edit action is cancelled or fails, so
/// we never silently clobber the user's clipboard with our sentinel or a
/// half-finished edit.
pub fn restore_clipboard(previous: Option<String>) {
    if let Some(text) = previous {
        if let Ok(mut clipboard) = Clipboard::new() {
            let _ = clipboard.set_text(text);
        }
    }
}
