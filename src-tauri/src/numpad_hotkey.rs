//! Numpad Enter and Numpad . as the talk key.
//!
//! The normal hotkey path (`RegisterHotKey`) can't do these: it sees Numpad
//! Enter as plain Enter (so both Enter keys would be hijacked), and Numpad .
//! turns into Delete when NumLock is off. A low-level keyboard hook sees the
//! hardware scan code and the "extended key" flag, which tell them apart.

use tauri::AppHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumpadKey {
    Enter,
    Decimal,
}

impl NumpadKey {
    /// Accepts the names the Dashboard saves ("Numpad Enter", "Numpad .").
    pub fn parse(name: &str) -> Option<Self> {
        let n: String = name.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
        match n.as_str() {
            "numpadenter" => Some(Self::Enter),
            "numpad." | "numpaddot" | "numpaddecimal" | "numpaddel" => Some(Self::Decimal),
            _ => None,
        }
    }

    /// Numpad Enter is Enter's scan code with the extended flag; Numpad . is
    /// Delete's scan code without it (the arrow-cluster Delete is extended).
    pub fn matches(self, scan_code: u32, extended: bool) -> bool {
        match self {
            Self::Enter => scan_code == 0x1C && extended,
            Self::Decimal => scan_code == 0x53 && !extended,
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::NumpadKey;
    use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Mutex, OnceLock};
    use tauri::AppHandle;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW, TranslateMessage,
        UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL,
        WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    /// 0 = none, 1 = Numpad Enter, 2 = Numpad .
    static ACTIVE: AtomicU8 = AtomicU8::new(0);
    /// Thread running the hook's message loop (0 = not running).
    static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
    /// Key edges go to a worker thread so the hook returns immediately
    /// (Windows removes hooks that take too long).
    static EDGES: OnceLock<Mutex<Sender<bool>>> = OnceLock::new();

    fn active_key() -> Option<NumpadKey> {
        match ACTIVE.load(Ordering::SeqCst) {
            1 => Some(NumpadKey::Enter),
            2 => Some(NumpadKey::Decimal),
            _ => None,
        }
    }

    unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            if let Some(key) = active_key() {
                let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
                let injected = kb.flags & LLKHF_INJECTED != 0;
                let extended = kb.flags & LLKHF_EXTENDED != 0;
                if !injected && key.matches(kb.scanCode, extended) {
                    let msg = wparam as u32;
                    let pressed = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                    let released = msg == WM_KEYUP || msg == WM_SYSKEYUP;
                    if pressed || released {
                        if let Some(tx) = EDGES.get() {
                            if let Ok(tx) = tx.lock() {
                                let _ = tx.send(pressed);
                            }
                        }
                    }
                    // Swallow it: the talk key must not also type Enter or ".".
                    return 1;
                }
            }
        }
        CallNextHookEx(0, code, wparam, lparam)
    }

    fn module_handle() -> isize {
        extern "C" {
            static __ImageBase: windows_sys::Win32::System::SystemServices::IMAGE_DOS_HEADER;
        }
        unsafe { &__ImageBase as *const _ as isize }
    }

    pub fn set(app: &AppHandle, key: Option<NumpadKey>) {
        ACTIVE.store(
            match key {
                None => 0,
                Some(NumpadKey::Enter) => 1,
                Some(NumpadKey::Decimal) => 2,
            },
            Ordering::SeqCst,
        );

        EDGES.get_or_init(|| {
            let (tx, rx) = channel::<bool>();
            let app = app.clone();
            std::thread::spawn(move || {
                for pressed in rx {
                    crate::handle_hotkey(&app, pressed);
                }
            });
            Mutex::new(tx)
        });

        let running = HOOK_THREAD.load(Ordering::SeqCst);
        match (key.is_some(), running != 0) {
            (true, false) => {
                std::thread::spawn(|| unsafe {
                    let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), module_handle(), 0);
                    if hook == 0 {
                        eprintln!("Numpad hotkey: could not install keyboard hook");
                        return;
                    }
                    HOOK_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
                    let mut msg: MSG = std::mem::zeroed();
                    while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    UnhookWindowsHookEx(hook);
                    HOOK_THREAD.store(0, Ordering::SeqCst);
                });
            }
            (false, true) => unsafe {
                PostThreadMessageW(running, WM_QUIT, 0, 0);
            },
            _ => {}
        }
    }
}

/// Makes `key` the talk key (installing the keyboard hook), or turns the hook
/// off with `None`.
pub fn set_numpad_hotkey(app: &AppHandle, key: Option<NumpadKey>) {
    #[cfg(windows)]
    imp::set(app, key);
    #[cfg(not(windows))]
    let _ = (app, key);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_parse() {
        assert_eq!(NumpadKey::parse("Numpad Enter"), Some(NumpadKey::Enter));
        assert_eq!(NumpadKey::parse("numpadenter"), Some(NumpadKey::Enter));
        assert_eq!(NumpadKey::parse("Numpad ."), Some(NumpadKey::Decimal));
        assert_eq!(NumpadKey::parse("Numpad Decimal"), Some(NumpadKey::Decimal));
        assert_eq!(NumpadKey::parse("Enter"), None);
        assert_eq!(NumpadKey::parse("ScrollLock"), None);
    }

    #[test]
    fn numpad_enter_is_not_main_enter() {
        assert!(NumpadKey::Enter.matches(0x1C, true));
        assert!(!NumpadKey::Enter.matches(0x1C, false), "main Enter must pass through");
    }

    #[test]
    fn numpad_dot_is_not_delete() {
        assert!(NumpadKey::Decimal.matches(0x53, false), "Numpad . (NumLock on or off)");
        assert!(!NumpadKey::Decimal.matches(0x53, true), "the Delete key must pass through");
        assert!(!NumpadKey::Decimal.matches(0x1C, true));
    }
}
