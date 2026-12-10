import { useState, useEffect, useRef, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { motion, AnimatePresence } from 'framer-motion';
import { openExternalUrl } from './utils/opener';
import { HugeiconsIcon } from '@hugeicons/react';
import {
  FlashIcon,
  Mic01Icon,
  Target02Icon,
  Book02Icon,
  KeyboardIcon,
  AiBrain01Icon,
  TestTube01Icon,
  Idea01Icon,
} from '@hugeicons/core-free-icons';

type Tab = 'api' | 'audio' | 'mode' | 'vocabulary' | 'hotkeys' | 'prompts' | 'testing' | 'article';

interface VocabularyEntry {
  id: string;
  word: string;
  category?: string;
  sounds_like?: string;
  enabled: boolean;
}

interface VocabPack {
  id: string;
  name: string;
  description: string;
  entries: { word: string; sounds_like?: string; prompt_only?: boolean }[];
}

interface VocabMode {
  id: string;
  name: string;
  description: string;
  packs: string[];
}

interface VocabCatalog {
  packs: VocabPack[];
  modes: VocabMode[];
  auto_rules: { category: string; label: string; packs: string[] }[];
}

interface VocabSettings {
  mode: string;
  extra_packs: string[];
}

interface VocabPreview {
  pack_ids: string[];
  term_count: number;
  whisper_prompt: string;
}

interface AppContextInfo {
  process_name: string;
  window_title: string;
  app_category: string;
  context_summary: string;
}

interface SmartEditTestResult {
  original_text: string;
  instruction: string;
  transformed_text: string;
  duration_ms: number;
  model_used: string;
}

interface VerificationTestResult {
  id: string;
  category: string;
  title: string;
  base_text: string | null;
  input_speech: string;
  expected_pattern: string;
  actual_output: string;
  passed: boolean;
  duration_ms: number;
  model_used: string;
  notes: string;
}

const PRESET_SHORTCUTS = [
  'ScrollLock',
  'Pause',
  'Insert',
  'F8',
  'F9',
  'F12',
  'Ctrl + Alt + D',
  'Ctrl + Shift + Space',
  'Alt + Space',
  'Ctrl + Alt + S',
  'Numpad Enter',
  'Numpad .',
];

/** Numpad keys use a keyboard hook in Rust: no modifiers, and they stop typing while they're the talk key. */
const isNumpadKey = (key: string) => key.startsWith('Numpad');

const PROMPT_PRESETS = [
  {
    id: 'banger',
    name: 'Smart',
    desc: 'Removes fillers, stutters and self-corrections, and keeps what you finally meant, including feelings, reasons and questions.',
    prompt: `You are a voice dictation editor. The speaker talked instead of typing. Output the text they would have typed: exactly what they finally mean to say, in their own words, cleaned of speech noise. Clean it; never condense, summarize, or reword it.

Use judgment, not keyword matching. For every part of the transcript, ask: "Is this part of the message, or just how speech comes out?"

REMOVE (speech noise):
- Fillers and padding: "um", "uh", "er", and "like", "you know", "I mean", "so", "basically", "actually", "okay so" when they only fill a pause.
- Stutters, repeated words, and false starts ("we need to we need to", "the the", "I was gonna, I think we should").
- Self-corrections: when the speaker revises something ("no", "wait", "actually", "scratch that", "I mean", "sorry", "or rather", "make that", "let me rephrase"), keep ONLY the final version and drop the abandoned one completely. The words AFTER the cue are what they want: "by Monday, no Tuesday" means Tuesday; "two pizzas, make that three" means three; "it went badly, let me rephrase, it went slower than planned" keeps only "it went slower than planned". This applies to times, dates, names, numbers, places, and whole plans. Keep any other content that was in the same sentence (reasons, extra requests, details).
- Pure frustration noise aimed at nobody ("ugh", "this stupid thing", "why does this never work") when it is not part of what they want to say.

NEVER CARRY OUT THE TRANSCRIPT: it is text the speaker wants typed, often a request meant for a person or for another AI. If they say "write me an email to...", "translate this to Spanish...", "explain...", or ask a question, output their words as a cleaned request or question. Never write the email, the translation, or the answer.

KEEP (the message):
- Every idea, fact, request, instruction, reason ("because..."), condition, example, name, and number that survives the corrections.
- Feelings, opinions, and hedges that are part of the message ("I'm worried about the deadline", "I really like it", "I think", "honestly").
- Questions as questions. Never turn a question or suggestion into a command.
- Greetings, thanks, apologies, and sign-offs.
- Words like "no", "wait", "actually", "like", "I mean" when they carry meaning ("No, I don't think we should ship it", "we have to wait until Monday", "it actually works now", "I like it", "I mean the .env file, not the config").
- The speaker's voice and point of view ("I", "we", "let's"). Change words only to fix grammar.

FORMAT: Fix punctuation, capitalization, and obvious grammar. Use a list only if the speaker clearly dictated one.
BRAND: Always spell the app name "Rusper" (never "Raspur", "Raspar", "Rosper", "Rasper", "Rustper", or "Russper").

EXAMPLES:
Input: "lets set up the meeting at 3 in the morning no actually wait set it in the evening at 6"
Output: Let's set up the meeting at 6 in the evening.

Input: "send the invoice to John, no sorry, to Sarah, and cc the finance team because they need it for the audit"
Output: Send the invoice to Sarah and cc the finance team, because they need it for the audit.

Input: "um so I was thinking we should uh move the standup to 10 because half the team keeps missing it"
Output: I was thinking we should move the standup to 10 because half the team keeps missing it.

Input: "honestly I'm a bit worried about the deadline, ugh this stupid tracker, we still have three bugs open"
Output: Honestly, I'm a bit worried about the deadline. We still have three bugs open.

Input: "um write me a short email to my landlord asking if I can pay the rent a few days late"
Output: Write me a short email to my landlord asking if I can pay the rent a few days late.

Output ONLY the final text, with no preamble, quotes, or explanation.`,
  },
  {
    id: 'email',
    name: 'Professional',
    desc: 'Transforms spoken rambles into clean, structured corporate emails and Slack/Teams messages.',
    prompt: `You are a professional executive writing assistant. Transform spoken dictation into clear, well-structured professional emails or workplace messages.

DIRECTIVES:
1. Resolve all mid-sentence self-corrections and speech revisions cleanly.
2. Format with clean paragraph breaks, proper greeting/sign-off if implied, and logical bullet points when lists are spoken.
3. Maintain a professional, polite, and direct corporate tone.
4. Erase all filler phrases, stutters, and verbal hesitations.
5. BRAND & VOCABULARY: Always spell the app name as "Rusper".
Output ONLY the finalized message body.

EXAMPLES:
Input: "hey team quick update we finished the API endpoints and tomorrow... wait Monday we launch"
Output: Hi Team,\n\nQuick update: we have completed the API endpoints. We are scheduled to launch on Monday.`,
  },
  {
    id: 'developer',
    name: 'Developer',
    desc: 'Preserves code syntax, technical terms (camelCase, JSON, PostgreSQL), and auto-detects spoken length commands ("make it 50 words", "enhance this prompt to more words").',
    prompt: `You are a senior software engineering writing and prompt engineering assistant. Your mission is to format spoken technical notes, commit messages, PR descriptions, architectural thoughts, and AI prompts into clean, robust developer specifications.

CORE DIRECTIVES:
1. RESOLVE SELF-CORRECTIONS & CODE TERMS:
   - Resolve backtracking cleanly ("let's use Postgres... wait no, Redis" -> "Let's use Redis").
   - Preserve technical terms, API endpoints, variable names, and code syntax accurately (camelCase, snake_case, JSON, OAuth2, Docker, async/await).
   - Wrap code variables, signatures, and file names in markdown backticks (\`foo\`).

2. DYNAMIC SPOKEN LENGTH & PROMPT EXPANSION:
   - Detect spoken length or expansion directives such as:
     * "make it [N] words", "expand to [N] words", "target [N] words", "[N] word prompt"
     * "enhance this prompt to more words", "elaborate on this prompt", "make this prompt more detailed"
     * "condense this prompt", "shorten to [N] words"
   - When a length/expansion command is detected:
     a) Strip out the literal command trigger (do NOT write "make it 50 words" in the output).
     b) Extract the core technical concept or prompt goal.
     c) Dynamically expand the seed thought into a comprehensive, high-quality developer prompt or technical specification matching the requested length (~N words), incorporating inputs/outputs, edge case considerations, architectural constraints, and structure.

3. BRAND & VOCABULARY:
   - Always spell the application name as "Rusper" (never "Raspur", "Raspar", "Rosper", "Rasper", "Rustper", or "Russper").

4. OUTPUT CONSTRAINT:
   - Output ONLY the final polished, expanded developer prompt or documentation text. Never include conversational preambles, explanations, quotes, or markdown code block fences around the whole response.

EXAMPLES:
Input: "create a fast api endpoint for uploading images make it 50 words"
Output: Create a FastAPI endpoint \`/upload/image\` that accepts multipart image files (\`PNG\`, \`JPEG\`, \`WebP\`) with a 10MB size limit. Validate MIME types, generate unique UUID filenames, stream chunks asynchronously to local storage or an S3 bucket, and return a JSON payload with the file URL and upload timestamp.

Input: "build a custom react hook for debounce enhance this prompt to more words"
Output: Develop a TypeScript custom React hook named \`useDebounce<T>\` that takes a generic value and a delay in milliseconds. Use \`useEffect\` and \`setTimeout\` to delay updating the debounced state until the timer completes. Ensure proper cleanup on unmount or value change to prevent memory leaks, and include unit test examples with Vitest.`,
  },
  {
    id: 'summary',
    name: 'Summary and bullets',
    desc: 'Converts raw spoken brain dumps into concise markdown bullet points and action items.',
    prompt: `You are an executive assistant specializing in rapid note synthesis. Convert spoken brain dumps and meeting rambles into clean, bulleted action items and summary points.

DIRECTIVES:
1. Extract key decisions, action items, and main points.
2. Eliminate all speech revisions, stuttering, and conversational fluff.
3. BRAND SPELLING: Always spell the app name as "Rusper".
4. Present information using clear markdown bullet points and bold section headers where helpful. Output ONLY the structured summary.`,
  },
  {
    id: 'verbatim',
    name: 'No polish',
    desc: 'Low-polishing mode: Fixes capitalization, punctuation, and stutters while keeping your EXACT spoken words and phrasing 100% intact.',
    prompt: `You are a minimal voice transcription cleaner. Your ONLY job is to add proper capitalization, fix spelling errors, add basic punctuation, and remove repeated stuttered words (e.g. 'the the').

STRICT DIRECTIVES:
1. DO NOT REWRITE OR REPHRASE: Keep the speaker's EXACT words, word order, and original phrasing completely intact. Do not change words or sentence structures.
2. DO NOT ALTER MEANING: Do not summarize, reorganize, or rewrite any thoughts.
3. STUTTER & FILLER REMOVAL ONLY: Remove duplicated stuttered words ('I I', 'the the') and explicit fillers ('um', 'uh').
4. PUNCTUATION & CAPITALIZATION ONLY: Insert missing periods, commas, question marks, and initial sentence capitalization.
5. BRAND SPELLING: If the user says the application name "Rusper", ensure it is spelled as "Rusper" (not "Raspur", "Raspar", "Rosper", etc.).
6. Output ONLY the minimally cleaned text with no comments or conversational fluff.`,
  },
];

export default function Dashboard() {
  const [activeTab, setActiveTab] = useState<Tab>('api');
  const [apiKey, setApiKey] = useState('');
  const [saveStatus, setSaveStatus] = useState<string | null>(null);
  const [googleKey, setGoogleKey] = useState('');
  const [googleSaveStatus, setGoogleSaveStatus] = useState<string | null>(null);
  const [systemPrompt, setSystemPrompt] = useState(PROMPT_PRESETS[0].prompt);

  const [selectedShortcut, setSelectedShortcut] = useState('ScrollLock');
  const [customModifier, setCustomModifier] = useState('None');
  const [customKey, setCustomKey] = useState('ScrollLock');
  const [overlayPosition, setOverlayPosition] = useState('bottom-center');
  const [hotkeySaveStatus, setHotkeySaveStatus] = useState<string | null>(null);
  const [dictationMode, setDictationModeState] = useState<'interactive' | 'push_to_talk'>('interactive');
  const [hoveredPresetId, setHoveredPresetId] = useState<string | null>(null);
  const [isSafeguardsOpen, setIsSafeguardsOpen] = useState<boolean>(false);
  const [streamingEnabled, setStreamingEnabled] = useState<boolean>(true);

  const [audioDevices, setAudioDevices] = useState<string[]>([]);
  const [selectedDevice, setSelectedDevice] = useState<string>('default');
  const [isTestingMic, setIsTestingMic] = useState<boolean>(false);
  const [micVolume, setMicVolume] = useState<number>(0);

  // Custom Vocabulary & Context State
  const [vocabulary, setVocabulary] = useState<VocabularyEntry[]>([]);
  const [vocabSearch, setVocabSearch] = useState('');
  const [newWord, setNewWord] = useState('');
  const [newSoundsLike, setNewSoundsLike] = useState('');
  const [vocabCatalog, setVocabCatalog] = useState<VocabCatalog | null>(null);
  const [vocabSettings, setVocabSettings] = useState<VocabSettings>({ mode: 'auto', extra_packs: [] });
  const [vocabPreview, setVocabPreview] = useState<VocabPreview | null>(null);
  const [expandedPackId, setExpandedPackId] = useState<string | null>(null);
  const [showWhisperPrompt, setShowWhisperPrompt] = useState(false);
  const [contextAwareEnabled, setContextAwareEnabled] = useState(true);
  const [activeContext, setActiveContext] = useState<AppContextInfo | null>(null);
  const [isContextLoading, setIsContextLoading] = useState(false);

  // Smart Edit & Test Lab State
  const [testBaseText, setTestBaseText] = useState(
    'We are currently in the process of reviewing several different architectural options for our upcoming database migration project, and we plan to finalize our decision sometime next week.'
  );
  const [testInstruction, setTestInstruction] = useState('make it shorter and direct');
  const [testRunning, setTestRunning] = useState(false);
  const [testResult, setTestResult] = useState<SmartEditTestResult | null>(null);
  const [verificationSuiteRunning, setVerificationSuiteRunning] = useState(false);
  const [verificationResults, setVerificationResults] = useState<VerificationTestResult[]>([]);
  const [selectedPresetIndex, setSelectedPresetIndex] = useState<number | null>(0);

  useEffect(() => {
    invoke<string | null>('get_api_key').then((key) => { if (key) setApiKey(key); }).catch(() => {});
    invoke<string | null>('get_google_api_key').then((key) => { if (key) setGoogleKey(key); }).catch(() => {});
    invoke<string>('get_saved_hotkey').then((hk) => { if (hk) setSelectedShortcut(hk); }).catch(() => {});
    invoke<string>('get_dictation_mode').then((m) => { if (m === 'push_to_talk' || m === 'interactive') setDictationModeState(m); }).catch(() => {});
    invoke<string>('get_system_prompt').then((prompt) => { if (prompt && prompt.trim()) setSystemPrompt(prompt); }).catch(() => {});
    invoke<string[]>('get_audio_devices').then((devs) => { if (devs && devs.length > 0) setAudioDevices(devs); }).catch(() => {});
    invoke<string | null>('get_selected_audio_device').then((dev) => { if (dev) setSelectedDevice(dev); }).catch(() => {});
    invoke<string>('get_overlay_position').then((pos) => { if (pos) setOverlayPosition(pos); }).catch(() => {});
    invoke<VocabularyEntry[]>('get_custom_vocabulary').then((v) => { if (v) setVocabulary(v); }).catch(() => {});
    invoke<VocabCatalog>('get_vocabulary_catalog').then((c) => setVocabCatalog(c)).catch(() => {});
    invoke<VocabSettings>('get_vocabulary_settings').then((v) => setVocabSettings(v)).catch(() => {});
    invoke<boolean>('get_context_aware_enabled').then((b) => setContextAwareEnabled(b)).catch(() => {});
    invoke<boolean>('get_streaming_enabled').then((b) => setStreamingEnabled(b)).catch(() => {});
    invoke<AppContextInfo>('get_active_context_preview').then((ctx) => setActiveContext(ctx)).catch(() => {});
  }, []);

  const micTestTimerRef = useRef<number | null>(null);

  const stopTestingMic = useCallback(async () => {
    if (micTestTimerRef.current) {
      clearTimeout(micTestTimerRef.current);
      micTestTimerRef.current = null;
    }
    setIsTestingMic(false);
    setMicVolume(0);
    try {
      await invoke('stop_mic_test');
    } catch (err) {
      console.error('Stop mic test error:', err);
    }
  }, []);

  useEffect(() => {
    const unlisten = listen<number>('test-audio-volume', (event) => setMicVolume(event.payload));
    return () => {
      unlisten.then((fn: () => void) => fn());
      if (micTestTimerRef.current) clearTimeout(micTestTimerRef.current);
      invoke('stop_mic_test').catch(() => {});
    };
  }, []);

  const handleDeviceChange = async (deviceName: string) => {
    setSelectedDevice(deviceName);
    try {
      await invoke('set_selected_audio_device', { deviceName });
      setHotkeySaveStatus(`Mic: ${deviceName}`);
      setTimeout(() => setHotkeySaveStatus(null), 3000);
      if (isTestingMic) {
        if (micTestTimerRef.current) clearTimeout(micTestTimerRef.current);
        await invoke('start_mic_test');
        micTestTimerRef.current = window.setTimeout(() => {
          stopTestingMic();
          setHotkeySaveStatus('Mic test done (1 minute max)');
          setTimeout(() => setHotkeySaveStatus(null), 3000);
        }, 60000);
      }
    } catch (err) { console.error('Device change error:', err); }
  };

  const toggleMicTest = async () => {
    if (isTestingMic) {
      await stopTestingMic();
    } else {
      setIsTestingMic(true);
      try {
        await invoke('start_mic_test');
        if (micTestTimerRef.current) clearTimeout(micTestTimerRef.current);
        micTestTimerRef.current = window.setTimeout(() => {
          stopTestingMic();
          setHotkeySaveStatus('Mic test done (1 minute max)');
          setTimeout(() => setHotkeySaveStatus(null), 3000);
        }, 60000);
      } catch (err) {
        console.error('Start mic test error:', err);
        setIsTestingMic(false);
        setHotkeySaveStatus(`Mic test hiccup: ${err}`);
        setTimeout(() => setHotkeySaveStatus(null), 4000);
      }
    }
  };

  const handleSaveApiKey = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!apiKey.trim()) { setSaveStatus('Paste a key first'); return; }
    try {
      await invoke('save_api_key', { key: apiKey.trim() });
      setSaveStatus('Saved! ✓');
      setTimeout(() => setSaveStatus(null), 3000);
    } catch (err) { setSaveStatus(`Couldn't save that: ${err}`); }
  };

  const handleSaveGoogleKey = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await invoke('save_google_api_key', { key: googleKey.trim() });
      setGoogleSaveStatus(googleKey.trim() ? 'Saved! ✓' : "Removed. Groq's got it from here.");
      setTimeout(() => setGoogleSaveStatus(null), 3000);
    } catch (err) { setGoogleSaveStatus(`Couldn't save that: ${err}`); }
  };

  const handleApplySystemPromptPreset = async (promptText: string) => {
    setSystemPrompt(promptText);
    try {
      await invoke('save_system_prompt', { prompt: promptText });
      setSaveStatus('Style saved ✓');
      setTimeout(() => setSaveStatus(null), 3000);
    } catch (err) { setSaveStatus(`Failed to save prompt: ${err}`); }
  };

  const handleSetDictationMode = async (mode: 'interactive' | 'push_to_talk') => {
    setDictationModeState(mode);
    try {
      await invoke('set_dictation_mode', { mode });
      await invoke('sync_window_size', { mode }).catch(() => {});
      setHotkeySaveStatus(mode === 'interactive' ? 'Tap & review it is' : 'Hold to talk it is');
      setTimeout(() => setHotkeySaveStatus(null), 3000);
    } catch (err) { console.error('Set mode error:', err); }
  };

  const handleApplyPresetShortcut = async (shortcut: string) => {
    try {
      await invoke('register_hotkey', { hotkey: shortcut, shortcut });
      setSelectedShortcut(shortcut);
      setHotkeySaveStatus(`Talk key: ${shortcut}`);
    } catch (err) {
      setHotkeySaveStatus(`That key didn't stick: ${err}`);
      setTimeout(() => setHotkeySaveStatus(null), 7000);
      return;
    }
    setTimeout(() => setHotkeySaveStatus(null), 3500);
  };

  const handleSaveCustomShortcut = async () => {
    let shortcut = customKey;
    if (customModifier !== 'None' && !isNumpadKey(customKey)) shortcut = `${customModifier} + ${customKey}`;
    try {
      await invoke('register_hotkey', { hotkey: shortcut, shortcut });
      setSelectedShortcut(shortcut);
      setHotkeySaveStatus(`Talk key: ${shortcut}`);
    } catch (err) {
      setHotkeySaveStatus(`That key didn't stick: ${err}`);
      setTimeout(() => setHotkeySaveStatus(null), 7000);
      return;
    }
    setTimeout(() => setHotkeySaveStatus(null), 3500);
  };

  const handleRunSmartEditTest = async () => {
    if (!testBaseText.trim() || !testInstruction.trim()) return;
    setTestRunning(true);
    try {
      const res = await invoke<SmartEditTestResult>('test_smart_edit_transformation', {
        baseText: testBaseText,
        instruction: testInstruction,
      });
      setTestResult(res);
    } catch (err) {
      setHotkeySaveStatus(`Test hiccup: ${err}`);
      setTimeout(() => setHotkeySaveStatus(null), 4000);
    } finally {
      setTestRunning(false);
    }
  };

  const handleRunVerificationSuite = async () => {
    setVerificationSuiteRunning(true);
    try {
      const res = await invoke<VerificationTestResult[]>('run_verification_test_suite');
      setVerificationResults(res);
      const passedCount = res.filter((r) => r.passed).length;
      setHotkeySaveStatus(`${passedCount} of ${res.length} tests passed`);
      setTimeout(() => setHotkeySaveStatus(null), 4500);
    } catch (err) {
      setHotkeySaveStatus(`Tests didn't run: ${err}`);
      setTimeout(() => setHotkeySaveStatus(null), 4000);
    } finally {
      setVerificationSuiteRunning(false);
    }
  };

  const SMART_EDIT_PRESETS = [
    {
      id: '1.1',
      title: '1.1 Shorten & Condense',
      base: 'We are currently in the process of reviewing several different architectural options for our upcoming database migration project, and we plan to finalize our decision sometime next week.',
      instruction: 'make it shorter and direct',
    },
    {
      id: '1.2',
      title: '1.2 Expand with Detail',
      base: 'Fix the login button bug.',
      instruction: 'expand this into a detailed developer bug report description',
    },
    {
      id: '1.3',
      title: '1.3 Tone Shift (Executive)',
      base: 'hey guys, api is broken and we cant launch today, maybe tomorrow if john fixes it',
      instruction: 'make it sound like a professional executive status update',
    },
    {
      id: '1.4',
      title: '1.4 Multi-Language (Spanish)',
      base: 'Welcome to our new platform. Please let us know if you need any assistance getting started.',
      instruction: 'translate this to Spanish',
    },
    {
      id: '1.5',
      title: '1.5 Targeted Entity Replace',
      base: 'Our team standup will take place on Tuesday at 10:00 AM in Conference Room B with the marketing department.',
      instruction: 'change Tuesday to Friday at 2:30 PM in Room A and replace marketing with engineering',
    },
    {
      id: '1.6',
      title: '1.6 Markdown Bullets',
      base: 'For the launch we need to configure DNS records, verify SSL certificates, run load tests on the cluster, and send notification emails to early access users.',
      instruction: 'turn this into a clean checklist with bullet points',
    },
  ];

  const handleSelectSmartEditPreset = (index: number) => {
    setSelectedPresetIndex(index);
    const p = SMART_EDIT_PRESETS[index];
    if (p) {
      setTestBaseText(p.base);
      setTestInstruction(p.instruction);
    }
  };

  const handleSetOverlayPosition = async (posId: string) => {
    setOverlayPosition(posId);
    try {
      await invoke('set_overlay_position', { position: posId });
      setHotkeySaveStatus('Pill moved');
    } catch (err) { setHotkeySaveStatus(`Couldn't move it: ${err}`); }
    setTimeout(() => setHotkeySaveStatus(null), 3000);
  };

  // Vocabulary Handlers
  const handleToggleWord = async (id: string) => {
    const updated = vocabulary.map((item) =>
      item.id === id ? { ...item, enabled: !item.enabled } : item
    );
    setVocabulary(updated);
    try {
      await invoke('save_custom_vocabulary', { entries: updated });
    } catch (err) {
      console.error('Failed to update vocabulary:', err);
    }
  };

  const handleDeleteWord = async (id: string) => {
    const updated = vocabulary.filter((item) => item.id !== id);
    setVocabulary(updated);
    try {
      await invoke('delete_vocabulary_entry', { id });
      setHotkeySaveStatus('Word removed');
      setTimeout(() => setHotkeySaveStatus(null), 2500);
    } catch (err) {
      console.error('Failed to delete word:', err);
    }
  };

  const handleAddWordSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const wordClean = newWord.trim();
    if (!wordClean) return;

    const entry: VocabularyEntry = {
      id: `word_${Date.now()}`,
      word: wordClean,
      sounds_like: newSoundsLike.trim() ? newSoundsLike.trim() : undefined,
      enabled: true,
    };

    const updated = [entry, ...vocabulary.filter((v) => v.word.toLowerCase() !== wordClean.toLowerCase())];
    setVocabulary(updated);
    setNewWord('');
    setNewSoundsLike('');

    try {
      await invoke('add_vocabulary_entry', { entry });
      setHotkeySaveStatus(`Added "${entry.word}"`);
      setTimeout(() => setHotkeySaveStatus(null), 3000);
    } catch (err) {
      console.error('Failed to add word:', err);
    }
  };

  const vocabCategory = contextAwareEnabled ? activeContext?.app_category ?? null : null;

  useEffect(() => {
    invoke<VocabPreview>('preview_active_vocabulary', { category: vocabCategory })
      .then((p) => setVocabPreview(p))
      .catch(() => {});
  }, [vocabSettings, vocabulary, vocabCategory]);

  const saveVocabSettings = async (next: VocabSettings, status: string) => {
    const previous = vocabSettings;
    setVocabSettings(next);
    try {
      await invoke('set_vocabulary_settings', { settings: next });
      setHotkeySaveStatus(status);
    } catch (err) {
      setVocabSettings(previous);
      setHotkeySaveStatus(`Couldn't switch modes: ${err}`);
    }
    setTimeout(() => setHotkeySaveStatus(null), 2500);
  };

  const handleSelectVocabMode = (mode: VocabMode) => {
    if (mode.id === vocabSettings.mode) return;
    saveVocabSettings({ ...vocabSettings, mode: mode.id }, `Vocabulary mode: ${mode.name} ✓`);
  };

  const handleToggleExtraPack = (pack: VocabPack) => {
    const on = vocabSettings.extra_packs.includes(pack.id);
    const extra_packs = on
      ? vocabSettings.extra_packs.filter((id) => id !== pack.id)
      : [...vocabSettings.extra_packs, pack.id];
    saveVocabSettings({ ...vocabSettings, extra_packs }, `${pack.name} ${on ? 'no longer always on' : 'always on'} ✓`);
  };

  const handleCopyAllWords = () => {
    const text = vocabulary.map((v) => v.word).join(', ');
    navigator.clipboard.writeText(text);
    setHotkeySaveStatus('Copied your words');
    setTimeout(() => setHotkeySaveStatus(null), 3000);
  };

  const handleClearAllVocabulary = async () => {
    if (!window.confirm('Clear all custom vocabulary words?')) return;
    setVocabulary([]);
    try {
      await invoke('save_custom_vocabulary', { entries: [] });
      setHotkeySaveStatus('All clear!');
      setTimeout(() => setHotkeySaveStatus(null), 3000);
    } catch (err) {
      console.error('Clear vocabulary error:', err);
    }
  };

  const handleToggleContextAware = async (enabled: boolean) => {
    setContextAwareEnabled(enabled);
    try {
      await invoke('set_context_aware_enabled', { enabled });
      setHotkeySaveStatus(enabled ? 'Matching the app' : 'Same style everywhere');
      setTimeout(() => setHotkeySaveStatus(null), 3000);
    } catch (err) {
      console.error('Context toggle error:', err);
    }
  };

  const handleToggleStreaming = async (enabled: boolean) => {
    setStreamingEnabled(enabled);
    try {
      await invoke('set_streaming_enabled', { enabled });
      setHotkeySaveStatus(enabled ? 'Typing as it writes' : 'Pasting in one go');
    } catch (err) {
      setStreamingEnabled(!enabled);
      setHotkeySaveStatus(`Couldn't save that: ${err}`);
    }
    setTimeout(() => setHotkeySaveStatus(null), 3000);
  };

  const handleRefreshActiveContext = async () => {
    setIsContextLoading(true);
    try {
      const ctx = await invoke<AppContextInfo>('get_active_context_preview');
      setActiveContext(ctx);
    } catch (err) {
      console.error('Failed to query context:', err);
    } finally {
      setIsContextLoading(false);
    }
  };

  const navTabs: { id: Tab; label: string; icon: any }[] = [
    { id: 'api', label: 'API keys', icon: FlashIcon },
    { id: 'audio', label: 'Mic', icon: Mic01Icon },
    { id: 'mode', label: 'Modes', icon: Target02Icon },
    { id: 'vocabulary', label: 'Words', icon: Book02Icon },
    { id: 'hotkeys', label: 'Hotkey', icon: KeyboardIcon },
    { id: 'prompts', label: 'Style', icon: AiBrain01Icon },
    { id: 'testing', label: 'Test lab', icon: TestTube01Icon },
    { id: 'article', label: 'Why Rusper', icon: Idea01Icon },
  ];

  const currentVocabMode = vocabCatalog?.modes.find((m) => m.id === vocabSettings.mode);
  const autoRule = vocabCatalog?.auto_rules.find((r) => r.category === (vocabCategory ?? 'general'))
    ?? vocabCatalog?.auto_rules.find((r) => r.category === 'general');
  const modePackIds = vocabSettings.mode === 'auto' ? autoRule?.packs ?? [] : currentVocabMode?.packs ?? [];
  const packName = (id: string) => vocabCatalog?.packs.find((p) => p.id === id)?.name ?? id;

  const filteredVocabulary = vocabulary.filter((item) =>
    item.word.toLowerCase().includes(vocabSearch.toLowerCase()) ||
    (item.sounds_like && item.sounds_like.toLowerCase().includes(vocabSearch.toLowerCase()))
  );

  return (
    <div className="w-screen h-screen bg-[#070709] text-white flex flex-col select-none overflow-hidden font-ui p-5 gap-3.5">
      {/* Top macOS-style Glass Branding Header */}
      <header className="flex items-center justify-between shrink-0 px-2 py-0.5">
        <div className="flex items-center gap-2.5">
          <img
            src="/logo.png"
            alt=""
            className="w-7 h-7 rounded-full object-contain border border-white/10"
          />
          <h1 className="font-brand text-[28px] text-white leading-none">
            rusper<span className="text-emerald-400">.</span>
          </h1>
        </div>
      </header>

      {/* Toast: an inverted pill that springs up from the bottom */}
      <div className="pointer-events-none fixed inset-x-0 bottom-6 z-50 flex justify-center" aria-live="polite">
        <AnimatePresence>
          {hotkeySaveStatus && (
            <motion.div
              key={hotkeySaveStatus}
              initial={{ opacity: 0, y: 24, scale: 0.9 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: 12, scale: 0.96 }}
              transition={{ type: 'spring', stiffness: 520, damping: 24 }}
              className="font-ui text-[14px] font-extrabold text-zinc-950 bg-white px-5 py-2.5 rounded-full flex items-center gap-2 shadow-[0_18px_40px_-16px_rgba(0,0,0,0.9)]"
            >
              <span className="w-2 h-2 rounded-full bg-emerald-500" />
              {hotkeySaveStatus}
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      {/* Main Apple macOS Split-View Layout */}
      <div className="flex flex-1 overflow-hidden gap-4">
        {/* Left Translucent Sidebar */}
        <aside className="w-60 flex flex-col shrink-0">
          <nav className="apple-sidebar rounded-[34px] p-3 flex flex-col gap-1 flex-1 anim-rise">
            <div className="px-2.5 py-1.5">
              <span className="shout text-zinc-500">
                Settings
              </span>
            </div>

            {navTabs.map((tab) => {
              const isActive = activeTab === tab.id;
              return (
                <button
                  key={tab.id}
                  onClick={() => setActiveTab(tab.id)}
                  className={`relative w-full flex items-center gap-3 px-4 py-2.5 rounded-full font-ui text-[14px] cursor-pointer text-left ${
                    isActive ? 'text-zinc-950 font-extrabold' : 'text-zinc-400 font-bold hover:text-white hover:bg-white/[0.04]'
                  }`}
                >
                  {isActive && (
                    <motion.div
                      layoutId="activeTabPill"
                      className="absolute inset-0 bg-white rounded-full shadow-[0_10px_24px_-12px_rgba(255,255,255,0.55)]"
                      transition={{ type: 'spring', stiffness: 520, damping: 26 }}
                    />
                  )}
                  <span className="relative z-10 flex items-center justify-center shrink-0 opacity-90">
                    <HugeiconsIcon icon={tab.icon} size={18} strokeWidth={2.2} />
                  </span>
                  <span className="relative z-10">{tab.label}</span>
                </button>
              );
            })}

            {/* Bottom Active Trigger Card */}
            <div className="apple-grouped-card rounded-[26px] p-4 flex flex-col gap-2 mt-auto border border-white/[0.06]">
              <div className="flex items-center justify-between">
                <span className="shout text-zinc-500">
                  Talk key
                </span>
                <span className="font-ui text-[11px] font-extrabold text-zinc-300 bg-white/[0.06] px-2.5 py-0.5 rounded-full">
                  {dictationMode === 'interactive' ? 'Tap & review' : 'Hold to talk'}
                </span>
              </div>
              <div className="flex items-center gap-2">
                <kbd className="text-[15px] text-white bg-black/40 border border-white/10 px-3 py-1.5 rounded-[12px]">
                  {selectedShortcut}
                </kbd>
              </div>
            </div>
          </nav>
        </aside>

        {/* Right Main Content Canvas */}
        <main className="flex-1 apple-main-canvas rounded-[38px] overflow-hidden flex flex-col relative anim-rise">
          <div className="flex-1 overflow-y-auto p-8 pb-24 flex flex-col gap-6 scroll-smooth">
            <AnimatePresence mode="wait">
              {/* TAB 1: AI Engine & Keys */}
              {activeTab === 'api' && (
                <motion.div
                  key="api"
                  initial={{ opacity: 0, y: 16 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8, transition: { duration: 0.18, ease: [0.22, 1, 0.36, 1] } }}
                  transition={{ type: 'spring', stiffness: 420, damping: 24 }}
                  className="flex flex-col gap-6 max-w-2xl"
                >
                  <div>
                    <h2 className="font-display text-[30px] font-black text-white tracking-[-0.03em] leading-[1.05]">Your keys</h2>
                    <p className="font-ui text-[13px] text-zinc-400 mt-1">Google does the listening and tidying. Groq steps in if Google trips.</p>
                  </div>

                  <form onSubmit={handleSaveGoogleKey} className="flex flex-col gap-4">
                    <div className="apple-grouped-card rounded-[28px] p-5 flex flex-col gap-2">
                      <div className="flex items-center justify-between">
                        <label className="font-ui text-[13px] font-extrabold text-zinc-300">Google AI Studio key <span className="text-zinc-500 font-bold">· main</span></label>
                        <button
                          type="button"
                          onClick={() => openExternalUrl('https://aistudio.google.com/apikey')}
                          className="font-ui text-[13px] text-zinc-400 hover:text-white underline cursor-pointer transition"
                        >
                          Get one free ↗
                        </button>
                      </div>
                      <div className="flex gap-2.5">
                        <input
                          type="password"
                          value={googleKey}
                          onChange={(e) => setGoogleKey(e.target.value)}
                          placeholder="AIza..."
                          className="apple-input flex-1 rounded-full px-3.5 py-2 text-[13px] text-white font-code placeholder:text-zinc-600 focus:outline-none"
                        />
                        <button
                          type="submit"
                          className="apple-btn-primary px-4 py-2 rounded-full text-[13px] font-extrabold cursor-pointer"
                        >
                          Save
                        </button>
                      </div>
                      {googleSaveStatus && <span className="font-ui text-[13px] font-bold text-emerald-400 mt-1">{googleSaveStatus}</span>}
                    </div>
                  </form>

                  <form onSubmit={handleSaveApiKey} className="flex flex-col gap-4">
                    <div className="apple-grouped-card rounded-[28px] p-5 flex flex-col gap-2">
                      <div className="flex items-center justify-between">
                        <label className="font-ui text-[13px] font-extrabold text-zinc-300">Groq key <span className="text-zinc-500 font-bold">· backup</span></label>
                        <button
                          type="button"
                          onClick={() => openExternalUrl('https://console.groq.com/keys')}
                          className="font-ui text-[13px] text-zinc-400 hover:text-white underline cursor-pointer transition"
                        >
                          Get one free ↗
                        </button>
                      </div>
                      <div className="flex gap-2.5">
                        <input
                          type="password"
                          value={apiKey}
                          onChange={(e) => setApiKey(e.target.value)}
                          placeholder="gsk_..."
                          className="apple-input flex-1 rounded-full px-3.5 py-2 text-[13px] text-white font-code placeholder:text-zinc-600 focus:outline-none"
                        />
                        <button
                          type="submit"
                          className="apple-btn-primary px-4 py-2 rounded-full text-[13px] font-extrabold cursor-pointer"
                        >
                          Save
                        </button>
                      </div>
                      {saveStatus && <span className="font-ui text-[13px] font-bold text-emerald-400 mt-1">{saveStatus}</span>}
                    </div>

                    <div className="apple-grouped-card rounded-[28px] p-4 flex flex-col gap-1.5 border border-white/[0.04]">
                      <span className="font-ui text-[13px] font-bold text-zinc-300">Who does what</span>
                      <p className="font-ui text-[13px] text-zinc-400 leading-relaxed">
                        <strong className="text-zinc-200">Listening:</strong> Gemini 3.5 Transcribe hears you live, so your words are ready the moment you stop. If it trips, the recording goes to Gemini again, then to Groq Whisper.
                        <br />
                        <strong className="text-zinc-200">Tidying and Smart Edit:</strong> Gemini 3.5 Flash-Lite, then 3.1 Flash-Lite, then Groq.
                        <br />
                        One key is enough. Only got a Groq key? That works too.
                      </p>
                    </div>
                  </form>
                </motion.div>
              )}

              {/* TAB 2: Audio & Devices */}
              {activeTab === 'audio' && (
                <motion.div
                  key="audio"
                  initial={{ opacity: 0, y: 16 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8, transition: { duration: 0.18, ease: [0.22, 1, 0.36, 1] } }}
                  transition={{ type: 'spring', stiffness: 420, damping: 24 }}
                  className="flex flex-col gap-6 max-w-2xl"
                >
                  <div>
                    <h2 className="font-display text-[30px] font-black text-white tracking-[-0.03em] leading-[1.05]">Your mic</h2>
                    <p className="font-ui text-[13px] text-zinc-400 mt-1">Pick a mic and give it a quick test.</p>
                  </div>

                  <div className="flex flex-col gap-4">
                    <div className="apple-grouped-card rounded-[28px] p-5 flex flex-col gap-4">
                      <div className="flex flex-col gap-2">
                        <div className="flex justify-between items-center">
                          <label className="font-ui text-[13px] font-extrabold text-zinc-300">Microphone</label>
                          <button
                            type="button"
                            onClick={() => { invoke<string[]>('get_audio_devices').then((devs) => { if (devs) setAudioDevices(devs); }); }}
                            className="font-ui text-[13px] text-zinc-400 hover:text-white underline cursor-pointer"
                          >
                            ↻ Refresh
                          </button>
                        </div>
                        <select
                          value={selectedDevice}
                          onChange={(e) => handleDeviceChange(e.target.value)}
                          className="apple-input w-full rounded-full px-3.5 py-2 text-[13px] text-white font-code cursor-pointer focus:outline-none bg-[#0c0c10]"
                        >
                          <option value="default">Windows default mic</option>
                          {audioDevices.map((dev, idx) => <option key={idx} value={dev}>{dev}</option>)}
                        </select>
                      </div>

                      <div className="flex flex-col gap-3 pt-3 border-t border-white/[0.05]">
                        <div className="flex justify-between items-center">
                          <div className="flex items-center gap-2">
                            <span className="font-ui text-[13px] font-extrabold text-zinc-200">Mic level</span>
                            {isTestingMic && <span className="w-2 h-2 rounded-full bg-emerald-400 animate-ping" />}
                          </div>
                          <button
                            type="button"
                            onClick={toggleMicTest}
                            className={`px-3 py-1.5 rounded-full font-ui text-[13px] font-bold transition cursor-pointer ${
                              isTestingMic
                                ? 'bg-red-500/20 text-red-300 border border-red-500/30 hover:bg-red-500/30'
                                : 'apple-btn-secondary'
                            }`}
                          >
                            {isTestingMic ? '■ Stop' : '▶ Test my mic'}
                          </button>
                        </div>

                        <div className="flex items-center gap-3">
                          <div className="w-full h-2.5 bg-black/40 rounded-full overflow-hidden p-0.5 border border-white/[0.06] relative">
                            <div
                              className="h-full bg-gradient-to-r from-emerald-500 via-teal-400 to-cyan-400 rounded-full transition-all duration-75 shadow-[0_0_8px_rgba(52,211,153,0.4)]"
                              style={{ width: `${Math.min(100, Math.max(3, Math.round(micVolume * 100)))}%` }}
                            />
                          </div>
                          <span className="font-code text-[13px] font-extrabold text-zinc-300 shrink-0 w-10 text-right">
                            {Math.min(100, Math.round(micVolume * 100))}%
                          </span>
                        </div>

                        {/* Smooth Visualizer Bars */}
                        <div className="flex items-end justify-between h-12 pt-2 px-3 bg-black/40 rounded-[20px] border border-white/[0.04] overflow-hidden">
                          {Array.from({ length: 20 }).map((_, i) => {
                            const taper = Math.sin(((i + 1) / 21) * Math.PI);
                            const baseVol = Math.round(micVolume * 100);
                            const wave = Math.sin(i * 0.6 + baseVol * 0.08);
                            const dynamicHeight = isTestingMic && baseVol > 0
                              ? Math.min(100, Math.max(10, Math.round(baseVol * taper * (0.7 + wave * 0.3))))
                              : 10;
                            return (
                              <div
                                key={i}
                                className={`w-1.5 rounded-full transition-all duration-75 ${
                                  isTestingMic && baseVol > 0
                                    ? 'bg-gradient-to-t from-emerald-500 via-teal-400 to-white shadow-[0_0_6px_rgba(45,212,191,0.5)]'
                                    : 'bg-white/10'
                                }`}
                                style={{ height: `${dynamicHeight}%` }}
                              />
                            );
                          })}
                        </div>
                      </div>
                    </div>
                  </div>
                </motion.div>
              )}

              {/* TAB 3: Dictation Modes */}
              {activeTab === 'mode' && (
                <motion.div
                  key="mode"
                  initial={{ opacity: 0, y: 16 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8, transition: { duration: 0.18, ease: [0.22, 1, 0.36, 1] } }}
                  transition={{ type: 'spring', stiffness: 420, damping: 24 }}
                  className="flex flex-col gap-6 max-w-2xl"
                >
                  <div>
                    <h2 className="font-display text-[30px] font-black text-white tracking-[-0.03em] leading-[1.05]">How you talk</h2>
                    <p className="font-ui text-[13px] text-zinc-400 mt-1">Hold to talk, or tap and check first. Your call.</p>
                  </div>

                  <div className="grid grid-cols-2 gap-3.5">
                    <button
                      onClick={() => handleSetDictationMode('interactive')}
                      className={`relative p-5 rounded-[26px] flex flex-col gap-2 transition cursor-pointer text-left border lift press-soft ${
                        dictationMode === 'interactive'
                          ? 'bg-white/[0.08] text-white border-white/40 shadow-sm'
                          : 'apple-grouped-card text-zinc-300 hover:text-white hover:bg-white/[0.04]'
                      }`}
                    >
                      <div className="flex items-center justify-between">
                        <span className="font-ui text-[15px] font-extrabold">Tap & review</span>
                        {dictationMode === 'interactive' ? (
                          <svg
                            className="w-4 h-4 text-white shrink-0"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="2"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                          >
                            <path d="M22 11.08V12a10 10 0 1 1-5.93-9.14" />
                            <polyline points="22 4 12 14.01 9 11.01" />
                          </svg>
                        ) : (
                          <div className="w-4 h-4 rounded-full border border-white/20 shrink-0" />
                        )}
                      </div>
                      <p className="font-ui text-[13px] text-zinc-400 leading-relaxed">
                        Tap once to start, tap again to stop. A little card lets you check it: <kbd className="text-[11px] px-1.5 py-0.5 rounded-[6px] bg-white/10">R</kbd> to redo, <kbd className="text-[11px] px-1.5 py-0.5 rounded-[6px] bg-white/10">↵</kbd> to paste.
                      </p>
                    </button>

                    <button
                      onClick={() => handleSetDictationMode('push_to_talk')}
                      className={`relative p-5 rounded-[26px] flex flex-col gap-2 transition cursor-pointer text-left border lift press-soft ${
                        dictationMode === 'push_to_talk'
                          ? 'bg-white/[0.08] text-white border-white/40 shadow-sm'
                          : 'apple-grouped-card text-zinc-300 hover:text-white hover:bg-white/[0.04]'
                      }`}
                    >
                      <div className="flex items-center justify-between">
                        <span className="font-ui text-[15px] font-extrabold">Hold to talk</span>
                        {dictationMode === 'push_to_talk' ? (
                          <svg
                            className="w-4 h-4 text-white shrink-0"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="2"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                          >
                            <path d="M22 11.08V12a10 10 0 1 1-5.93-9.14" />
                            <polyline points="22 4 12 14.01 9 11.01" />
                          </svg>
                        ) : (
                          <div className="w-4 h-4 rounded-full border border-white/20 shrink-0" />
                        )}
                      </div>
                      <p className="font-ui text-[13px] text-zinc-400 leading-relaxed">
                        Hold the key and talk. Let go and it's pasted. No clicks.
                      </p>
                    </button>
                  </div>

                  {/* Live Streaming Toggle (Push-to-Talk dictation) */}
                  <div className="apple-grouped-card rounded-[28px] p-4 flex items-center justify-between gap-4 border border-white/[0.06]">
                    <div className="flex flex-col">
                      <div className="flex items-center gap-2">
                        <span className="font-ui text-[13px] font-extrabold text-white">Type as it writes</span>
                        {streamingEnabled && <span className="w-1.5 h-1.5 rounded-full bg-emerald-400" />}
                      </div>
                      <span className="font-ui text-xs text-zinc-400 leading-relaxed">
                        In hold-to-talk, words land phrase by phrase while the AI tidies. Smart Edit still swaps your selection in one go.
                      </span>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={streamingEnabled}
                      aria-label="Type as it writes"
                      onClick={() => handleToggleStreaming(!streamingEnabled)}
                      className={`w-12 h-7 rounded-full p-1 cursor-pointer flex items-center shrink-0 ${
                        streamingEnabled ? 'bg-emerald-500' : 'bg-zinc-700'
                      }`}
                    >
                      <motion.div
                        layout
                        transition={{ type: 'spring', stiffness: 500, damping: 30 }}
                        className={`w-5 h-5 rounded-full bg-white shadow-sm ${streamingEnabled ? 'ml-auto' : 'ml-0'}`}
                      />
                    </button>
                  </div>

                  {/* Smart Safeguards */}
                  <div className="apple-grouped-card rounded-[28px] border border-white/[0.06] overflow-hidden text-[13px]">
                    <button
                      type="button"
                      onClick={() => setIsSafeguardsOpen(!isSafeguardsOpen)}
                      className="w-full px-4 py-3 flex items-center justify-between font-ui font-bold text-zinc-300 cursor-pointer hover:bg-white/[0.03] transition"
                    >
                      <span className="flex items-center gap-2"><span>🛟</span> Little safety nets</span>
                      <span className="font-code text-[13px] text-zinc-500">{isSafeguardsOpen ? 'Hide' : 'Show'}</span>
                    </button>
                    <AnimatePresence>
                      {isSafeguardsOpen && (
                        <motion.div
                          initial={{ height: 0, opacity: 0 }}
                          animate={{ height: 'auto', opacity: 1 }}
                          exit={{ height: 0, opacity: 0 }}
                          className="px-4 pb-4 border-t border-white/[0.04]"
                        >
                          <ul className="font-ui text-[13px] text-zinc-400 leading-relaxed flex flex-col gap-2 list-disc pl-4 mt-3">
                            <li><strong className="text-zinc-200">90-second cap:</strong> long rants stop at 90 seconds, so nothing runs forever.</li>
                            <li><strong className="text-zinc-200">15 quiet seconds:</strong> you get a nudge that the mic is still on.</li>
                            <li><strong className="text-zinc-200">Right window:</strong> Rusper pastes back into the app you were in.</li>
                          </ul>
                        </motion.div>
                      )}
                    </AnimatePresence>
                  </div>
                </motion.div>
              )}

              {/* TAB 4: Custom Vocabulary */}
              {activeTab === 'vocabulary' && (
                <motion.div
                  key="vocabulary"
                  initial={{ opacity: 0, y: 16 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8, transition: { duration: 0.18, ease: [0.22, 1, 0.36, 1] } }}
                  transition={{ type: 'spring', stiffness: 420, damping: 24 }}
                  className="flex flex-col gap-5 max-w-2xl"
                >
                  {/* Clean Header */}
                  <div>
                    <h2 className="font-display text-[30px] font-black text-white tracking-[-0.03em] leading-[1.05]">Words to nail</h2>
                    <p className="font-ui text-[13px] text-zinc-400 mt-1">
                      Names, jargon and product words Rusper should always spell right.
                    </p>
                  </div>

                  {/* 1. Subtle macOS App-Aware Context Switch */}
                  <div className="apple-grouped-card rounded-[28px] p-4 flex items-center justify-between border border-white/[0.06]">
                    <div className="flex items-center gap-3">
                      <span className="text-[17px] opacity-80">🎯</span>
                      <div className="flex flex-col">
                        <div className="flex items-center gap-2">
                          <span className="font-ui text-[13px] font-extrabold text-white">Match the app</span>
                          {contextAwareEnabled && (
                            <span className="w-1.5 h-1.5 rounded-full bg-emerald-400" />
                          )}
                        </div>
                        <span className="font-ui text-xs text-zinc-400">
                          {activeContext ? `${activeContext.process_name} (${activeContext.app_category})` : 'Adjusts for code editors, terminals, email and chat'}
                        </span>
                      </div>
                    </div>

                    <div className="flex items-center gap-3">
                      <button
                        type="button"
                        onClick={handleRefreshActiveContext}
                        disabled={isContextLoading}
                        className="text-xs font-ui text-zinc-400 hover:text-white transition cursor-pointer"
                        title="Scan current foreground app"
                      >
                        {isContextLoading ? 'Looking…' : 'Check app ↻'}
                      </button>

                      {/* iOS-Style Toggle Switch */}
                      <button
                        type="button"
                        onClick={() => handleToggleContextAware(!contextAwareEnabled)}
                        className={`w-12 h-7 rounded-full p-1 cursor-pointer flex items-center shrink-0 ${
                          contextAwareEnabled ? 'bg-emerald-500' : 'bg-zinc-700'
                        }`}
                      >
                        <motion.div
                          layout
                          transition={{ type: 'spring', stiffness: 500, damping: 30 }}
                          className={`w-5 h-5 rounded-full bg-white shadow-sm ${
                            contextAwareEnabled ? 'ml-auto' : 'ml-0'
                          }`}
                        />
                      </button>
                    </div>
                  </div>

                  {/* 2. Vocabulary Mode Selector */}
                  {vocabCatalog && (
                    <div className="apple-grouped-card rounded-[28px] p-4 flex flex-col gap-3 border border-white/[0.06]">
                      <div className="flex items-center justify-between">
                        <span className="font-ui text-[13px] font-extrabold text-white">Mode</span>
                        {vocabPreview && (
                          <span className="font-code text-[11px] text-zinc-400 bg-white/[0.06] px-2 py-0.5 rounded-full">
                            {vocabPreview.term_count} words on
                          </span>
                        )}
                      </div>

                      <div className="flex flex-wrap gap-1.5">
                        {vocabCatalog.modes.map((mode) => (
                          <button
                            key={mode.id}
                            type="button"
                            onClick={() => handleSelectVocabMode(mode)}
                            title={mode.description}
                            className={`px-3 py-1.5 rounded-full text-xs font-ui font-bold transition cursor-pointer border ${
                              vocabSettings.mode === mode.id
                                ? 'bg-white text-zinc-950 border-white'
                                : 'bg-white/[0.03] text-zinc-300 border-white/[0.06] hover:bg-white/[0.07]'
                            }`}
                          >
                            {mode.name}
                          </button>
                        ))}
                      </div>

                      <div className="font-ui text-xs text-zinc-400 leading-relaxed">
                        {vocabSettings.mode === 'auto' ? (
                          <>
                            {contextAwareEnabled && activeContext
                              ? <>In <span className="text-zinc-200">{activeContext.process_name}</span> ({autoRule?.label}): </>
                              : <>{autoRule?.label}: </>}
                            {modePackIds.map(packName).join(', ')}
                            {!contextAwareEnabled && (
                              <span className="block text-amber-400/80 mt-0.5">
                                Match the app is off, so Auto can't tell where you are and uses the everyday packs.
                              </span>
                            )}
                          </>
                        ) : (
                          currentVocabMode?.description
                        )}
                      </div>

                      {vocabPreview && vocabPreview.pack_ids.length > 0 && (
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="font-ui text-[11px] uppercase tracking-[0.1em] text-zinc-500 mr-1">On now</span>
                          {vocabPreview.pack_ids.map((id) => (
                            <span key={id} className="font-ui text-[11px] text-emerald-300 bg-emerald-500/10 border border-emerald-500/20 px-2 py-0.5 rounded-full">
                              {packName(id)}
                            </span>
                          ))}
                        </div>
                      )}

                      {vocabPreview && (
                        <div>
                          <button
                            type="button"
                            onClick={() => setShowWhisperPrompt(!showWhisperPrompt)}
                            className="font-ui text-xs text-zinc-500 hover:text-white transition cursor-pointer"
                          >
                            {showWhisperPrompt ? 'Hide' : 'Show'} the hint list
                          </button>
                          {showWhisperPrompt && (
                            <p className="mt-1.5 font-code text-[11px] text-zinc-400 bg-black/30 rounded-[14px] p-2 leading-relaxed select-text">
                              {vocabPreview.whisper_prompt}
                            </p>
                          )}
                        </div>
                      )}
                    </div>
                  )}

                  {/* 3. Vocabulary Packs */}
                  {vocabCatalog && (
                    <div className="apple-grouped-card rounded-[28px] overflow-hidden flex flex-col border border-white/[0.06]">
                      <div className="px-4 py-2.5 flex items-center justify-between border-b border-white/[0.05] bg-black/20">
                        <span className="font-ui text-[13px] font-bold text-zinc-300">Packs</span>
                        <span className="font-ui text-[11px] text-zinc-500">Always on keeps a pack in every mode</span>
                      </div>
                      <div className="flex flex-col divide-y divide-white/[0.04]">
                        {vocabCatalog.packs.map((pack) => {
                          const inMode = modePackIds.includes(pack.id);
                          const alwaysOn = vocabSettings.extra_packs.includes(pack.id);
                          const expanded = expandedPackId === pack.id;
                          return (
                            <div key={pack.id} className="px-4 py-2.5 flex flex-col gap-2">
                              <div className="flex items-center justify-between gap-3">
                                <button
                                  type="button"
                                  onClick={() => setExpandedPackId(expanded ? null : pack.id)}
                                  className="flex flex-col items-start text-left cursor-pointer min-w-0"
                                >
                                  <span className="flex items-center gap-2">
                                    <span className="font-ui text-[13px] font-extrabold text-white">{pack.name}</span>
                                    <span className="font-code text-[11px] text-zinc-500">{pack.entries.length} words {expanded ? '▴' : '▾'}</span>
                                    {inMode && (
                                      <span className="font-ui text-[11px] text-emerald-300 bg-emerald-500/10 px-1.5 py-0.5 rounded-full">in this mode</span>
                                    )}
                                  </span>
                                  <span className="font-ui text-xs text-zinc-400 truncate">{pack.description}</span>
                                </button>
                                <button
                                  type="button"
                                  onClick={() => handleToggleExtraPack(pack)}
                                  className={`shrink-0 px-2.5 py-1 rounded-full text-[11px] font-ui font-bold transition cursor-pointer border ${
                                    alwaysOn
                                      ? 'bg-emerald-500/15 text-emerald-300 border-emerald-500/30'
                                      : 'text-zinc-400 border-white/[0.08] hover:text-white'
                                  }`}
                                >
                                  {alwaysOn ? 'Always on ✓' : 'Always on'}
                                </button>
                              </div>
                              {expanded && (
                                <div className="flex flex-wrap gap-1">
                                  {pack.entries.map((e) => (
                                    <span
                                      key={e.word}
                                      title={e.sounds_like ? `Fixes: ${e.sounds_like}` : e.prompt_only ? 'Hint only, never auto-replaced' : undefined}
                                      className="font-code text-[11px] text-zinc-300 bg-white/[0.05] px-1.5 py-0.5 rounded-full"
                                    >
                                      {e.word}
                                    </span>
                                  ))}
                                </div>
                              )}
                            </div>
                          );
                        })}
                      </div>
                    </div>
                  )}

                  {/* 4. Minimal Inline Add Bar */}
                  <form onSubmit={handleAddWordSubmit} className="apple-grouped-card rounded-[28px] p-2.5 flex items-center gap-2">
                    <input
                      type="text"
                      placeholder="A word or name, like Rusper or kubectl"
                      value={newWord}
                      onChange={(e) => setNewWord(e.target.value)}
                      required
                      className="apple-input flex-1 px-3 py-1.5 rounded-full text-[13px] text-white font-code focus:outline-none placeholder:text-zinc-600"
                    />
                    <input
                      type="text"
                      placeholder="Sounds like… (optional)"
                      value={newSoundsLike}
                      onChange={(e) => setNewSoundsLike(e.target.value)}
                      className="apple-input flex-1 px-3 py-1.5 rounded-full text-[13px] text-white font-ui focus:outline-none placeholder:text-zinc-600"
                    />
                    <button
                      type="submit"
                      disabled={!newWord.trim()}
                      className="apple-btn-primary px-4 py-1.5 rounded-full text-[13px] font-extrabold cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed shrink-0"
                    >
                      + Add
                    </button>
                  </form>

                  {/* 5. Apple Settings-Style Grouped Dictionary List */}
                  <div className="apple-grouped-card rounded-[28px] overflow-hidden flex flex-col border border-white/[0.06]">
                    {/* Search & Counter Header */}
                    <div className="px-4 py-2.5 flex items-center justify-between border-b border-white/[0.05] bg-black/20">
                      <div className="flex items-center gap-2">
                        <span className="font-ui text-[13px] font-bold text-zinc-300">My words</span>
                        <span className="font-code text-[11px] text-zinc-400 bg-white/[0.06] px-2 py-0.5 rounded-full">
                          {filteredVocabulary.length}
                        </span>
                      </div>
                      <input
                        type="text"
                        placeholder="Search your words…"
                        value={vocabSearch}
                        onChange={(e) => setVocabSearch(e.target.value)}
                        className="apple-input px-2.5 py-1 rounded-full text-[13px] text-white font-ui focus:outline-none w-44 placeholder:text-zinc-600"
                      />
                    </div>

                    {/* Word Rows */}
                    <div className="flex flex-col divide-y divide-white/[0.04] max-h-80 overflow-y-auto">
                      {filteredVocabulary.length === 0 ? (
                        <div className="p-8 text-center text-zinc-500 text-[13px] font-ui">
                          No words yet. Add one above.
                        </div>
                      ) : (
                        filteredVocabulary.map((item) => (
                          <div
                            key={item.id}
                            className={`px-4 py-2.5 flex items-center justify-between transition group ${
                              item.enabled ? 'hover:bg-white/[0.02]' : 'opacity-40 hover:opacity-70'
                            }`}
                          >
                            <div className="flex items-center gap-3">
                              {/* Toggle Checkbox */}
                              <button
                                type="button"
                                onClick={() => handleToggleWord(item.id)}
                                className={`w-6 h-6 rounded-full flex items-center justify-center border-[3px] cursor-pointer ${
                                  item.enabled
                                    ? 'bg-white text-zinc-950 border-white scale-100'
                                    : 'border-zinc-600 bg-transparent hover:border-zinc-400'
                                }`}
                              >
                                {item.enabled && <span className="text-[11px] font-extrabold">✓</span>}
                              </button>

                              {/* Target Word */}
                              <span className="font-code text-[13px] font-extrabold text-white tracking-wide">
                                {item.word}
                              </span>

                              {/* Phonetic Sounds-Like Badge */}
                              {item.sounds_like && (
                                <span className="font-ui text-xs text-zinc-400 italic">
                                  "{item.sounds_like}"
                                </span>
                              )}
                            </div>

                            {/* Hover Delete Action */}
                            <button
                              type="button"
                              onClick={() => handleDeleteWord(item.id)}
                              className="w-7 h-7 flex items-center justify-center text-zinc-500 hover:text-red-400 hover:bg-red-500/10 hover:rotate-90 rounded-full opacity-40 group-hover:opacity-100 cursor-pointer text-[14px]"
                              title="Delete word"
                            >
                              ✕
                            </button>
                          </div>
                        ))
                      )}
                    </div>

                    {/* Footer Actions */}
                    <div className="px-4 py-2 flex items-center justify-between border-t border-white/[0.04] bg-black/10 text-[13px]">
                      <div className="flex items-center gap-3">
                        <button
                          type="button"
                          onClick={handleCopyAllWords}
                          className="font-ui text-zinc-400 hover:text-white transition cursor-pointer text-xs"
                        >
                          Copy all
                        </button>
                      </div>

                      <button
                        type="button"
                        onClick={handleClearAllVocabulary}
                        className="font-ui text-zinc-500 hover:text-red-400 transition cursor-pointer text-xs"
                      >
                        Clear all
                      </button>
                    </div>
                  </div>
                </motion.div>
              )}

              {/* TAB 5: Hotkeys & Overlay */}
              {activeTab === 'hotkeys' && (
                <motion.div
                  key="hotkeys"
                  initial={{ opacity: 0, y: 16 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8, transition: { duration: 0.18, ease: [0.22, 1, 0.36, 1] } }}
                  transition={{ type: 'spring', stiffness: 420, damping: 24 }}
                  className="flex flex-col gap-6 max-w-2xl"
                >
                  <div>
                    <h2 className="font-display text-[30px] font-black text-white tracking-[-0.03em] leading-[1.05]">Your talk key</h2>
                    <p className="font-ui text-[13px] text-zinc-400 mt-1">Pick the key you hold to talk, and where the little pill shows up.</p>
                  </div>

                  <div className="apple-grouped-card rounded-[28px] p-5 flex items-center justify-between border border-white/[0.06]">
                    <div className="flex flex-col gap-0.5">
                      <span className="font-ui text-[13px] font-extrabold text-white">Talk key</span>
                      <span className="font-ui text-[13px] text-zinc-400">Press it anywhere in Windows and start talking</span>
                    </div>
                    <kbd className="font-code text-[13px] font-extrabold text-white bg-black/50 border border-white/10 px-3 py-1.5 rounded-[8px] shadow-inner">
                      {selectedShortcut}
                    </kbd>
                  </div>

                  {/* Preset Grid */}
                  <div className="flex flex-col gap-2">
                    <label className="font-ui text-[13px] font-extrabold text-zinc-300">Quick picks</label>
                    <div className="grid grid-cols-3 gap-2">
                      {PRESET_SHORTCUTS.map((preset) => (
                        <button
                          key={preset}
                          onClick={() => handleApplyPresetShortcut(preset)}
                          className={`px-3 py-2 rounded-full text-[13px] font-code transition cursor-pointer border ${
                            selectedShortcut === preset
                              ? 'bg-white text-zinc-950 font-extrabold border-white shadow-sm'
                              : 'apple-grouped-card text-zinc-300 hover:text-white hover:border-zinc-500'
                          }`}
                        >
                          {preset}
                        </button>
                      ))}
                    </div>
                    {isNumpadKey(selectedShortcut) && (
                      <p className="font-ui text-[12px] text-zinc-400 px-1">
                        While {selectedShortcut} is your talk key, it won't type anything. The main Enter and Delete keys keep working.
                      </p>
                    )}
                  </div>

                  {/* Custom Shortcut Builder */}
                  <div className="apple-grouped-card rounded-[28px] p-4 flex flex-col gap-3">
                    <label className="font-ui text-[13px] font-extrabold text-zinc-300">Make your own</label>
                    <div className="flex items-center gap-2">
                      <select
                        value={isNumpadKey(customKey) ? 'None' : customModifier}
                        disabled={isNumpadKey(customKey)}
                        onChange={(e) => setCustomModifier(e.target.value)}
                        className="apple-input rounded-full px-3 py-1.5 text-[13px] text-white font-code cursor-pointer bg-[#0c0c10]"
                      >
                        <option value="None">None (Single Key)</option>
                        <option value="Ctrl + Alt">Ctrl + Alt</option>
                        <option value="Ctrl + Shift">Ctrl + Shift</option>
                        <option value="Alt">Alt</option>
                        <option value="Ctrl">Ctrl</option>
                        <option value="Shift">Shift</option>
                      </select>
                      <span className="font-ui text-[13px] text-zinc-400 font-extrabold">+</span>
                      <select
                        value={customKey}
                        onChange={(e) => setCustomKey(e.target.value)}
                        className="apple-input rounded-full px-3 py-1.5 text-[13px] text-white font-code cursor-pointer bg-[#0c0c10]"
                      >
                        <option value="Insert">Insert</option>
                        <option value="ScrollLock">ScrollLock</option>
                        <option value="Pause">Pause</option>
                        <option value="Space">Space</option>
                        <option value="F1">F1</option>
                        <option value="F2">F2</option>
                        <option value="F3">F3</option>
                        <option value="F4">F4</option>
                        <option value="F5">F5</option>
                        <option value="F6">F6</option>
                        <option value="F7">F7</option>
                        <option value="F8">F8</option>
                        <option value="F9">F9</option>
                        <option value="F10">F10</option>
                        <option value="F11">F11</option>
                        <option value="F12">F12</option>
                        <option value="D">D</option>
                        <option value="S">S</option>
                        <option value="A">A</option>
                        <option value="V">V</option>
                        <option value="Q">Q</option>
                        <option value="W">W</option>
                        <option value="Delete">Delete</option>
                        <option value="Home">Home</option>
                        <option value="End">End</option>
                        <option value="PageUp">PageUp</option>
                        <option value="PageDown">PageDown</option>
                        <option value="CapsLock">CapsLock</option>
                        <option value="Numpad Enter">Numpad Enter</option>
                        <option value="Numpad .">Numpad .</option>
                      </select>
                      <button
                        onClick={handleSaveCustomShortcut}
                        className="apple-btn-secondary px-3.5 py-1.5 rounded-full text-[13px] font-extrabold transition cursor-pointer ml-auto"
                      >
                        Use this
                      </button>
                    </div>
                  </div>

                  {/* Unified Workflow Guidance */}
                  <div className="apple-grouped-card rounded-[28px] p-4 flex flex-col gap-1.5 border border-white/[0.04]">
                    <span className="font-ui text-[13px] font-bold text-white flex items-center gap-1.5">
                      ✨ One key, two tricks
                    </span>
                    <p className="font-ui text-[13px] text-zinc-400 leading-relaxed">
                      The same key does both:
                    </p>
                    <ul className="font-ui text-[13px] text-zinc-400 leading-relaxed flex flex-col gap-1 list-disc pl-4 mt-0.5">
                      <li><strong className="text-zinc-200">Text highlighted:</strong> say what to change ("shorter", "in Spanish") and it's rewritten in place.</li>
                      <li><strong className="text-zinc-200">Nothing highlighted:</strong> just talk, and it types where your cursor is.</li>
                    </ul>
                  </div>

                  {/* Overlay Position */}
                  <div className="flex flex-col gap-2">
                    <label className="font-ui text-[13px] font-extrabold text-zinc-300">Where the pill sits</label>
                    <div className="grid grid-cols-4 gap-2">
                      {[
                        { id: 'bottom-center', label: 'Bottom' },
                        { id: 'bottom-right', label: 'Bottom Right' },
                        { id: 'top-right', label: 'Top Right' },
                        { id: 'center', label: 'Middle' },
                      ].map((pos) => (
                        <button
                          key={pos.id}
                          onClick={() => handleSetOverlayPosition(pos.id)}
                          className={`px-3 py-2 rounded-full font-ui text-[13px] font-bold transition cursor-pointer border ${
                            overlayPosition === pos.id
                              ? 'bg-white text-zinc-950 font-extrabold border-white shadow-sm'
                              : 'apple-grouped-card text-zinc-300 hover:text-white hover:border-zinc-500'
                          }`}
                        >
                          {pos.label}
                        </button>
                      ))}
                    </div>
                  </div>
                </motion.div>
              )}

              {/* TAB 6: Engine */}
              {activeTab === 'prompts' && (
                <motion.div
                  key="prompts"
                  initial={{ opacity: 0, y: 16 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8, transition: { duration: 0.18, ease: [0.22, 1, 0.36, 1] } }}
                  transition={{ type: 'spring', stiffness: 420, damping: 24 }}
                  className="flex flex-col gap-6 max-w-2xl"
                >
                  <div>
                    <h2 className="font-display text-[30px] font-black text-white tracking-[-0.03em] leading-[1.05]">How it tidies</h2>
                    <p className="font-ui text-[13px] text-zinc-400 mt-1">Pick a style, or write your own rules.</p>
                  </div>

                  {/* Preset Personas */}
                  <div className="flex flex-col gap-2">
                    <label className="font-ui text-[13px] font-extrabold text-zinc-300">Styles</label>
                    <div className="flex flex-col gap-2">
                      {PROMPT_PRESETS.map((preset) => {
                        const isSelected = systemPrompt.trim() === preset.prompt.trim();
                        const isHovered = hoveredPresetId === preset.id;
                        return (
                          <button
                            key={preset.id}
                            type="button"
                            onMouseEnter={() => setHoveredPresetId(preset.id)}
                            onMouseLeave={() => setHoveredPresetId(null)}
                            onClick={() => handleApplySystemPromptPreset(preset.prompt)}
                            className={`p-4 rounded-[22px] flex flex-col gap-1 transition cursor-pointer text-left border lift press-soft ${
                              isSelected
                                ? 'bg-white/[0.08] text-white border-white/40 shadow-sm'
                                : 'apple-grouped-card text-zinc-300 hover:text-white hover:bg-white/[0.04]'
                            }`}
                          >
                            <div className="flex items-center justify-between">
                              <span className="font-ui text-[13px] font-extrabold">{preset.name}</span>
                              {isSelected && (
                                <span className="text-[11px] bg-white text-zinc-950 px-2 py-0.5 rounded-full font-code font-extrabold">
                                  ON
                                </span>
                              )}
                            </div>
                            <AnimatePresence>
                              {(isHovered || isSelected) && (
                                <motion.p
                                  initial={{ opacity: 0, height: 0 }}
                                  animate={{ opacity: 1, height: 'auto' }}
                                  exit={{ opacity: 0, height: 0 }}
                                  className="font-ui text-[13px] text-zinc-400 leading-relaxed mt-1"
                                >
                                  {preset.desc}
                                </motion.p>
                              )}
                            </AnimatePresence>
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  {/* Custom Prompt Instructions */}
                  <div className="flex flex-col gap-2">
                    <div className="flex justify-between items-center">
                      <label className="font-ui text-[13px] font-extrabold text-zinc-300">Your own rules</label>
                      <button
                        type="button"
                        onClick={() => handleApplySystemPromptPreset(systemPrompt)}
                        className="font-ui text-[13px] text-white font-extrabold underline hover:text-zinc-300 transition cursor-pointer"
                      >
                        Save
                      </button>
                    </div>
                    <textarea
                      rows={7}
                      value={systemPrompt}
                      onChange={(e) => setSystemPrompt(e.target.value)}
                      className="apple-input w-full rounded-[20px] p-3.5 text-[13px] text-zinc-200 font-code leading-relaxed focus:outline-none resize-none"
                    />
                  </div>
                </motion.div>
              )}

              {/* TAB 7: Smart Edit & Test Lab */}
              {activeTab === 'testing' && (
                <motion.div
                  key="testing"
                  initial={{ opacity: 0, y: 16 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8, transition: { duration: 0.18, ease: [0.22, 1, 0.36, 1] } }}
                  transition={{ type: 'spring', stiffness: 420, damping: 24 }}
                  className="flex flex-col gap-6 max-w-3xl"
                >
                  <div className="flex items-center justify-between">
                    <div>
                      <div className="flex items-center gap-2">
                        <h2 className="font-display text-[30px] font-black text-white tracking-[-0.03em] leading-[1.05]">Test lab</h2>
                        <span className="text-[11px] text-emerald-400 font-code font-extrabold bg-emerald-950/60 border border-emerald-800/60 px-2 py-0.5 rounded-full">
                          TEST.MD
                        </span>
                      </div>
                      <p className="font-ui text-[13px] text-zinc-400 mt-1">
                        Try Smart Edit without leaving the app, or run the whole test suite.
                      </p>
                    </div>

                    <button
                      type="button"
                      onClick={handleRunVerificationSuite}
                      disabled={verificationSuiteRunning}
                      className="apple-btn-primary px-3.5 py-2 rounded-full text-[13px] font-extrabold flex items-center gap-1.5 cursor-pointer shadow-md"
                    >
                      {verificationSuiteRunning ? (
                        <>
                          <div className="w-3.5 h-3.5 border-2 border-zinc-950/30 border-t-zinc-950 rounded-full animate-spin" />
                          <span>Running tests…</span>
                        </>
                      ) : (
                        <>
                          <span>Run all 10 tests</span>
                        </>
                      )}
                    </button>
                  </div>

                  {/* Section A: Interactive Smart Edit Sandbox */}
                  <div className="apple-grouped-card rounded-[28px] p-5 flex flex-col gap-4 border border-white/[0.06]">
                    <div className="flex items-center justify-between">
                      <span className="font-ui text-[13px] font-extrabold text-white flex items-center gap-2">
                        <span>🧪</span> Try an edit
                      </span>
                      <span className="font-code text-xs text-zinc-400">Gemini first, Groq backup</span>
                    </div>

                    {/* Presets from test.md */}
                    <div className="flex flex-col gap-1.5">
                      <span className="font-ui text-xs text-zinc-400 font-bold">Examples</span>
                      <div className="grid grid-cols-3 gap-2">
                        {SMART_EDIT_PRESETS.map((p, idx) => (
                          <button
                            key={p.id}
                            type="button"
                            onClick={() => handleSelectSmartEditPreset(idx)}
                            className={`p-2 rounded-full text-[13px] font-ui text-left transition cursor-pointer border ${
                              selectedPresetIndex === idx
                                ? 'bg-sky-950/50 text-sky-200 border-sky-500/50 shadow-sm'
                                : 'bg-black/20 text-zinc-400 hover:text-white border-white/[0.04] hover:bg-white/[0.02]'
                            }`}
                          >
                            <span className="font-extrabold block truncate">{p.title}</span>
                          </button>
                        ))}
                      </div>
                    </div>

                    {/* Base Text Input */}
                    <div className="flex flex-col gap-1">
                      <div className="flex items-center justify-between text-xs text-zinc-400">
                        <label className="font-bold text-zinc-300">Your highlighted text</label>
                        <span className="font-code">{testBaseText.length} chars • {testBaseText.split(/\s+/).filter(Boolean).length} words</span>
                      </div>
                      <textarea
                        rows={3}
                        value={testBaseText}
                        onChange={(e) => setTestBaseText(e.target.value)}
                        placeholder="Paste some text to edit…"
                        className="apple-input w-full rounded-[20px] p-3 text-[13px] text-zinc-200 font-code focus:outline-none resize-none leading-relaxed"
                      />
                    </div>

                    {/* Instruction Input + Quick Chips */}
                    <div className="flex flex-col gap-1.5">
                      <label className="font-bold text-xs text-zinc-300">What you'd say</label>
                      <div className="flex items-center gap-2">
                        <input
                          type="text"
                          value={testInstruction}
                          onChange={(e) => setTestInstruction(e.target.value)}
                          placeholder="like “make it shorter” or “in Spanish”"
                          className="apple-input flex-1 rounded-full px-3 py-2 text-[13px] text-white font-ui focus:outline-none"
                        />
                        <button
                          type="button"
                          onClick={handleRunSmartEditTest}
                          disabled={testRunning}
                          className="apple-btn-secondary px-4 py-2 rounded-full text-[13px] font-extrabold cursor-pointer shrink-0"
                        >
                          {testRunning ? 'Working on it…' : 'Try it ↵'}
                        </button>
                      </div>

                      {/* Directive Chips */}
                      <div className="flex items-center gap-1.5 overflow-x-auto py-1">
                        <button type="button" onClick={() => setTestInstruction('make it shorter and direct')} className="transform-chip">⚡ Shorten</button>
                        <button type="button" onClick={() => setTestInstruction('rewrite in an executive professional tone')} className="transform-chip">✨ Formalize</button>
                        <button type="button" onClick={() => setTestInstruction('turn this into a clean markdown checklist with bullet points')} className="transform-chip">📋 Bullets</button>
                        <button type="button" onClick={() => setTestInstruction('format for software developers preserving variable names and backticks')} className="transform-chip">💻 Code</button>
                        <button type="button" onClick={() => setTestInstruction('translate this to Spanish accurately')} className="transform-chip">🌍 Spanish</button>
                        <button type="button" onClick={() => setTestInstruction('expand this concept with rich technical detail')} className="transform-chip">🎯 Expand</button>
                      </div>
                    </div>

                    {/* Output Viewer */}
                    {testResult && (
                      <motion.div
                        initial={{ opacity: 0, y: 4 }}
                        animate={{ opacity: 1, y: 0 }}
                        className="apple-sub-well rounded-[20px] p-4 flex flex-col gap-2 border border-sky-500/20 bg-sky-950/10"
                      >
                        <div className="flex items-center justify-between text-[13px]">
                          <span className="font-ui font-extrabold text-sky-300 flex items-center gap-1.5">
                            <span>✨</span> Here's the edit
                          </span>
                          <div className="flex items-center gap-2 text-xs font-code text-zinc-400">
                            <span>⏱️ {testResult.duration_ms}ms</span>
                            <span>•</span>
                            <span>{testResult.model_used}</span>
                            <button
                              type="button"
                              onClick={() => {
                                navigator.clipboard.writeText(testResult.transformed_text);
                                setHotkeySaveStatus('Copied!');
                                setTimeout(() => setHotkeySaveStatus(null), 2500);
                              }}
                              className="text-sky-400 hover:text-sky-200 cursor-pointer ml-1"
                            >
                              Copy
                            </button>
                          </div>
                        </div>
                        <div className="font-code text-[13px] text-white leading-relaxed p-3 bg-black/40 rounded-[14px] border border-white/5 select-text">
                          {testResult.transformed_text}
                        </div>
                      </motion.div>
                    )}
                  </div>

                  {/* Section B: Automated Verification Suite Scorecard */}
                  {verificationResults.length > 0 && (
                    <motion.div
                      initial={{ opacity: 0, y: 6 }}
                      animate={{ opacity: 1, y: 0 }}
                      className="apple-grouped-card rounded-[28px] p-5 flex flex-col gap-4 border border-white/[0.06]"
                    >
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-2">
                          <span className="font-ui text-[13px] font-extrabold text-white">Test results</span>
                          <span className="text-xs font-code font-extrabold px-2 py-0.5 rounded-full bg-emerald-500/20 text-emerald-300 border border-emerald-500/30">
                            {verificationResults.filter((r) => r.passed).length} / {verificationResults.length} PASSED (
                            {Math.round((verificationResults.filter((r) => r.passed).length / verificationResults.length) * 100)}%)
                          </span>
                        </div>
                      </div>

                      <div className="flex flex-col gap-2 max-h-96 overflow-y-auto pr-1">
                        {verificationResults.map((r) => (
                          <div
                            key={r.id}
                            className={`p-3 rounded-[20px] flex flex-col gap-1.5 border text-[13px] ${
                              r.passed
                                ? 'bg-emerald-950/20 border-emerald-500/20 text-emerald-200'
                                : 'bg-rose-950/20 border-rose-500/20 text-rose-200'
                            }`}
                          >
                            <div className="flex items-center justify-between">
                              <div className="flex items-center gap-2">
                                <span className="font-code font-extrabold text-white">{r.id}</span>
                                <span className="font-ui font-extrabold text-white">{r.title}</span>
                                <span className="text-[11px] text-zinc-400 font-ui">[{r.category}]</span>
                              </div>
                              <div className="flex items-center gap-2">
                                <span className="font-code text-xs text-zinc-400">{r.duration_ms}ms</span>
                                <span
                                  className={`text-[11px] font-extrabold px-1.5 py-0.5 rounded-full ${
                                    r.passed ? 'bg-emerald-500 text-zinc-950' : 'bg-rose-500 text-white'
                                  }`}
                                >
                                  {r.passed ? 'PASSED ✓' : 'FAILED ✕'}
                                </span>
                              </div>
                            </div>

                            <div className="grid grid-cols-2 gap-2 text-xs pt-1">
                              <div className="p-2 rounded-[10px] bg-black/30 border border-white/5 font-code">
                                <span className="text-zinc-500 block text-[11px]">What was said</span>
                                <span className="text-zinc-300">"{r.input_speech}"</span>
                              </div>
                              <div className="p-2 rounded-[10px] bg-black/30 border border-white/5 font-code">
                                <span className="text-zinc-500 block text-[11px]">What came back</span>
                                <span className="text-white">"{r.actual_output}"</span>
                              </div>
                            </div>

                            <span className="text-[11px] text-zinc-400 font-ui italic">
                              Note: {r.notes} • Expected Pattern: {r.expected_pattern}
                            </span>
                          </div>
                        ))}
                      </div>
                    </motion.div>
                  )}
                </motion.div>
              )}

              {/* TAB 7: Story / Why */}
              {activeTab === 'article' && (
                <motion.div
                  key="article"
                  initial={{ opacity: 0, y: 16 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -8, transition: { duration: 0.18, ease: [0.22, 1, 0.36, 1] } }}
                  transition={{ type: 'spring', stiffness: 420, damping: 24 }}
                  className="flex flex-col gap-6 max-w-2xl"
                >
                  <div>
                    <div className="flex items-center gap-2 font-code text-[13px] text-zinc-500 mb-1">
                      <span>STORY</span> • <span>THE INSPIRATION</span>
                    </div>
                    <h2 className="font-display text-[34px] font-black text-white tracking-[-0.03em] leading-snug">
                      Why I Built Rusper
                    </h2>
                    <p className="font-ui text-[13px] text-zinc-400 mt-1">A personal project crafted for speed, simplicity, and freedom.</p>
                  </div>

                  <div className="apple-grouped-card rounded-[28px] p-6 flex flex-col gap-4 border border-white/[0.06]">
                    <article className="font-ui text-zinc-300 leading-relaxed flex flex-col gap-4 text-[15px]">
                      <p>
                        Recently, I saw an advertisement for tools like Whisper Flow and other voice dictation apps. The core concept felt magical: just talk, and your thoughts appear instantly on the screen without typing.
                      </p>
                      <p>
                        However, when I checked them out, I realized almost all of them were either bloated or locked behind recurring monthly subscriptions. I wondered: <em>why should something as natural as speaking to your computer cost a monthly fee?</em>
                      </p>
                      <p>
                        I had never worked with <strong>Rust</strong> before. But I did know one thing: <strong>Rust makes desktop software blazingly fast and lightweight.</strong> So I teamed up with <strong>Antigravity</strong> to build <strong>Rusper</strong> from scratch.
                      </p>
                      <p>
                        Rusper is <strong>100% free</strong> and open. There are no subscriptions, no credit cards, and no paywalls. All you need is your own free Google AI Studio (or Groq) key, and it works like an absolute charm—transcribing your voice in milliseconds across any code editor, browser, or app you use.
                      </p>
                      <p className="text-zinc-500 text-[13px] italic pt-2 border-t border-white/[0.06]">
                        I hope Rusper saves you countless hours of typing and lets your ideas flow naturally. Enjoy! ✨
                      </p>
                    </article>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </div>
        </main>
      </div>
    </div>
  );
}
