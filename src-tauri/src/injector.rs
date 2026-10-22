use arboard::Clipboard;
use std::thread;
use std::time::Duration;

#[cfg(target_os = "windows")]
use windows_sys::Win32::Foundation::HWND;
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
};
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetForegroundWindow, SetForegroundWindow,
};

use std::sync::atomic::{AtomicIsize, Ordering};

static LAST_TARGET_HWND: AtomicIsize = AtomicIsize::new(0);

pub fn save_active_foreground_window() {
    #[cfg(target_os = "windows")]
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd != 0 {
            LAST_TARGET_HWND.store(hwnd, Ordering::SeqCst);
        }
    }
}

pub fn restore_active_foreground_window() {
    #[cfg(target_os = "windows")]
    unsafe {
        let hwnd = LAST_TARGET_HWND.load(Ordering::SeqCst);
        if hwnd != 0 {
            let hwnd_val = hwnd as HWND;
            let _ = BringWindowToTop(hwnd_val);
            let _ = SetForegroundWindow(hwnd_val);
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(dead_code)]
fn create_keydown_input(vk: u16) -> INPUT {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::MapVirtualKeyW;
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: unsafe { MapVirtualKeyW(vk as u32, 0) as u16 },
                dwFlags: 0,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(target_os = "windows")]
fn create_keyup_input(vk: u16) -> INPUT {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, KEYEVENTF_KEYUP};
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: unsafe { MapVirtualKeyW(vk as u32, 0) as u16 },
                dwFlags: KEYEVENTF_KEYUP,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(target_os = "windows")]
pub fn suppress_alt_menu_activation() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        VK_LMENU, VK_MENU, VK_RMENU,
    };

    let is_alt_down = (unsafe { GetAsyncKeyState(VK_MENU as i32) } as u16 & 0x8000) != 0
        || (unsafe { GetAsyncKeyState(VK_LMENU as i32) } as u16 & 0x8000) != 0
        || (unsafe { GetAsyncKeyState(VK_RMENU as i32) } as u16 & 0x8000) != 0;

    if is_alt_down {
        unsafe {
            // Send harmless dummy key event (VK_NONAME: 0xFC) to satisfy Windows that another key was struck with Alt, preventing SC_KEYMENU without cancelling text selections
            let mut dummy = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: 0xFC, // VK_NONAME
                            wScan: 0,
                            dwFlags: 0,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: 0xFC,
                            wScan: 0,
                            dwFlags: KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
            ];
            SendInput(2, dummy.as_mut_ptr(), std::mem::size_of::<INPUT>() as i32);
            thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn suppress_alt_menu_activation() {}

#[cfg(target_os = "windows")]
pub fn release_stray_modifiers() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
        VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE,
    };

    suppress_alt_menu_activation();

    unsafe {
        let mut inputs: Vec<INPUT> = Vec::with_capacity(32);

        let is_space_down = (GetAsyncKeyState(VK_SPACE as i32) as u16 & 0x8000) != 0;
        let is_shift_down = (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_LSHIFT as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_RSHIFT as i32) as u16 & 0x8000) != 0;
        let is_alt_down = (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_LMENU as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_RMENU as i32) as u16 & 0x8000) != 0;
        let is_win_down = ((GetAsyncKeyState(VK_LWIN as i32) as u16 & 0x8000) != 0)
            || ((GetAsyncKeyState(VK_RWIN as i32) as u16 & 0x8000) != 0);
        let is_ctrl_down = (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_LCONTROL as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_RCONTROL as i32) as u16 & 0x8000) != 0;

        if is_space_down {
            inputs.push(create_keyup_input(VK_SPACE));
        }
        if is_shift_down {
            inputs.push(create_keyup_input(VK_SHIFT));
            inputs.push(create_keyup_input(VK_LSHIFT));
            inputs.push(create_keyup_input(VK_RSHIFT));
        }
        if is_alt_down {
            inputs.push(create_keyup_input(VK_MENU));
            inputs.push(create_keyup_input(VK_LMENU));
            inputs.push(create_keyup_input(VK_RMENU));
        }
        if is_win_down {
            inputs.push(create_keyup_input(VK_LWIN));
            inputs.push(create_keyup_input(VK_RWIN));
        }
        if is_ctrl_down {
            inputs.push(create_keyup_input(VK_CONTROL));
            inputs.push(create_keyup_input(VK_LCONTROL));
            inputs.push(create_keyup_input(VK_RCONTROL));
        }

        if !inputs.is_empty() {
            SendInput(inputs.len() as u32, inputs.as_mut_ptr(), std::mem::size_of::<INPUT>() as i32);
            thread::sleep(Duration::from_millis(15));
        }
    }
}

#[cfg(target_os = "windows")]
fn push_key_event(inputs: &mut Vec<INPUT>, vk: u16, is_up: bool) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, KEYEVENTF_KEYUP};
    let scan = unsafe { MapVirtualKeyW(vk as u32, 0) as u16 };
    let dw_flags = if is_up { KEYEVENTF_KEYUP } else { 0 };
    inputs.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: dw_flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    });
}

#[cfg(target_os = "windows")]
pub fn simulate_copy() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL;
    release_stray_modifiers();
    unsafe {
        let mut down_inputs: Vec<INPUT> = Vec::with_capacity(2);
        push_key_event(&mut down_inputs, VK_CONTROL, false); // Ctrl down
        push_key_event(&mut down_inputs, 0x43, false); // 'C' down
        SendInput(
            down_inputs.len() as u32,
            down_inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );

        thread::sleep(Duration::from_millis(15));

        let mut up_inputs: Vec<INPUT> = Vec::with_capacity(2);
        push_key_event(&mut up_inputs, 0x43, true);  // 'C' up
        push_key_event(&mut up_inputs, VK_CONTROL, true);  // Ctrl up
        SendInput(
            up_inputs.len() as u32,
            up_inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn simulate_copy() {}

#[cfg(target_os = "windows")]
pub fn simulate_copy_terminal() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_SHIFT};
    release_stray_modifiers();
    unsafe {
        let mut down_inputs: Vec<INPUT> = Vec::with_capacity(3);
        push_key_event(&mut down_inputs, VK_CONTROL, false);
        push_key_event(&mut down_inputs, VK_SHIFT, false);
        push_key_event(&mut down_inputs, 0x43, false);
        SendInput(
            down_inputs.len() as u32,
            down_inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );

        thread::sleep(Duration::from_millis(15));

        let mut up_inputs: Vec<INPUT> = Vec::with_capacity(3);
        push_key_event(&mut up_inputs, 0x43, true);
        push_key_event(&mut up_inputs, VK_SHIFT, true);
        push_key_event(&mut up_inputs, VK_CONTROL, true);
        SendInput(
            up_inputs.len() as u32,
            up_inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn simulate_copy_terminal() {}

#[cfg(target_os = "windows")]
pub fn simulate_paste() -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL;

    release_stray_modifiers();

    unsafe {
        let mut inputs: Vec<INPUT> = Vec::with_capacity(4);
        push_key_event(&mut inputs, VK_CONTROL, false); // Ctrl down
        push_key_event(&mut inputs, 0x56, false); // 'V' down
        push_key_event(&mut inputs, 0x56, true);  // 'V' up
        push_key_event(&mut inputs, VK_CONTROL, true);  // Ctrl up

        let sent = SendInput(
            inputs.len() as u32,
            inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );

        if sent != inputs.len() as u32 {
            return Err("Failed to send paste keystrokes via SendInput".to_string());
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn simulate_undo() -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, KEYEVENTF_KEYUP, VK_CONTROL,
    };

    unsafe {
        let z_vk = b'Z' as u16;
        let z_scan = MapVirtualKeyW(z_vk as u32, 0) as u16;
        let ctrl_scan = MapVirtualKeyW(VK_CONTROL as u32, 0) as u16;

        let mut inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_CONTROL,
                        wScan: ctrl_scan,
                        dwFlags: 0,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: z_vk,
                        wScan: z_scan,
                        dwFlags: 0,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: z_vk,
                        wScan: z_scan,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_CONTROL,
                        wScan: ctrl_scan,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];

        let sent = SendInput(
            inputs.len() as u32,
            inputs.as_mut_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );

        if sent != inputs.len() as u32 {
            return Err("Failed to send undo keystrokes via SendInput".to_string());
        }
    }
    Ok(())
}

/// True while the window we saved at hotkey-press time still has focus.
pub fn target_still_foreground() -> bool {
    #[cfg(target_os = "windows")]
    unsafe {
        let target = LAST_TARGET_HWND.load(Ordering::SeqCst);
        target == 0 || GetForegroundWindow() == target
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}

pub fn copy_and_inject_text(text: &str) -> Result<(), String> {
    // 1. Copy to OS Clipboard
    let mut clipboard = Clipboard::new().map_err(|e| format!("Clipboard error: {}", e))?;
    clipboard.set_text(text).map_err(|e| format!("Failed to set clipboard: {}", e))?;

    // 2. Restore active window focus
    restore_active_foreground_window();

    // 3. Short sleep to allow OS window focus transition
    thread::sleep(Duration::from_millis(60));

    // 4. Native Paste keystroke
    #[cfg(target_os = "windows")]
    {
        simulate_paste()?;
        thread::sleep(Duration::from_millis(60));
    }

    #[cfg(not(target_os = "windows"))]
    {
        use enigo::{Direction, Enigo, Key, Keyboard, Settings};
        let mut enigo = Enigo::new(&Settings::default()).map_err(|e| format!("Enigo init error: {:?}", e))?;
        #[cfg(target_os = "macos")]
        let modifier = Key::Meta;
        #[cfg(not(target_os = "macos"))]
        let modifier = Key::Control;

        let _ = enigo.key(modifier, Direction::Press);
        let _ = enigo.key(Key::Unicode('v'), Direction::Click);
        let _ = enigo.key(modifier, Direction::Release);
    }

    Ok(())
}


