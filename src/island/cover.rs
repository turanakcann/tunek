//! Adanın ekranını tam ekran veya büyütülmüş bir pencere kaplıyor mu?

use super::state::Cover;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

#[derive(Clone, Copy, Debug)]
pub struct Win {
    pub rect: RECT,
    pub zoomed: bool,
    pub caption: bool,
}

/// Görev çubuğu otomatik gizliyken büyütülmüş pencere de ekranı kaplar; onu
/// tam ekrandan ayıran, başlık çubuğunun durmasıdır.
pub fn judge(w: Win, monitor: RECT) -> Cover {
    let r = w.rect;
    let covers = r.left <= monitor.left
        && r.top <= monitor.top
        && r.right >= monitor.right
        && r.bottom >= monitor.bottom;
    if covers && !(w.zoomed && w.caption) {
        Cover::Fullscreen
    } else if w.zoomed {
        Cover::Maximized
    } else {
        Cover::None
    }
}

/// Pencerenin ortası bu ekranda mı?
pub fn is_on(r: RECT, m: RECT) -> bool {
    let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    x >= m.left && x < m.right && y >= m.top && y < m.bottom
}

struct Search {
    monitor: RECT,
    found: Cover,
}

pub fn look(monitor: RECT) -> Cover {
    let mut s = Search { monitor, found: Cover::None };
    // Aranan bulununca geri çağırma FALSE döner; bu bir hata değildir.
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut s as isize));
    }
    s.found
}

/// Pencereler üstten alta gelir; bu ekrandaki ilk gerçek pencere belirler.
unsafe extern "system" fn each(h: HWND, p: LPARAM) -> BOOL {
    unsafe {
        let s = &mut *(p.0 as *mut Search);
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return true.into();
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0) != 0 {
            return true.into();
        }
        let mut rect = RECT::default();
        if GetWindowRect(h, &mut rect).is_err()
            || rect.right - rect.left < 200
            || rect.bottom - rect.top < 100
            || !is_on(rect, s.monitor)
        {
            return true.into();
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        if cloaked != 0 {
            return true.into();
        }
        let mut name = [0u16; 32];
        let n = GetClassNameW(h, &mut name) as usize;
        let name = String::from_utf16_lossy(&name[..n]);
        if name == "Progman" || name == "WorkerW" {
            return false.into();
        }
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        let w = Win {
            rect,
            zoomed: IsZoomed(h).as_bool(),
            caption: style & WS_CAPTION.0 == WS_CAPTION.0,
        };
        s.found = judge(w, s.monitor);
        false.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const M: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    fn win(l: i32, t: i32, r: i32, b: i32, zoomed: bool, caption: bool) -> Win {
        Win { rect: RECT { left: l, top: t, right: r, bottom: b }, zoomed, caption }
    }

    #[test]
    fn basliksiz_tam_kaplayan_tam_ekrandir() {
        assert_eq!(judge(win(0, 0, 1920, 1080, false, false), M), Cover::Fullscreen);
        assert_eq!(judge(win(0, 0, 1920, 1080, true, false), M), Cover::Fullscreen);
    }

    #[test]
    fn buyutulmus_pencere_tam_ekran_sayilmaz() {
        assert_eq!(judge(win(-8, -8, 1928, 1048, true, true), M), Cover::Maximized);
        // Görev çubuğu otomatik gizliyken.
        assert_eq!(judge(win(-8, -8, 1928, 1088, true, true), M), Cover::Maximized);
    }

    #[test]
    fn normal_pencere_kaplamaz() {
        assert_eq!(judge(win(100, 100, 900, 700, false, true), M), Cover::None);
    }

    #[test]
    fn eksi_koordinatli_ekran_ayirt_edilir() {
        let left = RECT { left: -1080, top: -853, right: 0, bottom: 1067 };
        let r = RECT { left: -1080, top: -853, right: 0, bottom: 1067 };
        assert!(is_on(r, left));
        assert!(!is_on(r, M));
    }
}
