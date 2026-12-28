use crate::{config::*, engine::KeyEvent, runtime};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
};
use windows::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
thread_local! {
    static PRESSED: RefCell<HashSet<u32>> = RefCell::new(HashSet::new());
    // The shell has seen an injected key-up, but BeaconHop still owns this physical gesture.
    static MASKED_WIN: Cell<u8> = const { Cell::new(0) };
}
const WIN_KEYS: [(VIRTUAL_KEY, u8); 2] = [(VK_LWIN, 1), (VK_RWIN, 2)];
const MENU_MASK: usize = 0x42484f50;
static READY: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);
pub fn is_ready() -> bool {
    READY.load(Ordering::Acquire)
}

fn name(code: u32) -> String {
    match code {
        65..=90 | 48..=57 => char::from_u32(code).unwrap().to_string(),
        9 => "Tab".into(),
        13 => "Enter".into(),
        27 => "Escape".into(),
        32 => "Space".into(),
        33 => "PageUp".into(),
        34 => "PageDown".into(),
        112..=135 => format!("F{}", code - 111),
        186 => ";".into(),
        187 => "=".into(),
        188 => ",".into(),
        189 => "-".into(),
        190 => ".".into(),
        191 => "/".into(),
        219 => "[".into(),
        221 => "]".into(),
        222 => "'".into(),
        192 => "Backquote".into(),
        220 => "Backslash".into(),
        8 => "Backspace".into(),
        37 => "ArrowLeft".into(),
        38 => "ArrowUp".into(),
        39 => "ArrowRight".into(),
        40 => "ArrowDown".into(),
        18 | 164 | 165 => "Alt".into(),
        17 | 162 | 163 => "Control".into(),
        91 | 92 => "Super".into(),
        16 | 160 | 161 => "Shift".into(),
        _ => "Unknown".into(),
    }
}

fn injected_key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                dwExtraInfo: MENU_MASK,
                ..Default::default()
            },
        },
    }
}

unsafe fn mask_system_gesture(win: u8, alt: bool) {
    if win == 0 && !alt {
        return;
    }
    // The dummy key prevents opening Start or the Alt menu on modifier release.
    // Releasing Win in the system also covers global hotkeys that observe the
    // chord separately from BeaconHop's hook, such as the Game Bar binding.
    let dummy = VIRTUAL_KEY(0xE8);
    let mut inputs = [
        injected_key(dummy, KEYBD_EVENT_FLAGS(0)),
        injected_key(dummy, KEYEVENTF_KEYUP),
        INPUT::default(),
        INPUT::default(),
    ];
    let mut count = 2;
    for (vk, bit) in WIN_KEYS {
        if win & bit != 0 {
            inputs[count] = injected_key(vk, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY);
            count += 1;
        }
    }
    let sent = SendInput(&inputs[..count], std::mem::size_of::<INPUT>() as i32);
    MASKED_WIN.with(|masked| {
        let released = WIN_KEYS
            .into_iter()
            .filter(|(_, bit)| win & bit != 0)
            .take(sent.saturating_sub(2) as usize)
            .fold(0, |keys, (_, bit)| keys | bit);
        masked.set(masked.get() | released);
    });
}

unsafe extern "system" fn callback(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        let message = w.0 as u32;
        if matches!(message, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP) {
            let event = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if event.dwExtraInfo == MENU_MASK {
                return CallNextHookEx(None, code, w, l);
            }
            // Lock keys must reach the system and any other keyboard hooks.
            if [VK_CAPITAL, VK_NUMLOCK, VK_SCROLL]
                .iter()
                .any(|key| event.vkCode == u32::from(key.0))
            {
                return CallNextHookEx(None, code, w, l);
            }
            let down = matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN);
            let key = name(event.vkCode);
            let repeat = PRESSED.with(|p| {
                let mut p = p.borrow_mut();
                if down {
                    !p.insert(event.vkCode)
                } else {
                    p.remove(&event.vkCode);
                    false
                }
            });
            let masked_win = MASKED_WIN.with(Cell::get);
            let mut held_win = 0;
            let mut masked_event = false;
            for (vk, bit) in WIN_KEYS {
                if event.vkCode == u32::from(vk.0) {
                    masked_event = masked_win & bit != 0;
                    if !down && masked_event {
                        MASKED_WIN.with(|keys| keys.set(masked_win & !bit));
                    }
                    if down {
                        held_win |= bit;
                    }
                } else if masked_win & bit != 0 || GetAsyncKeyState(vk.0 as i32) < 0 {
                    held_win |= bit;
                }
            }
            let mut modifiers = if held_win != 0 { SUPER } else { 0 };
            for (left, right, bit) in [
                (VK_LMENU, VK_RMENU, ALT),
                (VK_LCONTROL, VK_RCONTROL, CTRL),
                (VK_LSHIFT, VK_RSHIFT, SHIFT),
            ] {
                let state = |vk: VIRTUAL_KEY| {
                    if event.vkCode == vk.0 as u32 {
                        down
                    } else {
                        GetAsyncKeyState(vk.0 as i32) < 0
                    }
                };
                if state(left) || state(right) {
                    modifiers |= bit;
                }
            }
            let consumed = runtime::key(KeyEvent {
                key,
                code: event.vkCode,
                modifiers,
                down,
                repeat,
            });
            if masked_event && !down {
                // Other hooks can ignore synthetic input. They still need the
                // original key-up to balance the Win key-down they observed.
                return CallNextHookEx(None, code, w, l);
            }
            if consumed {
                if down && !repeat {
                    mask_system_gesture(held_win & !masked_win, modifiers & ALT != 0);
                }
                return LRESULT(1);
            }
            if masked_event {
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, w, l)
}
pub fn init(_: tauri::AppHandle) {
    std::thread::Builder::new()
        .name("keyboard-hook".into())
        .spawn(|| unsafe {
            THREAD.store(
                windows::Win32::System::Threading::GetCurrentThreadId(),
                Ordering::Release,
            );
            let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(callback), None, 0) else {
                log::error!("Could not install keyboard hook");
                return;
            };
            READY.store(true, Ordering::Release);
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            let _ = UnhookWindowsHookEx(hook);
            READY.store(false, Ordering::Release);
        })
        .expect("keyboard hook thread");
}
pub fn cleanup() {
    let id = THREAD.load(Ordering::Acquire);
    if id != 0 {
        unsafe {
            let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}
