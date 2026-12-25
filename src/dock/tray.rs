//! Dock'taki okun açtığı pencere: başka programların simgeleri.

use super::launcher::GAP;
use crate::i18n::t;
use crate::island::layout::{Rect, px};
use crate::render::core::{Core, Layer};
use crate::render::glass::Pane;
use crate::services::Bell;
use crate::services::tray_icons::{Reader, TrayIcon};
use crate::ui::painter::{Align, Painter};
use crate::ui::theme::Palette;
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const CLASS: PCWSTR = w!("TunekSimgeler");
const CELL: f32 = 40.0;
const PAD: f32 = 10.0;
const RADIUS: f32 = 14.0;
/// Üstüne gelinen simgenin adı.
const NAME: f32 = 26.0;
const COLUMNS: usize = 6;

pub struct Tray {
    pub hwnd: HWND,
    pub icons: Vec<TrayIcon>,
    pub hover: Option<usize>,
    pub reader: Reader,
    pub before: HWND,
    pub scale: f32,
    /// Okun ortası ve dock'un üstü.
    at: (i32, i32),
    screen: RECT,
    core: Rc<Core>,
    layer: Layer,
    pane: Pane,
    shown: bool,
    /// Çift tıklamanın ikinci bırakması ayrı bir tık değildir.
    pub twice: bool,
}

pub fn size(n: usize) -> (f32, f32) {
    let rows = n.div_ceil(COLUMNS).max(1);
    (COLUMNS as f32 * CELL + 2.0 * PAD, rows as f32 * CELL + 2.0 * PAD + NAME)
}

pub fn cell(i: usize) -> Rect {
    Rect::new(PAD + (i % COLUMNS) as f32 * CELL, PAD + (i / COLUMNS) as f32 * CELL, CELL, CELL)
}

pub fn hit(n: usize, x: f32, y: f32) -> Option<usize> {
    (0..n).find(|i| cell(*i).contains(x, y))
}

/// Ok tuşlarıyla gezinme.
pub fn step(at: Option<usize>, by: isize, n: usize) -> Option<usize> {
    let Some(i) = at else { return (n > 0).then_some(0) };
    i.checked_add_signed(by).filter(|i| *i < n).or(at)
}

pub const DOWN: isize = COLUMNS as isize;

impl Tray {
    /// Liste gelene kadar görünmez; boyu ona göre belli olur.
    pub fn new(core: Rc<Core>, proc: WNDPROC, msg: u32, at: (i32, i32), screen: RECT, scale: f32) -> Result<Self> {
        unsafe {
            let me = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW {
                style: CS_DBLCLKS, lpfnWndProc: proc, hInstance: me, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default()
            });
            let before = GetForegroundWindow();
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
                CLASS, w!("Tünek Simgeler"), WS_POPUP, 0, 0, 10, 10, None, None, Some(me), None,
            )?;
            let made = || -> Result<_> { Ok((Pane::new(&core, hwnd)?, core.layer((10.0, 10.0))?)) };
            let (pane, layer) = made().inspect_err(|_| {
                let _ = DestroyWindow(hwnd);
            })?;
            let reader = Reader::start(Bell::new(hwnd, msg));
            Ok(Self { hwnd, icons: Vec::new(), hover: None, reader, before, scale, at, screen, core, layer, pane, shown: false, twice: false })
        }
    }

    pub fn fill(&mut self, icons: Vec<TrayIcon>) -> Result<()> {
        self.hover = self.hover.filter(|h| *h < icons.len());
        self.icons = icons;
        let want = size(self.icons.len());
        if self.layer.size != want {
            self.layer = self.core.layer(want)?;
            self.layer.set_scale(self.scale)?;
            self.pane.hold(&self.layer)?;
        }
        Ok(())
    }

    pub fn draw(&mut self, pal: Palette) -> Result<()> {
        self.pane.fit(&self.core, pal, self.layer.size, RADIUS, self.scale)?;
        let (icons, hover) = (&self.icons, self.hover);
        self.core.draw(&mut self.layer, pal, |p| paint(p, icons, hover))?;
        Ok(())
    }

    /// Yerine koyar; ilk kez gösterilirken klavyeyi de alır.
    pub fn place(&mut self) {
        let (w, h) = (px(self.layer.size.0, self.scale), px(self.layer.size.1, self.scale));
        let (left, right) = (self.screen.left + 8, self.screen.right - w - 8);
        let x = (self.at.0 - w / 2).clamp(left, right.max(left));
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, self.at.1 - px(GAP, self.scale) - h, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            if !std::mem::replace(&mut self.shown, true) {
                let _ = SetForegroundWindow(self.hwnd);
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub fn paint(p: &Painter, icons: &[TrayIcon], hover: Option<usize>) -> Result<()> {
    let (c, s) = (p.pal, size(icons.len()));
    let r = Rect::new(0.5, 0.5, s.0 - 1.0, s.1 - 1.0);
    p.sheet(r, RADIUS, 0.92)?;
    for (i, icon) in icons.iter().enumerate() {
        let r = cell(i);
        if hover == Some(i) {
            p.fill(Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0), 9.0, c.card)?;
        }
        match &icon.image {
            Some(m) => p.image(m, Rect::new(r.x + 11.0, r.y + 11.0, 18.0, 18.0), 0.0)?,
            None => p.icon('\u{ECAA}', r, 15.0, c.muted)?,
        }
    }
    let name = match hover.and_then(|i| icons.get(i)) {
        Some(i) if i.name.is_empty() => t("Adsız simge", "Unnamed icon"),
        Some(i) => &i.name,
        None if icons.is_empty() => t("Simge yok", "No icons"),
        None => t("Açmak için tıkla, menü için sağ tıkla", "Click to open, right-click for the menu"),
    };
    p.text(name, Rect::new(PAD, s.1 - NAME - 4.0, s.0 - 2.0 * PAD, NAME), 12.0, false, Align::Center, if hover.is_some() { c.text } else { c.muted })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hucreler_pencereye_sigar_ve_bulunur() {
        for n in [1, 6, 7, 14] {
            let s = size(n);
            for i in 0..n {
                let r = cell(i);
                assert!(r.x + r.w <= s.0 && r.y + r.h <= s.1 - NAME);
                assert_eq!(hit(n, r.x + 20.0, r.y + 20.0), Some(i));
            }
        }
        assert_eq!(hit(2, 200.0, 20.0), None);
    }

    #[test]
    fn oklar_disari_cikmaz() {
        assert_eq!(step(None, 1, 5), Some(0));
        assert_eq!(step(Some(4), 1, 5), Some(4));
        assert_eq!(step(Some(1), DOWN, 9), Some(7));
        assert_eq!(step(None, 1, 0), None);
    }
}
