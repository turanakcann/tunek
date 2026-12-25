//! Caps Lock'un değiştiğini duyar. Ham girdi kullanılır, çünkü klavye kancası
//! her tuşa gecikme ekler. Caps Lock dışındaki tuşlar okunduğu anda atılır.
//!
//! Windows tuşu kancası çalışıyorsa bu kapalı olmalı: ham girdi dinleyen bir
//! sürecin kendi penceresi öndeyken Windows o sürecin kancasını çağırmıyor.
//! O zaman Caps Lock'u da `winkey` duyurur.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::RI_KEY_BREAK;

pub fn listen(hwnd: HWND, on: bool) {
    let keyboard = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 6,
        dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
        // Kaldırırken hedef boş olmalı.
        hwndTarget: if on { hwnd } else { HWND::default() },
    };
    unsafe {
        let _ = RegisterRawInputDevices(&[keyboard], size_of::<RAWINPUTDEVICE>() as u32);
    }
}

/// Bu girdi bırakılan Caps Lock tuşu mu?
pub fn released(lp: LPARAM) -> bool {
    let mut raw = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    unsafe {
        let head = size_of::<RAWINPUTHEADER>() as u32;
        let n = GetRawInputData(HRAWINPUT(lp.0 as _), RID_INPUT, Some((&raw mut raw).cast()), &mut size, head);
        if n == 0 || n == u32::MAX || raw.header.dwType != RIM_TYPEKEYBOARD.0 {
            return false;
        }
        let k = raw.data.keyboard;
        k.VKey == VK_CAPITAL.0 && u32::from(k.Flags) & RI_KEY_BREAK != 0
    }
}

pub fn is_on() -> bool {
    unsafe { GetKeyState(VK_CAPITAL.0.into()) & 1 != 0 }
}
