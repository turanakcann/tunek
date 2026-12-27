//! Adanın ekranını tam ekran veya büyütülmüş bir pencere kaplıyor mu?

use super::state::Cover;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXCLUDED_FROM_PEEK, DwmGetWindowAttribute, DwmSetWindowAttribute};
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
    if covers(w.rect, monitor) && !(w.zoomed && w.caption) {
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

/// Görünen bir pencere, sıradaki yerine göre yargılanmadan önce.
#[derive(Clone, Copy, Debug)]
pub struct Seen<'a> {
    pub class: &'a str,
    pub ex: u32,
    pub cloaked: bool,
    pub win: Win,
}

fn covers(r: RECT, m: RECT) -> bool {
    r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
}

/// Ekranın durumunu bu pencere belirliyorsa sonucu; belirlemiyorsa `None`, alttakine bakılır.
pub fn verdict(s: Seen, monitor: RECT) -> Option<Cover> {
    let r = s.win.rect;
    // Win+D pencereleri kapatmaz, masaüstünü üstlerine çıkarır; küçültülemeyen tam ekran
    // pencere altında açık kalır. Masaüstü öteki elemelerden önce tanınmalı: kendisi de
    // araç penceresidir ve bütün ekranlara yayıldığı için ortası bu ekranda olmayabilir.
    if matches!(s.class, "Progman" | "WorkerW") && covers(r, monitor) {
        return Some(Cover::None);
    }
    let skip = s.cloaked
        || s.ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0) != 0
        || r.right - r.left < 200
        || r.bottom - r.top < 100
        || !is_on(r, monitor);
    (!skip).then(|| judge(s.win, monitor))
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
        let mut rect = RECT::default();
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowRect(h, &mut rect).is_err() {
            return true.into();
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        let mut name = [0u16; 32];
        let n = GetClassNameW(h, &mut name) as usize;
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        let seen = Seen {
            class: &String::from_utf16_lossy(&name[..n]),
            ex: GetWindowLongPtrW(h, GWL_EXSTYLE) as u32,
            cloaked: cloaked != 0,
            win: Win { rect, zoomed: IsZoomed(h).as_bool(), caption: style & WS_CAPTION.0 == WS_CAPTION.0 },
        };
        match verdict(seen, s.monitor) {
            Some(c) => {
                s.found = c;
                false.into()
            }
            None => true.into(),
        }
    }
}

/// Bizim göstermiş olduğumuz pencere dışarıdan gizlendi veya üstte kalma hakkını yitirdi mi?
pub fn lost(h: HWND) -> bool {
    unsafe { !IsWindowVisible(h).as_bool() || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0 }
}

/// Masaüstüne göz atılırken (Win+virgül, görev çubuğunun köşesi) pencere silinmesin.
pub fn stay_in_peek(h: HWND) {
    let on = BOOL::from(true);
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, (&raw const on).cast(), 4);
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

    /// Üstten alta sıralı pencerelerden çıkan sonuç; `look`'un yaptığı.
    fn first(list: &[Seen], m: RECT) -> Cover {
        list.iter().find_map(|s| verdict(*s, m)).unwrap_or_default()
    }
    fn seen(class: &str, ex: u32, win: Win) -> Seen<'_> {
        Seen { class, ex, cloaked: false, win }
    }
    const TOOL: u32 = WS_EX_TOOLWINDOW.0;

    #[test]
    fn masaustu_gosterilince_altindaki_tam_ekran_sayilmaz() {
        let game = seen("Oyun", 0, win(0, 0, 1920, 1080, false, false));
        // Yeni Windows sürümleri `Progman`'ı, eskileri ayrı bir `WorkerW`'yi öne çıkarır.
        for class in ["Progman", "WorkerW"] {
            let desk = seen(class, TOOL, win(0, 0, 1920, 1080, false, false));
            assert_eq!(first(&[desk, game], M), Cover::None);
            assert_eq!(first(&[game, desk], M), Cover::Fullscreen);
        }
    }

    #[test]
    fn iki_ekrana_yayilan_masaustu_ikisinde_de_taninir() {
        let left = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        let desk = seen("WorkerW", TOOL, win(-1920, 0, 1920, 1080, false, false));
        let game = |m: RECT| seen("Oyun", 0, win(m.left, m.top, m.right, m.bottom, false, false));
        for m in [M, left] {
            assert_eq!(first(&[desk, game(m)], m), Cover::None);
        }
    }

    #[test]
    fn kucuk_workerw_ve_araclar_atlanir() {
        let game = seen("Oyun", 0, win(0, 0, 1920, 1080, false, false));
        let small = seen("WorkerW", TOOL, win(0, 0, 136, 39, false, false));
        let tool = seen("Arac", TOOL, win(0, 0, 1920, 1080, false, false));
        let away = Seen { cloaked: true, ..seen("Baska", 0, win(100, 100, 900, 700, false, true)) };
        assert_eq!(first(&[small, tool, away, game], M), Cover::Fullscreen);
    }
}
