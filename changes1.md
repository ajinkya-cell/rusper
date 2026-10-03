# Rusper (Flow Dictate) - Changelog & Technical Modifications (`changes1.md`)

This document provides a comprehensive record of all technical modifications, root cause analyses, and architectural fixes applied across the codebase.

---

## 1. Dictation Duration Limit & Auto-Stop Injection Fix

### Dictation Limits
- **Hard Ceiling Duration**: **90 seconds** (`src-tauri/src/audio.rs`, line 366: `now.duration_since(rec_start).as_secs() >= 90`).
- **Silence Auto-Pause Threshold**: **15 seconds** of continuous silence (`rms < 0.008`).

### Problem
When the 90-second recording limit was reached, the audio engine auto-stopped and emitted `max-duration-reached` to the frontend, which defaulted to setting the UI state to `'review'`. However:
1. In **Push-to-Talk (PTT)** mode, the window dimensions remained locked at the capsule size (`160×44`), which caused the review UI to squish, glitch, and overflow.
2. The transcribed text was never injected into the user's active application because `accept_text` was never called automatically in PTT mode.
3. When the user subsequently released the physical hotkey, a race condition triggered a second `stop` call on an already terminated recording session.

### Modifications
- **[`src-tauri/src/audio.rs`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src-tauri/src/audio.rs)**:
  - Added atomic flag `pub static AUTO_STOP_TRIGGERED: AtomicBool = AtomicBool::new(false);`.
  - When the 90-second duration is hit, set `AUTO_STOP_TRIGGERED.store(true, Ordering::SeqCst)`.
  - Reset to `false` whenever `stop()` is called.
- **[`src-tauri/src/lib.rs`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src-tauri/src/lib.rs)**:
  - In `ShortcutState::Released`, added `if crate::audio::AUTO_STOP_TRIGGERED.swap(false, Ordering::SeqCst) { return; }` to make the release a clean no-op if the session was already terminated by the auto-stop timer.
  - Emitted `ui-state: "injected"` upon successful clipboard copy and injection.
- **[`src/App.tsx`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src/App.tsx)**:
  - Rewrote `unlistenMaxDuration` listener:
    - In **Push-to-Talk** mode: Calls `stop_recording_and_process`, transitions state to `'injected'`, and automatically triggers `accept_text` to paste into the active cursor without expanding the window.
    - In **Interactive** mode: Calls `sync_window_size` to expand to review dimensions (`560×320`) and centers the window before displaying the review screen.
  - Added visual `'injected'` state ("Pasted ✓") with green checkmark animation.

---

## 2. Laptop Lid Close/Open & Sleep/Wake UI Corruption Fix

### Problem
Closing and opening the laptop lid (system sleep/wake and DPI scale recalculations) caused the floating HUD pop-up to corrupt into a black box, lose its background transparency, gain a default Windows 11 1px border, or have clipped render bounds.
- **Root Cause**: Windows Desktop Window Manager (DWM) drops DirectComposition alpha-channel backbuffers during sleep transitions. WebView2 fails to invalidate its transparent surface upon waking. Furthermore, display resolution/scaling re-evaluations desynchronized `100vw`/`100vh` CSS coordinates.

### Modifications
- **[`src-tauri/src/commands.rs`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src-tauri/src/commands.rs)**:
  - Injected Win32 GDI invalidation into `apply_pure_window_attributes`:
    ```rust
    InvalidateRect(hwnd_val, std::ptr::null(), 1);
    UpdateWindow(hwnd_val);
    ```
    This forces WebView2 and DirectComposition to reconstruct their surface backbuffer and flush black frames.
  - Refactored `apply_pure_hwnd` to handle both `&tauri::WebviewWindow` and `&tauri::Window`.
  - Updated `sync_window_size` to prioritize `window.current_monitor()` rather than the primary display, maintaining accurate DPI scaling across multi-monitor setups.
  - Added new Tauri command `force_window_redraw(app: AppHandle)`.
- **[`src-tauri/src/lib.rs`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src-tauri/src/lib.rs)**:
  - Registered `force_window_redraw` in `generate_handler![]`.
  - Added `app.on_window_event` listener responding to `ScaleFactorChanged`, `Resized`, and `Focused` to dynamically re-apply pure window attributes.
- **[`src/App.tsx`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src/App.tsx)**:
  - Added event listeners for `document.visibilitychange`, window `focus`, and `resize` calling `force_window_redraw()` upon wake.

---

## 3. Loading Animation Stopping Prematurely & Model Fallback Latency Fix

### Problem
The "Transcribing..." loading animation in the capsule stopped way too early, often reverting or disappearing before text was actually transcribed or injected.
- **Root Cause 1 (Race Condition)**: When the user pressed the hotkey, an async task (`capture_selected_text`) was spawned in the background (taking ~290ms). When the user finished speaking quickly and released the hotkey, the main thread emitted `ui-state: "processing"`. However, the delayed background task finished *after* the release and emitted `ui-state: "recording"`, clobbering the processing state and killing the spinner.
- **Root Cause 2 (Model 404 Cascade)**: `FALLBACK_MODELS` in `groq.rs` contained 5 non-existent model IDs (`openai/gpt-oss-120b`, `openai/gpt-oss-20b`, `groq/compound-mini`, `groq/compound`, `qwen/qwen3.6-27b`). Every request resulted in 5 consecutive HTTP 404 retries with exponential backoffs, delaying text generation by 5–10 seconds.

### Modifications
- **[`src-tauri/src/lib.rs`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src-tauri/src/lib.rs)**:
  - Introduced monotonic session tracker `static RECORDING_SESSION_ID: AtomicU64 = AtomicU64::new(0);`.
  - Incremented on every hotkey `Pressed` event.
  - Delayed background tasks now verify `if RECORDING_SESSION_ID.load(Ordering::SeqCst) == session_id && state.is_recording.load(Ordering::SeqCst)` before emitting any UI state, preventing stale events from killing the `"processing"` spinner.
- **[`src-tauri/src/groq.rs`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src-tauri/src/groq.rs)**:
  - Cleaned `FALLBACK_MODELS` to valid, high-availability models:
    ```rust
    pub const FALLBACK_MODELS: &[&str] = &[
        "llama-3.3-70b-versatile",
        "llama-3.1-8b-instant",
    ];
    ```
    This eliminated all 404 retry delays, making model inference instantaneous.

---

## 4. Dashboard Layout & Controls Recovery Fix

### Problem
Upon opening the Rusper Dashboard, all navigation controls, the left sidebar, the top header, and settings tabs disappeared, leaving only the right-hand "AI Engine & API Credentials" canvas stretched across the screen.
- **Root Cause 1 (CSS Collision)**: In `src/index.css`, `html, body, #root, main { position: fixed; inset: 0; width: 100%; height: 100%; }` applied to semantic `<main>` inside `src/Dashboard.tsx` (`<main className="flex-1 apple-main-canvas ...">`). This broke `<main>` out of the split-view flex container and stretched it over `(0, 0)`, completely overlaying the `<header>` and left `<aside>` sidebar.
- **Root Cause 2 (Window Event Leak)**: The `on_window_event` listener in `src-tauri/src/lib.rs` ran `apply_pure_window_attributes_to_window` on all windows, which stripped window borders and applied transparent glass attributes to the standard Dashboard window (`label == "dashboard"`).

### Modifications
- **[`src/index.css`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src/index.css)**:
  - Removed `main` from global layout rules.
  - Scoped `position: fixed; inset: 0; width: 100%; height: 100%;` and transparency strictly to `.hud-capsule-root` and `body:has(.hud-capsule-root)`.
  - Kept base `html, body, #root { width: 100%; height: 100%; margin: 0; padding: 0; overflow: hidden; }` intact for standard layout flow.
- **[`src/App.tsx`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src/App.tsx)**:
  - Attached `hud-capsule-root` class to the top-level container of the HUD overlay view (line 333).
- **[`src-tauri/src/lib.rs`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/src-tauri/src/lib.rs)**:
  - Added guard in `on_window_event`:
    ```rust
    if window.label() != "main" {
        return;
    }
    ```
    This ensures only the floating HUD capsule receives borderless transparency attributes, while the Dashboard window maintains standard desktop window decorations and full layout visibility.

---

## 5. Verification Status

| Check | Command | Status |
| :--- | :--- | :--- |
| **Rust Type & Borrow Check** | `cargo check --manifest-path src-tauri/Cargo.toml` | **Passed (0 errors, 0 warnings)** |
| **Rust Unit Tests** | `cargo test --manifest-path src-tauri/Cargo.toml` | **Passed (3/3 tests passed)** |
| **TypeScript & Vite Build** | `npm run build` | **Passed (`tsc && vite build` in 6.24s)** |
