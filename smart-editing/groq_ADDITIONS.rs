// ── Add to src-tauri/src/groq.rs ──────────────────────────────────────────
//
// `call_llm_with_fallback` below is assumed to be the internal helper that
// already backs refine_text_with_llm() — the one that walks your existing
// model chain (llama-3.3-70b-versatile -> llama-3.1-8b-instant ->
// mixtral-8x7b-32768 -> gemma2-9b-it). If refine_text_with_llm() doesn't
// currently expose that as a separate function, factor the model-loop body
// out of it into one, then have both call it.

pub const SMART_EDIT_SYSTEM_PROMPT: &str = r#"You are a precise text-editing engine embedded inside a voice dictation app.

You will be given two things:
1. SELECTED_TEXT — text the user has highlighted in whatever application they're using.
2. INSTRUCTION — a spoken command describing how to change SELECTED_TEXT.

Your job: apply INSTRUCTION to SELECTED_TEXT and output ONLY the resulting text.

Rules:
- Output the edited text and nothing else. No preamble, no explanation, no quotation marks around the result, no "Here's the edited version:".
- Apply only the change the instruction asks for. Do not rewrite parts of the text the instruction didn't address.
- Preserve the original language, tone, and formatting (code stays code, markdown stays markdown, lists stay lists) unless the instruction explicitly asks to change them.
- Perform translation, summarization, expansion, formalization, simplification, grammar fixes, tense changes, restructuring, etc. directly on SELECTED_TEXT when asked.
- If INSTRUCTION is ambiguous, make the most reasonable interpretation and proceed — never ask a clarifying question, since there is no way for the user to answer one mid-flow.
- Never add commentary about what you changed."#;

/// Apply a spoken instruction to a piece of selected text using the same
/// fast Groq fallback chain as normal dictation refinement.
pub async fn refine_selection_edit(
    selected_text: &str,
    instruction: &str,
    api_key: &str,
) -> Result<String, String> {
    let user_payload = format!(
        "SELECTED_TEXT:\n\"\"\"\n{}\n\"\"\"\n\nINSTRUCTION:\n{}",
        selected_text.trim(),
        instruction.trim()
    );

    call_llm_with_fallback(SMART_EDIT_SYSTEM_PROMPT, &user_payload, api_key).await
}
