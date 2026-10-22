# Rusper: Suggestions

> Written 2026-10-09 after a full read of the codebase (see `context.md`). The suggestions are ordered by impact.
> Each item says **what**, **why**, and **where** in the code. 🔴 = bug or user-visible problem, 🟠 = reliability or security, 🟢 = feature, 🔵 = code health.

---

## 1. Fix first (real bugs found in the code)

### 🔴 1.1 Smart Edit can trigger when nothing is selected (VS Code, JetBrains, etc.)
`smart_edit::capture_selected_text` sends `Ctrl+C` on **every** hotkey press. In VS Code (`editor.emptySelectionClipboard`, on by default), JetBrains IDEs, and some other editors, `Ctrl+C` with **no selection copies the whole current line**. Rusper then thinks a line is selected and goes into Smart Edit. The pasted result is inserted at the cursor instead of replacing anything, which duplicates or corrupts the line.
- **Fix options:**
  - (a) Use UI Automation (`IUIAutomationTextPattern::GetSelection`) to read the selection without touching the clipboard. Fall back to Ctrl+C only when UIA isn't supported.
  - (b) At minimum, if the captured text ends with a newline and equals a full line, treat it as "no selection" in `code` apps.
  - (c) Add a setting: "Smart Edit: auto-detect / always off / separate hotkey".
- Sending Ctrl+C into arbitrary apps on every dictation is also risky elsewhere: some apps bind Ctrl+C to other actions. Even with the Ctrl+Shift+C special case, a terminal *mis-classified* as `general` would receive SIGINT.

### 🔴 1.2 U16 microphones record silence
In `audio.rs` the `SampleFormat::U16` arm only calls `emit_volume`. It never writes samples to the WAV, so users with U16 devices get empty audio and "no speech" every time. Add a `write_input_data_u16` function.

### 🔴 1.3 Unbounded unused audio buffer
`AudioRecorder::new` creates `audio_buffer: Arc<Mutex<Vec<f32>>>` and `emit_volume` appends every sample to it, but nothing ever reads it. At 48 kHz stereo that is about 35 MB by the 90 s mark, plus a mutex lock in the realtime audio callback. **Delete it.** The I16 path also allocates a new `Vec<f32>` per callback just to compute RMS; compute RMS in place instead.

### 🔴 1.4 Vocabulary alias ordering corrupts words
`apply_vocabulary_replacements` processes entries in order:
- Kubernetes' alias `kube` runs before `kubectl`, so "kube ctl" becomes **"Kubernetes ctl"**.
- `tailwind` runs before `tailwind css`, so "tailwind css" becomes **"TailwindCSS css"**.

**Fix:** collect every (alias → word) pair, sort by alias length descending, and build **one** combined regex (`\b(alias1|alias2|…)\b`) so each span is replaced once. This is also faster.

### 🔴 1.5 "Clear all vocabulary" doesn't stick
`get_saved_vocabulary` treats an empty list as "missing" and rewrites the 10 defaults. Distinguish "file missing" (seed the defaults) from "file is `[]`" (respect it).

### 🔴 1.6 Real phrases rejected as hallucinations
`is_meaningful_speech` rejects exact `thank you`, `bye`, `you`, `so`, `the end`. Someone replying "Thank you!" in Slack gets "No speech detected". Instead:
- only apply the hallucination list when the **audio** was mostly silent (you already compute RMS; track peak/average and pass it along), or
- only apply it when the recording was shorter than about 1 s.

### 🔴 1.7 `&joined[..200]` can panic
In `vocabulary::get_vocabulary_prompt_keywords`, a byte slice at 200 will panic if a non-ASCII word (é, ü, CJK) straddles the boundary. Truncate on a char boundary instead, or better, truncate at the last `", "` before the limit.

### 🔴 1.8 The Whisper model dropdown does nothing
The Dashboard's `selectedModel` is never sent to Rust; `groq.rs` hard-codes `whisper-large-v3-turbo`. Either wire it up (persist it like the other settings and pass it to `transcribe_audio`) or remove it. Users who choose `whisper-large-v3` for accuracy are silently ignored.

### 🔴 1.9 `audio-device-error` is emitted but nobody listens
If the mic is unplugged or the laptop sleeps mid-recording, the HUD keeps showing "recording". Listen in `App.tsx`, show a toast, cancel the session, and reset `is_recording`.

### 🔴 1.10 The silence timeout doesn't actually stop recording
The docs and toast say "auto-paused", but recording continues until 90 s, and the toast is hidden in push-to-talk. Decide on one behavior and implement it:
- **Recommended:** in interactive mode, auto-stop and process after 15 s of silence (that mode is where people forget an open mic).
- In push-to-talk the key is physically held, so ignore silence there.

### 🔴 1.11 `validate_active_text_field` checks the wrong window
It reads the **current** foreground window (possibly the HUD itself, after the user clicks it), not the saved target HWND. Check `LAST_TARGET_HWND` instead, and also confirm it is still a valid window (`IsWindow`) before pasting.

### 🔴 1.12 The test lab reports the wrong model
`model_used: "openai/gpt-oss-120b"` is hard-coded in every test result. Make `call_llm_with_fallback` return `(text, model_name)` so the test lab, and a future history view, show the model that actually answered.

---

## 2. Reliability and security

### 🟠 2.1 Store the API key in Windows Credential Manager
The key is currently plaintext in `%APPDATA%\Rusper\flow_dictate_key.txt` **and** in `%TEMP%\flow_dictate_key.txt`. Use the `keyring` crate (DPAPI / Credential Manager). Migrate existing keys on first launch, then delete both plaintext copies.

### 🟠 2.2 Remove the `%TEMP%` "legacy" mirror for every setting
Every setter writes twice and every getter reads twice. Temp folders get cleaned by Disk Cleanup and are a poor place for secrets. Read the legacy files once to migrate, then stop writing them.

### 🟠 2.3 Put settings in one `settings.json` file
Replace the 7 `.txt` files with a single serde struct (`Settings { hotkey, mode, overlay_pos, device, system_prompt, context_aware, whisper_model, ... }`) with versioning and defaults (`#[serde(default)]`). This removes about 300 lines of copy-paste in `commands.rs`, and adding a new setting becomes one line. `tauri-plugin-store` is an option.

### 🟠 2.4 LLM fallback: timeouts, a shared client, and model validation
- Create **one** `reqwest::Client` (in `AppState` or a `OnceLock`). It is currently recreated per call, which loses connection reuse and adds TLS handshakes to every dictation.
- Add a per-model **timeout** (for example 4 s), so one slow model doesn't stall the chain.
- `qwen/qwen3.8-27b` in `FALLBACK_MODELS` should be verified against Groq's current `/models` list. An invalid ID costs a wasted round-trip on every fallback, which is the same "404 cascade" bug `changes1.md` already fixed once. Better: call `GET /openai/v1/models` once at startup, cache which models exist, and skip the missing ones.
- On **429 rate-limit**, read `retry-after` and move to the next model immediately.
- Consider a **latency-aware order** for plain dictation. `llama-3.1-8b-instant` is likely good enough for cleanup and much faster; keep `gpt-oss-120b` for Smart Edit. That means two chains: `DICTATION_MODELS` and `EDIT_MODELS`.

### 🟠 2.5 Single-instance lock
Launching Rusper twice registers the hotkey twice, creates two tray icons, and gives racing recorders. Add `tauri-plugin-single-instance` and focus the dashboard on the second launch.

### 🟠 2.6 Hide the dashboard to the tray on close, and start it hidden
The dashboard is `visible: true` at launch, so a startup app pops a window on every boot. Recommended:
- Show the dashboard only when there is no API key (first run).
- Intercept `CloseRequested` on the dashboard to `hide()` instead of closing.
- Add a left-click tray handler to open the dashboard.

### 🟠 2.7 Clipboard hygiene for normal dictation
After pasting, restore the user's previous clipboard (wait about 150–300 ms so the target app has read it). Today every dictation overwrites the clipboard. Make this a setting ("Keep transcript on clipboard": off by default). Also consider setting the Windows clipboard formats `ExcludeClipboardContentFromMonitorProcessing` / `CanIncludeInClipboardHistory = 0`, so transcripts and the sentinel token don't fill Win+V history and cloud clipboard sync.

### 🟠 2.8 Unique temp WAV path + cleanup
The fixed `%TEMP%\flow_dictate_recording.wav` means an overlapping session (for example, the 90 s cap racing a key release) can read a file that is being rewritten. Use `tempfile` (or a session-id suffix) and delete the file after upload. **Privacy:** the last recording currently stays on disk indefinitely.

### 🟠 2.9 Hotkey registration errors are swallowed
`sync_all_registered_hotkeys` ignores `register()` errors, so if another app owns the key, Rusper silently does nothing. Return the error to the Dashboard ("ScrollLock is taken by another app") and show the active hotkey in the tray tooltip.

### 🟠 2.10 `parse_shortcut_str` silently maps unknown keys to `D`
The `_ => Code::KeyD` arm means a typo such as "Ctrl + Alt + Ö" registers Ctrl+Alt+D. Return `None` for unknown keys so `register_hotkey`'s existing error path works.

### 🟠 2.11 Enable a CSP
`"csp": null` disables protection. Set a strict CSP (`default-src 'self'; connect-src ipc: http://ipc.localhost; style-src 'self' 'unsafe-inline'; font-src 'self'`). This also needs 3.13 (bundling the fonts).

### 🟠 2.12 Don't lock `std::sync::Mutex` with `unwrap()` in the audio callback
`emit_volume` calls `RECORDING_START.lock().unwrap()`. A poisoned mutex would panic inside the realtime audio thread. Use atomics (store the start time as `AtomicU64` millis) and avoid locks in the callback entirely.

---

## 3. Features that would make Rusper noticeably better

### 🟢 3.1 Dictation history + stats (the most-requested feature in this category)
Store each run locally (SQLite through `rusqlite`, or JSONL) with: timestamp, app/category, raw Whisper text, refined text, model, latency per stage, duration, and words. Add a **History** tab with search, copy, re-paste, and "re-run with a different persona". Add stats: words dictated, time saved versus typing at 40 WPM, and average latency. Include a retention setting and a "pause history" toggle for privacy.

### 🟢 3.2 Latency telemetry (local only)
Measure `record_stop → whisper_done → llm_done → pasted` with `Instant`s and show them in History and the Test Lab. This turns the "sub-300 ms" claim into a measured number and shows when a model is slowing things down.

### 🟢 3.3 Show the Smart Edit selection preview in the HUD
The backend already sends `selectionPreview` and `hasSelection`; `App.tsx` ignores them. Add a small "✏️ Editing: 'We are currently in the…'" line or tint. This reassures users that Rusper sees the right text and makes accidental Smart Edit (1.1) obvious.

### 🟢 3.4 Expose the quick re-transform actions in the review card
`retransform_smart_edit` (shorten / formalize / bullets / code / translate / expand / verbatim / custom) is fully implemented but has no UI. Add a row of chips under the review text in interactive mode, plus number keys `1`–`7`.

### 🟢 3.5 Undo hotkey / "oops" button
`undo_last_injection` exists but isn't bound to anything. Add an optional global hotkey (for example, double-tap the main hotkey within 1 s) and a tray item "Undo last paste".

### 🟢 3.6 Language support
`language = "en"` is hard-coded. Add an Auto / specific-language setting (omit `language` for auto-detect). Whisper is multilingual, which would open Rusper up to non-English users at almost no cost. Also add an "output language" option (dictate in Hindi, get English).

### 🟢 3.7 Per-app persona rules
App context currently just adds hints to one global persona. Let users map categories or specific exes to a persona: Slack → "Professional", VS Code → "Developer", Terminal → no LLM (verbatim plus vocabulary only). Doing this also cuts latency for terminals.

### 🟢 3.8 Voice commands / snippets
Expand spoken triggers into saved text: "insert my email signature", "paste my address", "new line", "new paragraph", "bullet point". Run a cheap deterministic pass before the LLM, so these are exact and free.

### 🟢 3.9 Hands-free toggle mode with a VAD
A third mode: press once and talk, and it auto-stops after N seconds of silence, without holding a key or pressing again. Uses the RMS you already compute, or the `webrtc-vad` / Silero crate for robustness.

### 🟢 3.10 Streaming / chunked transcription for long dictations
For recordings over about 20 s, upload chunks in the background while the user is still talking (split on silence), then stitch them. Perceived latency at release becomes roughly the length of the last chunk. This also allows raising the 90 s cap.

### 🟢 3.11 Offline mode (whisper.cpp / `whisper-rs`)
This has been on the roadmap since v0.1. Optional local `ggml-base.en` / `small.en`, with a "No internet? use local" automatic fallback. Skip the LLM, or use a local small model through Ollama. This is a strong privacy story.

### 🟢 3.12 Audio cues
Short, subtle start/stop/pasted sounds (off by default, volume slider). Push-to-talk users can't always see the pill; sound confirms that recording actually started, which matters with the 50–300 ms delay before the HUD appears.

### 🟢 3.13 Bundle the fonts locally
`index.css` loads Google Fonts over the network. When offline or on first launch the UI flashes fallback fonts, and every launch pings Google. Use `@fontsource/dm-sans` etc. or copy the woff2 files into `public/`. This is also needed for the CSP in 2.11.

### 🟢 3.14 Onboarding flow
A 3-step first run:
1. Paste the key, with **live validation** (call `/models`; show "✓ Key works").
2. Pick the mic, with a level meter.
3. Press your hotkey now, then say "hello world" into a demo textbox.

This replaces the current "dashboard pops open, figure it out" experience.

### 🟢 3.15 Auto-start with Windows + auto-update
- `tauri-plugin-autostart` (toggle in the Dashboard).
- `tauri-plugin-updater` against GitHub Releases, so users get fixes. Signing the installer (even self-signed through Azure Trusted Signing) avoids SmartScreen warnings.

### 🟢 3.16 Import/export settings + vocabulary
JSON export and import of vocabulary, custom personas, and per-app rules. Expose all three preset packs (`devops` and `exec` exist in Rust but have no UI button).

### 🟢 3.17 Custom personas as a list, not one textarea
Let users save multiple named personas, switch between them from the tray ("Persona ▸ Smart / Developer / …"), and optionally bind a hotkey to cycle through them.

### 🟢 3.18 Respect the taskbar and multiple monitors for HUD placement
Use `monitor.work_area()` (Tauri 2 has it) instead of the full monitor size, and place the HUD on the monitor of the **target window** (`MonitorFromWindow(LAST_TARGET_HWND)`), not the HUD's current monitor. An "auto, near the caret" anchor (`GetGUIThreadInfo` caret rect) would feel magical.

---

## 4. Code health and maintainability

### 🔵 4.1 Deduplicate the hotkey handler in `lib.rs`
The push-to-talk and interactive "start session" blocks are about 90 nearly identical lines. Extract `fn begin_session(app, mode)` and `fn finish_session(app, mode)`. The same applies to the 4 copy-pasted mic-test callbacks in `audio.rs` (make one generic `fn rms<T: Sample>`) and to the 10 nearly identical test cases in `commands.rs` (make them data-driven: a `struct TestCase { id, base, instr, check: fn(&str)->bool }` table).

### 🔵 4.2 Split `commands.rs` (1300 lines) and `Dashboard.tsx` (1600 lines)
- Rust: `commands/{settings,recording,vocabulary,window,testlab}.rs`.
- React: one component per tab under `src/dashboard/`, a shared `useStatusToast()` hook (the dashboard currently routes every message through `hotkeySaveStatus`), and a typed `api.ts` wrapper around `invoke` so command names and argument shapes are checked by the compiler.

### 🔵 4.3 Shared types between Rust and TS
Use `specta` + `tauri-specta` (or `ts-rs`) to generate TS types for `VocabularyEntry`, `AppContextInfo`, `UiStatePayload`, and the test results. They are currently hand-duplicated. Also replace the `any` icon type in the new Hugeicons `navTabs` with `IconSvgElement` from `@hugeicons/react`.

### 🔵 4.4 Typed UI state instead of strings
`ui-state` sometimes carries a string and sometimes an object, and modes are `"push_to_talk"`/`"interactive"` strings throughout. Use Rust enums with `#[serde(rename_all="snake_case")]` and a TS discriminated union. That deletes the dual-format parsing in `App.tsx`.

### 🔵 4.5 Cache vocabulary and compiled regexes
`get_saved_vocabulary()` reads and parses JSON from disk 3–4 times per dictation, and every regex is recompiled per call. Keep `Arc<RwLock<Vocabulary>>` in `AppState`, plus a compiled matcher rebuilt only when the vocabulary is saved.

### 🔵 4.6 More unit tests (cheap wins)
These are all pure functions and easy to test:
- `classify_context`: a table of exe/title → category, including the false positives listed in `context.md` §11.
- `apply_vocabulary_replacements`: catches 1.4.
- `is_meaningful_speech`
- `parse_shortcut_str`
- `compute_window_position`

### 🔵 4.7 CI
A GitHub Actions workflow on `windows-latest` running `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, and `npm run build` (tsc). Optionally build the NSIS installer on tags and attach it to a Release.

### 🔵 4.8 Logging
`env_logger` only goes to a console that release builds don't have. Use `tauri-plugin-log` to write to `%APPDATA%\Rusper\logs\`, and replace the `eprintln!`s. Add "Open logs folder" to the Dashboard, because users can't currently send you anything useful when something breaks.

### 🔵 4.9 Repo tidy-up
- Move the docs into `docs/` (`release*.md`, `0.2.md`, `changes1.md`, `test*.md`, `SHOWCASE_ACCORDION.md`, `new.txt`, `description.md`, `make_better.md`, `whisperflow-research.md`), and keep `interview*.md` out of the public repo (add to `.gitignore` or a private folder).
- Delete or archive `smart-editing/`; it's merged and is confusing next to the real `src-tauri/src/smart_edit.rs`.
- Delete the empty `src/App.css`, `src/assets/react.svg`, `public/vite.svg`, and `public/tauri.svg` if unused.
- Remove the `clsx`/`tailwind-merge` dependencies if they stay unused.
- Fix the README's placeholder `github.com/<YOUR_USERNAME>` links.
- Rename `capabilities/default.json`'s description from "FlowDictate".

### 🔵 4.10 Keep the docs honest
Several docs overstate or contradict the code (see `context.md` §19: 16 kHz resampling, canvas waveform, model list, RAM/latency figures). Interviewers *will* open the code. Either implement the claims (resampling to 16 kHz mono would also cut upload size about 6× for 48 kHz stereo mics, which is a real latency win) or reword the docs.

### 🔵 4.11 Accessibility
`outline: 0 !important` globally removes all focus rings, so the Dashboard is unusable by keyboard. Use `:focus-visible` rings instead. Also add `prefers-reduced-motion` handling for the waveform and springs; the `apple-design` skill itself calls for it.

---

## 5. Suggested order of work

1. **Bug sprint (1–2 days):** 1.2, 1.3, 1.4, 1.5, 1.7, 1.9, 2.10, 2.12, plus tests 4.6 for each fix.
2. **Smart Edit safety:** 1.1 (UIA selection or an empty-selection heuristic), 3.3 (preview in the HUD), 1.11.
3. **Trust and polish:** 2.1 (keyring), 2.2/2.3 (settings.json), 2.4 (shared client, timeouts, split chains), 2.5, 2.6, 2.7, 2.8.
4. **Wire up what's half-built:** 1.8 (model select), 3.4 (re-transform chips), 3.5 (undo), 1.12.
5. **Big features:** 3.1 History + 3.2 latency stats, then 3.6 languages, 3.7 per-app personas, 3.14 onboarding, 3.15 autostart/updater.
6. **Stretch:** 3.10 streaming, 3.11 offline whisper, 3.18 caret-anchored HUD.
