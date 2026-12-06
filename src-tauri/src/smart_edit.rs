use arboard::Clipboard;
use std::time::Duration;
use tokio::time::sleep;

use crate::injector;

const COPY_POLL_ATTEMPTS: u32 = 10;
const COPY_POLL_INTERVAL_MS: u64 = 25;
const SENTINEL: &str = "___RUSPER_SELECTION_SENTINEL_TOKEN_8F9A2C1D___";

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
    sleep(Duration::from_millis(25)).await;

    if is_terminal {
        tokio::task::spawn_blocking(|| {
            injector::simulate_copy_terminal();
        }).await.ok();
    } else {
        tokio::task::spawn_blocking(|| {
            injector::simulate_copy();
        }).await.ok();
    }

    let mut captured: Option<String> = None;
    for _ in 0..COPY_POLL_ATTEMPTS {
        sleep(Duration::from_millis(COPY_POLL_INTERVAL_MS)).await;
        if let Ok(text) = clipboard.get_text() {
            if text != SENTINEL && !text.trim().is_empty() {
                captured = Some(text.trim().to_string());
                break;
            }
        }
    }

    // If nothing was selected, restore the user's previous clipboard immediately
    // so we never leave the sentinel token on their clipboard.
    if captured.is_none() {
        restore_clipboard(previous_clipboard.clone());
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
        if text == SENTINEL {
            return;
        }
        if let Ok(mut clipboard) = Clipboard::new() {
            let _ = clipboard.set_text(text);
        }
    }
}
