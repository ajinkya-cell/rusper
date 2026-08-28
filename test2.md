# 🧪 Rusper AI Voice Dictation — Master Verification & Test Suite (`test2.md`)

This document is the **definitive, end-to-end quality assurance and verification workbook** for **Rusper**. It covers 100% of the features, modules, edge cases, safeguards, and user workflows across Windows.

---

## 📑 Table of Contents
1. [Module 1: ⌨️ Unified Hotkey & Win32 Window Focus Management](#module-1-️-unified-hotkey--win32-window-focus-management)
2. [Module 2: ⚡ Zero-Friction Context-Driven Workflow Switch](#module-2--zero-friction-context-driven-workflow-switch)
3. [Module 3: 🎨 Floating Pop-up HUD & Universal "Transcribing..." Loader](#module-3--floating-pop-up-hud--universal-transcribing-loader)
4. [Module 4: ✨ Voice Smart Edit (Highlight & Transform Engine)](#module-4--voice-smart-edit-highlight--transform-engine)
5. [Module 5: 🗣️ Verbal Self-Correction & Backtracking Engine](#module-5-️-verbal-self-correction--backtracking-engine)
6. [Module 6: 🧹 Emotion Stripping, Filler Removal & Hallucination Defense](#module-6--emotion-stripping-filler-removal--hallucination-defense)
7. [Module 7: 💻 Developer Mode & Spoken Prompt Expansion Engine](#module-7--developer-mode--spoken-prompt-expansion-engine)
8. [Module 8: 🎯 App-Aware Context Detection (IDE, Terminal, Email, Chat)](#module-8--app-aware-context-detection)
9. [Module 9: 📚 Custom Vocabulary & Phonetic Dictionary](#module-9--custom-vocabulary--phonetic-dictionary)
10. [Module 10: 🎮 Operating Modes (Push-to-Talk vs Interactive Review)](#module-10--operating-modes)
11. [Module 11: 🛡️ Edge Cases, Timeouts, Silence & Safeguards](#module-11-️-edge-cases-timeouts-silence--safeguards)
12. [Module 12: 🔬 Dashboard Diagnostics, Mic Testing & Verification Lab](#module-12--dashboard-diagnostics-mic-testing--verification-lab)
13. [🏁 Master Quality Assurance Scorecard](#-master-quality-assurance-scorecard)

---

## Module 1: ⌨️ Unified Hotkey & Win32 Window Focus Management

### Overview
Verifies that only a single global hotkey is used for all workflows, modifier keys release cleanly, and Windows does not open context menus or lose text focus.

---

### Test 1.1: `Alt + Space` Menu Suppression
* **Target Setup**: Open Notepad, VS Code, or Google Chrome. Type a test sentence and place your cursor.
* **Hotkey**: Set primary trigger to `Alt + Space` in Dashboard.
* **Action**: Press `Alt + Space` while focused in the target window.
* **Expected Outcome**:
  - The window's system context menu (Restore, Move, Size, Minimize, Close) does **NOT** pop up.
  - The menubar is **NOT** focused.
  - Rusper floating HUD appears smoothly.
* **Checklist**:
  - [ ] No `SC_KEYMENU` titlebar popup appears.
  - [ ] Target application keeps text input focus.

---

### Test 1.2: Selection Retention Across Key Down
* **Target Setup**: In VS Code or Chrome, highlight the word `"Configuration"`.
* **Action**: Press `Alt + Space` (or your configured hotkey).
* **Expected Outcome**:
  - The blue highlight on `"Configuration"` remains selected in the target app until replacement occurs.
  - Rusper captures the text without losing focus to the overlay window.
* **Checklist**:
  - [ ] Selection is captured 100% reliably.
  - [ ] No stray modifier keys (`Alt`, `Ctrl`, `Shift`, `Win`) remain stuck.

---

### Test 1.3: Clipboard Restoration Integrity
* **Target Setup**: Copy any private token or string (e.g. `MY_SECRET_KEY_123`) to your Windows clipboard (<kbd>Ctrl + C</kbd>).
* **Action**: Highlight some text in a document, press hotkey, speak: *"make it uppercase"*, and let Rusper replace the text.
* **Action 2**: Paste into an empty area (<kbd>Ctrl + V</kbd>).
* **Expected Outcome**:
  - The pasted content is still `MY_SECRET_KEY_123`.
  - Rusper's internal clipboard use for text injection did **NOT** destroy your pre-existing clipboard contents.
* **Checklist**:
  - [ ] Pre-existing clipboard snapshot restored accurately.

---

## Module 2: ⚡ Zero-Friction Context-Driven Workflow Switch

### Overview
Ensure that pressing the identical hotkey toggles between Smart Editing mode and Dictation mode exclusively according to the current text selection. The hotkey must activate Smart Editing when text is highlighted and switch to Dictation when no selection exists, without requiring additional keys or settings changes or configuration adjustments today.

---

### Test 2.1: Highlight Present → Smart Edit Mode
* **Target Setup**: Highlight the sentence:
  ```text
  Please send the updated quarterly report by Thursday afternoon.
  ```
* **Action**: Press hotkey, speak: *"change Thursday to Monday morning"*.
* **Expected Outcome**:
  - Replaces selection with:
    ```text
    Please send the updated quarterly report by Monday morning.
    ```
* **Checklist**:
  - [ ] Automatic Smart Edit triggered.
  - [ ] Target sentence modified in place.

---

### Test 2.2: No Highlight → Fresh Dictation Mode
* **Target Setup**: Place cursor at the end of the line (no words selected).
* **Action**: Press the **same hotkey**, speak: *"And also cc the finance team."*
* **Expected Outcome**:
  - Types fresh text at cursor:
    ```text
    And also CC the finance team.
    ```
* **Checklist**:
  - [ ] Standard dictation executes without modifying existing text.

---

## Module 3: 🎨 Floating Pop-up HUD & Universal "Transcribing..." Loader

### Overview
Verifies that the floating pop-up remains sleek, distraction-free, and always shows the universal `"Transcribing..."` loader.

---

### Test 3.1: Push-to-Talk Capsule HUD
* **Setup**: Set Dictation Mode to **Push-to-Talk**.
* **Action**: Hold global hotkey down.
* **Expected Outcome**:
  - Sleek capsule appears with smooth dynamic audio waveform matching your voice intensity.
  - No banner boxes, extra text previews, or layout jumps.
  - On release, circular spinner appears displaying **`Transcribing...`**.
  - Capsule fades out immediately after text injection.
* **Checklist**:
  - [ ] Capsule dimensions remain compact and stable.
  - [ ] Displays `Transcribing...` during processing.

---

### Test 3.2: Interactive Review HUD
* **Setup**: Set Dictation Mode to **Interactive Review**.
* **Action**: Tap global hotkey once.
* **Expected Outcome**:
  - Clean card appears with duration counter and live waveform.
  - When clicking **Done** (or hitting <kbd>Enter</kbd>), loader shows **`Transcribing...`**.
  - Review socket opens showing finalized transcript with `🔁 Redo`, `✕ Cancel`, and `✓ Paste` buttons.
* **Checklist**:
  - [ ] Loader text is strictly `Transcribing...`.
  - [ ] Keyboard navigation (<kbd>Enter</kbd> to paste, <kbd>R</kbd> to redo, <kbd>Esc</kbd> to cancel) works seamlessly.

---

### Test 3.3: Screen Placement Persistence
* **Setup**: In Dashboard -> Hotkeys & Placement -> Test each position:
  - **Bottom Center**
  - **Bottom Right**
  - **Top Right**
  - **Screen Center**
* **Action**: Trigger Rusper in each position.
* **Expected Outcome**:
  - Pop-up spawns precisely at the selected coordinate offset on the active monitor without overlapping taskbars or clipping.
* **Checklist**:
  - [ ] Placement saves and persists across app restarts.

---

## Module 4: ✨ Voice Smart Edit (Highlight & Transform Engine)

---

### Test 4.1: Shorten & Condense
* **Highlight Base Text**:
  ```text
We’re choosing architecture for our database migration; stakes are high—wrong choice wastes weeks, hurts performance, and impacts customers. We must decide next week and commit to a reliable, secure solution..
  ```
* **🗣️ Spoken Audio**: *"make it shorter and direct"*
* **✅ Expected Output**:
  ```text
  We are reviewing architectural options for our database migration and will finalize our decision next week.
  ```
* **Checklist**:
  - [ ] Word count reduced by ~40-60%.
  - [ ] Core meaning preserved.

---

### Test 4.2: Expand with Technical Context
* **Highlight Base Text**:
  ```text
Implement an authentication middleware that intercepts every request to user‑specific endpoints, validates JWT or OAuth2 tokens, checks user roles, refreshes expired sessions, logs authentication attempts, handles errors gracefully, and denies unauthorized access, thereby fully protecting all user routes within the application. It also includes rate limiting, CSRF protection, and integrates with the existing logging framework for audit trails.   Implement an authentication middleware that intercepts every request to user‑specific endpoints, validates JWT or OAuth2 tokens, checks user roles, refreshes expired sessions, logs authentication attempts, handles errors gracefully, and denies unauthorized access, thereby fully protecting all user routes within the application. It also includes rate limiting, CSRF protection, and integrates with the existing logging framework for audit trails.    Implement an authentication middleware that intercepts every request to user‑specific endpoints, validates JWT or OAuth2 tokens, checks user roles, refreshes expired sessions, logs authentication attempts, handles errors gracefully, and denies unauthorized access, thereby fully protecting all user routes within the application. It also includes rate limiting, CSRF protection, and integrates with the existing logging framework for audit trails.   Implement an authentication middleware that intercepts every request to user‑specific endpoints, validates JWT or OAuth2 tokens, checks user roles, refreshes expired sessions, logs authentication attempts, handles errors gracefully, and denies unauthorized access, thereby fully protecting all user routes within the application. It also includes rate limiting, CSRF protection, and integrates with the existing logging framework for audit trails. Is it working fine or not?
  ```
* **🗣️ Spoken Audio**: *"expand this into a detailed developer task description"*
* **✅ Expected Output**:
  ```text
  Implement authentication middleware to protect all `/user/*` routes. Verify JWT bearer tokens from incoming request headers, handle expired and malformed tokens with appropriate 401 Unauthorized responses, attach the decoded user payload to the request context, and add unit tests covering authorized and unauthorized access paths.
  ```
* **Checklist**:
  - [ ] Expanded logically into a technical specification.

---

### Test 4.3: Tone Shift (Casual Slang → Executive Corporate)
* **Highlight Base Text**:
  ```text
  yo guys the staging build crashed again because of some dumb memory leak we gotta delay the demo
  ```
* **🗣️ Spoken Audio**: *"make it sound like an executive corporate status update"*
* **✅ Expected Output**:
  ```text
  Hi Team,

  Please be advised that the product demonstration is temporarily rescheduled. We identified a memory leak in the staging environment that our engineering team is actively resolving to ensure platform stability.
  ```
* **Checklist**:
  - [ ] Slang and complaints removed.
  - [ ] Professional corporate tone applied.

---

### Test 4.4: Multi-Language Translation
* **Highlight Base Text**:
  ```text
  Thank you for contacting customer support. We have received your inquiry and will respond within 24 hours.
  ```
* **🗣️ Spoken Audio**: *"translate this to German"*
* **✅ Expected Output**:
  ```text
  Vielen Dank für Ihre Kontaktaufnahme mit dem Kundensupport. Wir haben Ihre Anfrage erhalten und werden innerhalb von 24 Stunden antworten.
  ```
* **Checklist**:
  - [ ] Accurate German translation replaces English text.

---

### Test 4.5: Structured Markdown Conversion
* **Highlight Base Text**:
  ```text
  Deploy steps: run database migrations, build production Docker image, push container to registry, deploy Kubernetes helm chart, run health check suite.
  ```
* **🗣️ Spoken Audio**: *"convert this into a markdown checklist"*
* **✅ Expected Output**:
  ```markdown
  - [ ] Run database migrations
  - [ ] Build production Docker image
  - [ ] Push container to registry
  - [ ] Deploy Kubernetes Helm chart
  - [ ] Run health check suite
  ```
* **Checklist**:
  - [ ] Clean markdown task checklist formatted.

---

## Module 5: 🗣️ Verbal Self-Correction & Backtracking Engine

---

### Test 5.1: Multi-Step Date, Time & Location Correction
* **Setup**: Focus empty text area.
* **🗣️ Spoken Audio**:
  > *"Let's schedule the architecture review for Monday at 10am... actually no, Monday is a holiday, let's do Wednesday at 3pm in Conference Room 2... wait Room 1 because Room 2 is booked."*
* **✅ Expected Output**:
  ```text
  Schedule the architecture review for Wednesday at 3:00 PM in Conference Room 1.
  ```
* **Checklist**:
  - [ ] Discarded plans (Monday 10am, Room 2) completely erased.
  - [ ] Only final chosen parameters present.

---

### Test 5.2: Technical Decision Backtracking
* **Setup**: Focus code editor.
* **🗣️ Spoken Audio**:
  > *"We should fetch user records using synchronous REST calls... wait no, that will block the event loop, let's use async GraphQL queries with batching."*
* **✅ Expected Output**:
  ```text
  Fetch user records using async GraphQL queries with batching to avoid blocking the event loop.
  ```
* **Checklist**:
  - [ ] Discarded synchronous REST proposal stripped.
  - [ ] Async GraphQL directive preserved with rationale.

---

## Module 6: 🧹 Emotion Stripping, Filler Removal & Hallucination Defense

---

### Test 6.1: Frustration Stripping
* **Setup**: Focus empty text field.
* **🗣️ Spoken Audio**:
  > *"Ugh why is webpack config always so frustrating, I hate this build tool, anyway, add the bundle analyzer plugin to webpack production config."*
* **✅ Expected Output**:
  ```text
  Add the bundle analyzer plugin to the Webpack production config.
  ```
* **Checklist**:
  - [ ] Emotional rant stripped.
  - [ ] Technical directive retained cleanly.

---

### Test 6.2: Heavy Filler & Stutter Removal
* **Setup**: Focus empty text field.
* **🗣️ Spoken Audio**:
  > *"Um, like, so yeah, basically, you know, we should, uh, we should update our dependencies to the latest patch version."*
* **✅ Expected Output**:
  ```text
  We should update our dependencies to the latest patch version.
  ```
* **Checklist**:
  - [ ] All fillers (*"um", "like", "you know", "basically", "so yeah", "uh"*) and stutters removed.

---

### Test 6.3: Whisper Hallucination Defense (Silence Filter)
* **Setup**: Trigger recording and remain completely silent for 3 seconds. Finish recording.
* **Expected Outcome**:
  - Displays friendly notification: `🔇 No audio detected. Left input field blank.`
  - Does **NOT** paste hallucinated phrases like `"Thank you for watching"`, `"Subtitles by..."`, or `"Amara.org"`.
* **Checklist**:
  - [ ] 0 characters injected into the active window.

---

## Module 7: 💻 Developer Mode & Spoken Prompt Expansion Engine

---

### Test 7.1: Spoken Word Count Target (~50 Words)
* **Setup**: Set System Prompt to **Developer & Technical Specification**.
* **🗣️ Spoken Audio**:
  > *"Create a Redis caching layer for user session tokens make it 50 words"*
* **✅ Expected Output (approx. 50 words)**:
  ```text
  Implement a Redis caching layer to store user session tokens with a configurable TTL of 24 hours. Connect using a connection pool, serialize session payloads to JSON, handle cache misses by falling back to PostgreSQL, and implement atomic token revocation upon user logout or password reset.
  ```
* **Checklist**:
  - [ ] Trigger command `"make it 50 words"` is **NOT** in the output.
  - [ ] High-quality developer prompt generated matching ~50 words.

---

### Test 7.2: Spoken Prompt Enhancement Directive
* **🗣️ Spoken Audio**:
  > *"Write a Python script to scrape product prices enhance this prompt to more words"*
* **✅ Expected Output**:
  ```text
  Develop a Python web scraping script using `BeautifulSoup` and `httpx` with async support to extract product titles, prices, and availability from e-commerce listings. Implement user-agent rotation, rate limiting with exponential backoff, robust HTML parsing error handling, and export the structured results to a CSV file.
  ```
* **Checklist**:
  - [ ] Trigger `"enhance this prompt to more words"` stripped.
  - [ ] Expanded with libraries, async support, rate limiting, and export structure.

---

## Module 8: 🎯 App-Aware Context Detection

---

### Test 8.1: Inside Code Editor (VS Code / Cursor)
* **Target App**: VS Code (active file `controller.ts`).
* **🗣️ Spoken Audio**: *"create a function validate auth token that returns boolean"*
* **✅ Expected Output**:
  ```text
  Create a function `validateAuthToken` that returns a `boolean`.
  ```
* **Checklist**:
  - [ ] Code variables formatted in `camelCase` and wrapped in backticks.

---

### Test 8.2: Inside Terminal (Windows Terminal / PowerShell)
* **Target App**: Windows Terminal / PowerShell.
* **🗣️ Spoken Audio**: *"docker compose up with build flag and detached mode"*
* **✅ Expected Output**:
  ```text
  docker compose up --build -d
  ```
* **Checklist**:
  - [ ] Spoken words mapped to standard CLI flags (`--build`, `-d`).

---

### Test 8.3: Inside Email (Gmail / Outlook)
* **Target App**: Gmail Compose window.
* **🗣️ Spoken Audio**: *"hi john please find attached the revised contract let me know if you have any questions best ajinkya"*
* **✅ Expected Output**:
  ```text
  Hi John,

  Please find attached the revised contract. Let me know if you have any questions.

  Best,
  Ajinkya
  ```
* **Checklist**:
  - [ ] Formatted into proper email paragraphs with greeting and sign-off.

---

## Module 9: 📚 Custom Vocabulary & Phonetic Dictionary

---

### Test 9.1: Brand Name Normalization (Rusper)
* **🗣️ Spoken Audio**: *"I am dictating using raspur and rustper works great."*
* **✅ Expected Output**:
  ```text
  I am dictating using Rusper and Rusper works great.
  ```
* **Checklist**:
  - [ ] Always spelled strictly as **Rusper**.

---

### Test 9.2: Technical Acronyms (`kubectl`, `CI/CD`, `gRPC`, `OAuth2`)
* **🗣️ Spoken Audio**: *"We deployed kube control with g r p c and configured o auth two authentication."*
* **✅ Expected Output**:
  ```text
  We deployed kubectl with gRPC and configured OAuth2 authentication.
  ```
* **Checklist**:
  - [ ] Exact casing preserved for `kubectl`, `gRPC`, `OAuth2`.

---

## Module 10: 🎮 Operating Modes

---

### Test 10.1: Push-to-Talk Instant Workflow
1. Hold down global hotkey (<kbd>Alt + Space</kbd> / <kbd>ScrollLock</kbd>).
2. Speak: *"Testing instant voice capture."*
3. Release hotkey.
4. **Result**: Text is typed directly into active cursor position with zero clicks.
* **Checklist**:
  - [ ] Auto-pastes on key release.
  - [ ] Capsule dismisses automatically.

---

### Test 10.2: Interactive Review Keyboard Workflow
1. Tap global hotkey once. Speak: *"Testing review workflow."*
2. Press <kbd>Enter</kbd> -> Transcribes and opens review card.
3. Press <kbd>R</kbd> -> Re-records speech.
4. Speak: *"Updated review text."* Hit <kbd>Enter</kbd>.
5. Hit <kbd>Enter</kbd> again -> Injects `"Updated review text."` into document.
* **Checklist**:
  - [ ] Keyboard navigation (<kbd>Enter</kbd>, <kbd>R</kbd>, <kbd>Esc</kbd>) functions 100% reliably.

---

## Module 11: 🛡️ Edge Cases, Timeouts, Silence & Safeguards

---

### Test 11.1: 15-Second Continuous Silence Auto-Pause
* **Setup**: Start recording in Interactive Review mode and leave microphone untouched in silence.
* **Expected Outcome**:
  - After 15 seconds, recording stops automatically and displays a warning toast.
* **Checklist**:
  - [ ] Prevents runaway recording sessions.

---

### Test 11.2: 60-Second Maximum Recording Limit
* **Setup**: Start recording and continuously speak for 60 seconds.
* **Expected Outcome**:
  - At the 60-second mark, recording auto-finalizes and processes the speech block cleanly.
* **Checklist**:
  - [ ] Enforces 60-second safety cap.

---

### Test 11.3: Instant 1-Keystroke Undo (<kbd>Ctrl + Z</kbd>)
* **Setup**: Dictate a paragraph into Notepad or VS Code.
* **Action**: Press <kbd>Ctrl + Z</kbd>.
* **Expected Outcome**:
  - The entire injected paragraph is removed in one single undo step.
* **Checklist**:
  - [ ] Atomic clipboard injection allows clean single-step undo.

---

## Module 12: 🔬 Dashboard Diagnostics, Mic Testing & Verification Lab

---

### Test 12.1: Live Microphone VU Meter & 60-Second Test Limit
* **Setup**: Open Dashboard -> Audio Devices tab -> Click **Test Microphone**.
* **Action**: Speak into microphone.
* **Expected Outcome**:
  - Dynamic green-yellow-red VU meter reflects live input levels.
  - Test automatically terminates after 60 seconds with a completion toast.
* **Checklist**:
  - [ ] Live volume levels animate smoothly.
  - [ ] Auto-stops at 60 seconds without hanging audio threads.

---

### Test 12.2: Automated Smart Edit Transformation Lab
* **Setup**: In Dashboard -> Smart Edit Lab tab.
* **Action**: Click **Run AI Transformation Test**.
* **Expected Outcome**:
  - Sends base text + instruction to Groq LLM fallback chain.
  - Displays original text, instruction, refined output, latency (~400-800ms), and model used (`openai/gpt-oss-120b`).
* **Checklist**:
  - [ ] Transformation completes in under 1.5s with clean output.

---

### Test 12.3: Built-in 8-Test Verification Suite
* **Setup**: In Dashboard -> Smart Edit Lab tab -> Click **Run Full Verification Suite (8 Tests)**.
* **Expected Outcome**:
  - Automatically executes all 8 core test scenarios (Shorten, Expand, Formalize, Bullets, Code Formatting, Spanish Translation, French Translation, Markdown Conversion).
  - Reports `8 / 8 Passed` with execution metrics for each test.
* **Checklist**:
  - [ ] All 8 automated test cases report PASS.

---

## 🏁 Master Quality Assurance Scorecard

| Module # | Feature Area | Test Cases | Target Component | Status |
| :---: | :--- | :--- | :--- | :---: |
| **1** | **Hotkey & Focus** | Tests 1.1 – 1.3 | Win32 Menu Suppression & Clipboard Integrity | ⬜ PASS / ⬜ FAIL |
| **2** | **Workflow Switch** | Tests 2.1 – 2.2 | Selection-based Auto Mode Detection | ⬜ PASS / ⬜ FAIL |
| **3** | **HUD & Loader** | Tests 3.1 – 3.3 | Pop-up Design, Universal `Transcribing...`, Placement | ⬜ PASS / ⬜ FAIL |
| **4** | **Voice Smart Edit** | Tests 4.1 – 4.5 | Shorten, Expand, Tone Shift, Translate, Bullets | ⬜ PASS / ⬜ FAIL |
| **5** | **Self-Correction** | Tests 5.1 – 5.2 | Verbal Backtracking & Entity Revisions | ⬜ PASS / ⬜ FAIL |
| **6** | **Emotion & Filters** | Tests 6.1 – 6.3 | Frustration Stripping, Fillers, Silence Filter | ⬜ PASS / ⬜ FAIL |
| **7** | **Prompt Expansion** | Tests 7.1 – 7.2 | Spoken Length (~50w) & Enhanced Specs | ⬜ PASS / ⬜ FAIL |
| **8** | **App Context** | Tests 8.1 – 8.3 | IDE Code Syntax, Terminal CLI Flags, Email | ⬜ PASS / ⬜ FAIL |
| **9** | **Vocabulary** | Tests 9.1 – 9.2 | Brand 'Rusper', Acronyms (`kubectl`, `OAuth2`) | ⬜ PASS / ⬜ FAIL |
| **10** | **Operating Modes** | Tests 10.1 – 10.2 | Push-to-Talk Auto-Paste & Interactive Keyboard Nav | ⬜ PASS / ⬜ FAIL |
| **11** | **Edge Safeguards** | Tests 11.1 – 11.3 | 15s Silence Pause, 60s Max Limit, 1-Click Undo | ⬜ PASS / ⬜ FAIL |
| **12** | **Diagnostics Lab** | Tests 12.1 – 12.3 | Live Mic VU Meter, AI Test Lab, 8-Test Suite | ⬜ PASS / ⬜ FAIL |

---

*🚀 Rusper Verification Master Suite (`test2.md`) generated successfully.*
