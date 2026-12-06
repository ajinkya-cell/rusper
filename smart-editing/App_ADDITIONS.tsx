// ── Additions to src/App.tsx ───────────────────────────────────────────

type HudMode = "dictate" | "smart_edit";

interface UiStateEvent {
  state: "recording" | "processing" | "review" | "settings" | "idle";
  mode?: HudMode;
  hasSelection?: boolean;
  selectionPreview?: string;
  error?: string;
}

// Add alongside your existing hudState useState:
const [mode, setMode] = useState<HudMode>("dictate");
const [hasSelection, setHasSelection] = useState(false);
const [selectionPreview, setSelectionPreview] = useState("");

// Extend (or add alongside) your existing "ui-state" listener:
useEffect(() => {
  const unlistenPromise = listen<UiStateEvent>("ui-state", (event) => {
    const { state: nextState, mode: nextMode, hasSelection: sel, selectionPreview: preview } =
      event.payload;

    setHudState(nextState);
    setMode(nextMode ?? "dictate");
    setHasSelection(!!sel);
    setSelectionPreview(preview ?? "");
  });
  return () => {
    unlistenPromise.then((unlisten) => unlisten());
  };
}, []);

// In the "recording" render branch, above the waveform, surface what's
// about to be edited (or that nothing was selected, so this will just be
// a normal dictation):
{hudState === "recording" && mode === "smart_edit" && (
  <div className="smart-edit-banner">
    {hasSelection ? (
      <>
        <span className="smart-edit-label">Editing selection</span>
        <span className="smart-edit-preview">
          "{selectionPreview}
          {selectionPreview.length >= 80 ? "…" : ""}"
        </span>
      </>
    ) : (
      <span className="smart-edit-label">
        No text selected — dictating fresh instead
      </span>
    )}
  </div>
)}

// Minimal CSS to drop into index.css:
//
// .smart-edit-banner {
//   display: flex;
//   flex-direction: column;
//   gap: 2px;
//   font-family: "DM Sans", sans-serif;
//   font-size: 11px;
//   color: rgba(255, 255, 255, 0.6);
//   padding: 4px 10px;
// }
// .smart-edit-label {
//   font-weight: 600;
//   color: rgba(255, 255, 255, 0.85);
// }
// .smart-edit-preview {
//   font-family: "JetBrains Mono", monospace;
//   font-size: 10px;
//   white-space: nowrap;
//   overflow: hidden;
//   text-overflow: ellipsis;
//   max-width: 260px;
// }
