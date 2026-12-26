//! Tanıtım turu: gerçek adanın altında ve dock'un üstünde duran küçük kart.
//! Adımlar açık olan özelliklere göre seçilir; tur hiçbir ayarı değiştirmez.

use crate::action::Action;
use crate::config::{Config, OpenOn};
use crate::i18n::t;
use crate::island::layout::{Rect, px};
use crate::panels::PanelId;
use crate::render::core::{Core, Layer};
use crate::render::glass::Pane;
use crate::ui::painter::{Align, Hits, Painter};
use crate::ui::theme::Palette;
use crate::ui::widgets;
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

const CLASS: PCWSTR = w!("TunekTur");
pub const SIZE: (f32, f32) = (440.0, 196.0);
const RADIUS: f32 = 18.0;
const GAP: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Hello,
    Island,
    Plans,
    Search,
    Dock,
    WinKey,
    Taskbar,
    End,
}

/// Kartın yanında duracağı şey.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Near {
    Middle,
    /// Bu sekmesi açık adanın altı.
    Island(PanelId),
    Dock,
}

pub fn steps(c: &Config) -> Vec<Step> {
    let has = |id| c.tabs.contains(&id);
    let all = [
        (Step::Hello, true),
        (Step::Island, true),
        (Step::Plans, has(PanelId::Calendar)),
        (Step::Search, has(PanelId::Search)),
        (Step::Dock, c.dock),
        (Step::WinKey, c.dock && c.dock_win),
        (Step::Taskbar, c.dock && c.dock_alone),
        (Step::End, true),
    ];
    all.into_iter().filter(|s| s.1).map(|s| s.0).collect()
}

impl Step {
    pub fn near(self, c: &Config) -> Near {
        match self {
            Self::Hello | Self::End => Near::Middle,
            Self::Island => Near::Island(c.tabs[0]),
            Self::Plans => Near::Island(PanelId::Calendar),
            Self::Search => Near::Island(PanelId::Search),
            Self::Dock | Self::WinKey | Self::Taskbar => Near::Dock,
        }
    }

    pub fn text(self, c: &Config) -> (&'static str, String) {
        let (title, body) = match self {
            Self::Hello => (
                t("Tünek'e hoş geldin", "Welcome to Tünek"),
                t("Küçük işlerin iki yerde toplanır: ekranın üstündeki ada ve altındaki dock. Bir dakikalık turla yerlerini gösterelim mi? Sonradan Ayarlar > Genel'den de açabilirsin.",
                  "Small everyday tools live in two places: the island at the top of the screen and the dock at the bottom. Want a one-minute tour? You can also start it later from Settings > General."),
            ),
            Self::Island => (
                t("Bu, ada", "This is the island"),
                if c.open_on == OpenOn::Click {
                    t("Ekranın üst ortasındaki hapa tıklayınca açılır, imleç gidince kapanır. Üstteki simgeler sekmelerdir: müzik, pano, dosya rafı, notlar… Tam ekran oyunda ve videoda kendiliğinden gizlenir.",
                      "Click the pill at the top centre to open it; it closes when the pointer leaves. The icons are its tabs: music, clipboard, file shelf, notes… It hides during full-screen games and videos.")
                } else {
                    t("İmleci ekranın üst ortasına götürünce açılır, çekince kapanır. Üstteki simgeler sekmelerdir: müzik, pano, dosya rafı, notlar… Tam ekran oyunda ve videoda kendiliğinden gizlenir.",
                      "Move the pointer to the top centre to open it, and away to close it. The icons are its tabs: music, clipboard, file shelf, notes… It hides during full-screen games and videos.")
                },
            ),
            Self::Plans => (
                t("Planını yaz, Tünek hatırlatsın", "Type a plan, get a reminder"),
                t("Kutuya \"yarın 9:30 dişçi\" veya \"5 dk sonra çay\" yazıp Enter'a bas. Günün planları Bugün sekmesinde görünür, vakti gelince haber verilir.",
                  "Type \"tomorrow 9:30 dentist\" or \"in 5 min tea\" and press Enter. The day's plans show on the Today tab, and you are told when it is time."),
            ),
            Self::Search => {
                let key = c.search_key.map(|k| k.name());
                let how = match &key {
                    Some(k) => format!("{} {k}. ", t("Her yerden açan kısayol:", "Open it from anywhere with")),
                    None => String::new(),
                };
                let s = t("Uygulama, Windows ayarı veya dosya adı yaz; oklarla seç, Enter ile aç.", "Type an app, a Windows setting or a file name; pick with the arrows, open with Enter.");
                return (t("Ara ve aç", "Find and open"), format!("{how}{s}"));
            }
            Self::Dock => (
                t("Bu, dock", "This is the dock"),
                t("Sabitlediğin ve açık olan uygulamalar burada. Sağ tık: sabitle, yönetici olarak çalıştır, dosya konumu. Sağdaki düğmeler ses, ağ, bildirim ve takvim panellerini açar.",
                  "Your pinned and open apps are here. Right-click to pin, run as administrator or show the file. The buttons on the right open sound, network, notifications and calendar."),
            ),
            Self::WinKey => (
                t("Windows tuşu arama açar", "The Windows key opens search"),
                t("Windows tuşuna bas ve yazmaya başla. Win+E gibi kısayollar değişmez. Windows'un kendi Başlat menüsü Ctrl+Esc ile gelir.",
                  "Press the Windows key and start typing. Shortcuts such as Win+E still work. The Windows Start menu opens with Ctrl+Esc."),
            ),
            Self::Taskbar => (
                t("Görev çubuğun kaybolmadı", "Your taskbar is not gone"),
                t("Dock onun yerini aldı. Geçici olarak getirmek için dock'un boş yerine sağ tıkla. Kalıcı olarak geri almak için Ayarlar > Dock. Tünek kapanınca da kendiliğinden döner.",
                  "The dock took its place. Right-click an empty part of the dock to bring it back for a moment, or turn hiding off in Settings > Dock. It also returns when Tünek quits."),
            ),
            Self::End => (
                t("Hazırsın", "You are all set"),
                t("Renk, tema, sekme ve dock ayarları adadaki dişlidedir. Tünek'in saatin yanındaki simgesinden duraklatabilir, çıkabilir veya bu turu yeniden açabilirsin.",
                  "Colour, theme, tabs and dock settings are behind the gear on the island. Use the Tünek icon by the clock to pause, quit or see this tour again."),
            ),
        };
        (title, body.to_string())
    }
}

pub struct Tour {
    pub hwnd: HWND,
    pub at: usize,
    pub hits: Hits,
    pub scale: f32,
    core: Rc<Core>,
    layer: Layer,
    pane: Pane,
}

impl Tour {
    pub fn new(core: Rc<Core>, proc: WNDPROC) -> Result<Self> {
        unsafe {
            let me = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: proc, hInstance: me, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default() });
            // Klavyeyi almaz: arkadaki işi bölmesin, ada ve dock denenebilsin.
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                CLASS, &HSTRING::from(t("Tünek Tur", "Tünek Tour")), WS_POPUP, 0, 0, 10, 10, None, None, Some(me), None,
            )?;
            let made = || -> Result<_> {
                let (pane, layer) = (Pane::new(&core, hwnd)?, core.layer(SIZE)?);
                pane.hold(&layer)?;
                Ok((pane, layer))
            };
            let (pane, layer) = made().inspect_err(|_| {
                let _ = DestroyWindow(hwnd);
            })?;
            Ok(Self { hwnd, at: 0, hits: Hits::default(), scale: 0.0, core, layer, pane })
        }
    }

    pub fn draw(&mut self, c: &Config, pal: Palette, scale: f32) -> Result<()> {
        if self.scale != scale {
            self.scale = scale;
            self.layer.set_scale(scale)?;
        }
        self.pane.fit(&self.core, pal, SIZE, RADIUS, scale)?;
        let at = self.at;
        self.hits = self.core.draw(&mut self.layer, pal, |p| paint(p, c, at))?;
        Ok(())
    }

    /// `edge`: adanın altı veya dock'un üstü; ortada `None`.
    pub fn place(&self, screen: RECT, edge: Option<Edge>) {
        let (x, y, w, h) = spot(screen, edge, self.scale);
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
}

impl Drop for Tour {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Edge {
    /// Bunun altına.
    Under(i32),
    /// Bunun üstüne; ikincisi yatay orta.
    Over(i32, i32),
}

fn spot(s: RECT, edge: Option<Edge>, scale: f32) -> (i32, i32, i32, i32) {
    let (w, h, gap) = (px(SIZE.0, scale), px(SIZE.1, scale), px(GAP, scale));
    let middle = (s.left + s.right) / 2;
    let (x, y) = match edge {
        None => (middle, (s.top + s.bottom - h) / 2),
        Some(Edge::Under(y)) => (middle, y + gap),
        Some(Edge::Over(y, x)) => (x, y - gap - h),
    };
    let fit = |v: i32, a: i32, b: i32| v.clamp(a + 8, (b - 8).max(a + 8));
    (fit(x - w / 2, s.left, s.right - w), fit(y, s.top, s.bottom - h), w, h)
}

pub fn paint(p: &Painter, c: &Config, at: usize) -> Result<()> {
    let all = steps(c);
    let at = at.min(all.len() - 1);
    let last = at + 1 == all.len();
    let (title, body) = all[at].text(c);
    let ink = p.pal;
    p.sheet(Rect::new(0.5, 0.5, SIZE.0 - 1.0, SIZE.1 - 1.0), RADIUS, 0.96)?;
    p.text(title, Rect::new(24.0, 16.0, SIZE.0 - 48.0, 28.0), 17.0, true, Align::Left, ink.text)?;
    p.lines(&body, Rect::new(24.0, 48.0, SIZE.0 - 48.0, 90.0), 13.0, ink.muted)?;

    let y = SIZE.1 - 48.0;
    for i in 0..all.len() {
        let w = if i == at { 16.0 } else { 6.0 };
        let x = 24.0 + i as f32 * 12.0 + if i > at { 10.0 } else { 0.0 };
        p.fill(Rect::new(x, y + 13.0, w, 6.0), 3.0, if i == at { ink.accent } else { ink.faint })?;
    }
    let right = SIZE.0 - 20.0;
    let next = Rect::new(right - 92.0, y, 92.0, 32.0);
    crate::welcome::primary(p, next, if last { t("Bitir", "Finish") } else if at == 0 { t("Tura başla", "Start") } else { t("İleri", "Next") }, Action::Tour(at + 1))?;
    if at > 0 {
        widgets::button(p, Rect::new(right - 180.0, y, 80.0, 32.0), t("Geri", "Back"), Action::Tour(at - 1))?;
    }
    if at == 0 {
        // İlk kart bir sorudur: iki yanıt da düğme.
        widgets::button(p, Rect::new(right - 196.0, y, 96.0, 32.0), t("Turu atla", "Skip tour"), Action::Tour(usize::MAX))?;
    } else if !last {
        let r = Rect::new(right - 256.0, y, 68.0, 32.0);
        p.text(t("Turu atla", "Skip"), Rect::new(r.x, r.y, r.w, r.h - 1.0), 13.0, false, Align::Center, ink.muted)?;
        p.hit(r, Action::Tour(usize::MAX));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kapali_ozellik_anlatilmaz() {
        let all = steps(&Config::fresh());
        assert_eq!(all.len(), 8);
        let bare = Config { dock: false, tabs: vec![PanelId::Music], ..Config::fresh() };
        assert_eq!(steps(&bare), [Step::Hello, Step::Island, Step::End]);
        assert_eq!(Step::Island.near(&bare), Near::Island(PanelId::Music));
        let kept = Config { dock_alone: false, dock_win: false, ..Config::fresh() };
        assert!(!steps(&kept).contains(&Step::Taskbar) && !steps(&kept).contains(&Step::WinKey));
    }

    #[test]
    fn kart_ekrandan_tasmaz() {
        let s = RECT { left: 0, top: 0, right: 1280, bottom: 720 };
        for scale in [1.0, 1.5] {
            for e in [None, Some(Edge::Under(px(400.0, scale))), Some(Edge::Over(660, 40)), Some(Edge::Over(660, 640))] {
                let (x, y, w, h) = spot(s, e, scale);
                assert!(x >= 0 && y >= 0 && x + w <= s.right && y + h <= s.bottom, "{e:?} {scale}: {x} {y}");
            }
        }
    }
}
