//! Saatin yanındaki simge ve menüsü.

use crate::APP_NAME;
use crate::i18n::t;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

pub const WM_TRAY: u32 = WM_APP + 1;
pub const ID: u32 = 1;
/// `NIN_BALLOONUSERCLICK`; pakette adı yok.
pub const BALLOON_CLICK: u32 = WM_USER + 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Settings,
    /// Bekleyen sürüm.
    Update,
    Tour,
    Pause,
    Quit,
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ID,
        ..Default::default()
    }
}

/// `false`: Explorer o an yanıt vermedi; yeniden denenmeli.
pub fn add(hwnd: HWND) -> bool {
    let mut d = data(hwnd);
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    for (to, from) in d.szTip.iter_mut().zip(APP_NAME.encode_utf16()) {
        *to = from;
    }
    unsafe {
        let me = GetModuleHandleW(None).unwrap_or_default();
        let size = GetSystemMetrics(SM_CXSMICON);
        if let Ok(i) = LoadImageW(Some(me.into()), PCWSTR(1 as _), IMAGE_ICON, size, size, LR_SHARED) {
            d.hIcon = HICON(i.0);
        }
        // Zaman aşımında simge yine de eklenmiş olabilir; değiştirmek bunu ayırt eder.
        Shell_NotifyIconW(NIM_ADD, &d).as_bool() || Shell_NotifyIconW(NIM_MODIFY, &d).as_bool()
    }
}

/// Windows bildirimi; Eylem Merkezi'nde de kalır.
pub fn say(hwnd: HWND, title: &str, text: &str) {
    let mut d = data(hwnd);
    d.uFlags = NIF_INFO;
    d.dwInfoFlags = NIIF_USER | NIIF_NOSOUND;
    let put = |to: &mut [u16], s: &str| {
        let room = to.len() - 1;
        to.iter_mut().zip(s.encode_utf16().take(room)).for_each(|(a, b)| *a = b);
    };
    put(&mut d.szInfoTitle, title);
    put(&mut d.szInfo, text);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
    }
}

pub fn remove(hwnd: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
    }
}

/// Menü açıkken mesajlar işlenir; çağıran bu sırada `App`'i ödünç tutmamalı.
pub fn menu(hwnd: HWND, paused: bool, update: Option<&str>) -> Option<Choice> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let pause = if paused { t(w!("Devam et"), w!("Resume")) } else { t(w!("Duraklat"), w!("Pause")) };
        if let Some(v) = update {
            let name = format!("{} {v}", t("Güncelle:", "Update to"));
            let _ = AppendMenuW(menu, MF_STRING, 5, &HSTRING::from(name));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        }
        let _ = AppendMenuW(menu, MF_STRING, 3, t(w!("Ayarlar"), w!("Settings")));
        let _ = AppendMenuW(menu, MF_STRING, 4, t(w!("Tanıtım turu"), w!("Guided tour")));
        let _ = AppendMenuW(menu, MF_STRING, 1, pause);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 2, t(w!("Çıkış"), w!("Quit")));
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Öne alınmazsa menü dışarı tıklanınca kapanmaz.
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, None, hwnd, None);
        let _ = DestroyMenu(menu);
        match picked.0 {
            1 => Some(Choice::Pause),
            2 => Some(Choice::Quit),
            3 => Some(Choice::Settings),
            4 => Some(Choice::Tour),
            5 => Some(Choice::Update),
            _ => None,
        }
    }
}
