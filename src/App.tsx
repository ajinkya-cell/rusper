import { useState, useEffect, useCallback, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { motion, AnimatePresence } from 'framer-motion';
import Dashboard from './Dashboard';
import AudioReactiveWaveform from './components/AudioReactiveWaveform';
import { openExternalUrl } from './utils/opener';

type HudMode = 'dictate' | 'smart_edit';

type ViewState = 'recording' | 'processing' | 'writing' | 'injected' | 'moved' | 'review' | 'settings' | 'no_speech';

interface UiStatePayload {
  state?: ViewState | 'idle';
  mode?: HudMode;
  session?: number;
  hasSelection?: boolean;
  selectionPreview?: string;
  error?: string;
  dictationMode?: 'interactive' | 'push_to_talk';
}

interface SessionText {
  session: number;
  text: string;
}

// Order of phases within one session; a lower phase never replaces a higher one.
const PHASE_RANK: Partial<Record<string, number>> = {
  recording: 1,
  processing: 2,
  writing: 3,
  injected: 4,
  no_speech: 4,
  moved: 4,
};

export default function App() {
  const isDashboard = window.location.hash.includes('dashboard');
  if (isDashboard) {
    return <Dashboard />;
  }

  const [viewState, setViewState] = useState<ViewState>('recording');
  const latestSessionRef = useRef(0);
  const sessionPhaseRef = useRef(0);
  const [hudMode, setHudMode] = useState<HudMode>('dictate');
  const [resultText, setResultText] = useState('');
  const [apiKeyInput, setApiKeyInput] = useState('');
  const [showApiKey, setShowApiKey] = useState(false);
  const [saveStatus, setSaveStatus] = useState<string | null>(null);
  const [dictationMode, setDictationModeState] = useState<'interactive' | 'push_to_talk'>('interactive');
  // Listeners read the mode from a ref so they are subscribed once, not on every mode change.
  const dictationModeRef = useRef<'interactive' | 'push_to_talk'>('interactive');
  const setDictationMode = useCallback((m: 'interactive' | 'push_to_talk') => {
    dictationModeRef.current = m;
    setDictationModeState(m);
  }, []);
  // Words heard so far while recording (review mode, Google key only).
  const [liveText, setLiveText] = useState('');
  // True while the AI's version is still streaming into the review card.
  const [isStreaming, setIsStreaming] = useState(false);
  // Sessions at or below this were cancelled; their late events are ignored.
  const cancelledSessionRef = useRef(0);
  const liveTextRef = useRef<HTMLDivElement | null>(null);
  const reviewTextRef = useRef<HTMLDivElement | null>(null);
  const [toast, setToast] = useState<{ message: string; type: 'warning' | 'info' | 'success' } | null>(null);
  const [audioVolume, setAudioVolume] = useState<number>(0);
  const [recordingDuration, setRecordingDuration] = useState<number>(0);

  const showToast = useCallback((message: string, type: 'warning' | 'info' | 'success' = 'info') => {
    setToast({ message, type });
    setTimeout(() => setToast(null), 4500);
  }, []);

  // Load initial API key & dictation mode on startup
  useEffect(() => {
    // Google is the main engine; a Groq key alone also works.
    Promise.all([
      invoke<string | null>('get_google_api_key').catch(() => null),
      invoke<string | null>('get_api_key').catch(() => null),
    ]).then(([googleKey, groqKey]) => {
      const key = googleKey || groqKey;
      if (key) {
        setApiKeyInput(key);
      } else {
        setViewState('settings');
      }
    });

    invoke<string>('get_dictation_mode')
      .then((m) => {
        if (m === 'push_to_talk' || m === 'interactive') {
          setDictationMode(m);
        }
      })
      .catch(() => {});
  }, []);

  // Handlers
  const handleStopRecording = useCallback(async () => {
    setViewState('processing');
    try {
      const text = await invoke<string>('stop_recording_and_process');
      const clean = text ? text.trim() : '';
      if (!clean || clean === '(No audio detected)' || clean === '(No speech detected)') {
        setResultText('(No audio detected)');
        showToast("Didn't catch that. Nothing was typed.", 'warning');
      } else {
        setResultText(clean);
      }
      setIsStreaming(false);
      setViewState('review');
    } catch (err) {
      setResultText(`Error: ${err}`);
      setIsStreaming(false);
      setViewState('review');
    }
  }, [showToast]);

  // Listen for real-time audio volume stream from Rust audio thread
  useEffect(() => {
    const unlistenVol = listen<number>('audio-volume', (event) => {
      if (typeof event.payload === 'number') {
        setAudioVolume(event.payload);
      }
    });

    return () => {
      unlistenVol.then((fn) => fn());
    };
  }, []);

  // Track speech duration timer during active recording
  useEffect(() => {
    let timer: number | null = null;
    if (viewState === 'recording') {
      setRecordingDuration(0);
      timer = window.setInterval(() => {
        setRecordingDuration((prev) => prev + 1);
      }, 1000);
    } else {
      setRecordingDuration(0);
      setAudioVolume(0);
    }

    return () => {
      if (timer) clearInterval(timer);
    };
  }, [viewState]);

  // Listen for backend UI state, silence timeout, max recording duration, and transcription events
  useEffect(() => {
    const unlistenUI = listen<string | UiStatePayload>('ui-state', (event) => {
      if (typeof event.payload === 'string') {
        if (event.payload === 'recording') {
          setViewState('recording');
          setResultText('');
        } else if (event.payload === 'processing') {
          setViewState('processing');
        } else if (event.payload === 'injected') {
          setViewState('injected');
        } else if (event.payload === 'settings') {
          setViewState('settings');
        } else if (event.payload === 'no_speech') {
          setViewState('no_speech');
        }
      } else if (event.payload && typeof event.payload === 'object') {
        const p = event.payload;

        // Drop events from older sessions, and late events that would move this
        // session backwards (e.g. "recording" arriving after "processing").
        if (typeof p.session === 'number') {
          if (p.session < latestSessionRef.current) return;
          if (p.session > latestSessionRef.current) {
            latestSessionRef.current = p.session;
            sessionPhaseRef.current = 0;
          }
          const rank = p.state ? PHASE_RANK[p.state] : undefined;
          if (rank !== undefined) {
            if (rank < sessionPhaseRef.current) return;
            sessionPhaseRef.current = rank;
          }
        }

        if (typeof p.session === 'number' && p.session <= cancelledSessionRef.current) return;
        if (p.dictationMode === 'interactive' || p.dictationMode === 'push_to_talk') {
          setDictationMode(p.dictationMode);
        }
        if (p.mode) {
          setHudMode(p.mode);
        }
        if (p.state === 'recording') {
          setViewState('recording');
          setResultText('');
          setLiveText('');
          setIsStreaming(false);
        } else if (
          p.state === 'processing' ||
          p.state === 'writing' ||
          p.state === 'injected' ||
          p.state === 'moved' ||
          p.state === 'settings' ||
          p.state === 'no_speech'
        ) {
          setViewState(p.state);
        }
      }
    });

    // The Dashboard switched modes: Rust already ended the session and hid the HUD.
    const unlistenModeChanged = listen<string>('dictation-mode-changed', (event) => {
      if (event.payload === 'interactive' || event.payload === 'push_to_talk') {
        setDictationMode(event.payload);
      }
      cancelledSessionRef.current = latestSessionRef.current;
      setViewState('recording');
      setResultText('');
      setLiveText('');
      setIsStreaming(false);
    });

    // Words as they are heard (review mode).
    const unlistenLive = listen<SessionText>('live-transcript', (event) => {
      const p = event.payload;
      if (!p || p.session < latestSessionRef.current || p.session <= cancelledSessionRef.current) return;
      setLiveText(p.text);
    });

    // The AI's version, streaming into the review card.
    const unlistenReview = listen<SessionText>('review-stream', (event) => {
      const p = event.payload;
      if (!p || p.session < latestSessionRef.current || p.session <= cancelledSessionRef.current) return;
      setResultText(p.text);
      setIsStreaming(true);
      setViewState('review');
    });

    const unlistenTranscript = listen<string>('transcription-result', (event) => {
      const clean = event.payload ? event.payload.trim() : '';
      if (!clean || clean === '(No audio detected)' || clean === '(No speech detected)') {
        setResultText('(No audio detected)');
        showToast("Didn't catch that. Nothing was typed.", 'warning');
      } else {
        setResultText(clean);
      }
      setIsStreaming(false);
      setViewState('review');
    });

    const unlistenTranscriptError = listen<string>('transcription-error', (event) => {
      setResultText(`Error: ${event.payload}`);
      setIsStreaming(false);
      setViewState('review');
    });

    const unlistenSilence = listen('silence-timeout', () => {
      showToast('15 quiet seconds. Still listening!', 'warning');
    });

    const unlistenMaxDuration = listen('max-duration-reached', async () => {
      showToast('90 seconds is the max. Wrapping up…', 'info');
      setViewState('processing');
      try {
        const text = await invoke<string>('stop_recording_and_process');
        const clean = text ? text.trim() : '';
        const currentMode = dictationModeRef.current;
        if (currentMode === 'push_to_talk') {
          if (clean && clean !== '(No audio detected)' && clean !== '(No speech detected)') {
            setViewState('injected');
            await invoke('accept_text');
          } else {
            setViewState('no_speech');
            setTimeout(() => {
              invoke('cancel_popover').catch(() => {});
            }, 800);
          }
        } else {
          // Interactive Mode: resize window to review card dimensions before showing
          await invoke('sync_window_size', { mode: 'interactive' }).catch(() => {});
          if (!clean || clean === '(No audio detected)' || clean === '(No speech detected)') {
            setResultText('(No audio detected)');
            showToast("Didn't catch that. Nothing was typed.", 'warning');
          } else {
            setResultText(clean);
          }
          setIsStreaming(false);
          setViewState('review');
        }
      } catch (err) {
        console.error('Auto-stop processing error:', err);
        if (dictationModeRef.current === 'push_to_talk') {
          invoke('cancel_popover').catch(() => {});
        } else {
          setResultText(`Error: ${err}`);
          setViewState('review');
        }
      }
    });

    return () => {
      unlistenUI.then((fn) => fn());
      unlistenTranscript.then((fn) => fn());
      unlistenTranscriptError.then((fn) => fn());
      unlistenSilence.then((fn) => fn());
      unlistenMaxDuration.then((fn) => fn());
      unlistenModeChanged.then((fn) => fn());
      unlistenLive.then((fn) => fn());
      unlistenReview.then((fn) => fn());
    };
  }, [showToast, setDictationMode]);

  // Keep the newest words in view.
  useEffect(() => {
    liveTextRef.current?.scrollTo({ top: liveTextRef.current.scrollHeight });
  }, [liveText]);
  useEffect(() => {
    if (isStreaming) reviewTextRef.current?.scrollTo({ top: reviewTextRef.current.scrollHeight });
  }, [resultText, isStreaming]);

  const handleAcceptText = useCallback(async () => {
    if (isStreaming) return;
    if (!resultText || resultText === '(No audio detected)' || resultText === '(No speech detected)') {
      showToast('Nothing to paste yet.', 'warning');
      return;
    }
    try {
      const isValidField = await invoke<boolean>('validate_active_text_field');
      if (!isValidField) {
        showToast('Click into a text box, then paste.', 'warning');
        return;
      }
      setViewState('injected');
      await invoke('accept_text');
    } catch (err) {
      console.error('Accept text error:', err);
    }
  }, [resultText, showToast, isStreaming]);

  // Recover from sleep / laptop lid close & reopen by forcing window redrawing
  useEffect(() => {
    const handleWakeOrFocus = () => {
      if (document.visibilityState === 'visible') {
        invoke('force_window_redraw').catch(() => {});
      }
    };
    document.addEventListener('visibilitychange', handleWakeOrFocus);
    window.addEventListener('focus', handleWakeOrFocus);
    window.addEventListener('resize', handleWakeOrFocus);
    return () => {
      document.removeEventListener('visibilitychange', handleWakeOrFocus);
      window.removeEventListener('focus', handleWakeOrFocus);
      window.removeEventListener('resize', handleWakeOrFocus);
    };
  }, []);

  const handleRedoRecording = useCallback(async () => {
    setResultText('');
    setLiveText('');
    setIsStreaming(false);
    setViewState('recording');
    try {
      await invoke('start_recording');
    } catch (err) {
      console.error('Redo recording error:', err);
    }
  }, []);

  const handleCancelPopover = useCallback(async () => {
    cancelledSessionRef.current = latestSessionRef.current;
    setIsStreaming(false);
    try {
      await invoke('cancel_popover');
    } catch (err) {
      console.error('Cancel popover error:', err);
    }
  }, []);

  const handleSaveApiKey = async (e?: React.FormEvent) => {
    if (e) e.preventDefault();
    if (!apiKeyInput.trim()) {
      setSaveStatus('Paste a key first');
      return;
    }
    try {
      const key = apiKeyInput.trim();
      // Groq keys start with gsk_; anything else is treated as a Google AI Studio key.
      await invoke(key.startsWith('gsk_') ? 'save_api_key' : 'save_google_api_key', { key });
      setSaveStatus('Saved! You can talk now.');
      setTimeout(() => {
        setSaveStatus(null);
        setViewState('recording');
      }, 900);
    } catch (err) {
      setSaveStatus(`Couldn't save that: ${err}`);
    }
  };

  // Keyboard Shortcuts (Enter / Esc / R)
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Enter') {
        if (viewState === 'recording') {
          e.preventDefault();
          handleStopRecording();
        } else if (viewState === 'review') {
          e.preventDefault();
          handleAcceptText();
        }
      } else if (e.key === 'Escape') {
        e.preventDefault();
        handleCancelPopover();
      } else if ((e.key === 'r' || e.key === 'R') && viewState === 'review' && !isStreaming && !e.metaKey && !e.ctrlKey) {
        e.preventDefault();
        handleRedoRecording();
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [viewState, isStreaming, handleStopRecording, handleAcceptText, handleCancelPopover, handleRedoRecording]);

  useEffect(() => {
    const handleFocus = () => {
      if (document.activeElement && document.activeElement !== document.body) {
        (document.activeElement as HTMLElement).blur();
      }
    };
    window.addEventListener('focus', handleFocus);
    return () => window.removeEventListener('focus', handleFocus);
  }, []);

  const isPushToTalk = dictationMode === 'push_to_talk';

  return (
    <main
      tabIndex={-1}
      className="hud-capsule-root flex items-center justify-center w-full h-full p-0 m-0 bg-transparent overflow-hidden outline-none focus:outline-none border-none select-none"
    >
      <motion.div
        tabIndex={-1}
        initial={{ opacity: 0, scale: 0.92 }}
        animate={{ opacity: 1, scale: 1 }}
        transition={{ type: 'spring', stiffness: 480, damping: 24 }}
        style={{ borderRadius: isPushToTalk ? '9999px' : '30px' }}
        className={`skeuo-capsule-card text-white relative overflow-hidden outline-none focus:outline-none border-0 shadow-none ${
          isPushToTalk
            ? 'w-full h-full !rounded-full p-0 m-0 flex flex-row items-center justify-center'
            : 'w-full h-full p-4 rounded-[30px] flex flex-col justify-between'
        }`}
      >

        {/* Top Header Navigation (Interactive Mode Only) */}
        {!isPushToTalk && (
          <div className="flex items-center justify-between text-zinc-400 shrink-0 pb-1">
            <div className="flex items-center gap-2">
              <img src="/logo.png" alt="" className="w-6 h-6 rounded-full object-contain border border-white/10" />
              <span className="font-brand text-[22px] text-white leading-none">
                rusper<span className="text-emerald-400">.</span>
              </span>
            </div>
            <button
              onClick={() => setViewState(viewState === 'settings' ? 'recording' : 'settings')}
              title="Settings"
              aria-label="Settings"
              className="group w-8 h-8 flex items-center justify-center text-zinc-400 hover:text-white cursor-pointer rounded-full bg-white/[0.05] hover:bg-white/10"
            >
              <svg className="transition-transform duration-300 group-hover:rotate-[40deg]" xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <circle cx="12" cy="12" r="3"></circle>
                <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"></path>
              </svg>
            </button>
          </div>
        )}

        {/* Toast Notification Banner (hidden in push-to-talk mode to keep the pill clean) */}
        <AnimatePresence>
          {toast && !isPushToTalk && (
            <motion.div
              initial={{ opacity: 0, y: -10, scale: 0.94 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ type: 'spring', stiffness: 520, damping: 26 }}
              className={`px-3.5 py-1.5 rounded-full text-xs font-ui font-extrabold flex items-center justify-between border ${
                toast.type === 'warning'
                  ? 'bg-amber-950/95 border-amber-600/70 text-amber-200'
                  : toast.type === 'success'
                  ? 'bg-emerald-950/95 border-emerald-600/70 text-emerald-200'
                  : 'bg-zinc-900/95 border-zinc-700 text-white'
              }`}
            >
              <span>{toast.message}</span>
              <button onClick={() => setToast(null)} aria-label="Dismiss" className="ml-2 font-extrabold opacity-70 hover:opacity-100 hover:rotate-90 cursor-pointer">✕</button>
            </motion.div>
          )}
        </AnimatePresence>

        <AnimatePresence>
          {/* State 1: Recording View */}
          {viewState === 'recording' && (
            <motion.div
              key="recording"
              initial={{ opacity: 0, scale: 0.9, y: 4 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.96 }}
              transition={{ type: 'spring', stiffness: 520, damping: 26 }}
              className={`flex ${isPushToTalk ? 'items-center justify-center w-full h-full' : 'flex-col justify-center flex-1 gap-1.5'}`}
            >
              {isPushToTalk ? (
                <div className="flex-1 flex items-center justify-center overflow-hidden w-full h-full px-2">
                  <AudioReactiveWaveform
                    volume={audioVolume}
                    compact={true}
                    showTimer={false}
                  />
                </div>
              ) : (
                <>
                {liveText && (
                  <div
                    ref={liveTextRef}
                    aria-live="polite"
                    className="anim-pop px-1 text-[14px] font-bold text-zinc-100 leading-snug max-h-[42px] overflow-y-auto break-words"
                  >
                    {liveText}
                    <span className="anim-blink ml-0.5 text-emerald-400">▍</span>
                  </div>
                )}
                <div className="flex items-center justify-between gap-3 w-full my-auto">
                  <div className="flex-1 flex items-center justify-center px-1 overflow-hidden">
                    <AudioReactiveWaveform
                      volume={audioVolume}
                      compact={false}
                      showTimer={true}
                      durationSeconds={recordingDuration}
                    />
                  </div>
                  <button
                    onClick={handleStopRecording}
                    title="Done (Enter)"
                    className="skeuo-raised-btn anim-breathe text-[14px] font-ui font-extrabold px-5 py-2.5 rounded-full flex items-center gap-1.5 cursor-pointer select-none text-zinc-950 shrink-0"
                  >
                    <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
                      <polyline points="20 6 9 17 4 12"></polyline>
                    </svg>
                    <span>Done</span>
                    <kbd className="text-[11px] opacity-60 ml-0.5">↵</kbd>
                  </button>
                </div>
                </>
              )}
            </motion.div>
          )}

          {/* State 2: Processing View */}
          {viewState === 'processing' && (
            <motion.div
              key="processing"
              initial={{ opacity: 0, scale: 0.9, y: 4 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.96 }}
              transition={{ type: 'spring', stiffness: 520, damping: 26 }}
              className={`flex items-center justify-center gap-2.5 overflow-hidden ${
                isPushToTalk ? 'flex-1 h-full rounded-full p-0' : 'h-14 rounded-[20px] px-4 my-auto'
              }`}
            >
              <div className="relative w-4 h-4 flex items-center justify-center shrink-0">
                <div className="absolute inset-0 border-[3px] border-white/20 border-t-white rounded-full animate-spin" />
              </div>
              <span className="font-ui font-extrabold text-white text-[14px] truncate">
                {hudMode === 'smart_edit' ? 'Editing…' : 'Got it…'}
              </span>
            </motion.div>
          )}

          {/* State: Writing (streamed text is landing in the target app) */}
          {viewState === 'writing' && (
            <motion.div
              key="writing"
              initial={{ opacity: 0, scale: 0.9, y: 4 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.96 }}
              transition={{ type: 'spring', stiffness: 520, damping: 26 }}
              className={`flex items-center justify-center gap-2.5 overflow-hidden ${
                isPushToTalk ? 'flex-1 h-full rounded-full p-0' : 'h-14 rounded-[20px] px-4 my-auto'
              }`}
            >
              {/* Same spinner as "Transcribing...": the loader stays up until the last text lands */}
              <div className="relative w-4 h-4 flex items-center justify-center shrink-0">
                <div className="absolute inset-0 border-[3px] border-white/20 border-t-emerald-400 rounded-full animate-spin" />
              </div>
              <span className="font-ui font-extrabold text-white text-[14px] truncate">
                {hudMode === 'smart_edit' ? 'Editing…' : 'Writing…'}
              </span>
            </motion.div>
          )}

          {/* State: Moved Away (user switched windows mid-stream) */}
          {viewState === 'moved' && (
            <motion.div
              key="moved"
              initial={{ opacity: 0, scale: 0.85 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.96 }}
              transition={{ type: 'spring', stiffness: 520, damping: 26 }}
              title="You switched windows, so the rest is on your clipboard"
              className={`flex items-center justify-center gap-1.5 overflow-hidden text-amber-300 font-ui text-xs font-bold select-none ${
                isPushToTalk ? 'flex-1 h-full rounded-full px-2' : 'h-14 rounded-[20px] px-4 my-auto'
              }`}
            >
              <span className="truncate">Rest is copied</span>
            </motion.div>
          )}

          {/* State: Injected / Pasted Feedback */}
          {viewState === 'injected' && (
            <motion.div
              key="injected"
              initial={{ opacity: 0, scale: 0.85 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.96 }}
              transition={{ type: 'spring', stiffness: 520, damping: 26 }}
              className={`flex items-center justify-center gap-1.5 overflow-hidden text-emerald-400 font-ui text-[13px] font-extrabold select-none ${
                isPushToTalk ? 'flex-1 h-full rounded-full p-0' : 'h-14 rounded-[20px] px-4 my-auto'
              }`}
            >
              <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
                <polyline points="20 6 9 17 4 12"></polyline>
              </svg>
              <span>Pasted!</span>
            </motion.div>
          )}

          {/* State: No Speech Detected Feedback */}
          {viewState === 'no_speech' && (
            <motion.div
              key="no_speech"
              initial={{ opacity: 0, scale: 0.85 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.96 }}
              transition={{ type: 'spring', stiffness: 520, damping: 26 }}
              className={`flex items-center justify-center gap-1.5 overflow-hidden text-amber-300 font-ui text-[13px] font-bold select-none ${
                isPushToTalk ? 'flex-1 h-full rounded-full p-0' : 'h-14 rounded-[20px] px-4 my-auto'
              }`}
            >
              <span>Didn't catch that</span>
            </motion.div>
          )}

          {/* State 3: Review View (Interactive Mode) */}
          {viewState === 'review' && (
            <motion.div
              key="review"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ type: 'spring', stiffness: 520, damping: 26 }}
              className="flex flex-col justify-between flex-1 gap-2 pt-0.5"
            >
              <div
                ref={reviewTextRef}
                aria-live="polite"
                className="skeuo-inner-socket px-4 py-2.5 rounded-[18px] text-[14px] font-bold text-zinc-100 max-h-24 overflow-y-auto break-words leading-snug select-text"
              >
                {resultText}
                {isStreaming && <span className="anim-blink ml-0.5 text-emerald-400">▍</span>}
              </div>

              <div className="flex items-center justify-end gap-2 pt-0.5">
                {isStreaming && (
                  <span className="mr-auto flex items-center gap-1.5 text-[12px] font-extrabold text-zinc-400">
                    <span className="relative w-3 h-3">
                      <span className="absolute inset-0 border-2 border-white/20 border-t-emerald-400 rounded-full animate-spin" />
                    </span>
                    Tidying…
                  </span>
                )}
                <button
                  onClick={handleRedoRecording}
                  disabled={isStreaming}
                  title="Redo (R)"
                  className="disabled:opacity-40 disabled:cursor-not-allowed skeuo-raised-btn-dark font-ui text-[13px] px-2.5 py-1.5 rounded-full cursor-pointer text-zinc-200 flex items-center gap-1 hover:text-white"
                >
                  <span>Redo</span>
                  <kbd className="text-[11px] text-zinc-400">R</kbd>
                </button>
                <button
                  onClick={handleCancelPopover}
                  title="Cancel (Esc)"
                  className="skeuo-raised-btn-dark font-ui text-[13px] px-2.5 py-1.5 rounded-full cursor-pointer text-zinc-200 hover:text-white"
                >
                  Cancel <kbd className="text-[11px] text-zinc-400">Esc</kbd>
                </button>
                <button
                  onClick={handleAcceptText}
                  disabled={isStreaming}
                  title="Paste (Enter)"
                  className="disabled:opacity-40 disabled:cursor-not-allowed skeuo-raised-btn font-ui text-[13px] font-extrabold px-3.5 py-1.5 rounded-full cursor-pointer flex items-center gap-1 tracking-tight text-zinc-950"
                >
                  <span>Paste</span>
                  <kbd className="text-[11px] opacity-60">↵</kbd>
                </button>
              </div>
            </motion.div>
          )}

          {/* State 4: Settings View */}
          {viewState === 'settings' && (
            <motion.form
              key="settings"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ type: 'spring', stiffness: 520, damping: 26 }}
              onSubmit={handleSaveApiKey}
              className="flex flex-col gap-2 py-0.5"
            >
              <div className="flex items-center justify-between">
                <label className="font-ui text-[14px] font-extrabold text-zinc-100">Paste your key</label>
                <button
                  type="button"
                  onClick={() => openExternalUrl('https://aistudio.google.com/apikey')}
                  className="font-ui text-xs text-zinc-400 hover:text-white underline cursor-pointer transition flex items-center gap-1"
                  title="Open Google AI Studio in your default browser to create an API key (a Groq gsk_ key also works)"
                >
                  Get one free ↗
                </button>
              </div>

              <div className="relative flex items-center">
                <input
                  type={showApiKey ? 'text' : 'password'}
                  value={apiKeyInput}
                  onChange={(e) => setApiKeyInput(e.target.value)}
                  placeholder="AIza... (or a Groq gsk_ key)"
                  className="skeuo-sub-well w-full rounded-full px-4 py-2 pr-14 text-[13px] text-white placeholder-zinc-500 focus:outline-none"
                />
                <button
                  type="button"
                  onClick={() => setShowApiKey(!showApiKey)}
                  className="absolute right-3 text-zinc-400 hover:text-white text-[11px] font-extrabold cursor-pointer"
                  title={showApiKey ? 'Hide Key' : 'Show Key'}
                >
                  {showApiKey ? 'Hide' : 'Show'}
                </button>
              </div>

              {saveStatus && (
                <span className="font-ui text-xs text-zinc-300 font-bold">{saveStatus}</span>
              )}

              <div className="flex items-center justify-end gap-2 mt-0.5">
                <button
                  type="button"
                  onClick={() => setViewState('recording')}
                  className="skeuo-raised-btn-dark font-ui text-[13px] px-3 py-1.5 rounded-full text-zinc-300 cursor-pointer"
                >
                  Back
                </button>
                <button
                  type="submit"
                  className="skeuo-raised-btn font-ui text-[13px] font-extrabold px-4 py-1.5 rounded-full cursor-pointer transition text-zinc-950"
                >
                  Save
                </button>
              </div>
            </motion.form>
          )}
        </AnimatePresence>
      </motion.div>
    </main>
  );
}

