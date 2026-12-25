//! Windows görev çubuğunu gizleme ve geri getirme.
//!
//! Kural: önceki durum, dokunmadan önce diske yazılır ve ancak geri
//! yüklenince silinir. Dosya duruyorsa çubuk hâlâ bizim gizlediğimiz haldedir;
//! çıkışta, Windows kapanırken, çökünce (gözcü süreç) ve bir sonraki açılışta
//! geri yüklenir.

use crate::store;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// Çökmeyi bekleyen ikinci sürecin parametresi.
pub const WATCHDOG: &str = "--gozcu";

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Before {
    /// `ABM_GETSTATE`: otomatik gizleme ve üstte kalma bitleri.
    durum: Option<u32>,
}

fn file(dir: &Path) -> PathBuf {
    dir.join("gorev-cubugu.json")
}

pub fn bar() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None).ok() }
}

/// Ana çubuk ve öteki ekranlarınkiler. Otomatik gizleme ötekilerde yetmez:
/// imleç ekranın altına inince yine çıkarlar.
fn all() -> Vec<HWND> {
    let mut out: Vec<HWND> = bar().into_iter().collect();
    let mut last = None;
    while let Ok(h) = unsafe { FindWindowExW(None, last, w!("Shell_SecondaryTrayWnd"), None) } {
        out.push(h);
        last = Some(h);
    }
    out
}

pub fn is_bar(h: HWND) -> bool {
    all().contains(&h)
}

fn data(bar: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bar, ..Default::default() }
}

fn state(bar: HWND) -> u32 {
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data(bar)) as u32 }
}

fn set_state(bar: HWND, s: u32) {
    let mut d = data(bar);
    d.lParam = LPARAM(s as isize);
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
}

fn show(on: bool) {
    // Beklemeden: Explorer takılmışsa biz de takılmayalım.
    for bar in all() {
        unsafe {
            let _ = ShowWindowAsync(bar, if on { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

/// Yarım kalmış bir gizleme varsa eski durumu değiştirmeden döner.
fn remember(dir: &Path, now: u32) -> bool {
    let f = file(dir);
    if store::load::<Before>(&f).durum.is_some() {
        return true;
    }
    store::save(&f, &Before { durum: Some(now) });
    // Yazıldığı görülmeden çubuğa dokunulmaz.
    store::load::<Before>(&f).durum == Some(now)
}

pub fn hide(dir: &Path) -> bool {
    let Some(b) = bar() else { return false };
    let now = state(b);
    if !remember(dir, now) {
        return false;
    }
    // Otomatik gizleme, pencerelere çubuğun yerini de bırakır.
    set_state(b, now | ABS_AUTOHIDE);
    show(false);
    true
}

/// Çubuk bizim yüzümüzden gizliyse eski haline getirir.
pub fn restore(dir: &Path) -> bool {
    let f = file(dir);
    let Some(old) = store::load::<Before>(&f).durum else { return false };
    // Explorer yeniden başlıyor olabilir.
    for _ in 0..25 {
        if let Some(b) = bar() {
            set_state(b, old);
            show(true);
            std::thread::sleep(Duration::from_millis(60));
            if all().iter().all(|b| unsafe { IsWindowVisible(*b).as_bool() }) && state(b) == old {
                let _ = std::fs::remove_file(&f);
                return true;
            }
        }
        std::thread::sleep(Duration::from_millis(140));
    }
    false
}

/// Gözcüyü başlatır: bu süreç nasıl biterse bitsin çubuk geri gelir.
pub fn guard(dir: &Path) {
    let Ok(me) = std::env::current_exe() else { return };
    let r = std::process::Command::new(me).arg(WATCHDOG).arg(std::process::id().to_string()).arg(dir).spawn();
    if let Err(e) = r {
        eprintln!("gözcü başlatılamadı: {e}");
    }
}

/// Gözcü sürecin tamamı.
pub fn watch(pid: u32, dir: &Path) {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(h, INFINITE);
        }
    }
    crate::services::tray_icons::sweep();
    // Yeniden başlatılan Tünek çubuğu devralmış olabilir; ona karışılmaz.
    std::thread::sleep(Duration::from_millis(400));
    if unsafe { FindWindowW(w!("TunekAda"), None) }.is_err() {
        restore(dir);
    }
}

/// Başlat'ı açar. Windows tuşu taklit edilmez: o an basılı başka bir tuş
/// onu kısayola çevirir. Bu istek gizli çubukta da çalışır.
pub fn start_menu() {
    if let Some(b) = bar() {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(b, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            let _ = PostMessageW(Some(b), WM_SYSCOMMAND, WPARAM(SC_TASKLIST as usize), LPARAM(0));
        }
    }
}

/// Pencereleri indirir, yeniden çağrılınca geri getirir. Gizli çubukta da çalışır.
pub fn show_desktop() {
    /// Explorer'ın "masaüstünü göster" düğmesinin komutu.
    const TOGGLE: usize = 407;
    if let Some(b) = bar() {
        unsafe {
            let _ = PostMessageW(Some(b), WM_COMMAND, WPARAM(TOGGLE), LPARAM(0));
        }
    }
}

/// Menüden geçici gösterme.
pub fn reveal() {
    if let Some(b) = bar() {
        show(true);
        unsafe {
            let _ = SetForegroundWindow(b);
        }
    }
}

pub fn conceal() {
    show(false);
}

/// Geçici gösterilen çubuğun kullanımı.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// İmleç üstünde veya bir menüsü açık.
    Busy,
    /// Çubuk önde ama imleç uzakta: kullanıcı gelmekte veya vazgeçmiş olabilir.
    Idle,
    /// Başka bir pencereye geçildi.
    Left,
}

/// `front`: çubuk gösterilirken öndeki pencere. Windows öne almayı bazen
/// reddeder; o zaman öndekinin değişmemesi "gidildi" demek değildir.
pub fn usage(front: HWND) -> Use {
    unsafe {
        let now = GetForegroundWindow();
        let mut name = [0u16; 64];
        let n = GetClassNameW(now, &mut name) as usize;
        let name = String::from_utf16_lossy(&name[..n]);
        let (mut at, mut r) = (POINT::default(), RECT::default());
        let _ = GetCursorPos(&mut at);
        let over = all().iter().any(|b| {
            GetWindowRect(*b, &mut r).is_ok() && at.x >= r.left && at.x < r.right && at.y >= r.top - 4 && at.y < r.bottom + 4
        });
        match name.as_str() {
            _ if over => Use::Busy,
            "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland" | "#32768" => Use::Busy,
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => Use::Idle,
            _ if now == front => Use::Idle,
            _ => Use::Left,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ilk_durum_ikinci_gizlemede_ezilmez() {
        let t = store::Temp::new("cubuk");
        assert!(remember(&t.0, 2));
        // Çöküp yeniden açılınca çubuk zaten otomatik gizlidir (3); aslı 2'ydi.
        assert!(remember(&t.0, 3));
        assert_eq!(store::load::<Before>(&file(&t.0)).durum, Some(2));
    }

    #[test]
    fn dosya_yoksa_cubuga_dokunulmaz() {
        let t = store::Temp::new("cubuk-yok");
        assert!(!restore(&t.0));
    }
}
