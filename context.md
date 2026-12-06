# Rusper (flow-dictate): Project Context

> Last rewritten: 2026-10-09, from a full read of the source on branch `feature/smart-edit-testing` (HEAD `cd06b0e`, plus uncommitted Dashboard/package changes).
> This file describes **what the code actually does today**. Where older docs (`0.2.md`, `release.md`, `changes1.md`, `interview*.md`, the previous `context.md`) disagree with the code, the code wins. Section 12 lists the known mismatches.

---

## 1. What Rusper is

Rusper is a Windows-first voice dictation app built with Tauri v2. You press a global hotkey, speak, and the app transcribes your speech with Groq Whisper, cleans it up with a Groq-hosted LLM, then pastes it into whatever app had focus.

| Item | Value |
|---|---|
| Product name | **Rusper** (repo/folder: `flow-dictate`) |
| Version | `0.2.1` (`package.json`, `Cargo.toml`, `tauri.conf.json`) |
| Bundle identifier | `com.rusper.dictate` |
| Rust crate | `rusper` / lib `rusper_lib` |
| License | AGPL-3.0-only (`LICENSE`) |
| Target OS | Windows 10/11. The code has `cfg(not(windows))` fallbacks (enigo paste), but non-Windows paths are not tested. |
| Business model | **BYOK**: the user brings a free Groq API key (`gsk_...`). There is no backend server, no account, and no telemetry. |
| Author / git user | `ajinkya-cell` |

### Core value proposition (the decisions behind the product)
1. **Free, with no subscription.** The user's own Groq key replaces a SaaS proxy.
2. **Speed.** Groq LPU inference with `whisper-large-v3-turbo`, followed by a single LLM cleanup pass.
3. **Lightweight native shell.** Tauri + Rust instead of Electron.
4. **Works in any app.** Text goes in through clipboard + synthetic `Ctrl+V`, not through per-app integrations.
5. **Smart Edit.** Highlight text anywhere, hold the same hotkey, and speak an instruction ("make it shorter"). The selection is rewritten in place.

---

## 2. Tech stack

### Frontend (`src/`)
- React **19.1**, TypeScript **~5.8**, Vite **7**
- Tailwind CSS **v4** (via `@tailwindcss/vite`), no config file. Styles live in `src/index.css`.
- Framer Motion **12** (all transitions and springs)
- `@hugeicons/react` + `@hugeicons/core-free-icons`. **New and uncommitted**, used for the Dashboard sidebar icons.
- `@tauri-apps/api` v2, `@tauri-apps/plugin-global-shortcut`, `@tauri-apps/plugin-opener`
- `clsx` and `tailwind-merge` are installed but barely used.
- Fonts come from **Google Fonts over the network** (`@import` in `index.css`): *Instrument Serif* (display, italic), *DM Sans* (UI), *JetBrains Mono* (code/shortcuts).

### Backend (`src-tauri/`)
- Rust 2021, Tauri **2** (feature `tray-icon`)
- `tauri-plugin-global-shortcut`, `tauri-plugin-opener`
- `tokio` (full), `reqwest` 0.12 (json, multipart, stream), `tokio-util` (codec, for streaming the WAV upload)
- `cpal` 0.15 (audio capture through WASAPI), `hound` 3.5 (WAV writer)
- `arboard` 3.4 (clipboard), `enigo` 0.2 (used only on non-Windows targets)
- `windows-sys` 0.52 (Win32: WindowsAndMessaging, Dwm, Gdi, KeyboardAndMouse, Threading, ProcessStatus)
- `regex`, `serde`/`serde_json`, `anyhow`, `log` + `env_logger`, `dotenvy` (loads `.env` at startup, so `GROQ_API_KEY` can come from env)

### Tooling / repo extras
- `.agents/skills/apple-design/SKILL.md`: an "Apple design" agent skill (from `emilkowalski/skills`, pinned in `skills-lock.json`) used to steer UI work.
- `smart-editing/`: the **original scaffold/spec** for Smart Edit (`*_ADDITIONS.rs/tsx`, `README_smart_edit.md`). It has already been merged into `src-tauri/src/`, so the folder is reference material only and is not compiled.

---

## 3. Repository map

```
flow-dictate/
├── src/                          React frontend (two windows share one bundle)
│   ├── main.tsx                  React root (StrictMode)
│   ├── App.tsx                   Router + floating HUD (main window)
│   ├── Dashboard.tsx             8-tab settings/control center (dashboard window), ~1600 lines
│   ├── components/AudioReactiveWaveform.tsx   Animated bar waveform
│   ├── utils/opener.ts           3-tier external URL opener
│   ├── index.css                 Design tokens, glass/skeuo classes, fonts
│   └── App.css                   (empty, 1 line)
├── src-tauri/
│   ├── tauri.conf.json           Two windows: main (HUD) + dashboard
│   ├── capabilities/default.json core:default, global-shortcut:*, opener:default
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs               dotenv + env_logger, calls rusper_lib::run()
│       ├── lib.rs                Builder, plugins, HOTKEY STATE MACHINE, tray, setup, command registry
│       ├── state.rs              AppState (Arc<Atomic*/Mutex>)
│       ├── commands.rs           All #[tauri::command]s, config persistence, window geometry, test lab
│       ├── audio.rs              cpal capture → WAV, volume events, 90s cap, 15s silence detection
│       ├── groq.rs               Whisper upload, LLM fallback chain, prompts, sanitizers
│       ├── injector.rs           HWND save/restore, modifier release, Ctrl+C / Ctrl+Shift+C / Ctrl+V / Ctrl+Z
│       ├── smart_edit.rs         Selection capture via clipboard sentinel + restore
│       ├── context.rs            Foreground app detection → category
│       └── vocabulary.rs         Custom vocabulary JSON + regex replacements + Whisper prompt
├── smart-editing/                Original Smart Edit scaffold (not compiled)
├── public/                       logo.png, fonts (.otf), svgs
├── test.md / test2.md            Manual verification workbooks (24+ scenarios)
├── changes1.md                   Changelog of the Oct-3 bug-fix pass
├── 0.2.md, release.md, release-beta.md, RELEASE_v0.1.0.md   Release notes
├── README.md, description.md, SHOWCASE_ACCORDION.md, new.txt (demo video script)
├── interview.md, interview-2.md  Interview prep (untracked)
├── make_better.md, whisperflow-research.md   Early research/ideas
└── context.md (this file), suggestion.md
```

---

## 4. Windows and UI architecture

`tauri.conf.json` defines two windows. Both load the same React bundle.

| Label | Purpose | Config |
|---|---|---|
| `main` | Floating HUD | 160×44, `transparent`, `decorations:false`, `shadow:false`, `alwaysOnTop`, `skipTaskbar`, `visible:false`, not resizable |
| `dashboard` | Settings | URL `index.html#/dashboard`, 920×640, resizable, decorated, **`visible: true` on launch** |

- `App.tsx` checks `window.location.hash.includes('dashboard')`. If it matches, it renders `<Dashboard/>`. Otherwise it renders the HUD.
- **CSP is disabled** (`"csp": null`).
- `WEBVIEW2_DEFAULT_BACKGROUND_COLOR=0` is set before the builder runs, so the transparent HUD never flashes white.
- **HUD geometry** is set in Rust (`commands::sync_window_size`). Sizes are logical and multiplied by the current monitor's scale factor:
  - Push-to-talk: **160×44** (a pill)
  - Interactive: **360×200** (a card)
  - Anchor (`flow_dictate_overlay_pos.txt`): `bottom-center` (default; 85 logical px above the bottom), `bottom-right`, `top-right`, `center`. The 40/85 px offsets are scaled by DPI. The taskbar height is **not** queried; the code uses the full monitor height.
- **Window "purity" (Win32, `apply_pure_hwnd`)**: DWM corner preference `DONOTROUND`, border color `DWMWA_COLOR_NONE`, `SetWindowPos(HWND_TOPMOST, NOACTIVATE)`, and `InvalidateRect` + `UpdateWindow` to repaint. It runs on show, resize, scale change, and focus, but **only for `main`** (`on_window_event` returns early for other labels). This fixed the dashboard being stripped of its frame.
- **Sleep/wake fix**: the HUD listens for `visibilitychange`, `focus`, and `resize` and calls `force_window_redraw`, which re-syncs size and re-applies the attributes. This fixes the HUD turning into a black box after lid close.

### Tray
Tray menu: **Open Dashboard** and **Quit Rusper**. There is no left-click handler. Closing the dashboard window currently closes it (there is no hide-to-tray interception).

---

## 5. The core flow: hotkey state machine (`lib.rs`)

One global hotkey (default **`ScrollLock`**) drives everything. The same hotkey does both normal dictation and Smart Edit; the mode is chosen automatically by whether text is selected. (The original scaffold proposed a second `Ctrl+Alt+Space` hotkey for Smart Edit. **We decided against that.** One key, with auto-detection.)

Module-level statics:
- `RECORDING_SESSION_ID: AtomicU64` is the monotonic session counter. Late async tasks compare against it so they never overwrite a newer UI state.
- `RECORDING_START_INSTANT: Mutex<Option<Instant>>` is used for the 400 ms debounce in interactive mode.
- `commands::ACTIVE_RECORDER: Mutex<Option<AudioRecorder>>` holds the single live recorder.
- `audio::AUTO_STOP_TRIGGERED: AtomicBool` makes key release a no-op after the 90 s cap fires.
- `injector::LAST_TARGET_HWND: AtomicIsize` is the window to paste back into.

### On key **Pressed** (both modes)
1. `suppress_alt_menu_activation()`. If Alt is down, it sends a dummy `VK_NONAME (0xFC)` down/up so releasing Alt does not open the target app's menu bar.
2. If no API key is found (memory, then disk, then env), it shows and focuses the **dashboard** and stops.
3. **Push-to-talk**: if already recording, it treats the press as key auto-repeat and ignores it. **Interactive**: if already recording and more than 400 ms since start, it treats the press as **stop**: emits `ui-state {state: processing}`, runs `stop_recording_and_process`, and emits `transcription-result` or `transcription-error`.
4. Otherwise it starts a new session:
   - `session_id = ++RECORDING_SESSION_ID`, then `is_recording = true`, and the start instant is stored.
   - `save_active_foreground_window()` stores the HWND **before** the HUD appears.
   - It spawns `start_recording` immediately, so no audio is lost.
   - It reads `context::get_active_app_context()` and stores it in state if context-awareness is on. `is_terminal` decides the copy shortcut.
   - `is_capturing_selection = true`, then it spawns `smart_edit::capture_selected_text(is_terminal)`:
     - If text is selected: `is_smart_edit = true` and it stores `active_selected_text`, `last_base_text`, and the clipboard snapshot.
     - Otherwise it clears those fields.
   - Then, **only if the session id still matches and we are still recording**, it shows the HUD (sync size, then show, then purity) and emits `ui-state {state: "recording", mode: "smart_edit"|"dictate", hasSelection, selectionPreview (first 80 chars)}`.

> The HUD therefore appears **after** selection capture (about 50–300 ms), not instantly. This was deliberate, so the mode badge is correct from the first frame and the HUD window does not steal the selection.

### On key **Released** (push-to-talk only; interactive ignores releases)
1. If `AUTO_STOP_TRIGGERED` is set, it clears the flag and returns (the 90 s cap already handled the stop).
2. It sets `SESSION_PHASE = Processing` **immediately**, then spawns `process_ptt_session(session_id)` (`lib.rs`).
3. `process_ptt_session` waits up to 20×15 ms for selection capture, emits `processing`, waits up to 15×20 ms for the recorder, then runs `run_ptt_pipeline`:
   - `commands::finish_recording` stops the recorder and gathers the key, prompt, context, and selection.
   - **Selection present → Smart Edit** (`commands::run_smart_edit`), followed by one atomic paste.
   - **No selection, streaming on, prompt set →** Whisper only (raw text), the meaningful-speech check, then `stream_inject::stream_dictation`, which emits `writing` when the first phrase lands. If every model fails before producing text, it pastes the raw transcript atomically.
   - **Streaming off or empty prompt →** today's atomic path (Whisper + LLM, then paste).
4. Outcome: `injected` (hold 300 ms), `no_speech` (700 ms), `moved` (1400 ms), or an error (500 ms). A superseded session returns without touching the HUD.
5. It hides the HUD **only if this session is still the current one**.

### Interactive mode, after `transcription-result`
The HUD shows the **review** card: `Enter` pastes (`accept_text`), `R` re-records, `Esc` cancels (`cancel_popover`). Before pasting, the frontend calls `validate_active_text_field`. That check only rejects the desktop and taskbar (`Progman`, `WorkerW`, `Shell_TrayWnd`) classes, and it checks the **current** foreground window, which may be the HUD itself.

---

## 6. `stop_recording_and_process` (`commands.rs`), the processing pipeline

1. Takes the recorder, calls `stop()` (drops the stream, finalizes the WAV), and sets `is_recording = false`.
2. Resolves the API key and system prompt from memory, then disk, then the built-in default.
3. Resolves the context (if enabled): the stored press-time context, otherwise it re-queries.
4. Waits for selection capture (up to 300 ms), then **takes** `active_selected_text` and the clipboard snapshot.
5. **Smart Edit branch** (selection present):
   - Whisper transcribes the instruction (with `system_prompt = None`, so there is no LLM cleanup of the instruction).
   - If the instruction is meaningful: `groq::refine_selection_edit(base, instruction, key, ctx)`. If the result is not meaningful, it restores the clipboard and returns the original base text.
   - If the instruction is not meaningful, it restores the clipboard and returns `"(No audio detected)"`.
6. **Dictation branch**:
   - Whisper, then `refine_text_with_llm(raw, key, system_prompt, ctx)`, then vocabulary replacements.
   - If the result is not meaningful, it returns `"(No audio detected)"`.
7. Saves the result to `last_transcription` and returns it.

### `is_meaningful_speech` (anti-hallucination filter)
It rejects empty or punctuation-only text and exact matches (after trimming punctuation) of: `no speech detected`, `no audio detected`, `there is no text to refine…`, `the input is empty`, `no text provided`, `there is no audio`, `input is empty`, **`thank you`**, `thank you for watching`, `subtitles by`, `amara.org`, **`bye`**, **`you`**, **`so`**, `the end`. It also rejects anything starting with `subtitles by` or containing `amara.org`, `no text to refine`, or `input is empty`.

> Side effect: a user who genuinely dictates just "Thank you." or "Bye." gets "no speech".

---

## 7. Speech and text engines

### 7.0 Google Gemini: the main engine (`gemini.rs`, `keys.rs`), added 2026-12-06
Google is tried first for every step and Groq is the fallback. Either key alone is enough; the Dashboard has one card per key, and the HUD's first-run field saves a `gsk_` key as Groq and anything else as Google.

| Step | Order |
|---|---|
| Speech to text | (1) `gemini-3.5-transcribe-live` over the Live API WebSocket **while the user speaks**: `start_recording` opens the session before the recorder, `audio.rs::write_mono` taps the 16 kHz mono samples into it, `finish_recording` ends the turn (`activityEnd`), and `transcribe_audio` waits up to 3.5 s for the final text. (2) `gemini-3.5-transcribe` on the WAV (Interactions API, inline base64). (3) Groq Whisper. |
| Cleanup, personas, Smart Edit | `gemini-3.5-flash-lite` → `gemini-3.1-flash-lite` (`generateContent` / `streamGenerateContent?alt=sse`, `thinkingLevel: "minimal"`, no temperature override) → the Groq chain below. |

- Both transcribe calls use **smart mode** (fillers removed, self-corrections resolved) and send the active vocabulary (up to 100 terms) as `custom_vocabulary`. Because the smart transcript is usually already clean, the Smart persona's fast path (`prompts::is_already_clean`) skips the LLM most of the time.
- Live session details: manual activity detection (push-to-talk), 100 ms PCM chunks, final text = last `serverContent.inputTranscription.text` (cumulative in SMART mode), done on `turnComplete` or `generationComplete`. Mics below 16 kHz skip live and use the WAV upload. The key goes in the WebSocket URL (`?key=`), as Google's docs show.
- Google key: `%APPDATA%\Rusper\flow_dictate_google_key.txt` (no `%TEMP%` mirror), else `GEMINI_API_KEY` / `GOOGLE_API_KEY`. Commands: `get_google_api_key`, `save_google_api_key` (empty string removes it).
- Free-tier AI Studio data may be used by Google to improve its products; the paid tier is not.
- Live check: `cargo test --manifest-path src-tauri/Cargo.toml google_smoke -- --ignored --nocapture` (needs `GEMINI_API_KEY`; speaks a test sentence with Windows TTS and times every Google call).

### 7.1 Groq: the fallback engine (`groq.rs`)

### Transcription
- `POST https://api.groq.com/openai/v1/audio/transcriptions`, multipart, with the WAV streamed from disk (`FramedRead`).
- `model = whisper-large-v3-turbo` (**hard-coded**; the Dashboard model dropdown is not wired up), `response_format = json`, **`language = en`** (hard-coded, so English only).
- `prompt` = enabled vocabulary words joined, cut to about 200 chars, plus `", Rusper, Whisper, Groq"`. This biases Whisper toward those spellings.
- The output goes through `normalize_app_spelling` (Raspur/Raspar/Rasper/Rosper/Russper/Rustper/Raspu, with optional `'s`, mapped to Rusper while preserving ALL-CAPS).

### LLM fallback chain (`call_llm_with_fallback`)
Models are tried **sequentially** with `temperature 0.1` until one returns non-empty text:
```
openai/gpt-oss-120b  →  openai/gpt-oss-20b  →  qwen/qwen3.8-27b  →  llama-3.3-70b-versatile  →  llama-3.1-8b-instant
```
- **Current decision:** `gpt-oss-120b` is primary (it was chosen for Smart Edit quality in the "nailed smart editing" commit). `changes1.md` says the chain was cut back to the two llama models; that statement is **outdated**.
- There is no per-request timeout, no retry backoff, and a new `reqwest::Client` is created per call.
- The output goes through `sanitize_refined_text`: it strips `<think>…</think>`, normalizes NBSP/NNBSP/FIGURE SPACE/BOM, strips wrapping ``` fences and `"""`/`'''`, trims surrounding quotes and backticks, then normalizes the brand spelling. After that, `apply_vocabulary_replacements` runs.
- If all models fail, dictation falls back to the **raw Whisper text** (with spelling and vocabulary fixes applied). Smart Edit returns an error instead.

### Dictation prompt (`refine_text_with_llm`)
A **meta system prompt** wraps the user's chosen persona prompt:
- "Do NOT answer questions in the transcription / don't act as a chatbot"
- "Execute spoken length directives ('make it 50 words'); never output the trigger phrase"
- "Preserve registered vocabulary casing: [list]"
- "Adapt formatting to the active application context," followed by the context block (`Target Application`, `Window Title`, `Environment Category`, `Formatting Guidance`)
- `=== USER EDITING GUIDELINES ===` followed by the persona prompt
- The user message is: `RAW SPOKEN VOICE TRANSCRIPTION TO CLEAN & FORMAT: """…""" REFINED TRANSCRIPTION OUTPUT:`

If the system prompt is empty, the LLM is skipped entirely (only spelling and vocabulary are applied).

### Smart Edit prompt (`SMART_EDIT_SYSTEM_PROMPT`)
"Precise text-editing engine": input `SELECTED_TEXT` + `INSTRUCTION`. Output only the edited text, with no preamble, quotes, or fences. Change only what is asked, preserve language and format, never ask clarifying questions, keep the brand spelling. The registered vocabulary and app context are appended.

---

## 8. Smart Edit (`smart_edit.rs` + `injector.rs`)

### Selection capture
1. Open the clipboard and snapshot the previous text.
2. Write the sentinel `___RUSPER_SELECTION_SENTINEL_TOKEN_8F9A2C1D___` and wait 25 ms.
3. Synthesize a copy: `Ctrl+C`, or **`Ctrl+Shift+C` in terminals** (plain Ctrl+C would send SIGINT). Both first call `release_stray_modifiers()`.
4. Poll the clipboard 10×25 ms. If it now holds non-empty text other than the sentinel, that text is the selection.
5. If nothing was captured, restore the previous clipboard immediately.

### Replacement
Pasting while the original selection is still highlighted replaces it. The paste uses the same `copy_and_inject_text`.

### Clipboard policy
- Smart Edit restores the user's clipboard on cancel, failure, or no speech.
- **Normal dictation and successful Smart Edits leave the result on the clipboard.** The original clipboard is not restored.

### Re-transform (`retransform_smart_edit`)
Quick actions on `last_base_text` (falling back to `last_transcription`): `shorten`, `formalize`, `bullets`, `code`, `spanish`, `expand`, `verbatim`, `custom`. The command is registered and the backend supports it, but the HUD does not currently expose these buttons.

---

## 9. Text injection (`injector.rs`)

`copy_and_inject_text(text)`:
1. `arboard` sets the clipboard text.
2. `restore_active_foreground_window()` calls `BringWindowToTop` + `SetForegroundWindow` on the saved HWND.
3. Sleep 60 ms.
4. `simulate_paste()` → `release_stray_modifiers()`, which calls `suppress_alt_menu_activation`, then reads `GetAsyncKeyState` for Space, Shift(L/R), Alt(L/R), Win(L/R), and Ctrl(L/R) and sends KEYUP for any that are down, followed by a 15 ms sleep. After that it sends `Ctrl↓ V↓ V↑ Ctrl↑` in one `SendInput` with scan codes from `MapVirtualKeyW`.
5. Sleep 60 ms.

The other helpers:
- `simulate_copy` / `simulate_copy_terminal` send the down events, wait 15 ms, then send the up events.
- `simulate_undo` sends `Ctrl+Z`; `undo_last_injection` refocuses the target, waits 60 ms, then undoes. It is registered, but no hotkey or UI is bound to it yet.

> The older docs say "A..Z keys are released". The code releases only Space and the modifiers.

---

## 10. Audio (`audio.rs`)

- `cpal::default_host()` (WASAPI). The device is the saved name or the default. If the saved device is missing, it silently falls back to the default.
- **Format:** the WAV is written as **16 kHz mono, 16-bit PCM** (`MonoDownsampler`: averages channels, then box-filter downsamples; handles non-integer ratios like 44.1→16 kHz; devices already at or below 16 kHz keep their own rate) to `%TEMP%\flow_dictate_recording.wav` (one fixed path, overwritten each time). Whisper converts to 16 kHz mono server-side anyway. The developer's mic is 48 kHz stereo, so this cuts the upload 6× (about 1.9 MB → 0.3 MB per 10 s). Measured: same transcript, Whisper about 1.5 s → about 0.6 s.
- Sample formats: F32, I16, and U16 are all written (U16 was previously only metered, never written). Other formats fail.
- Volume: RMS converted to dB, then `clamp((dB + 50) / 48, 0, 1)`. `audio-volume` is emitted at most every 25 ms while recording; `test-audio-volume` at most every 28 ms during the mic test (which stops emitting after 60 s; the Dashboard also stops it after 60 s).
- **90 s cap:** emits `max-duration-reached` and sets `AUTO_STOP_TRIGGERED`. The frontend then calls `stop_recording_and_process` and either pastes (push-to-talk) or shows the review card (interactive).
- **15 s silence** (RMS < 0.008): emits `silence-timeout` once. The frontend only shows a toast, and **only in interactive mode**. Recording does **not** stop.
- `audio-device-error` is emitted on stream errors. **No frontend listener exists.**
- `AudioRecorder` also keeps an `Arc<Mutex<Vec<f32>>>` buffer that every callback appends to. **It is never read.** It is an unbounded memory growth (up to 90 s × rate × channels × 4 bytes, about 35 MB at 48 kHz stereo) per recording, freed on drop.

---

## 11. Context awareness (`context.rs`) and vocabulary (`vocabulary.rs`)

### App context
Win32 `GetForegroundWindow` → `GetWindowTextW` → PID → `QueryFullProcessImageNameW` → lowercase exe name, then `classify_context`. The checks run **in this order** (first match wins):

| Category | Exe matches | Title substrings |
|---|---|---|
| `terminal` | windowsterminal, wt, powershell, pwsh, cmd, alacritty, wezterm(-gui), mintty, bash, wsl, warp, hyper, kitty, git-bash, tabby | powershell, command prompt, bash, terminal |
| `code` | code, cursor, devenv, idea64, pycharm64, webstorm64, clion64, goland64, rustrover64, sublime_text, notepad++, atom, zed, neovide | visual studio code, cursor, `.rs`, `.ts`, `.tsx`, `.py`, `.js` |
| `email` | outlook, thunderbird, mailspring, superhuman | gmail, outlook, inbox, compose, draft |
| `chat` | slack, discord, teams, telegram, whatsapp, signal, mattermost, element, skype | slack, discord, teams, chat |
| `document` | winword, wordpad, notion, obsidian, onenote, evernote, logseq, typora, acrobat | google docs, notion, obsidian, confluence, document, notes |
| `general` | everything else | |

Because these are loose substring checks, false positives happen. Any browser tab whose title contains ".js", "chat", "terminal", or "draft" gets that category, and so would "ChatGPT".

Toggle: `flow_dictate_context_aware.txt` (default **on**). The Dashboard has a live "scan foreground window" preview.

### Vocabulary
`VocabularyEntry { id, word, category?, sounds_like? (comma-separated), enabled }` in `flow_dictate_vocabulary.json`.
- There are 10 defaults: Rusper, FastAPI, TypeScript, PostgreSQL, Kubernetes(k8s, kube), kubectl, TailwindCSS, OAuth2, Docker, GitHub.
- The presets (`import_vocabulary_preset`) are `dev`, `devops`, and `exec`. The UI only exposes `dev`.
- How it is used:
  1. As Whisper prompt keywords.
  2. In the LLM system prompt list.
  3. In post-processing regex: for each entry, each alias `(?i)\bALIAS\b` becomes the word, then casing is enforced with `(?i)\bWORD\b` mapped to the word.
- The file is **re-read from disk on every call**, and each regex is recompiled on every call.
- **Saving an empty list resets to the defaults**, because an empty file is treated as missing. So "Clear all" does not stick.
- Entries are processed in order, which causes bugs. "kube ctl" becomes "Kubernetes ctl" because the Kubernetes alias `kube` runs first, and "tailwind css" becomes "TailwindCSS css".

---

## 12. Persistence (`%APPDATA%\Rusper\`)

All settings are plain text. **Every writer also mirrors to `%TEMP%\`** ("legacy" location), and readers fall back to it.

| File | Content | Default |
|---|---|---|
| `flow_dictate_google_key.txt` | Google AI Studio key (main engine). Not mirrored to `%TEMP%` | — (then `GEMINI_API_KEY` / `GOOGLE_API_KEY` env/.env) |
| `flow_dictate_key.txt` | Groq key, fallback (must start `gsk_`) | — (then `%TEMP%` copy, then `GROQ_API_KEY` env/.env) |
| `flow_dictate_hotkey.txt` | e.g. `ScrollLock`, `Ctrl + Shift + Space` | `ScrollLock` |
| `flow_dictate_mode.txt` | `interactive` \| `push_to_talk` | `interactive` |
| `flow_dictate_overlay_pos.txt` | anchor | `bottom-center` |
| `flow_dictate_device.txt` | mic name | system default |
| `flow_dictate_system_prompt.txt` | persona prompt | built-in "Smart" prompt in `commands.rs` |
| `flow_dictate_context_aware.txt` | `true`/`false` | `true` |
| `flow_dictate_vocabulary.json` | vocabulary array | 10 defaults |

> The API key is stored **in plaintext in two places**, one of them the world-readable temp directory.

---

## 13. Frontend details

### HUD (`App.tsx`)
- View states: `recording`, `processing`, `injected` ("Pasted ✓"), `no_speech`, `review`, `settings` (inline API-key form shown on first run).
- `hudMode`: `dictate` | `smart_edit`. It changes the processing label ("Transcribing..." vs "Smart Editing...").
  - **The selection preview sent by the backend is not rendered yet.**
- Push-to-talk: a full-pill waveform (16 bars), no header, no toasts.
- Interactive: a header (logo + italic "Rusper" + Settings), waveform (18 bars) with a timer, and a **Done [↵]** button. The review card has **Redo [R]**, **Cancel [Esc]**, and **Paste [↵]**.
- Keyboard handling: Enter stops or pastes, Esc cancels, R redoes. Window focus blurs the active element.
- On every `ui-state` event the HUD re-reads the mode and calls `sync_window_size`.
- Events listened to: `ui-state` (string or object payload), `audio-volume`, `transcription-result`, `transcription-error`, `silence-timeout`, `max-duration-reached`.

### Waveform (`AudioReactiveWaveform.tsx`)
`requestAnimationFrame` loop; the volume is kept in a ref. Each bar's height combines:
- a sine **bell-curve taper** across the bars
- a 3-term travelling-wave mix
- an attack/decay lerp (0.38 attack, 0.16 decay)
- an idle "breathing" motion when silent

It renders **DOM bars through React state** (`setBarHeights` every frame). It does **not** use `<canvas>`, so the interview docs' "zero re-render canvas" claim is inaccurate.

### Dashboard (`Dashboard.tsx`)
Sidebar tabs (Hugeicons, uncommitted change):

| id | Label | Icon | What's there |
|---|---|---|---|
| `api` | AI Engine & Keys | FlashIcon | Key field (show/hide, save), "Get key" link, **Whisper model select (UI-only, not wired)** |
| `audio` | Audio & Devices | Mic01Icon | Device list + refresh, mic test (60 s) with live meter |
| `mode` | Dictation Modes | Target02Icon | Interactive vs Push-to-Talk cards, collapsible "safeguards" explainer |
| `vocabulary` | Custom Vocabulary | Book02Icon | Search, add word + sounds-like, toggle, delete, import dev pack, copy all, clear all, context-aware toggle + live context preview |
| `hotkeys` | Hotkeys & Overlay | KeyboardIcon | 10 preset shortcuts, custom builder (one modifier + key), 4 overlay anchors |
| `prompts` | **Engine** (renamed from "Prompt Engine") | AiBrain01Icon | 5 persona presets + custom textarea |
| `testing` | Smart Edit & Test Lab | TestTube01Icon | 6 Smart Edit presets → `test_smart_edit_transformation`; "Run verification suite" → 10 backend tests |
| `article` | Why Rusper | Idea01Icon | Origin-story article |

**Persona presets** (the `PROMPT_PRESETS` ids are unchanged; display names were just shortened, uncommitted):

| id | New name | Old name |
|---|---|---|
| `banger` | **Smart** (default). Text lives in `src-tauri/src/prompts.rs::SMART_PROMPT`; the Dashboard copy must match exactly (test-enforced). Rewritten 2026-10-10, see D27 | 🔥 Smart Self-Correction & Emotion Stripping (Banger) |
| `email` | **Professional** | ✉️ Professional Email & Workplace Message |
| `developer` | **Developer** | 💻 Developer & Technical Specification |
| `summary` | **Summary and bullets** | 📝 Executive Summary & Action Items |
| `verbatim` | **No polish** | ✍️ Minimal Polish & Clean Verbatim |

Status messages mostly reuse a single `hotkeySaveStatus` toast, whatever tab they come from.

### Design system (`index.css`)
- Dark glass: about `rgba(18,18,22,.7)`, `backdrop-filter: blur(32px) saturate(180%)`, hairline `rgba(255,255,255,.08)` borders with an inset highlight.
- Class families:
  - `apple-*` (dashboard): `apple-grouped-card`, `apple-input`, `apple-main-canvas`
  - `skeuo-*` (HUD): `skeuo-capsule-card`, `skeuo-raised-btn(-dark)`, `skeuo-inner-socket`, `skeuo-sub-well`
- Global outline removal (`outline: 0 !important`). **This hurts keyboard accessibility.**
- `.hud-capsule-root` and `body:has(.hud-capsule-root)` are the only places with `position: fixed; inset: 0` + transparency. This fixed the dashboard layout collapse.

---

## 14. IPC surface

### Commands (registered in `lib.rs`)
| Area | Commands |
|---|---|
| Recording | `start_recording`, `stop_recording_and_process`, `accept_text`, `cancel_popover`, `undo_last_injection`, `validate_active_text_field` |
| Settings | `get_api_key`, `save_api_key`, `get_saved_hotkey`, `register_hotkey`, `get/set_overlay_position`, `get/set_dictation_mode`, `get_system_prompt`, `save_system_prompt` |
| Audio | `get_audio_devices`, `get/set_selected_audio_device`, `start_mic_test`, `stop_mic_test` |
| Window | `sync_window_size`, `force_window_redraw`, `open_external_url` |
| Vocabulary / context | `get_custom_vocabulary`, `save_custom_vocabulary`, `add_vocabulary_entry`, `delete_vocabulary_entry`, `import_vocabulary_preset`, `get_active_context_preview`, `get/set_context_aware_enabled` |
| LLM / test lab | `test_prompt_expansion`, `test_smart_edit_transformation`, `retransform_smart_edit`, `run_single_verification_test`, `run_verification_test_suite` |

### Events (Rust → JS)
| Event | Payload | Listened by |
|---|---|---|
| `ui-state` | `{state, mode, hasSelection?, selectionPreview?}` (or a legacy string) | HUD |
| `audio-volume` | `f32` 0..1 | HUD |
| `test-audio-volume` | `f32` 0..1 | Dashboard |
| `transcription-result` / `transcription-error` | string | HUD |
| `max-duration-reached` | `true` | HUD |
| `silence-timeout` | `true` | HUD (toast) |
| `audio-device-error` | string | **nobody** |

---

## 15. Testing and verification

- **Rust unit tests** (`groq.rs`, 3 tests): brand-spelling normalization (including no false hits on "raspberry"/"jasper"), `sanitize_refined_text`, and the Smart Edit prompt contents. Run with `cargo test --manifest-path src-tauri/Cargo.toml`.
- **In-app verification suite** (`run_verification_test_suite`): 10 live-API tests (Smart Edit 1.1–1.6, self-correction 2.1, emotion stripping 3.1, length expansion 4.1, brand spelling 6.1) with heuristic pass checks. They hit the real Groq API with the user's key. `model_used` is hard-coded to the string `"openai/gpt-oss-120b"` even when a fallback model actually answered.
- **Manual workbooks**: `test.md` (24 scenarios, 8 categories), `test2.md`.
- There are no frontend tests, no CI, and no clippy/lint gate in the repo.

---

## 16. Build and run

```powershell
npm install
npm run tauri dev        # Vite on :1420 (strictPort) + Rust
npm run tauri build      # NSIS installer → src-tauri/target/release/bundle/nsis/
cargo test --manifest-path src-tauri/Cargo.toml
```
Prerequisites: Node 18+, Rust stable, VS 2022 C++ build tools, WebView2 runtime. An optional `.env` with `GROQ_API_KEY=gsk_...` (see `.env.example`; `.env` is git-ignored).

Bundle targets are `"all"`. The bundle has a NSIS installer icon; there is no code signing and no updater.

---

## 17. Decision log (why things are the way they are)

| # | Decision | Rationale / history |
|---|---|---|
| D1 | Tauri v2 + Rust, not Electron | Small footprint, native Win32 access |
| D2 | BYOK Groq, no server | $0 infra, privacy, low latency |
| D3 | Paste via clipboard + `SendInput Ctrl+V`, not typing characters | Instant, atomic, a single Ctrl+Z undoes it, avoids IDE autocomplete interference |
| D4 | Save HWND at **press** time and restore before paste | The HUD or the user's clicks must not redirect the paste |
| D5 | Release stray modifiers + `VK_NONAME` Alt trick | Fixed runaway spaces and the Alt menu-bar steal with `Alt+Space` style hotkeys |
| D6 | Start the audio stream before anything else on press | Don't clip the first syllable |
| D7 | Monotonic `RECORDING_SESSION_ID` | Fixed the late selection-capture task overwriting the "processing" spinner |
| D8 | Show the HUD only after selection capture | Correct mode badge; avoids focus/selection interference |
| D9 | **One hotkey, auto-detect Smart Edit by selection** | Rejected the scaffold's second Smart Edit hotkey; simpler mental model |
| D10 | Clipboard sentinel for selection detection | An unchanged clipboard reliably means "no selection" |
| D11 | `Ctrl+Shift+C` for terminals | Plain Ctrl+C would send SIGINT |
| D12 | `gpt-oss-120b` first in the LLM chain, with llama models as fallbacks | Better instruction following for Smart Edit (this replaced the Oct-3 llama-only chain described in `changes1.md`) |
| D13 | Raw Whisper text if every LLM fails (dictation) | Never lose the user's words |
| D14 | 90 s hard cap + 15 s silence warning | Bound memory and API cost; nudge forgotten open mics |
| D15 | Push-to-talk auto-pastes; interactive shows a review card | Two workflows: speed vs control |
| D16 | Window purity applied only to `main` | Fixed the dashboard losing its frame and layout |
| D17 | GDI invalidate on wake/focus/resize | Fixed the black HUD after sleep |
| D18 | Hard-coded brand-spelling regex + defaults in vocabulary and every persona | "Rusper" is constantly misheard |
| D19 | `ScrollLock` default hotkey | Single key, almost never used by other apps, no modifier issues |
| D21 | **Push-to-talk dictation streams into the field** (`stream_inject.rs`). The LLM is called with `stream: true`, deltas are cut into phrases (at `. ! ? , ; :`, a newline, or 8 words; only at whitespace), each phrase gets brand-spelling + vocabulary cleanup, then is injected right away. A Dashboard toggle "Stream text as it's written" (`flow_dictate_streaming.txt`, default on) controls it. | The text appears while the AI is still writing, instead of after the full response |
| D22 | **Streamed phrases are delivered with the same paste used for normal dictation** (`injector::copy_and_inject_text`: restore focus, release modifiers, Ctrl+V), one paste per phrase, in every app. Afterwards the full text is left on the clipboard, as before. If the user switches windows mid-stream, pasting stops and the rest goes to the clipboard (HUD shows "Rest copied"). | An earlier version typed Unicode keystrokes (`SendInput KEYEVENTF_UNICODE`); in real use it **dropped words** ("See if           working fine"), so it was removed. Paste is the path already proven to work |
| D23 | **Smart Edit never streams.** It always replaces the selection with one atomic paste. Interactive mode and an empty persona prompt also keep the atomic paste. | Smart Edit re-edits the selection; partial typing over a selection would corrupt it |
| D24 | **HUD timing follows the real pipeline.** `SESSION_PHASE` (Recording → Processing → Writing → Done) plus a `session` id on every `ui-state` event. The HUD ignores events from older sessions and late events that would move a session backwards. It shows "Writing…" only when the first phrase actually lands, "Pasted ✓" only after the last one, and an old session never hides a newer session's HUD. | Fixed the loader vanishing before the text appeared (a late "recording" event overwrote "processing"), and the old 350 ms hide timer killing a new recording |
| D25 | **The engine is not changed by streaming.** Same models, order, prompts and temperature; the streaming request differs only by `stream: true`. Every Groq call shares one pooled `reqwest` client (connection reuse only). The streaming path alone has generous hang guards (15 s to respond, 20 s between chunks) and falls back to the next model only before any text was produced. | A trial of `reasoning_effort: "low"` changed the output wording (dropped "Let's"), so it was reverted; the user wants the engine untouched |
| D26 | **Release-to-first-text latency work, without touching the engine.** Measured with the real pipeline (TTS clip of the developer's own sentence and a 10 s clip, sent to Groq):<br>(1) record 16 kHz mono (see §10);<br>(2) vocabulary regexes compiled once per dictation (`VocabularyMatcher`, test-proven identical to the old per-call loop) and the brand-spelling regex compiled once (`OnceLock`); before this, each streamed phrase spent 200–470 ms recompiling;<br>(3) each paste takes every phrase already queued (Groq delivers the whole text within about 70 ms of the first word, so this is usually 1–2 pastes instead of one per phrase);<br>(4) the Groq HTTPS connection is warmed at hotkey press (`groq::prewarm_connection`, `GET /models`);<br>(5) narrow/no-break spaces in streamed text are normalized like the old sanitizer did;<br>(6) the HUD's "Writing…" state keeps a spinner, so the loader never disappears before the text is done. | First text went from about 2.1–2.5 s to about 1.0–1.4 s after key release; all text from about 2.8–4.3 s to about 1.1–1.5 s. Remaining wait is Whisper (about 0.6 s) + the model's first token (about 0.4–0.7 s) |
| D27 | **The Smart persona cleans; it doesn't condense.** It is a judgment-based "voice dictation editor" prompt. Remove speech noise: fillers, stutters, false starts, throat-clearing, and frustration noise aimed at nobody. For self-corrections ("3 in the morning… no wait… 6 in the evening"), keep **only the final version** and keep the rest of the sentence. Keep everything that is the message: ideas, reasons, feelings and hedges, questions as questions, greetings, thanks, and the speaker's voice. "no", "wait", "actually", "like", and "I mean" are judged by meaning. The chat context hint changed from "concise, punchy" to "casual, conversational; keep all of the speaker's content", and the wrapper's "concise chat" became "casual chat". An **unmodified** old Smart prompt saved in `%APPDATA%` is upgraded automatically on read (`prompts::migrate_legacy_prompt`); customised prompts are never touched. | The old prompt ("keep only the core message", "strip emotional venting", command-style examples) deleted real content ("I'm worried about the deadline"), turned questions into commands, and dropped clauses. The new prompt passed 17 tricky live cases plus 8 must-keep sentences (plain and Slack) on gpt-oss-120b |
| D20 | **(In progress)** Emoji tab icons replaced with Hugeicons; persona names shortened; "Prompt Engine" renamed "Engine" | Cleaner, more native-looking, less noisy UI. Ongoing Dashboard visual cleanup on `feature/smart-edit-testing`. |

---

## 18. Current work in progress (branch `feature/smart-edit-testing`)

Uncommitted at the time of writing:
- `package.json` / `package-lock.json`: added `@hugeicons/react` and `@hugeicons/core-free-icons`.
- `src/Dashboard.tsx`: sidebar icons switched to `HugeiconsIcon` (size 16, stroke 1.75); persona display names shortened; tab label changed to "Engine"; the `navTabs` icon type is `any`.
- Untracked: `interview.md`, `interview-2.md` (interview prep docs).

The branch's theme is hardening and testing Smart Edit: the test lab, the verification suite, `test2.md`, and the race-condition fixes.

---

## 19. Known mismatches between older docs and the code

| Claim in docs | Reality in code |
|---|---|
| Audio resampled to 16 kHz mono | **Now true** (D26). Before 2026-10-10 it wrote the native rate and channels |
| Waveform is a zero-re-render `<canvas>` | DOM bars updated through React state each frame |
| Fallback chain = llama-3.3-70b → llama-3.1-8b (changes1.md) / incl. mixtral, gemma (old context.md) | gpt-oss-120b → gpt-oss-20b → qwen/qwen3.8-27b → llama-3.3-70b → llama-3.1-8b |
| Interactive card 560×320 (changes1.md) | 360×200 |
| Injection releases A..Z keys | Releases only Space + Shift/Alt/Win/Ctrl |
| 15 s silence "auto-pauses" | Only emits an event; the HUD toasts in interactive mode; recording continues |
| Whisper model selectable | The dropdown is cosmetic; the model is hard-coded |
| "~25 MB RAM", "sub-300 ms" | Not measured anywhere in the repo; marketing figures |
| 7 dashboard tabs | 8 (the Test Lab was added) |
