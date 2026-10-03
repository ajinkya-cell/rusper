<p align="center">
  <img src="https://raw.githubusercontent.com/ajinkya-cell/rusper/main/public/logo.png" alt="Rusper Logo" width="108" height="108" style="border-radius: 24px; box-shadow: 0 10px 35px rgba(0,0,0,0.6);" />
</p>

<h1 align="center">🎙️ Rusper v0.2.1 — Official Release</h1>

<p align="center">
  <strong>The Blazingly Fast, Context-Aware AI Voice Dictation & In-Place Smart Editing OS for Windows.</strong>
</p>

<p align="center">
  <em>Say goodbye to $20/month subscriptions. Dictate at 200+ WPM with sub-300ms cloud inference, or highlight text and transform it with spoken commands using your own free Groq API key.</em>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Release-v0.2.1-emerald?style=for-the-badge&logo=windows" alt="Version">
  <img src="https://img.shields.io/badge/License-AGPLv3_%2B_Trademark-blue?style=for-the-badge" alt="License">
  <a href="https://console.groq.com/keys"><img src="https://img.shields.io/badge/Powered_by-Groq_LPU-orange?style=for-the-badge&logo=fastapi" alt="Groq LPU"></a>
  <a href="https://tauri.app/"><img src="https://img.shields.io/badge/Built_with-Tauri_v2_%2B_Rust-24c8db?style=for-the-badge&logo=rust" alt="Tauri + Rust"></a>
  <img src="https://img.shields.io/badge/Cost-%240%20%2F%20Free%20Forever-success?style=for-the-badge" alt="Free">
</p>

---

## 🌟 Executive Overview

**Rusper v0.2.1** brings together high-speed AI voice dictation and in-place AI text editing into a unified, privacy-first desktop utility for Windows 10/11. Built with **Rust**, **Tauri v2**, and **Groq LPUs**, Rusper offers sub-300ms voice transcription alongside a comprehensive suite of developer, productivity, and customization features.

With **v0.2.1**, users can dictate thoughts at 200+ WPM across any software, or simply highlight existing text and speak natural revision directives (*"make this more concise"*, *"translate to Japanese"*, *"refactor to async/await"*) to transform text in-place without touching a browser or chatbot interface.

---

## 📦 Download & Installation Packages

| Artifact | File Name | Purpose |
| :--- | :--- | :--- |
| **🪟 Windows Setup Installer** *(Recommended)* | `rusper_0.2.1_x64-setup.exe` | Standard desktop installer with desktop/start shortcuts & auto-updater |
| **📦 Windows Enterprise MSI** | `rusper_0.2.1_x64_en-US.msi` | Managed enterprise deployment & silent installation package |
| **⚡ Standalone Executable** | `rusper.exe` | Portable binary (run instantly without installation) |

> **Build Output Directory**: `src-tauri/target/release/bundle/nsis/rusper_0.2.1_x64-setup.exe`

---

## ✨ Key Highlights in v0.2.1

```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│  🧠 Highlight Text  ──>  🎙️ Hold Hotkey & Speak Directive  ──>  ⚡ Instant Transform  │
│                                                                                        │
│  "make this concise"      "translate to Spanish"         "convert to snake_case"       │
│  "fix grammar & tone"     "summarize into 3 bullets"     "refactor into TypeScript"    │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

### 1. 🧠 In-Place Voice Smart Editing Engine
Transform selected text anywhere in Windows with spoken directives:
* **Workflow**:
  1. Highlight any text in your IDE (VS Code, Cursor), chat (Slack, Discord, Teams), document (Word, Notion, Obsidian), or browser.
  2. Press and hold your shortcut key (or trigger review mode).
  3. Speak what you want to change (e.g. *"rewrite in a professional tone"*, *"convert to bullet points"*, *"translate to German"*).
  4. Release the key.
  5. Rusper analyzes your selected snippet, applies the voice instruction via Groq LPUs, and smoothly pastes the transformed result in-place.
* **Non-Destructive Clipboard Protection**: Prior clipboard contents are safely backed up and restored if the operation is cancelled or no speech is detected.

---

### 2. ⏳ Synchronized Transcribing & Smart Edit HUD Loader
* **0ms Audio Initialization**: Audio streaming starts instantaneously when the hotkey is triggered, eliminating clipped initial syllables.
* **Smooth Screen Confirmation**: The animated "Transcribing..." / "Smart Editing..." loader stays smoothly anchored on screen through transcription and clipboard injection, dismissing gracefully only after text physically lands in the active window.
* **Gentle Silence Feedback**: Tapping the hotkey without speaking displays a discrete *"🔇 No speech detected"* badge rather than abruptly disappearing.

---

### 3. 🎨 Apple-Inspired Glassmorphic Dashboard & Overlay
* **Layered Translucent Materials**: Specular highlights, subtle `1px` translucent borders (`border-white/[0.06]`), and ultra-deep backdrop canvases (`#070709` / `#0f0f14`).
* **Fluid Framer Motion Transitions**: macOS-style split-view dashboard navigation with responsive spring physics (`stiffness: 350`, `damping: 30`).
* **Minimal Vector Indicators**: Elegant SVG checkmark indicators and unified segmented controls.
* **Custom Typography**: *Instrument Serif* italic headers, clean *Inter* interface typography, and high-contrast *JetBrains Mono* for shortcuts and API credentials.

---

### 4. 📚 Custom Vocabulary & Phonetic Dictionary
* **Keyword Enforcement**: Register technical terms, library names, and company jargon (e.g. `Rusper`, `PostgreSQL`, `TailwindCSS`, `Kubernetes`, `GraphQL`, `Supabase`).
* **Phonetic "Sounds-Like" Mapping**: Map misheard phonetic variations directly to their canonical spelling (e.g. *"rust per"* → `Rusper`, *"sequel"* → `SQL`).
* **Curated 1-Click Presets**: Pre-configured dictionary templates for **Developer / Tech Stack**, **Medical / Clinical**, and **Legal / Corporate** workflows.

---

### 5. 🎯 App-Aware Context Adaptation
Rusper automatically recognizes the active foreground application and tailors its output structure:
* 💻 **Code Editors & IDEs** (`code.exe`, `cursor.exe`, `nvim.exe`, etc.) → Preserves variable casings (`camelCase`, `snake_case`), code symbols, and backtick formatting.
* 💬 **Chat & Collaboration** (`slack.exe`, `discord.exe`, `teams.exe`) → Concise, conversational, natural workplace messaging.
* 🌐 **Browsers & Search** (`chrome.exe`, `firefox.exe`, `msedge.exe`, `brave.exe`) → Clean search queries and URL formats.
* 📄 **Writing & Documents** (`word.exe`, `obsidian.exe`, `notion.exe`) → Rich paragraphing, proper punctuation, and executive prose.
* 🖥️ **Terminals & Consoles** (`powershell.exe`, `cmd.exe`, `windowsterminal.exe`) → Direct shell commands without conversational filler.

---

### 6. 🎙️ Real-Time dB Audio VU Meter & Microphone Diagnostics
* **Live Decibel Audio Meter**: Visual volume bars in the Dashboard let you check input gain and detect microphone clipping before dictation.
* **Hot-Pluggable Device Selection**: Enumerate and switch between connected Windows WASAPI input devices on the fly.
* **Optimized 16kHz Mono Sampling**: Formatted natively for Whisper acoustic recognition.

---

### 7. ⌨️ Robust Windows Keystroke Injection & Global Shortcuts
* **Zero Focus Stealing**: Rusper overlay windows use `WS_EX_NOACTIVATE` and `HWND_TOPMOST` with Win32 APIs, ensuring your active caret never loses focus.
* **Global Hotkey Support**: Choose between `ScrollLock`, `F8`, `F9`, `F10`, `CapsLock`, `Ctrl+Shift+Space`, and custom modifier combinations.
* **Dual Operating Modes**:
  * **Push-to-Talk Capsule**: Hold to dictate, release to auto-paste.
  * **Interactive Review HUD**: Tap once to record, review the text in a floating card with options to copy, re-record (`R`), cancel (`Esc`), or inject (`Enter`).

---

### 8. 🛡️ 100% Privacy & Zero Subscriptions (BYOK)
* **Direct Groq LPU Connection**: Audio is streamed straight from your local PC to your private Groq API endpoint using OpenAI's **Whisper Large v3 Turbo** and **Llama 3.3 70B Versatile**.
* **Zero Telemetry & Zero Intermediate Servers**: No middlemen, no audio logging, and no recurring SaaS subscription fees.
* **Persistent Local Storage**: Settings and API keys reside securely in `%APPDATA%\Rusper`.

---

## 🐛 Bug Fixes & Refinements in v0.2.1

* **Overlay Visibility Lifecycle**: Fixed an issue where the floating capsule could inadvertently show on app startup before being activated.
* **Cancel Popover State Handling**: Fixed cancellation flows in `cancel_popover` so that active recording threads and recorder states are cleanly terminated when pressing Escape or clicking Cancel.
* **Clipboard Snapshot Restoration**: Ensured clipboard snapshots taken during Smart Edit are accurately restored after operation completion or cancellation.
* **Window Position Persistence**: Hardened position coordinate parsing and display boundary constraints for multi-monitor setups.
* **Hotkey Handler Stability**: Resolved double-tap debounce issues when switching rapidly between Push-to-Talk and Review modes.

---

## 🚀 Quickstart Guide

1. **Download & Install**: Run `rusper_0.2.1_x64-setup.exe`.
2. **Launch Rusper**: The app starts minimized in your Windows System Tray.
3. **Set your Groq API Key**:
   * Get a free API key from [Groq Console](https://console.groq.com/keys).
   * Open Rusper Settings from the tray icon, navigate to **⚡ AI Engine & Keys**, paste your key, and click **Save Key**.
4. **Start Dictating**:
   * **Voice Dictation**: Place your cursor anywhere, hold `ScrollLock` (or your chosen hotkey), speak your mind, and release to paste.
   * **Smart Editing**: Highlight any snippet of text, hold your hotkey, say *"make this more professional"*, and release to transform.

---

## 🏗️ Architecture Overview

```mermaid
flowchart TD
    subgraph WindowsDesktop ["🪟 Windows Desktop"]
        App["Target Application (IDE / Slack / Word)"]
        Clip["Windows Clipboard"]
        Mic["🎙️ WASAPI Microphone Stream"]
    end

    subgraph RusperCore ["🦀 Rusper Rust Core (Tauri v2)"]
        Hook["Global Hotkey & Win32 Caret Manager"]
        AudioEng["16kHz Audio Resampler & WAV Encoder"]
        ContextEng["App-Aware Context Detector"]
        SmartEdit["Smart Edit Selection Manager"]
        Inject["Win32 SendInput Keystroke Injector"]
    end

    subgraph GroqCloud ["⚡ Groq LPU Cloud (BYOK)"]
        Whisper["Whisper Large v3 Turbo (~216x Realtime)"]
        LLM["Llama 3.3 70B Refiner / Smart Editor"]
    end

    Hook -->|Trigger Hotkey| SmartEdit
    SmartEdit -->|Capture Selected Text| Hook
    Hook -->|Record Audio| Mic
    Mic --> AudioEng
    ContextEng -->|Detect Active App & Process| LLM
    AudioEng -->|WAV Stream| Whisper
    Whisper -->|Raw Transcript + Spoken Directive| LLM
    LLM -->|Polished Output / Refactored Text| Inject
    Inject -->|Restore Caret & Auto-Paste| Clip
    Clip -->|SendInput VK_CONTROL + V| App
```

---

<p align="center">
  <strong>Rusper</strong> is free and open-source under the <strong>AGPL-3.0 License</strong>.<br>
  Built with ❤️ for speed, privacy, and seamless desktop voice productivity.
</p>
