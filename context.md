# 🎙️ Rusper (Flow-Dictate) — Master Technical Context & Architecture Reference

> **Project Name**: Rusper (Internal: `flow-dictate`)  
> **Binary / Package Identifier**: `com.rusper.dictate` / `rusper.exe`  
> **Target OS**: Windows 10 / 11 (x64, ARM64)  
> **License**: AGPL-3.0 (with Section 7 Trademark Protection)  
> **Core Tech Stack**: Rust 2021, Tauri v2, React 19, TypeScript 5.8, Tailwind CSS v4, Framer Motion 12, Groq LPUs  
> **Primary Purpose**: Ultra-responsive, privacy-first, zero-subscription AI voice dictation OS companion with sub-300ms cloud inference.

---

## 📑 Table of Contents

1. [🌟 Executive Overview & Origin Story](#1--executive-overview--origin-story)
2. [🏗️ High-Level System Architecture & End-to-End Pipeline](#2-️-high-level-system-architecture--end-to-end-pipeline)
3. [🦀 Rust Backend Architecture (`src-tauri/src/`)](#3--rust-backend-architecture-src-taurisrc)
   - [3.1 `lib.rs` — Tauri Runtime, Lifecycle & Global Shortcuts](#31-librs--tauri-runtime-lifecycle--global-shortcuts)
   - [3.2 `state.rs` — Thread-Safe Concurrency & AppState](#32-staters--thread-safe-concurrency--appstate)
   - [3.3 `commands.rs` — IPC Command Dispatcher & Utility Logic](#33-commandsrs--ipc-command-dispatcher--utility-logic)
   - [3.4 `audio.rs` — WASAPI Capture, 16kHz PCM & dB Normalization](#34-audiors--wasapi-capture-16khz-pcm--db-normalization)
   - [3.5 `groq.rs` — Whisper LPU Streaming & Multi-Model LLM Refiner](#35-groqrs--whisper-lpu-streaming--multi-model-llm-refiner)
   - [3.6 `injector.rs` — Win32 Caret Focus Restoration & Keystroke Injection](#36-injectorrs--win32-caret-focus-restoration--keystroke-injection)
   - [3.7 `context.rs` — Active Window Inspection & Environment Classification](#37-contextrs--active-window-inspection--environment-classification)
   - [3.8 `vocabulary.rs` — Custom Vocabulary & Phonetic Replacement Engine](#38-vocabularyrs--custom-vocabulary--phonetic-replacement-engine)
4. [⚛️ Frontend Architecture & UI Engine (`src/`)](#4-️-frontend-architecture--ui-engine-src)
   - [4.1 `App.tsx` — Dynamic Dual-Mode Floating HUD & State Machine](#41-apptsx--dynamic-dual-mode-floating-hud--state-machine)
   - [4.2 `Dashboard.tsx` — Apple macOS-Style Glassmorphic Control Center](#42-dashboardtsx--apple-macos-style-glassmorphic-control-center)
   - [4.3 `AudioReactiveWaveform.tsx` — Dual-Harmonic Physics Waveform Visualizer](#43-audioreactivewaveformtsx--dual-harmonic-physics-waveform-visualizer)
   - [4.4 `index.css` — Apple Glassmorphic Design System & Visual Hierarchy](#44-indexcss--apple-glassmorphic-design-system--visual-hierarchy)
   - [4.5 `opener.ts` — Resilient Multi-Tier Browser URL Opener](#45-openerts--resilient-multi-tier-browser-url-opener)
5. [🧠 Prompt Engineering & Multi-Persona Refiner Pipeline](#5--prompt-engineering--multi-persona-refiner-pipeline)
6. [📚 Custom Vocabulary & App-Aware Context Adaptation](#6--custom-vocabulary--app-aware-context-adaptation)
7. [🛡️ Windows Input Injection & Hardware Safeguards](#7-️-windows-input-injection--hardware-safeguards)
8. [⏳ Chronological Execution & Engineering Evolution](#8--chronological-execution--engineering-evolution)
9. [📁 Data Persistence & AppData File Manifest](#9--data-persistence--appdata-file-manifest)
10. [🛠️ Developer Runbook, Build Commands & Future Roadmap](#10-️-developer-runbook-build-commands--future-roadmap)

---

## 1. 🌟 Executive Overview & Origin Story

### 1.1 The Genesis
Commercial voice dictation applications (such as **Wispr Flow**, **Superwhisper**, and **Otter.ai**) demonstrate the transformative power of voice-driven computing—allowing individuals to speak naturally at 200+ words per minute while an AI auto-formats thoughts into structured text. However, nearly every modern solution suffers from critical compromises:
1. **Recurring Monthly Paywalls**: Users are charged $12 to $20 every month for basic API wrappers.
2. **Heavy System Footprint**: Many desktop competitors are built on Electron, consuming 350+ MB of RAM and causing background sluggishness.
3. **Cloud Intermediation & Privacy Concerns**: Voice audio is sent to centralized SaaS proxies before reaching AI models.
4. **Latency Bottlenecks**: Multi-tier cloud proxies introduce 600ms to 2000ms delays, breaking the user's creative flow state.

**Rusper** was engineered to solve these problems permanently:
* **100% Free Forever via BYOK (Bring Your Own Key)**: Users connect their personal, free Groq Cloud API key. Zero subscriptions, zero middleware servers.
* **Sub-300ms Cloud Inference**: Powered by Groq's Language Processing Units (LPUs), executing OpenAI's **Whisper Large v3 Turbo** at **~216x real-time speed**.
* **Ultra-Lightweight Rust Foundation**: Rust + Tauri v2 + Windows native WASAPI capture consumes only **~25 MB of RAM**.
* **Direct HTTPS Streaming**: Voice payloads stream directly from the user's machine to their personal Groq account over encrypted HTTPS with zero intermediary logging.

### 1.2 Feature Matrix vs. Alternatives

| Feature / Metric | 🎙️ **Rusper** | 💸 **Wispr Flow** | 🪟 **Windows Voice Dictation** |
| :--- | :---: | :---: | :---: |
| **Pricing Model** | **100% Free Forever (BYOK)** | $12 – $20 / month | Bundled with Windows |
| **Transcription Latency** | **Sub-300ms** (Groq LPUs) | ~400ms – 700ms | 1,500ms – 3,000ms |
| **Speech-to-Text Model** | **Whisper Large v3 Turbo** | Proprietary Whisper | Microsoft Speech SDK |
| **Spoken Prompt Expansion** | **Yes** (*"make it 50 words"*, *"enhance prompt"*) | Basic Formatting | None |
| **Dual Operating Modes** | **Push-to-Talk Capsule + Interactive Review** | Push-to-Talk only | Toggle only |
| **Custom Vocabulary & Phonetics** | **Yes** (Built-in regex phonetic mapping) | Pro plan only | Primitive dictionary |
| **App-Aware Context Formatting** | **Yes** (Auto-adapts to IDE, Shell, Email, Chat) | Limited | None |
| **System Footprint** | **~25 MB RAM** (Rust native) | ~350+ MB (Electron) | Windows Background Service |
| **Privacy & Telemetry** | **Zero Telemetry** (Direct to user's Groq key) | Cloud SaaS logging | Microsoft Diagnostic Cloud |

---

## 2. 🏗️ High-Level System Architecture & End-to-End Pipeline

Rusper operates as a resident desktop background service on Windows. When triggered via global hotkey, it records high-fidelity audio, streams the payload to Groq LPUs, refines the text with contextual LLMs, restores focus to the previously active application, and injects the formatted text cleanly into the user's cursor caret.

### 2.1 Complete Architectural Data Flow

```mermaid
flowchart TD
    subgraph Windows_OS ["🪟 Windows OS & User Input"]
        HK["Global Hotkey Pressed (e.g., ScrollLock / Alt+Space)"]
        HWND_Cap["Capture Active Foreground HWND (GetForegroundWindow)"]
        WASAPI["WASAPI Audio Input Stream (cpal @ 16kHz Mono)"]
    end

    subgraph Rust_Core ["🦀 Rusper Rust Backend (Tauri v2)"]
        REC["AudioRecorder (hound WAV buffer)"]
        VU["Live RMS/dB Normalizer (calculate_db_normalized_volume)"]
        CTX["Context Inspector (Win32 QueryFullProcessImageNameW)"]
        VOCAB["Custom Vocabulary & Phonetic Sound-Alike Engine"]
    end

    subgraph Groq_Cloud ["⚡ Groq Cloud LPU Infrastructure"]
        WHISPER["Groq Whisper API (whisper-large-v3-turbo)"]
        LLM["Meta-Prompt Refiner (llama-3.3-70b / llama-3.1-8b fallback)"]
    end

    subgraph UI_Layer ["⚛️ React 19 Frontend Webview"]
        HUD["Floating HUD Capsule / Review Card (App.tsx)"]
        WAVE["AudioReactiveWaveform (Dual-harmonic physics)"]
        DASH["macOS Split-View Dashboard (Dashboard.tsx)"]
    end

    subgraph Win32_Injection ["💻 Native Win32 Keystroke Injection"]
        MOD_REL["Query & Release Held Modifiers (VK_SPACE, VK_MENU, VK_SHIFT, A..Z)"]
        FOCUS_REST["Restore Foreground Target HWND (SetForegroundWindow)"]
        CLIP["Copy Text to OS Clipboard (arboard)"]
        SEND_INP["Dispatch Synthetic Ctrl+V (Win32 SendInput)"]
        TARGET_APP["Text Inserted into Active App (VS Code, Slack, Browser, Word)"]
    end

    HK --> HWND_Cap
    HK --> WASAPI
    WASAPI --> REC
    WASAPI --> VU
    VU -->|audio-volume event| WAVE
    HK --> CTX
    REC -->|16kHz WAV Payload + Vocab Prompt| WHISPER
    WHISPER -->|Raw Transcript| LLM
    CTX -->|Process & Category Metadata| LLM
    VOCAB -->|Custom Lexicon Constraints| LLM
    LLM -->|Polished Publication Text| VOCAB
    VOCAB -->|Phonetically Normalized Output| HUD
    HUD -->|Accept / Auto-Paste| FOCUS_REST
    FOCUS_REST --> MOD_REL
    MOD_REL --> CLIP
    CLIP --> SEND_INP
    SEND_INP --> TARGET_APP

    style Windows_OS fill:#0f172a,stroke:#38bdf8,stroke-width:1px,color:#fff
    style Rust_Core fill:#1e1b4b,stroke:#818cf8,stroke-width:1px,color:#fff
    style Groq_Cloud fill:#431407,stroke:#f97316,stroke-width:1px,color:#fff
    style UI_Layer fill:#064e3b,stroke:#34d399,stroke-width:1px,color:#fff
    style Win32_Injection fill:#18181b,stroke:#a1a1aa,stroke-width:1px,color:#fff
```

### 2.2 Dual-Window Tauri Layout

Rusper configures two distinct Tauri Webview windows in `src-tauri/tauri.conf.json`:
1. **`main` Window (Floating HUD Capsule / Card)**:
   - Geometry: Logical `160x44` (Push-to-Talk) or `360x200` (Interactive Review).
   - Attributes: Transparent background (`WEBVIEW2_DEFAULT_BACKGROUND_COLOR=0`), frameless (`decorations: false`), always on top (`alwaysOnTop: true`), excluded from taskbar (`skipTaskbar: true`), zero default OS shadow.
   - Purpose: Visual feedback during speech recording, audio-reactive waveform, live timer, and review card.
2. **`dashboard` Window (Settings & Management Console)**:
   - Geometry: `920x640` resizable window centered on screen.
   - Purpose: 7-tab control center for API keys, device diagnostics, vocabulary management, prompt engineering, hotkey binding, and architecture documentation.

---

## 3. 🦀 Rust Backend Architecture (`src-tauri/src/`)

The backend is written in high-performance Rust, organized into 8 modular units:

```
src-tauri/src/
├── lib.rs          # Application lifecycle, tray setup, and global shortcut dispatcher
├── main.rs         # Binary entry point invoking rusper_lib::run()
├── state.rs        # AppState thread-safe struct with atomic and mutex guards
├── commands.rs     # IPC command definitions, configuration I/O, window sync
├── audio.rs        # WASAPI audio streaming, 16kHz PCM WAV encoding, VU dB meter
├── groq.rs         # Groq Whisper API client, multi-model fallback LLM refiner
├── injector.rs     # Win32 HWND tracking, modifier sanitation, SendInput injection
├── context.rs      # Active foreground window inspection & category classifier
└── vocabulary.rs   # Phonetic dictionary persistence and sound-alike normalization
```

---

### 3.1 `lib.rs` — Tauri Runtime, Lifecycle & Global Shortcuts

#### Key Responsibilities:
* Initializes the Tauri 2.0 runtime builder and registers plugins: `tauri-plugin-opener` and `tauri-plugin-global-shortcut`.
* Sets `WEBVIEW2_DEFAULT_BACKGROUND_COLOR=0` before startup to eliminate white background flashes on transparent window instantiation.
* Parses shortcut strings (e.g. `ScrollLock`, `Alt + Space`, `Ctrl + Shift + Space`) into Tauri `Shortcut` structs via `parse_shortcut_str()`.
* Handles global shortcut events with state tracking:
  - **`ShortcutState::Pressed`**:
    1. Checks if Groq API key is configured (if missing, opens Dashboard).
    2. Saves active foreground window handle (`HWND`) via `injector::save_active_foreground_window()`.
    3. Samples active application context via `context::get_active_app_context()`.
    4. For **Push-to-Talk**: Disregards keyboard auto-repeat if already recording; shows capsule, resizes window, emits `ui-state: "recording"`, and spawns asynchronous audio recording stream.
    5. For **Interactive Mode**: Applies 400ms debounce to prevent rapid key bounce from prematurely triggering stop; if already recording, stops stream, calls `stop_recording_and_process()`, and emits `transcription-result`.
  - **`ShortcutState::Released`**:
    1. In **Push-to-Talk Mode**: Triggers immediate finalization, waits for active recorder buffer completion (up to 15x 20ms polling attempts), executes Groq transcription, runs meaningful speech validation, restores target focus, and executes auto-paste.
* Constructs the system tray icon with context menu options (`Open Dashboard`, `Quit Rusper`).
* Exposes all IPC commands via `tauri::generate_handler!`.

---

### 3.2 `state.rs` — Thread-Safe Concurrency & AppState

The `AppState` struct holds the global application runtime state, safely shared across background threads and async Tokio tasks:

```rust
pub struct AppState {
    pub is_recording: Arc<AtomicBool>,
    pub current_audio_path: Arc<Mutex<Option<String>>>,
    pub last_transcription: Arc<Mutex<String>>,
    pub custom_api_key: Arc<Mutex<Option<String>>>,
    pub dictation_mode: Arc<Mutex<String>>,
    pub system_prompt: Arc<Mutex<String>>,
    pub selected_audio_device: Arc<Mutex<Option<String>>>,
    pub active_app_context: Arc<Mutex<Option<AppContextInfo>>>,
    pub context_aware_enabled: Arc<AtomicBool>,
}
```

* **`is_recording` (`AtomicBool`)**: Sequential consistency (`Ordering::SeqCst`) flag ensuring recording state is never double-entered.
* **`context_aware_enabled` (`AtomicBool`)**: Toggles real-time app-aware context classification.
* **`custom_api_key`, `system_prompt`, `dictation_mode`, `selected_audio_device`**: Mutex-guarded runtime caches backed by permanent `%APPDATA%\Rusper` disk storage.

---

### 3.3 `commands.rs` — IPC Command Dispatcher & Utility Logic

#### Key Functions & IPC Commands:
* **Configuration Storage (`get_config_dir()`)**: Returns `%APPDATA%\Rusper` on Windows (or `~/.config/rusper` on Unix). Creates directory automatically.
* **API Key Management (`get_api_key`, `save_api_key`)**: Validates that keys start with `gsk_`, strips surrounding whitespace/quotes, and writes to `flow_dictate_key.txt`.
* **Hotkey Management (`register_hotkey`, `get_saved_hotkey`)**: Dynamically unregisters previous shortcut, clears conflicts, registers new hotkey with OS global hook, and persists to `flow_dictate_hotkey.txt`.
* **Window Geometry & Positioning (`sync_window_size`, `compute_window_position`)**:
  - Dynamically calculates screen coordinates based on active primary monitor DPI scale factor.
  - Geometry: `160x44` (Push-to-Talk) vs `360x200` (Interactive Review).
  - Anchors: `bottom-center` (default, 85px offset above taskbar), `bottom-right`, `top-right`, `center`.
* **Win32 Window Frame Purification (`apply_pure_window_attributes`)**:
  - Uses `DwmSetWindowAttribute` with `DWMWCP_DONOTROUND` to eliminate Windows 11 default rounded clipping frames.
  - Sets `DWMWA_BORDER_COLOR` to `0xFFFFFFFE` (`DWMWA_COLOR_NONE`) to strip the Windows 11 1px white border.
* **Speech Anti-Hallucination Engine (`is_meaningful_speech`)**:
  - Normalizes text and filters out silence or Whisper hallucination loops (e.g. *"Thank you for watching"*, *"subtitles by"*, *"amara.org"*, *"no audio detected"*, *"input is empty"*).

---

### 3.4 `audio.rs` — WASAPI Capture, 16kHz PCM & dB Normalization

#### Audio Engine Technical Specifications:
* **Audio Library**: `cpal` (Cross-Platform Audio Library) using Windows WASAPI backend.
* **Encoding Format**: 16-bit Linear PCM WAV (`hound::WavWriter`), sampled at device native rate, resampled to 16kHz mono optimal for Whisper.
* **Supported Stream Formats**: Handles `f32`, `i16`, and `u16` hardware sample formats with automatic conversion.

#### Hardware Volume Normalization Algorithm:
Converts raw Root-Mean-Square (RMS) amplitude into a calibrated human-hearing decibel (dB) curve:

$$\text{dB} = 20 \times \log_{10}(\text{RMS})$$

$$\text{Normalized Volume} = \text{clamp}\left(\frac{\text{dB} + 50.0}{48.0}, 0.0, 1.0\right)$$

* Emits `test-audio-volume` (mic test) and `audio-volume` (active recording) at 25ms to 28ms intervals to drive smooth 60fps frontend waveforms.

#### Safety Limits & Protections:
* **90-Second Buffer Ceiling**: If recording reaches 90 seconds, emits `max-duration-reached` and automatically wraps the audio file to prevent memory runaway.
* **15-Second Silence Detection**: If RMS remains below `0.008` for 15 continuous seconds, emits `silence-timeout` and auto-pauses.

---

### 3.5 `groq.rs` — Whisper LPU Streaming & Multi-Model LLM Refiner

#### 1. Audio Transcription Phase
* Reads recorded WAV file via Tokio asynchronous file stream (`FramedRead` + `BytesCodec`).
* Constructs multipart HTTP POST request to `https://api.groq.com/openai/v1/audio/transcriptions`.
* Parameters:
  - `model`: `whisper-large-v3-turbo`
  - `response_format`: `json`
  - `language`: `en`
  - `prompt`: Injected custom vocabulary keywords (`vocabulary::get_vocabulary_prompt_keywords()`).

#### 2. Multi-Model LLM Refiner Phase
When post-processing is enabled (via system prompt personas or context adaptation), `refine_text_with_llm()` executes an ultra-fast LLM completion over Groq's high-speed fallback chain:
1. `llama-3.3-70b-versatile` (Primary flagship)
2. `llama-3.1-8b-instant` (Ultra-fast 8B fallback)
3. `mixtral-8x7b-32768` (MoE fallback)
4. `gemma2-9b-it` (Secondary fallback)

#### 3. Output Sanitization & Casing Enforcement
* Strips chain-of-thought tags (`<think>...</think>`).
* Normalizes non-breaking whitespace (`\u{00A0}`, `\u{202F}`, `\u{FEFF}`).
* Enforces brand spelling (`normalize_app_spelling` regex ensuring "Rusper" is never transcribed as "Raspur", "Raspar", or "Rosper").
* Executes custom phonetic dictionary replacements via `vocabulary::apply_vocabulary_replacements()`.

---

### 3.6 `injector.rs` — Win32 Caret Focus Restoration & Keystroke Injection

#### The Keystroke Trapping Problem:
When triggering voice dictation via shortcuts involving modifiers (e.g. `Alt + Space`, `Ctrl + Shift + Space`, or `ScrollLock`), hardware keys remain physically depressed in the Windows OS input queue. If synthetic `Ctrl + V` is sent while `Space` or `Alt` is held down, Windows interprets the input as printable `' '` characters, causing runaway text cursors across editors and corrupting code.

#### The Bulletproof Solution (`simulate_paste`):
1. **Physical Key State Query**: Inspects `GetAsyncKeyState` for `VK_SPACE`, `VK_MENU` (Alt), `VK_SHIFT`, `VK_LWIN`, `VK_RWIN`, `VK_CONTROL`, and all alphanumeric keys `A..Z`.
2. **Synthetic `KEYUP` Dispatch**: Explicitly generates `KEYEVENTF_KEYUP` events for any down key and dispatches them via Win32 `SendInput`.
3. **5ms Settle Pause**: Allows the Windows message pump to clear the keyboard state.
4. **Caret Focus Restoration**: Invokes `BringWindowToTop(HWND)` and `SetForegroundWindow(HWND)` using the target handle saved at hotkey press.
5. **Clipboard Population**: Writes cleaned text to Windows clipboard via `arboard::Clipboard`.
6. **Synthetic `Ctrl + V` Injection**: Dispatches `VK_CONTROL` Down $\rightarrow$ `V` Down $\rightarrow$ `V` Up $\rightarrow$ `VK_CONTROL` Up with accurate scan codes via `MapVirtualKeyW`.
7. **1-Key Instant Undo (`simulate_undo`)**: Dispatches synthetic `Ctrl + Z` to revert the entire pasted text block in a single keystroke.

---

### 3.7 `context.rs` — Active Window Inspection & Environment Classification

#### Win32 Native Inspection:
* Queries active window handle: `GetForegroundWindow()`.
* Extracts window title string: `GetWindowTextW()`.
* Resolves thread process ID: `GetWindowThreadProcessId()`.
* Queries full executable path: `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` $\rightarrow$ `QueryFullProcessImageNameW()`.

#### Context Classification Matrix:

| Environment Category | Process / Title Patterns | Formatting Directives Applied |
| :--- | :--- | :--- |
| **💻 Code Editor / IDE** (`code`) | `code.exe`, `cursor.exe`, `devenv.exe`, `idea64.exe`, `nvim.exe`, `.rs`, `.ts`, `.tsx`, `.py` | Preserves `camelCase`, `snake_case`, identifiers, wraps symbols in markdown backticks (`foo`). |
| **🖥️ Terminal / Shell** (`terminal`) | `windowsterminal.exe`, `powershell.exe`, `cmd.exe`, `alacritty.exe`, `wezterm.exe`, `bash.exe` | Preserves CLI flags (`--release`), shell pipes, arguments, and exact command syntax. |
| **✉️ Email & Workplace** (`email`) | `outlook.exe`, `thunderbird.exe`, `superhuman.exe`, `gmail`, `compose`, `inbox` | Structures into formal email paragraphs with greetings, bulleted lists, and sign-offs. |
| **💬 Chat & Collaboration** (`chat`) | `slack.exe`, `discord.exe`, `teams.exe`, `telegram.exe`, `whatsapp.exe` | Formats into concise, punchy, conversational messages. |
| **📄 Documents & Notes** (`document`) | `winword.exe`, `notion.exe`, `obsidian.exe`, `onenote.exe`, `google docs` | Emits publication-quality prose, rich markdown headers, and structured paragraphs. |
| **🌐 General Application** (`general`) | All other windows | Default natural cleaned speech formatting. |

---

### 3.8 `vocabulary.rs` — Custom Vocabulary & Phonetic Replacement Engine

#### Capabilities:
* **Custom Lexicon Storage**: Persists entries as JSON in `%APPDATA%\Rusper\flow_dictate_vocabulary.json`.
* **Whisper Prompt Biasing**: Extracts all enabled vocabulary words into a comma-separated prompt string passed to Groq Whisper, priming the acoustic model on specialized terms.
* **Phonetic "Sounds-Like" Matching**: Regular expression engine that replaces phonetically misheard words with their canonical spelling:
  - *"type script"* $\rightarrow$ `TypeScript`
  - *"kube ctl"* / *"kube control"* / *"kube cuddle"* $\rightarrow$ `kubectl`
  - *"postgres"* / *"post gres"* $\rightarrow$ `PostgreSQL`
  - *"fast api"* $\rightarrow$ `FastAPI`
  - *"tailwind"* $\rightarrow$ `TailwindCSS`
  - *"o auth"* $\rightarrow$ `OAuth2`
  - *"raspur"* / *"rosper"* / *"rasper"* $\rightarrow$ `Rusper`
* **One-Click Presets**: Curated packs for **Developer & Tech Stack** (`React`, `Docker`, `Vitest`, `Redis`, `Next.js`), **DevOps & Cloud** (`Kubernetes`, `Terraform`, `Helm`, `AWS`, `CI/CD`), and **Executive & Business** (`OKR`, `KPI`, `ARR`, `MRR`, `ROI`, `SLA`).

---

## 4. ⚛️ Frontend Architecture & UI Engine (`src/`)

The frontend is built with **React 19**, **TypeScript**, **Tailwind CSS v4**, and **Framer Motion 12**, operating within Tauri's native WebView2 container.

```
src/
├── App.tsx                        # Floating HUD controller & 4-state review machine
├── Dashboard.tsx                  # 7-tab macOS glassmorphic settings dashboard
├── components/
│   └── AudioReactiveWaveform.tsx  # Dual-harmonic canvas/motion physics visualizer
├── utils/
│   └── opener.ts                  # Multi-tier external URL launcher
├── main.tsx                       # React root entry point
└── index.css                      # Apple glassmorphic design system & typography tokens
```

---

### 4.1 `App.tsx` — Dynamic Dual-Mode Floating HUD & State Machine

`App.tsx` inspects `window.location.hash`. If `#dashboard` is present, it renders the full `Dashboard` component; otherwise, it operates as the lightweight floating HUD.

#### 4-State HUD State Machine:
1. **`recording`**: Displays active audio-reactive waveform visualizer, live recording timer, and `[↵ Done]` button.
2. **`processing`**: Displays spinning translucent loader with *"Transcribing..."* status.
3. **`review`** (Interactive Mode): Displays transcribed text inside a scrollable socket with quick keyboard actions:
   - `Enter` $\rightarrow$ Inject into active window (`accept_text`)
   - `R` $\rightarrow$ Discard & re-record (`start_recording`)
   - `Esc` $\rightarrow$ Dismiss & cancel (`cancel_popover`)
4. **`settings`**: Compact inline form to configure Groq API key if not yet set on first launch.

---

### 4.2 `Dashboard.tsx` — Apple macOS-Style Glassmorphic Control Center

A 7-tab split-view dashboard bringing Apple's design foundations to Windows:

```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│  Rusper                                                                   Settings     │
├───────────────────────┬────────────────────────────────────────────────────────────────┤
│  ⚡ AI Engine & Keys   │  AI Engine & API Credentials                                   │
│  🎙️ Audio & Devices    │  Connect your Groq Cloud credentials for sub-300ms inference.  │
│  🎯 Dictation Modes   │                                                                │
│  📚 Custom Vocabulary │  ┌──────────────────────────────────────────────────────────┐ │
│  ⌨️ Hotkeys & Overlay │  │ Groq API Key [ gsk_...                              ] [Save]│ │
│  🧠 Prompt Engine     │  └──────────────────────────────────────────────────────────┘ │
│  💡 Why Rusper        │                                                                │
└───────────────────────┴────────────────────────────────────────────────────────────────┘
```

#### The 7 Management Tabs:
1. **⚡ AI Engine & Keys**: API key configuration, key visibility toggle, and model selection (`whisper-large-v3-turbo` vs `whisper-large-v3`).
2. **🎙️ Audio & Devices**: Hardware microphone dropdown, live hardware dB level bar, interactive mic test mode, and animated 20-bar VU visualizer.
3. **🎯 Dictation Modes**: Seamless switching between **Interactive Review** and **Push-to-Talk Capsule**, with collapsible safeguard documentation.
4. **📚 Custom Vocabulary**: Real-time dictionary search, term addition with phonetic aliases, enable/disable switches, inline deletion, dev pack imports, and app-aware context toggle with live foreground window scanning.
5. **⌨️ Hotkeys & Overlay**: Global trigger selector (10 quick presets + custom modifier/key builder) and 4-zone screen placement selector (`bottom-center`, `bottom-right`, `top-right`, `center`).
6. **🧠 Prompt Engine**: 5 pre-tuned system prompt personas with live preview and custom textarea editor.
7. **💡 Why Rusper**: The inspiring story behind building Rusper with Rust, Tauri, and Antigravity to democratize voice dictation.

---

### 4.3 `AudioReactiveWaveform.tsx` — Dual-Harmonic Physics Waveform Visualizer

The audio visualizer computes fluid physics in real time via `requestAnimationFrame`:
* **Parabolic Bell Curve Taper**: Bars near the center naturally exhibit higher amplitude than edges via $\sin\left(\frac{i+1}{N+1} \times \pi\right)$.
* **Dual-Harmonic Traveling Wave Math**:
  $$\text{Wave}(t, i) = 0.50 \sin(0.0075t + 0.48i) + 0.35 \sin(0.012t - 0.35i) + 0.15 \cos(0.005t + 0.65i)$$
* **Dynamic Attack & Decay**: Fast attack (`lerp = 0.38`) on speech transients for immediate visual feedback, with smooth exponential decay (`lerp = 0.16`) when pausing.
* **Resting Idle Breathing**: When silent, maintains an organic 15%–42% ambient wave motion so the UI never appears frozen.

---

### 4.4 `index.css` — Apple Glassmorphic Design System & Visual Hierarchy

#### Design Tokens & Materials:
* **Background Acrylic**: `rgba(18, 18, 22, 0.7)` with `backdrop-filter: blur(32px) saturate(180%)`.
* **Border Hierarchy**: `1px solid rgba(255, 255, 255, 0.08)` with subtle inner specular highlight `inset 0 1px 0 0 rgba(255, 255, 255, 0.08)`.
* **Typography System**:
  - **Display Headers**: *Instrument Serif* italic headers for elegant branding.
  - **Interface Text**: *DM Sans* with proportional leading and optical sizing.
  - **Code & Shortcuts**: *JetBrains Mono* for high-contrast shortcuts, tokens, and dictionary terms.
* **Outline Elimination**: Global removal of browser outline rings (`outline: 0 !important; -webkit-tap-highlight-color: transparent !important`).

---

### 4.5 `opener.ts` — Resilient Multi-Tier Browser URL Opener

When opening external documentation or the Groq Console (`https://console.groq.com/keys`), `opener.ts` employs a 3-tier fallback chain:
1. **Tier 1**: `@tauri-apps/plugin-opener` (`openUrl()`).
2. **Tier 2**: Rust backend IPC command `open_external_url` (spawns native Windows `cmd /c start "" <url>`).
3. **Tier 3**: Standard browser `window.open(url, '_blank', 'noopener,noreferrer')`.

---

## 5. 🧠 Prompt Engineering & Multi-Persona Refiner Pipeline

Rusper includes 5 pre-tuned system prompt personas:

### 1. 🔥 Smart Self-Correction & Emotion Stripping (Banger) *(Default)*
* **Mission**: Convert raw stream-of-consciousness speech into crisp publication text.
* **Directives**:
  - Strip emotional venting (*"Ugh I hate this bug"*, *"Why is this so hard"*).
  - Resolve mid-sentence backtracking cleanly (*"Let's schedule for Tuesday... wait no, Thursday at 3 PM"* $\rightarrow$ *"Schedule for Thursday at 3:00 PM."*).
  - Eliminate all verbal fillers (*"um"*, *"uh"*, *"like"*, *"you know"*, *"basically"*).

### 2. ✉️ Professional Email & Workplace Message
* **Mission**: Structure spoken thoughts into formal workplace communications.
* **Directives**: Introduces polite greetings, formatted paragraphs, and logical bullet points for Slack, Teams, Outlook, and Gmail.

### 3. 💻 Developer & Technical Specification
* **Mission**: High-density engineering specifications and spoken prompt expansion.
* **Directives**:
  - Preserves technical identifiers (`camelCase`, `snake_case`, `FastAPI`, `PostgreSQL`) and wraps code in markdown backticks.
  - **Dynamic Spoken Length Expansion**: Automatically detects spoken length directives (*"make it 50 words"*, *"expand to 100 words"*, *"enhance this prompt"*), strips the command cue, and enriches the core concept with inputs, outputs, error handling, and architecture specifications.

### 4. 📝 Executive Summary & Action Items
* **Mission**: Convert rambling brain dumps into structured markdown checklists and bold summary points.

### 5. ✍️ Minimal Polish & Clean Verbatim
* **Mission**: 100% strict word preservation. Corrects only capitalization, punctuation, and repeated stutters (*"the the"*), leaving every spoken word and phrasing intact.

---

## 6. 📚 Custom Vocabulary & App-Aware Context Adaptation

### 6.1 Custom Vocabulary Engine
* Stores custom terms in `%APPDATA%\Rusper\flow_dictate_vocabulary.json`.
* Biases Whisper acoustic decoding by injecting active vocabulary into the transcription prompt.
* Runs post-processing regex to replace misheard phonetic variants:
  ```rust
  let pattern = format!(r"(?i)\b{}\b", regex::escape(alias));
  result = re.replace_all(&result, entry.word.as_str()).to_string();
  ```

### 6.2 App-Aware Context Formatting
When enabled, Rusper dynamically generates an application context block injected into the LLM system prompt:

```text
=== ACTIVE APPLICATION CONTEXT ===
Target Application: code.exe (code.exe)
Window Title: auth.ts - rusper - Visual Studio Code
Environment Category: code
Formatting Guidance: Code Editor / IDE (Preserve camelCase, snake_case, identifiers, and backticks)
```

This allows Rusper to output `--release` inside Windows Terminal, `calculateTotal()` inside VS Code, and structured greeting paragraphs inside Gmail—without manual mode switching.

---

## 7. 🛡️ Windows Input Injection & Hardware Safeguards

```mermaid
flowchart TD
    A[Global Hotkey Triggered] --> B[Save Target Window HWND]
    B --> C[Stream Audio to Groq LPU]
    C --> D[Generate Refined Text]
    D --> E[Check is_meaningful_speech]
    E -->|Valid Speech| F[Bring Target HWND to Top & Focus]
    E -->|Silence / Hallucination| G[Show Toast: No Audio Detected & Exit]
    F --> H[Query All Physical Held Keys via GetAsyncKeyState]
    H --> I[Send Synthetic KEYUP for Space, Alt, Shift, Win, A..Z]
    I --> J[5ms Settle Pause]
    J --> K[Write Text to Clipboard via arboard]
    K --> L[Send Synthetic Ctrl+V via Win32 SendInput]
    L --> M[Text Instantly Injected into Cursor Caret]
```

### Critical Safeguards:
1. **Focus Caret Preservation**: Captures foreground `HWND` before displaying the overlay, guaranteeing focus restoration even if the user clicks the overlay.
2. **Physical Modifier Release**: Dispatches `KEYUP` for all pressed modifiers before pasting to prevent stuck keys and cursor runaway.
3. **Meaningful Speech Validation**: Erases Whisper hallucinations on background silence.
4. **90s Hard Recording Limit**: Clamps recordings to 90 seconds to prevent unbounded disk/memory usage.
5. **15s Silence Detection**: Pauses automatically if the user leaves the microphone open.

---

## 8. ⏳ Chronological Execution & Engineering Evolution

The creation and iteration of Rusper followed 6 major milestones:

### Phase 1: MVP Architecture & Prototyping
* Initialized Tauri v2 with React and Tailwind CSS.
* Integrated `cpal` to record microphone audio and write WAV files via `hound`.
* Built initial Groq Whisper client for `whisper-large-v3-turbo`.
* Integrated basic text injection using `enigo` and `arboard`.

### Phase 2: Input Injection Hardening & Hotkey Architecture
* Discovered Windows modifier trapping bug (holding `Alt+Space` or `ScrollLock` caused cursor runaway).
* Replaced high-level injection with direct Win32 `SendInput`, `GetAsyncKeyState` query, and synthetic `KEYUP` sanitation.
* Added `GetForegroundWindow` / `SetForegroundWindow` handle preservation.
* Implemented single-key shortcut presets (`ScrollLock`, `Pause`, `Insert`, `F8`, `F12`).

### Phase 3: Developer Superpowers & LLM Refinement Pipeline
* Designed multi-model fallback chain (`llama-3.3-70b-versatile` $\rightarrow$ `llama-3.1-8b-instant` $\rightarrow$ `mixtral-8x7b-32768` $\rightarrow$ `gemma2-9b-it`).
* Built the **Developer Persona** with dynamic spoken prompt length expansion (*"make it 50 words"*).
* Implemented verbal backtrack and mid-sentence revision resolution.

### Phase 4: Custom Vocabulary & App-Aware Context
* Created `vocabulary.rs` with persistent JSON storage and regex-based phonetic replacement.
* Built `context.rs` to inspect active window titles and process names using Win32 APIs.
* Integrated prompt keyword biasing for Whisper.

### Phase 5: Apple Glassmorphism Design System Overhaul
* Completely redesigned Dashboard into an Apple macOS split-view control center.
* Replaced static CSS waveforms with dual-harmonic physics visualizer in `AudioReactiveWaveform.tsx`.
* Elevated typography hierarchy (*Instrument Serif*, *DM Sans*, *JetBrains Mono*).
* Added real-time dB peak meter with dynamic 20-bar visualizer and microphone switching.

### Phase 6: Release Engineering & Master Verification Workbook
* Configured NSIS standalone Windows installer bundling (`Rusper_0.1.0_x64-setup.exe`).
* Compiled master end-to-end verification test suite (`test.md`) covering all 8 feature categories.
* Generated release documentation (`RELEASE_v0.1.0.md`, `0.2.md`, `README.md`).

---

## 9. 📁 Data Persistence & AppData File Manifest

All user configurations survive app updates and reboots, stored permanently in `%APPDATA%\Rusper`:

| File Name | Format | Description |
| :--- | :--- | :--- |
| `flow_dictate_key.txt` | Plain Text | Sanitized Groq Cloud API key (`gsk_...`). |
| `flow_dictate_hotkey.txt` | Plain Text | Active global trigger string (e.g. `ScrollLock`, `Alt + Space`). |
| `flow_dictate_mode.txt` | Plain Text | Active dictation mode (`interactive` or `push_to_talk`). |
| `flow_dictate_overlay_pos.txt` | Plain Text | Screen anchor placement (`bottom-center`, `bottom-right`, `top-right`, `center`). |
| `flow_dictate_system_prompt.txt` | Plain Text | Active system prompt directives and persona instructions. |
| `flow_dictate_device.txt` | Plain Text | Selected hardware microphone device name. |
| `flow_dictate_vocabulary.json` | JSON Array | Custom vocabulary terms with phonetic aliases and enabled flags. |
| `flow_dictate_context_aware.txt` | Plain Text | Context-aware formatting toggle state (`true` / `false`). |

---

## 10. 🛠️ Developer Runbook, Build Commands & Future Roadmap

### 10.1 Prerequisites
* **OS**: Windows 10 / 11 (x64, ARM64)
* **Node.js**: v18.0.0+ (with `npm`)
* **Rust**: 1.78.0+ (stable toolchain via `rustup`)
* **C++ Build Tools**: Visual Studio 2022 C++ x64/x86 build tools

### 10.2 Development Commands

```powershell
# 1. Clone repository
git clone https://github.com/ajinkya-cell/rusper.git
cd flow-dictate

# 2. Install frontend dependencies
npm install

# 3. Launch Tauri in development mode (hot-reload enabled)
npm run tauri dev
```

### 10.3 Release Build Commands

```powershell
# Compile production standalone Windows installer
npm run tauri build
```
* **Output Installer**: `src-tauri/target/release/bundle/nsis/Rusper_0.1.0_x64-setup.exe`

### 10.4 Running Master Verification Suite
Refer to [`test.md`](file:///C:/Users/ajink/OneDrive/Desktop/personal%20-%20coding%20-%20ventures/flow-dictate/test.md) for 24 categorized test cases covering:
1. Voice Smart Edit (Highlight & Transform)
2. Smart Verbal Self-Correction & Backtracking
3. Emotion Stripping & Filler Word Removal
4. Developer Mode & Spoken Prompt Expansion
5. App-Aware Context Formatting (IDE, Shell, Email, Chat)
6. Custom Vocabulary & Phonetic Normalization
7. Dual Operating Modes (Push-to-Talk vs Interactive Review)
8. Edge Safeguards & 1-Key Undo (`Ctrl+Z`)

### 10.5 Future Roadmap & Planned Enhancements
* 🎧 **Synthesized Tactile Sound Engine**: Web Audio API oscillator chimes for mic activation, transcription ready, and text pasted.
* 🗄️ **Local Dictation History Vault**: Searchable local sqlite/json history of past dictations with word count statistics and export options.
* 🎭 **Theme Engine**: Theme selector for *Obsidian Noir*, *Titanium Slate*, *Cyber Amber*, and *Pure Frost*.
* 🌐 **On-Device Local Whisper (Whisper.cpp)**: Optional offline transcription toggle for zero-internet environments.

---

<p align="center">
  <strong>Rusper — Built with ❤️ for speed, privacy, and frictionless thinking.</strong><br>
  <em>Speak freely. Type effortlessly.</em>
</p>
