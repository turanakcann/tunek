//! Dock'un sağındaki göstergeler: ağ, pil ve klavye dili.

use crate::services::Bell;
use std::sync::{Arc, Mutex};
use windows::Networking::Connectivity::{NetworkInformation, NetworkStatusChangedEventHandler};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME2};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Net {
    #[default]
    None,
    Wired,
    /// 0-5 çubuk.
    Wifi(u8),
}

pub struct Network {
    now: Arc<Mutex<Net>>,
    token: Arc<Mutex<Option<i64>>>,
}

pub fn read() -> Net {
    let read = || -> windows::core::Result<Net> {
        let p = NetworkInformation::GetInternetConnectionProfile()?;
        Ok(if p.IsWlanConnectionProfile()? { Net::Wifi(p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4)) } else { Net::Wired })
    };
    read().unwrap_or_default()
}

impl Network {
    /// Windows değişikliği kendi iş parçacığında haber verir; yoklama yoktur.
    pub fn start(bell: Bell) -> Self {
        let now = Arc::new(Mutex::new(Net::None));
        let token = Arc::new(Mutex::new(None));
        let (out, keep) = (now.clone(), token.clone());
        let _ = std::thread::Builder::new().name("ag".into()).stack_size(256 * 1024).spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            let update = move || {
                let n = read();
                if out.lock().is_ok_and(|mut o| std::mem::replace(&mut *o, n) != n) {
                    bell.ring(0);
                }
            };
            update();
            let t = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| {
                update();
                Ok(())
            }));
            if let Ok(mut k) = keep.lock() {
                *k = t.ok();
            }
        });
        Self { now, token }
    }

    pub fn now(&self) -> Net {
        self.now.lock().map(|n| *n).unwrap_or_default()
    }
}

impl Drop for Network {
    fn drop(&mut self) {
        if let Some(t) = self.token.lock().ok().and_then(|mut t| t.take()) {
            let _ = NetworkInformation::RemoveNetworkStatusChanged(t);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

/// Pili olmayan bilgisayarda `None`.
pub fn battery() -> Option<Battery> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100)
        .then_some(Battery { percent: s.BatteryLifePercent, charging: s.ACLineStatus == 1 })
}

pub fn battery_glyph(b: Battery) -> char {
    let step = u32::from(b.percent.min(100)) / 10;
    // Pil simgeleri 0-9 ardışık, dolusu ayrıdır.
    let base = if b.charging { 0xE85A } else { 0xE850 };
    match (step, b.charging) {
        (10, false) => '\u{E83F}',
        (10, true) => '\u{EA93}',
        _ => char::from_u32(base + step).unwrap_or('\u{E850}'),
    }
}

pub fn net_glyph(n: Net) -> char {
    match n {
        Net::None => '\u{F384}',
        Net::Wired => '\u{E839}',
        Net::Wifi(0 | 1) => '\u{E872}',
        Net::Wifi(2) => '\u{E873}',
        Net::Wifi(3) => '\u{E874}',
        Net::Wifi(_) => '\u{E701}',
    }
}

/// Öndeki pencerenin klavye dili ("TUR"). Tek düzen varsa gösterilmez.
pub fn language(front: HWND) -> Option<String> {
    unsafe {
        if GetKeyboardLayoutList(None) < 2 {
            return None;
        }
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(front, None));
        let mut b = [0u16; 9];
        let n = GetLocaleInfoW(layout.0 as usize as u32 & 0xFFFF, LOCALE_SISO639LANGNAME2, Some(&mut b)) as usize;
        Some(String::from_utf16_lossy(&b[..n.saturating_sub(1)]).to_uppercase()).filter(|s| !s.is_empty())
    }
}

/// Öndeki pencereyi sıradaki klavye diline geçirir.
pub fn next_language(front: HWND) {
    unsafe {
        let _ = PostMessageW(Some(front), WM_INPUTLANGCHANGEREQUEST, WPARAM(INPUTLANGCHANGE_FORWARD as usize), LPARAM(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pil_simgesi() {
        let g = |percent, charging| battery_glyph(Battery { percent, charging });
        assert_eq!((g(0, false), g(55, false), g(100, false)), ('\u{E850}', '\u{E855}', '\u{E83F}'));
        assert_eq!((g(99, true), g(100, true)), ('\u{E863}', '\u{EA93}'));
    }
}
