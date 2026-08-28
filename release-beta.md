<p align="center">
  <img src="https://raw.githubusercontent.com/ajinkya-cell/rusper/main/public/logo.png" alt="Rusper Logo" width="108" height="108" style="border-radius: 24px; box-shadow: 0 10px 35px rgba(0,0,0,0.6);" />
</p>

<h1 align="center">🎙️ Rusper v0.2.0-beta — Tester & Public Beta Release</h1>

<p align="center">
  <strong>The Blazingly Fast, Context-Aware AI Voice Dictation & In-Place Smart Editing OS for Windows.</strong>
</p>

<p align="center">
  <em>Say goodbye to $20/month subscriptions. Dictate at 200+ WPM with sub-300ms cloud inference, or highlight text and transform it with spoken commands using your own free Groq API key.</em>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Release-v0.2.0--beta-emerald?style=for-the-badge&logo=windows" alt="Version">
  <img src="https://img.shields.io/badge/License-AGPLv3_%2B_Trademark-blue?style=for-the-badge" alt="License">
  <a href="https://console.groq.com/keys"><img src="https://img.shields.io/badge/Powered_by-Groq_LPU-orange?style=for-the-badge&logo=fastapi" alt="Groq LPU"></a>
  <a href="https://tauri.app/"><img src="https://img.shields.io/badge/Built_with-Tauri_v2_%2B_Rust-24c8db?style=for-the-badge&logo=rust" alt="Tauri + Rust"></a>
  <img src="https://img.shields.io/badge/Cost-%240%20%2F%20Free%20Forever-success?style=for-the-badge" alt="Free">
</p>

---

## 🌟 Executive Overview for Beta Testers

**Rusper v0.2.0-beta** is a massive milestone release. In addition to high-speed voice dictation, this beta introduces **Smart Editing**—a groundbreaking capability that allows you to highlight text in **any application** (VS Code, Slack, Word, Chrome, Notion), hold your shortcut key, and speak a natural instruction to rewrite, translate, condense, or reformat that text in-place.

This release also delivers a completely overhauled **Apple-inspired Glassmorphism Dashboard**, a **Custom Vocabulary & Phonetics Engine**, **App-Aware Context Adaptation**, a **Live dB Audio VU Meter**, and a **Synchronized Transcribing Loader** that stays visible until text physically lands on your screen.

---

## 📦 Download & Installation (Beta Binaries)

| Artifact | File Name | Purpose |
| :--- | :--- | :--- |
| **🪟 Windows Setup Installer** *(Recommended)* | `rusper_0.2.0_x64-setup.exe` | Standard one-click desktop installer with auto-updates |
| **📦 Windows Enterprise MSI** | `rusper_0.2.0_x64_en-US.msi` | Windows Installer package for managed environments |
| **⚡ Standalone Executable** | `rusper.exe` | Portable binary (run directly without installation) |

> **Local Build Location**: `src-tauri/target/release/bundle/nsis/rusper_0.2.0_x64-setup.exe`

---

## ✨ What's New in v0.2.0-beta

```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│  🧠 Highlight Text  ──>  🎙️ Hold Hotkey & Speak Directive  ──>  ⚡ Instant Transform  │
│                                                                                        │
│  "make this concise"      "translate to Japanese"        "convert to snake_case"       │
│  "fix grammar & tone"     "summarize into 3 bullets"     "expand into full docstring"  │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

---

### 1. 🧠 In-Place Smart Editing Engine
Transform selected text anywhere in Windows with voice directives.

* **How to Use**:
  1. Highlight any snippet of text in your code editor, document, chat box, or browser.
  2. Press and hold your dictation shortcut (default: `ScrollLock` or custom key combination).
  3. Speak what you want to change (e.g. *"translate this to German"*, *"turn this into bullet points"*, *"refactor this into modern async/await"*).
  4. Release the key.
  5. Rusper analyzes your selected text, applies your spoken directive with Groq LLM inference, and replaces the highlighted text directly in-place.
* **Non-Destructive Clipboard**: Your previous clipboard history is snapshot and safely restored if the action is cancelled or no audio is detected.

---

### 2. ⏳ Synchronized Transcribing Loader & 0ms Capture Latency
No more disappearing loaders or clipped speech.

* **0ms Audio Initialization**: Audio recording now starts the exact millisecond you press the hotkey in parallel with context detection, eliminating first-word clipping on quick phrases.
* **Seamless Screen Synchronization**: The animated "Transcribing..." / "Smart Editing..." loader stays smoothly on screen throughout transcription and keystroke paste, dismissing only *after* the text has physically appeared in your active application (~450ms confirmation window).
* **Instant Spinner Mount**: Removed exit-transition bottlenecks so the spinning loader appears instantaneously upon key release.
* **Gentle Silence Feedback**: If you tap the key without speaking, the HUD displays a soft *"🔇 No speech detected"* pill instead of flashing or vanishing abruptly.

---

### 3. 🎨 Apple Glassmorphic Design System Overhaul
The dashboard and pop-up HUD have been rebuilt with Apple's fluid design language:

* **Translucent Materials & Layered Depth**: Subtle translucent borders (`border-white/[0.06]`), deep dark canvases (`#070709` / `#0f0f14`), and ambient specular highlights.
* **macOS-Style Split-View Navigation**: 7 categorized settings tabs with fluid spring physics powered by Framer Motion.
* **Minimal Vector Check Indicators**: Understated SVG checkmarks for active dictation modes.
* **Refined Typography**: Optical kerning with *Instrument Serif* italic headers, *Inter / DM Sans* UI text, and *JetBrains Mono* for shortcuts and code tokens.

---

### 4. 📚 Custom Vocabulary & Phonetic Dictionary Engine
Never let Whisper misspell your company name, tech stack, or medical terminology again.

* **Keyword Enforcement**: Register proprietary brand terms, developer frameworks, and custom acronyms (e.g. `Rusper`, `PostgreSQL`, `TailwindCSS`, `Kubernetes`, `GraphQL`, `Supabase`).
* **Phonetic "Sounds-Like" Matching**: Map spoken homophones directly to their correct spelling (e.g. *"rust per"* $\rightarrow$ `Rusper`, *"sequel"* $\rightarrow$ `SQL`, *"dockerized"* $\rightarrow$ `Dockerized`).
* **One-Click Curated Presets**: Instantly load pre-built dictionaries for **Developer / Tech Stack**, **Medical / Clinical**, and **Legal / Corporate** workflows.

---

### 5. 🎯 App-Aware Context Adaptation
Rusper detects what application you are currently typing in and adapts its AI prompt engineering automatically:

| Application Environment | Target Apps | Formatting Behavior |
| :--- | :--- | :--- |
| **💻 Code Editors / IDEs** | VS Code, Cursor, Visual Studio, IntelliJ, Neovim | Preserves identifiers, casing (`camelCase`, `snake_case`), backtick formatting |
| **💬 Chat & Messaging** | Slack, Discord, Teams, Telegram, WhatsApp | Natural workplace chat tone, concise paragraphs |
| **🌐 Browsers & Search** | Chrome, Edge, Firefox, Brave, Arc | Clean search syntax, web queries |
| **📄 Documents & Notes** | Word, Obsidian, Notion, Google Docs | Full executive grammar, rich punctuation, structured paragraphs |
| **🖥️ Terminals & Shells** | PowerShell, Windows Terminal, CMD, Alacritty | Pure executable CLI commands |

---

### 6. 🎙️ Live dB VU Meter & Microphone Diagnostics
* **Live Dynamic Audio Meter**: Test and monitor your input gain directly in the Dashboard with real-time decibel normalization.
* **Dynamic Audio Device Selection**: Switch between USB microphones, headsets, and virtual inputs on the fly without restarting the app.

---

### 7. ⌨️ Bulletproof Input Injection & Alt-Key Trap Suppression
* **Hardware-Level Keystroke Dispatch**: Uses native Win32 `SendInput` for reliable paste injection.
* **Alt Menu Trap Prevention**: Automatically suppresses Windows `SC_KEYMENU` / Alt titlebar traps, ensuring keys like `Alt+Space` or `Ctrl+Alt` never freeze your active window.

---

## 🛠️ Getting Started (Beta Tester Guide)

### 1. Launch & Configure API Key
1. Install and launch **Rusper**.
2. Open the **Dashboard** from the system tray icon or through the initial setup prompt.
3. Paste your free **Groq API Key** (`gsk_...`) in the **AI Engine & Keys** tab. *(Get a free key at [console.groq.com/keys](https://console.groq.com/keys))*.

### 2. Choose Your Dictation Mode
* **Push-to-Talk** *(Default)*: Hold your hotkey (`ScrollLock`), speak naturally, and release. Rusper will transcribe and auto-paste directly into your editor or chat.
* **Interactive Mode**: Tap the hotkey once to record, tap again or press Enter to review and edit before pasting.

### 3. Test Smart Editing
1. Highlight any sentence in any text editor.
2. Hold your shortcut key (`ScrollLock`).
3. Say: *"Make this more professional and concise"* or *"Translate this to French"*.
4. Release the key and watch the selected text transform instantly.

---

## 🔍 Architecture & Data Flow

```mermaid
flowchart TD
    subgraph Trigger [1. Input Trigger]
        A[User Presses Hotkey] --> B{Text Selected?}
    end

    subgraph Capture [2. Audio & Context Capture]
        B -->|Yes| C[Capture Highlighted Text & Active App Context]
        B -->|No| D[Capture Active App Context]
        A --> E[🎙️ Instant 0ms WASAPI Audio Stream]
    end

    subgraph GroqCloud [3. Groq LPU Cloud Inference]
        E -->|Audio WAV| F[⚡ Whisper Large v3 Turbo]
        F -->|Raw Transcript| G{Mode Check}
        G -->|Dictation| H[🧠 Context-Aware LLM Cleaner]
        G -->|Smart Edit| I[🧠 In-Place Transformation Engine]
        C --> I
        D --> H
    end

    subgraph Injection [4. Windows Input Injection]
        H --> J[Restore Target HWND Focus]
        I --> J
        J --> K[📋 Native Win32 SendInput Paste]
        K --> L[✨ Synchronized Loader Dismissal]
    end

    style A fill:#121216,stroke:#24c8db,stroke-width:2px,color:#fff
    style E fill:#121216,stroke:#34d399,stroke-width:2px,color:#fff
    style F fill:#121216,stroke:#f97316,stroke-width:2px,color:#fff
    style H fill:#121216,stroke:#a855f7,stroke-width:2px,color:#fff
    style I fill:#121216,stroke:#ec4899,stroke-width:2px,color:#fff
    style K fill:#121216,stroke:#10b981,stroke-width:2px,color:#fff
    style L fill:#121216,stroke:#38bdf8,stroke-width:2px,color:#fff
```

---

## 💬 Beta Feedback & Issue Reporting

Thank you for testing Rusper v0.2.0-beta! If you encounter any edge cases, audio device glitches, or have feature suggestions:
* **GitHub Issues**: [Open an issue on GitHub](https://github.com/ajinkya-cell/rusper/issues)
* **Log Directory**: `%APPDATA%\Rusper`
* **Configuration Files**: `%APPDATA%\Rusper\flow_dictate_*.txt`
