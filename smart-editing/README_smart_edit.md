# Voice Smart Edit — Integration Notes

Implements test category #1 from `test.md`: highlight text anywhere, press a
hotkey, speak a transform instruction, and have the selection rewritten in
place.

## Files

| File | What it is |
|---|---|
| `src-tauri/src/smart_edit.rs` | New module. Add as-is. |
| `src-tauri/src/injector_ADDITIONS.rs` | Two new functions — copy into `injector.rs`. |
| `src-tauri/src/groq_ADDITIONS.rs` | New persona + LLM call — copy into `groq.rs`. |
| `src-tauri/src/lib_and_state_and_commands_ADDITIONS.rs` | State fields, IPC commands, hotkey handling — split across `state.rs`, `commands.rs`, `lib.rs` per the section headers inside. |
| `src/App_ADDITIONS.tsx` | HUD state + banner for showing what's being edited. |

None of these are drop-in-and-compile — your actual `injector.rs`/`groq.rs`
have private helpers (modifier release, the LLM fallback loop) with names I
don't have visibility into. Wire the new functions to call your existing
ones; the logic and prompt are complete as written.

## How it works

1. **Second hotkey** (default `Ctrl+Alt+Space`, configurable like the main
   one) is registered independently of your normal dictation hotkey.
2. **On press**: snapshot the clipboard → write a sentinel value → check
   `context::get_active_app_context()` to decide `Ctrl+C` vs `Ctrl+Shift+C`
   (terminals bind plain Ctrl+C to SIGINT) → synthesize the copy → poll the
   clipboard up to ~270ms for it to change away from the sentinel. That's
   your captured selection, or `None` if nothing was highlighted.
3. Recording starts exactly like normal dictation. The HUD gets an
   `ui-state` event with `mode: "smart_edit"` and a 80-char preview of the
   captured selection, so the user can see *what* they're about to edit
   while they're still talking.
4. **On release**: transcribe the spoken instruction via Whisper as usual,
   then call `refine_selection_edit(original, instruction)` — a dedicated
   prompt that returns *only* the transformed text, not a chat-style reply.
5. Paste back via your existing `simulate_paste()` — no changes needed
   there. Since the original selection is still active in the target app,
   the paste replaces it directly.
6. **No selection detected** → falls back to `refine_text_with_llm`
   (normal free dictation), so the hotkey never dead-ends.
7. **Cancelled / failed** → `smart_edit::restore_clipboard()` puts the
   user's original clipboard content back so nothing is silently lost.

## Dashboard changes (optional, not included as code)

Add a second row under **⌨️ Hotkeys & Overlay** for the Smart Edit trigger,
using the same preset/custom-builder UI you already have — just pointed at
`get_saved_smart_edit_hotkey` / `save_smart_edit_hotkey` instead.

## Known edge cases to test against `test.md` §1

- Apps with no Ctrl+C binding at all (rare, but some canvas-based editors)
  → falls back to free dictation, as designed.
- Selection spanning across the boundary Whisper hallucination filter
  (empty instruction) → same `is_meaningful_speech` guard as normal
  dictation, selection is left untouched, clipboard restored.
- Very long selections (multi-paragraph) → no truncation applied before
  sending to the LLM; consider a soft cap (e.g. 8k chars) if you want to
  bound latency/cost, trimming from the middle with a marker so instructions
  like "shorten this" still have head+tail context.
- User moves focus away from the target field between capture and paste
  (e.g. alt-tabs mid-recording) → `injector::save_active_foreground_window()`
  + focus restoration in `simulate_paste()` already handles this the same
  way normal dictation does.
