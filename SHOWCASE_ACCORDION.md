# 🌟 Rusper Website Showcase: Sidebar & Minimal Accordion Reference

> **Complete copy, categorized Q&A matrix, and copy-paste ready React + Tailwind component featuring a modern 2-Column Sidebar + Minimal Subtle Accordion layout.**

---

## 📑 Table of Contents (Accordion Categories)

1. [🧠 Category 1: Smart Prompt Engines & Dynamic Personas](#-category-1-smart-prompt-engines--dynamic-personas)
2. [✂️ Category 2: Voice Smart Editing (Transform Text In-Place)](#-category-2-voice-smart-editing-transform-text-in-place)
3. [📚 Category 3: Custom Vocabulary & App-Aware Context](#-category-3-custom-vocabulary--app-aware-context)
4. [⌨️ Category 4: Global Hotkeys & Native Windows Injection](#-category-4-global-hotkeys--native-windows-injection)
5. [🎙️ Category 5: Operating Modes & Glassmorphic HUD](#-category-5-operating-modes--glassmorphic-hud)
6. [⚡ Category 6: Sub-300ms Speed, Privacy & $0 BYOK Model](#-category-6-sub-300ms-speed-privacy--0-byok-model)
7. [⚛️ Copy-Paste React + Tailwind Component (Sidebar + Minimal Accordion)](#-copy-paste-react--tailwind-component-sidebar--minimal-accordion)

---

## 🧠 Category 1: Smart Prompt Engines & Dynamic Personas

### Q1.1: How do Rusper's different prompt engines format the same raw voice recording?
> **Answer:**  
> Rusper doesn't just transcribe raw speech; it refines your spoken stream-of-consciousness through specialized LLM prompt personas. You can switch personas with one click in the Dashboard or create your own custom prompt:
> 
> * **💻 Developer & Technical Specification:** Preserves code signatures, camelCase, JSON formats, wraps variables in backticks (`` `userId` ``), and detects spoken length/expansion cues.
> * **🔥 Smart Self-Correction & Emotion Stripping (Banger):** Erases verbal venting, frustration, and throat-clearing while seamlessly resolving mid-sentence plan revisions.
> * **✉️ Professional Email & Workplace Message:** Formats spoken rambles into clean, structured corporate emails or Slack updates with proper paragraphs, bullet points, and greetings.
> * **📝 Executive Summary & Action Items:** Condenses meetings and brain dumps into scannable markdown bullet points.
> * **✍️ Clean Verbatim:** Minimal polish that fixes spelling, punctuation, and stutters while keeping 100% of your exact spoken words intact.
> * **⚙️ Custom Persona:** Write your own system instructions to format text however your specific workflow demands.

---

### Q1.2: How does Developer Mode expand prompts from spoken cues like "make it 50 words"?
> **Answer:**  
> In Developer Mode, the engine listens for spoken length and detail directives (e.g., *"make it 50 words"*, *"enhance this prompt to more words"*, *"condense to 20 words"*, *"make a full spec"*).
> 
> When detected, Rusper:
> 1. Strips out the spoken command trigger phrase entirely.
> 2. Extracts your seed technical concept.
> 3. Dynamically enriches it into a comprehensive developer specification matching your target length, incorporating inputs/outputs, edge case considerations, and architectural structure.
> 
> **Example:**
> * **🗣️ Spoken Input:** `"create a fast api endpoint for uploading images make it 50 words"`
> * **✨ Rusper Output:** `Create a FastAPI endpoint /upload/image that accepts multipart image files (PNG, JPEG, WebP) with a 10MB size limit. Validate MIME types, generate unique UUID filenames, stream chunks asynchronously to local storage or an S3 bucket, and return a JSON payload with the file URL and upload timestamp.`

---

### Q1.3: How does the "Banger" engine strip emotional venting and mid-sentence backtracks?
> **Answer:**  
> When speaking naturally, we often backtrack, vent, or change our mind mid-sentence. Rusper’s default *Banger* engine automatically resolves your final chosen thought while erasing discarded attempts and emotional commentary.
> 
> **Example:**
> * **🗣️ Spoken Input:** `"Ugh I'm so annoyed with this bug, wait no, let's actually just fix the database query by adding an index on user_id, yeah that should do it, oh wait also tell John to deploy it by 5pm."`
> * **✨ Rusper Output:** `"Add an index on user_id to fix the database query, and tell John to deploy it by 5:00 PM."`

---

### Q1.4: Can I create custom prompt engines with my own rules?
> **Answer:**  
> Yes! In the **Prompts** tab of the Rusper Dashboard, you can edit existing presets or write your own custom system prompt. You can configure it to output Markdown tables, JSON payloads, Jira ticket descriptions, or any custom persona your workflow requires.

---

## ✂️ Category 2: Voice Smart Editing (Transform Text In-Place)

### Q2.1: What is Voice Smart Editing and how does it work across all Windows apps?
> **Answer:**  
> Voice Smart Editing is Rusper’s superpower for rewriting existing text anywhere in Windows without manual copy-pasting:
> 1. **Highlight** any text in any application (VS Code, Word, Chrome, Slack, Notion, etc.).
> 2. **Press your Smart Edit hotkey** (default `Ctrl + Alt + Space` or custom key).
> 3. **Speak your instruction** (e.g., *"translate this to Spanish"*, *"make this punchy"*, *"turn into bullet points"*, *"fix spelling and grammar"*).
> 4. **Release:** Rusper sends your selection + voice instruction to Groq, transforms the text, and instantly replaces the highlighted selection in-place.

---

### Q2.2: What kind of transformation instructions can I speak in Smart Edit mode?
> **Answer:**  
> Any instruction you would give to an AI coding assistant or copy editor:
> 
> | Spoken Cue | What Rusper Does to Highlighted Text |
> | :--- | :--- |
> | **🗣️ *"Make it shorter and more direct"*** | Condenses verbose text into clear, punchy prose. |
> | **🗣️ *"Translate this error handler to TypeScript"*** | Rewrites the highlighted code block into TypeScript. |
> | **🗣️ *"Turn this paragraph into a 3-bullet action list"*** | Converts narrative text into structured markdown bullets. |
> | **🗣️ *"Fix grammar and make the tone professional"*** | Polishes tone and syntax while preserving core meaning. |
> | **🗣️ *"Add JSDoc documentation to this function"*** | Injects parameter and return types above the highlighted function. |

---

### Q2.3: What happens if I trigger Smart Edit without highlighting any text?
> **Answer:**  
> Rusper has built-in graceful fallback. If no text selection is detected within ~270ms, it automatically transitions to standard voice dictation so your spoken thought is never lost.

---

### Q2.4: Does Smart Edit destroy or overwrite my existing clipboard?
> **Answer:**  
> No. Rusper snapshots your clipboard before capturing the highlighted selection. If the dictation is cancelled, no speech is detected, or an error occurs, your original clipboard content is automatically restored.

---

## 📚 Category 3: Custom Vocabulary & App-Aware Context

### Q3.1: How does the Custom Vocabulary phonetic sound-alike engine work?
> **Answer:**  
> Standard speech models frequently mishear specialized tech stacks, uncommon proper nouns, and niche jargon. Rusper features a dedicated Custom Vocabulary engine with **Sounds-Like (Phonetic) Mapping**:
> 
> | Spoken / Heard As | Phonetic Rule | Replaced Injected Term |
> | :--- | :--- | :--- |
> | *"cube cuddle"* | `sounds_like: "cube cuddle"` | **`kubectl`** |
> | *"pie torch"* | `sounds_like: "pie torch"` | **`PyTorch`** |
> | *"taw-ree"* | `sounds_like: "taw-ree"` | **`Tauri`** |
> | *"post gres"* | `sounds_like: "post gres"` | **`PostgreSQL`** |
> | *"super base"* | `sounds_like: "super base"` | **`Supabase`** |

---

### Q3.2: How does App-Aware Context Detection work?
> **Answer:**  
> The moment you trigger dictation, Rusper’s native Rust engine queries the Windows Win32 API to inspect the active foreground window’s process name, window title, and application category:
> * **In VS Code / Terminal:** Automatically optimizes for technical formatting, code variables, camelCase/snake_case, and backtick wrapping.
> * **In Slack / Teams / Discord:** Optimizes for quick, direct workplace communication.
> * **In Outlook / Word / Google Docs:** Optimizes for structured executive emails and formal documents.

---

## ⌨️ Category 4: Global Hotkeys & Native Windows Injection

### Q4.1: Which hotkeys are supported for dictation and Smart Edit?
> **Answer:**  
> Rusper supports single-key hardware triggers and custom modifier combinations:
> * **Dedicated Single Keys (Zero Hand Strain):** `ScrollLock` (Default), `Pause / Break`, `Insert`, `F8`, `F9`, `F12`.
> * **Modifier Combinations:** `Ctrl + Shift + Space`, `Alt + Space`, `Ctrl + Alt + D`, `Ctrl + Alt + S`, or any custom key builder.
> * **Separate Smart Edit Hotkey:** You can assign an independent shortcut specifically for Voice Smart Editing (e.g. `Ctrl + Alt + Space`).

---

### Q4.2: Why are single keys like ScrollLock and Pause recommended?
> **Answer:**  
> Most productivity apps do not use `ScrollLock` or `Pause`. Using a single dedicated physical key lets you tap or hold with a single finger without contorting your hand for 3-key chord shortcuts (`Ctrl+Alt+Shift+...`).

---

### Q4.3: How does Win32 HWND Caret Restoration guarantee accurate auto-pasting?
> **Answer:**  
> When you press your hotkey, Rusper immediately captures your active application's foreground window handle (`HWND`) and text caret position. When transcription finishes, Rusper restores focus back to your exact window before dispatching native Win32 `SendInput` keyboard events, preventing lost focus or misplaced text.

---

## 🎙️ Category 5: Operating Modes & Glassmorphic HUD

### Q5.1: What is the difference between Push-to-Talk and Interactive Review Mode?
> **Answer:**  
> * **Push-to-Talk Capsule (Speed Mode):** Hold your hotkey while talking. Releasing the key automatically transcribes and pastes the text directly at your cursor in under 300ms.
> * **Interactive Review Mode (Control Mode):** Tap your hotkey once to record. A sleek, floating glassmorphic pill appears with live controls:
>   * `Enter` $\rightarrow$ Inject text into active app
>   * `Ctrl + C` $\rightarrow$ Copy to clipboard
>   * `R` $\rightarrow$ Re-record
>   * `Esc` $\rightarrow$ Cancel and dismiss

---

### Q5.2: What safeguards prevent runaway recordings or infinite loops?
> **Answer:**  
> Rusper includes multi-layered hardware safeguards:
> * **90-Second Runaway Protection:** Automatically caps recordings to prevent runaway memory/API usage.
> * **15-Second Silence Detection:** Automatically stops recording if no vocal signal is detected.
> * **Hallucination & Empty Audio Filter:** If you sneeze, clear your throat, or say nothing, Rusper leaves your text field completely untouched instead of pasting AI hallucinations.

---

## ⚡ Category 6: Sub-300ms Speed, Privacy & $0 BYOK Model

### Q6.1: How does Rusper achieve sub-300ms transcription latency?
> **Answer:**  
> Rusper runs on **Groq's specialized Language Processing Units (LPUs)**. Groq LPUs execute OpenAI's **Whisper Large v3 Turbo** model in the cloud at **~216x real-time speed**, giving you instantaneous transcription faster than local GPUs and without heating up your computer.

---

### Q6.2: Why is Rusper 100% Free Forever with no monthly subscription?
> **Answer:**  
> Commercial dictation apps charge $12 to $20 every month primarily to cover their centralized server markups and paywalls. Rusper operates on the **BYOK (Bring Your Own Key)** model—you plug in your own free API key from console.groq.com. Groq offers generous free-tier quotas that are more than enough for daily voice dictation.

---

### Q6.3: Where is my voice audio stored, and who can access it?
> **Answer:**  
> Your audio is never sent to any third-party SaaS middleman, database, or telemetry service. It streams over encrypted HTTPS directly from your PC to your private Groq account. Rusper stores zero audio logs on disk or in the cloud.

---

### Q6.4: Why does Rusper use only ~25 MB of RAM compared to 300+ MB on Electron?
> **Answer:**  
> Competitors package entire Chromium browsers and Node.js runtimes using Electron. Rusper is engineered natively in **Rust** using **Tauri v2** and the native Windows WASAPI audio subsystem, running at near-zero CPU and just ~25 MB of memory.

---

## ⚛️ Copy-Paste React + Tailwind Component (Sidebar + Minimal Accordion)

```tsx
import React, { useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';

interface FAQCategory {
  id: string;
  name: string;
  icon: string;
  description: string;
}

interface FAQItem {
  id: string;
  categoryId: string;
  question: string;
  answer: string;
  badge?: string;
}

const CATEGORIES: FAQCategory[] = [
  {
    id: 'prompts',
    name: 'Prompt Engines & Personas',
    icon: '🧠',
    description: 'Specialized LLM refiner personas for coding, email, executive summaries, and custom prompts.',
  },
  {
    id: 'smart-edit',
    name: 'Voice Smart Editing',
    icon: '✂️',
    description: 'Transform or rewrite existing highlighted text anywhere in Windows with your voice.',
  },
  {
    id: 'vocabulary',
    name: 'Custom Vocabulary & Context',
    icon: '📚',
    description: 'Phonetic sounds-like mapping for acronyms/jargon and app-aware active window context.',
  },
  {
    id: 'hotkeys',
    name: 'Hotkeys & Caret Injection',
    icon: '⌨️',
    description: 'Zero-conflict single keys, custom combos, and Win32 HWND caret restoration.',
  },
  {
    id: 'modes',
    name: 'Operating Modes & HUD',
    icon: '🎙️',
    description: 'Push-to-Talk capsule, Interactive Review card, and runaway audio safeguards.',
  },
  {
    id: 'privacy',
    name: 'Speed, Privacy & BYOK',
    icon: '⚡',
    description: 'Sub-300ms Groq LPUs, 100% free forever, encrypted HTTPS, and ~25 MB RAM.',
  },
];

const FAQ_ITEMS: FAQItem[] = [
  // 1. Prompts
  {
    id: 'p1',
    categoryId: 'prompts',
    question: 'How do Rusper’s prompt engines format the same voice recording differently?',
    answer: 'Rusper provides 5 built-in personas (Developer Mode, Banger Self-Correction, Professional Email, Executive Summary, Clean Verbatim) plus fully custom prompts. Each persona refines raw spoken voice into publication-ready text tailored for your specific task.',
    badge: 'Multi-Persona',
  },
  {
    id: 'p2',
    categoryId: 'prompts',
    question: 'How does Developer Mode expand prompts from spoken cues like "make it 50 words"?',
    answer: 'Developer Mode automatically listens for spoken length cues like "make it 50 words" or "enhance this prompt". It strips the spoken command phrase, extracts your seed technical concept, and enriches it into a comprehensive specification with code syntax and parameters ready for Claude, ChatGPT, or Cursor.',
    badge: 'Developer Mode',
  },
  {
    id: 'p3',
    categoryId: 'prompts',
    question: 'How does the "Banger" engine resolve backtracks and remove emotional venting?',
    answer: 'Saying "Ugh I hate this bug, wait no, let’s add an index on user_id to the database query" automatically synthesizes into: "Add an index on user_id to the database query." All emotional complaints, filler words ("um", "uh"), and discarded thoughts are erased.',
    badge: 'Self-Correction',
  },
  {
    id: 'p4',
    categoryId: 'prompts',
    question: 'Can I create completely custom system prompts for my specific workflows?',
    answer: 'Yes. In the Prompts tab of the Rusper Dashboard, you can edit existing presets or write your own custom system prompt to output markdown tables, JSON structures, Jira tickets, or any specialized formatting.',
  },

  // 2. Smart Edit
  {
    id: 's1',
    categoryId: 'smart-edit',
    question: 'What is Voice Smart Editing and how does it work across all Windows apps?',
    answer: 'Highlight any text in VS Code, Word, Chrome, Slack, or Notion, press your Smart Edit hotkey (Ctrl + Alt + Space), and speak what you want done ("translate to Rust", "make concise", "turn into bullet points"). Rusper transforms the text and replaces the selection in-place.',
    badge: 'Killer Feature',
  },
  {
    id: 's2',
    categoryId: 'smart-edit',
    question: 'What happens if I trigger Smart Edit without selecting any text?',
    answer: 'Rusper has built-in graceful fallback. If no text selection is detected within ~270ms, it automatically falls back to standard free dictation so your spoken voice is never lost.',
  },
  {
    id: 's3',
    categoryId: 'smart-edit',
    question: 'Does Smart Edit destroy or overwrite my previous clipboard?',
    answer: 'No. Rusper takes a snapshot of your clipboard before capturing the highlighted selection. If dictation is cancelled, no speech is heard, or an error occurs, your original clipboard content is automatically restored.',
  },

  // 3. Vocabulary
  {
    id: 'v1',
    categoryId: 'vocabulary',
    question: 'How does Custom Vocabulary with Phonetic Sounds-Like mapping work?',
    answer: 'Map phonetic sound-alikes to exact terms in the Dashboard. For example, saying "cube cuddle" automatically injects "kubectl", "pie torch" becomes "PyTorch", and "super base" becomes "Supabase".',
    badge: 'Zero Mishears',
  },
  {
    id: 'v2',
    categoryId: 'vocabulary',
    question: 'How does App-Aware Context Detection adjust formatting automatically?',
    answer: 'Rusper inspects the active foreground window via native Win32 APIs. It automatically uses camelCase and code blocks in VS Code, concise casual style in Slack, and formal paragraphs in Outlook or Word.',
  },

  // 4. Hotkeys
  {
    id: 'h1',
    categoryId: 'hotkeys',
    question: 'Which global hotkeys can I use for dictation and Smart Edit?',
    answer: 'Choose single-key triggers like ScrollLock (default), Pause/Break, Insert, F8, F9, F12, or custom combinations like Ctrl + Shift + Space and Alt + Space. You can also configure an independent hotkey for Smart Editing.',
  },
  {
    id: 'h2',
    categoryId: 'hotkeys',
    question: 'How does native Win32 caret restoration guarantee accurate auto-pasting?',
    answer: 'Rusper captures your active window handle (HWND) the moment dictation starts, restores focus upon transcription, and dispatches native Win32 SendInput keystrokes (Ctrl + V) with zero lost focus.',
  },

  // 5. Modes
  {
    id: 'm1',
    categoryId: 'modes',
    question: 'What is the difference between Push-to-Talk and Interactive Review Mode?',
    answer: 'Push-to-Talk auto-pastes directly into your app the moment you release the hotkey. Interactive Review Mode displays a sleek floating card letting you preview, copy, re-record (R), cancel (Esc), or inject (Enter).',
  },
  {
    id: 'm2',
    categoryId: 'modes',
    question: 'What safeguards prevent runaway recordings or infinite loops?',
    answer: 'Rusper includes 90-second runaway auto-cutoff, 15-second silence auto-pause, and an intelligent hallucination filter that leaves your document untouched if only ambient noise or a cough is heard.',
  },

  // 6. Privacy & Speed
  {
    id: 'pr1',
    categoryId: 'privacy',
    question: 'How does Rusper achieve sub-300ms latency for 100% free?',
    answer: 'Rusper connects directly to Groq LPUs running Whisper Large v3 Turbo at ~216x real-time speed using your personal free API key. No $20/mo subscription, no middleman server lag, and zero audio logging.',
    badge: 'Sub-300ms',
  },
  {
    id: 'pr2',
    categoryId: 'privacy',
    question: 'Why does Rusper use only ~25 MB RAM compared to 300+ MB for competitors?',
    answer: 'Rusper is written natively in Rust with Tauri v2 and Windows WASAPI audio, eliminating the heavy Chromium and Electron runtime overhead of traditional apps.',
    badge: '~25 MB RAM',
  },
];

export default function RusperMinimalSidebarAccordion() {
  const [activeCategory, setActiveCategory] = useState<string>('prompts');
  const [openItems, setOpenItems] = useState<Record<string, boolean>>({ p1: true });

  const currentCategory = CATEGORIES.find((c) => c.id === activeCategory) || CATEGORIES[0];
  const items = FAQ_ITEMS.filter((item) => item.categoryId === activeCategory);

  const toggleItem = (id: string) => {
    setOpenItems((prev) => ({
      ...prev,
      [id]: !prev[id],
    }));
  };

  return (
    <section className="py-24 px-4 sm:px-6 lg:px-8 max-w-6xl mx-auto text-white">
      {/* Header */}
      <div className="mb-16">
        <span className="text-xs font-mono uppercase tracking-widest text-cyan-400 font-semibold">
          Capabilities & FAQ
        </span>
        <h2 className="text-3xl sm:text-4xl lg:text-5xl font-semibold tracking-tight text-neutral-100 mt-2">
          Frequently asked questions.
        </h2>
        <p className="text-neutral-400 text-sm sm:text-base mt-3 max-w-xl">
          Everything you need to know about prompt engines, in-place smart editing, hotkeys, and privacy.
        </p>
      </div>

      {/* 2-Column Desktop Grid Layout */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-10 lg:gap-14 items-start">
        
        {/* Left Sidebar Navigation */}
        <aside className="lg:col-span-4 space-y-1 lg:sticky lg:top-24">
          <p className="text-xs font-medium uppercase tracking-wider text-neutral-500 mb-3 px-3">
            Categories
          </p>

          <nav className="flex flex-row lg:flex-col gap-1 overflow-x-auto pb-2 lg:pb-0 scrollbar-none">
            {CATEGORIES.map((cat) => {
              const isActive = activeCategory === cat.id;
              const count = FAQ_ITEMS.filter((item) => item.categoryId === cat.id).length;

              return (
                <button
                  key={cat.id}
                  onClick={() => setActiveCategory(cat.id)}
                  className={`group relative flex items-center justify-between px-3.5 py-2.5 rounded-xl text-xs sm:text-sm font-medium transition-all duration-150 whitespace-nowrap lg:whitespace-normal cursor-pointer text-left ${
                    isActive
                      ? 'bg-neutral-800/80 text-white shadow-sm'
                      : 'text-neutral-400 hover:text-neutral-200 hover:bg-neutral-900/50'
                  }`}
                >
                  <div className="flex items-center gap-2.5">
                    <span className="text-base opacity-90">{cat.icon}</span>
                    <span>{cat.name}</span>
                  </div>

                  <span
                    className={`ml-3 text-[11px] font-mono px-2 py-0.5 rounded-full transition-colors ${
                      isActive
                        ? 'bg-white/10 text-neutral-200'
                        : 'bg-neutral-800/60 text-neutral-500 group-hover:text-neutral-400'
                    }`}
                  >
                    {count}
                  </span>

                  {isActive && (
                    <motion.div
                      layoutId="activeSidebarIndicator"
                      className="absolute left-0 top-1/2 -translate-y-1/2 w-1 h-5 bg-cyan-400 rounded-r-full hidden lg:block"
                      transition={{ type: 'spring', stiffness: 400, damping: 30 }}
                    />
                  )}
                </button>
              );
            })}
          </nav>
        </aside>

        {/* Right Minimal Accordion Canvas */}
        <main className="lg:col-span-8">
          {/* Category Header */}
          <div className="pb-6 mb-4 border-b border-white/[0.06]">
            <div className="flex items-center gap-2.5">
              <span className="text-2xl">{currentCategory.icon}</span>
              <h3 className="text-xl font-medium text-neutral-100">{currentCategory.name}</h3>
            </div>
            <p className="text-xs sm:text-sm text-neutral-400 mt-1.5 leading-relaxed">
              {currentCategory.description}
            </p>
          </div>

          {/* Minimal Accordion List */}
          <div className="divide-y divide-white/[0.06]">
            {items.map((item) => {
              const isOpen = !!openItems[item.id];

              return (
                <div key={item.id} className="py-4.5 group">
                  <button
                    onClick={() => toggleItem(item.id)}
                    className="w-full flex items-start justify-between gap-4 text-left cursor-pointer select-none py-1"
                  >
                    <div className="flex-1 pr-2">
                      <div className="flex items-center gap-2">
                        <span
                          className={`text-sm sm:text-base font-medium transition-colors ${
                            isOpen
                              ? 'text-white'
                              : 'text-neutral-300 group-hover:text-neutral-100'
                          }`}
                        >
                          {item.question}
                        </span>
                        {item.badge && (
                          <span className="text-[10px] uppercase font-mono px-2 py-0.5 rounded-full bg-cyan-500/10 text-cyan-400 border border-cyan-500/20">
                            {item.badge}
                          </span>
                        )}
                      </div>
                    </div>

                    {/* Minimal Plus/Minus Morph Icon */}
                    <div className="shrink-0 mt-0.5 text-neutral-400 group-hover:text-neutral-200 transition-colors">
                      <motion.div
                        animate={{ rotate: isOpen ? 45 : 0 }}
                        transition={{ type: 'spring', duration: 0.25, bounce: 0 }}
                        className="w-6 h-6 flex items-center justify-center text-lg leading-none"
                      >
                        +
                      </motion.div>
                    </div>
                  </button>

                  {/* Animated Answer Drawer */}
                  <AnimatePresence initial={false}>
                    {isOpen && (
                      <motion.div
                        initial={{ height: 0, opacity: 0 }}
                        animate={{ height: 'auto', opacity: 1 }}
                        exit={{ height: 0, opacity: 0 }}
                        transition={{ type: 'spring', duration: 0.3, bounce: 0 }}
                        className="overflow-hidden"
                      >
                        <div className="pt-3 pb-2 text-xs sm:text-sm text-neutral-400 leading-relaxed font-normal">
                          <p>{item.answer}</p>
                        </div>
                      </motion.div>
                    )}
                  </AnimatePresence>
                </div>
              );
            })}
          </div>
        </main>
      </div>
    </section>
  );
}
```
