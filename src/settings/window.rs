//! Ayarlar penceresi. Açıkken yaşar; kapanınca yüzeyi de gider.

use crate::config::Config;
use crate::i18n::t;
use crate::island::layout::px;
use crate::render::core::{Core, Layer};
use crate::services::update::State;
use crate::ui::field::Field;
use crate::ui::painter::{Hits, Painter};
use crate::ui::theme::Palette;
use std::rc::Rc;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, Result, w};

pub const CLASS: PCWSTR = w!("TunekAyarlar");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);

pub struct SettingsWindow {
    pub hwnd: HWND,
    pub page: usize,
    pub hits: Hits,
    pub scale: f32,
    /// Yazılıyorsa saydamlık kutusunun içi.
    pub edit: Option<Field>,
    /// Yeni kısayolu beklenen satır.
    pub capture: Option<u8>,
    core: Rc<Core>,
    layer: Layer,
    _target: DesktopWindowTarget,
}

impl SettingsWindow {
    /// `near`: adanın ekranı; pencere onun ortasına gelir.
    pub fn open(core: Rc<Core>, near: RECT, proc: WNDPROC, class: PCWSTR, size: (f32, f32)) -> Result<Self> {
        unsafe {
            let me = GetModuleHandleW(None)?.into();
            // İkinci açılışta sınıf zaten vardır; dönen 0 önemsizdir.
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: proc,
                hInstance: me,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hIcon: LoadIconW(Some(me), PCWSTR(1 as _))?,
                lpszClassName: class,
                ..Default::default()
            });
            let (cx, cy) = ((near.left + near.right) / 2, (near.top + near.bottom) / 2);
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP, class, w!(""), STYLE, cx, cy, 10, 10, None, None, Some(me), None,
            )?;
            let dpi = GetDpiForWindow(hwnd);
            let scale = dpi as f32 / 96.0;
            let mut r = RECT { left: 0, top: 0, right: px(size.0, scale), bottom: px(size.1, scale) };
            AdjustWindowRectExForDpi(&mut r, STYLE, false, WS_EX_NOREDIRECTIONBITMAP, dpi)?;
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            SetWindowPos(hwnd, None, cx - w / 2, cy - h / 2, w, h, SWP_NOZORDER | SWP_NOACTIVATE)?;
            let target = core.target(hwnd)?;
            let mut layer = core.layer(size)?;
            layer.set_scale(scale)?;
            target.SetRoot(&layer.visual)?;
            Ok(Self { hwnd, page: 0, hits: Hits::default(), scale, edit: None, capture: None, core, layer, _target: target })
        }
    }

    pub fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    pub fn draw(&mut self, config: &Config, pal: Palette, taken: [bool; 2], update: &State) -> Result<()> {
        let look = super::Look { page: self.page, edit: self.edit.as_ref(), capture: self.capture, taken, startup: crate::setup::startup(), update: Some(update), portable: !crate::setup::installed() };
        self.hits = Self::paint(self.hwnd, &self.core, &mut self.layer, t("Tünek Ayarları", "Tünek Settings"), pal, |p| super::draw(p, config, &look))?;
        Ok(())
    }

    /// Aynı pencerede başka bir içerik (kurulum seçenekleri).
    pub fn show_page(&mut self, title: &str, pal: Palette, f: impl FnOnce(&Painter) -> Result<()>) -> Result<()> {
        self.hits = Self::paint(self.hwnd, &self.core, &mut self.layer, title, pal, f)?;
        Ok(())
    }

    fn paint(hwnd: HWND, core: &Core, layer: &mut Layer, title: &str, pal: Palette, f: impl FnOnce(&Painter) -> Result<()>) -> Result<Hits> {
        let dark = BOOL::from(!pal.light);
        unsafe {
            let _ = SetWindowTextW(hwnd, &HSTRING::from(title));
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4);
        }
        core.draw(layer, pal, |p| {
            p.clear(pal.glass);
            f(p)
        })
    }

    /// Başka ölçekli bir ekrana taşındı.
    pub fn rescale(&mut self, dpi: u32, r: RECT) -> Result<()> {
        self.scale = dpi as f32 / 96.0;
        self.layer.set_scale(self.scale)?;
        unsafe {
            SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE)
        }
    }
}
