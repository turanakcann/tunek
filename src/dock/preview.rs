//! Simgenin üstünde açılan pencere önizlemeleri. Görüntüyü DWM canlı çizer;
//! pencere başına kopya tutulmaz.

use super::apps::Win;
use crate::island::layout::{Rect, px};
use crate::render::core::{Core, Layer};
use crate::render::glass::Pane;
use crate::ui::painter::Align;
use crate::ui::theme::Palette;
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

pub const CLASS: PCWSTR = w!("TunekOnizleme");
const TILE: (f32, f32) = (208.0, 156.0);
const PAD: f32 = 8.0;
const HEAD: f32 = 28.0;
const RADIUS: f32 = 14.0;

pub struct Preview {
    pub hwnd: HWND,
    core: Rc<Core>,
    layer: Layer,
    pane: Pane,
    thumbs: Vec<isize>,
    pub wins: Vec<Win>,
    pub open: bool,
    scale: f32,
}

/// Önizlemede tıklanan yer: pencere ve kapatma düğmesi mi.
pub fn hit(n: usize, x: f32, y: f32) -> Option<(usize, bool)> {
    let i = ((x - PAD) / TILE.0).floor();
    if i < 0.0 || i as usize >= n || !(PAD..PAD + TILE.1).contains(&y) {
        return None;
    }
    let inside = x - PAD - i * TILE.0;
    Some((i as usize, y < PAD + HEAD && inside > TILE.0 - 34.0))
}

impl Preview {
    pub fn new(core: Rc<Core>, proc: WNDPROC) -> Result<Self> {
        unsafe {
            let me = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: proc, hInstance: me, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                CLASS, w!(""), WS_POPUP, 0, 0, 10, 10, None, None, Some(me), None,
            )?;
            let pane = Pane::new(&core, hwnd)?;
            let layer = core.layer((10.0, 10.0))?;
            Ok(Self { hwnd, core, layer, pane, thumbs: Vec::new(), wins: Vec::new(), open: false, scale: 1.0 })
        }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// `at`: altta ortalanacak nokta. Pencere yoksa yalnızca adı yazar.
    pub fn show(&mut self, wins: &[Win], name: &str, at: (i32, i32), screen: RECT, scale: f32, pal: Palette) -> Result<()> {
        self.hide();
        self.scale = scale;
        // Ekrana sığdığı kadar.
        let most = (((screen.right - screen.left) as f32 / scale - 40.0) / TILE.0) as usize;
        self.wins = wins.iter().copied().take(most.max(1)).collect();
        let n = self.wins.len();
        let mut size = (n as f32 * TILE.0 + 2.0 * PAD, TILE.1 + 2.0 * PAD);
        let titles: Vec<String> = self.wins.iter().map(|w| w.title()).collect();
        if n == 0 {
            size = (260.0, 34.0);
        }
        self.layer = self.core.layer(size)?;
        self.layer.set_scale(scale)?;
        self.pane.hold(&self.layer)?;
        let mut width = size.0;
        self.core.draw(&mut self.layer, pal, |p| {
            if n == 0 {
                width = (p.width(name, 13.0)? + 28.0).clamp(40.0, size.0).ceil();
            }
            let r = Rect::new(0.5, 0.5, width - 1.0, size.1 - 1.0);
            p.sheet(r, RADIUS, 0.9)?;
            if n == 0 {
                return p.text(name, Rect::new(8.0, 0.0, width - 16.0, size.1 - 1.0), 13.0, false, Align::Center, pal.text);
            }
            for (i, s) in titles.iter().enumerate() {
                let x = PAD + i as f32 * TILE.0;
                p.text(s, Rect::new(x + 8.0, PAD, TILE.0 - 46.0, HEAD), 12.0, false, Align::Left, pal.text)?;
                p.icon('\u{E711}', Rect::new(x + TILE.0 - 34.0, PAD, 28.0, HEAD), 10.0, pal.muted)?;
                p.fill(Rect::new(x + 4.0, PAD + HEAD, TILE.0 - 8.0, TILE.1 - HEAD - 4.0), 8.0, pal.card)?;
            }
            Ok(())
        })?;
        self.pane.fit(&self.core, pal, (width, size.1), RADIUS, scale)?;
        let (w, h) = (px(width, scale), px(size.1, scale));
        let x = (at.0 - w / 2).clamp(screen.left + 8, (screen.right - w - 8).max(screen.left + 8));
        unsafe {
            SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, at.1 - h, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
        }
        self.open = true;
        for (i, w) in self.wins.iter().enumerate() {
            let area = Rect::new(PAD + i as f32 * TILE.0 + 8.0, PAD + HEAD + 4.0, TILE.0 - 16.0, TILE.1 - HEAD - 12.0);
            if let Ok(t) = unsafe { self.thumb(*w, area) } {
                self.thumbs.push(t);
            }
        }
        Ok(())
    }

    unsafe fn thumb(&self, w: Win, area: Rect) -> Result<isize> {
        unsafe {
            let t = DwmRegisterThumbnail(self.hwnd, w.hwnd())?;
            let s = DwmQueryThumbnailSourceSize(t).unwrap_or_default();
            let (sw, sh) = ((s.cx as f32).max(1.0), (s.cy as f32).max(1.0));
            // Küçük pencere büyütülmez.
            let k = (area.w / sw).min(area.h / sh).min(1.0 / self.scale);
            let (tw, th) = (sw * k, sh * k);
            let (x, y) = (area.x + (area.w - tw) / 2.0, area.y + (area.h - th) / 2.0);
            let e = |v| px(v, self.scale);
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                rcDestination: RECT { left: e(x), top: e(y), right: e(x + tw), bottom: e(y + th) },
                opacity: 255,
                fVisible: true.into(),
                ..Default::default()
            };
            DwmUpdateThumbnailProperties(t, &p)?;
            Ok(t)
        }
    }

    pub fn hide(&mut self) {
        for t in self.thumbs.drain(..) {
            unsafe {
                let _ = DwmUnregisterThumbnail(t);
            }
        }
        if std::mem::take(&mut self.open) {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            let _ = self.layer.release();
        }
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.hide();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::hit;

    #[test]
    fn kapatma_dugmesi_kosede() {
        assert_eq!(hit(2, 20.0, 80.0), Some((0, false)));
        assert_eq!(hit(2, 8.0 + 208.0 - 10.0, 20.0), Some((0, true)));
        assert_eq!(hit(2, 300.0, 100.0), Some((1, false)));
        assert_eq!(hit(2, 430.0, 100.0), None);
        assert_eq!(hit(0, 20.0, 20.0), None);
    }
}
