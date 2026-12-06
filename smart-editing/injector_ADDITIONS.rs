// ── Add to src-tauri/src/injector.rs ──────────────────────────────────────
//
// These reuse whatever helpers simulate_paste() already has for querying
// held modifiers (GetAsyncKeyState) and releasing them before injecting a
// synthetic combo — rename `release_stray_modifiers` / `push_key_event`
// below to match your existing private helper names if they differ.
//
// VK_SHIFT = 0x10, VK_CONTROL = 0x11 (already used elsewhere in this file
// per the architecture doc's modifier-query list).

/// Synthesize Ctrl+C — copy, for standard text controls.
pub fn simulate_copy() {
    unsafe {
        release_stray_modifiers();

        let mut inputs: Vec<INPUT> = Vec::with_capacity(4);
        push_key_event(&mut inputs, VK_CONTROL, false); // Ctrl down
        push_key_event(&mut inputs, 0x43, false); // 'C' down
        push_key_event(&mut inputs, 0x43, true); // 'C' up
        push_key_event(&mut inputs, VK_CONTROL, true); // Ctrl up

        SendInput(
            inputs.len() as u32,
            inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

/// Synthesize Ctrl+Shift+C — copy, for terminal emulators (Windows
/// Terminal, PowerShell, WezTerm, Alacritty...) where plain Ctrl+C is
/// bound to SIGINT/break instead of copy.
pub fn simulate_copy_terminal() {
    unsafe {
        release_stray_modifiers();

        let mut inputs: Vec<INPUT> = Vec::with_capacity(6);
        push_key_event(&mut inputs, VK_CONTROL, false);
        push_key_event(&mut inputs, VK_SHIFT, false);
        push_key_event(&mut inputs, 0x43, false);
        push_key_event(&mut inputs, 0x43, true);
        push_key_event(&mut inputs, VK_SHIFT, true);
        push_key_event(&mut inputs, VK_CONTROL, true);

        SendInput(
            inputs.len() as u32,
            inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}
