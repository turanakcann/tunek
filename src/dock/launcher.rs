//! Dock'un üstünde açılan pencere: arama (Başlat'ın yerini tutar), bildirimler,
//! bağlantılar, ses, takvim, güç veya sağ tık menüsü. Yalnızca açıkken vardır; kapanınca listeler, simgeler ve
//! iş parçacıkları da gider.

use super::apps::Id;
use super::layout::{BAR_H, Spot};
use crate::action::Action;
use crate::island::layout::{Rect, px};
use crate::i18n::t;
use crate::panels::{Act, Panel, alerts::AlertPanel, clock::ClockPanel, links::LinkPanel, power::PowerPanel, search::{self, Search}, sound::SoundPanel};
use crate::render::core::{Core, Layer};
use crate::render::glass::Pane;
use crate::services::icons::Icons;
use crate::services::{Bell, View};
use crate::ui::painter::{Hits, Painter};
use crate::ui::theme::Palette;
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, h, w};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

const CLASS: PCWSTR = w!("TunekArama");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Search,
    Alerts,
    Links,
    Sound,
    Clock,
    Power,
    Menu,
}

pub fn size(w: What) -> (f32, f32) {
    match w {
        What::Search => (560.0 + search::SIDE, 434.0),
        What::Alerts => (380.0, 480.0),
        What::Links | What::Sound => (360.0, 470.0),
        What::Clock => (680.0, 408.0),
        // İçeriğine göre boylanır.
        What::Power | What::Menu => (268.0, 200.0),
    }
}

pub type Make = Box<dyn FnOnce(Bell) -> Box<dyn Panel>>;

pub fn make(what: What) -> Make {
    Box::new(move |bell| match what {
        What::Alerts => Box::new(AlertPanel::new(bell)),
        What::Links => Box::new(LinkPanel::new(bell)),
        What::Sound => Box::new(SoundPanel::new(bell)),
        What::Clock => Box::new(ClockPanel::new()),
        What::Power => Box::new(PowerPanel::new()),
        What::Search | What::Menu => Box::new(Search::browse(bell)),
    })
}

/// Pencerenin yatay yeri.
#[derive(Clone, Copy)]
pub enum Side {
    /// Arama dock solda ise onunla hizalanır, değilse ortalanır.
    Left(i32),
    Middle,
    /// Açan düğmenin ortası.
    At(i32),
}
/// Dock ile arasındaki boşluk.
pub const GAP: f32 = 8.0;
const RADIUS: f32 = 18.0;
/// Windows'un kendi Başlat menüsünü açan düğme.
pub const START: Act = Act::Button(0);

pub struct Launcher {
    pub hwnd: HWND,
    pub what: What,
    /// Açan düğme; menüde ayrıca üstünde tıklanan uygulama.
    pub from: Spot,
    pub subject: Option<Id>,
    pub panel: Box<dyn Panel>,
    pub hits: Hits,
    pub icons: Icons,
    /// Fareyle yazı seçiliyor.
    pub selecting: bool,
    /// Emojinin gelen ilk yarısı.
    pub half: u16,
    /// Açılmadan önce öndeki pencere.
    pub before: HWND,
    pub scale: f32,
    size: (f32, f32),
    place: (RECT, i32, Side),
    core: Rc<Core>,
    layer: Layer,
    pane: Pane,
}

impl Launcher {
    /// `top`: dock'un üstü.
    /// Önce çizilir, sonra `show` ile görünür.
    #[allow(clippy::too_many_arguments)]
    pub fn new(core: Rc<Core>, what: What, from: Spot, make: Make, proc: WNDPROC, msg: u32, place: (RECT, i32, Side), scale: f32) -> Result<Self> {
        unsafe {
            let me = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: proc, hInstance: me, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default()
            });
            let size = size(what);
            let (x, y, w, h) = spread(size, place, scale);
            let title = match what {
                What::Search => t("Tünek Arama", "Tünek Search"),
                What::Alerts => t("Tünek Bildirimler", "Tünek Notifications"),
                What::Links => t("Tünek Bağlantılar", "Tünek Connections"),
                What::Sound => t("Tünek Ses", "Tünek Sound"),
                What::Clock => t("Tünek Takvim", "Tünek Calendar"),
                What::Power => t("Tünek Güç", "Tünek Power"),
                What::Menu => t("Tünek Menü", "Tünek Menu"),
            };
            let before = GetForegroundWindow();
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
                CLASS, &HSTRING::from(title), WS_POPUP, x, y, w, h, None, None, Some(me), None,
            )?;
            let made = || -> Result<_> {
                let pane = Pane::new(&core, hwnd)?;
                let mut layer = core.layer(size)?;
                layer.set_scale(scale)?;
                pane.hold(&layer)?;
                Ok((pane, layer))
            };
            let (pane, layer) = made().inspect_err(|_| {
                let _ = DestroyWindow(hwnd);
            })?;
            let bell = Bell::new(hwnd, msg);
            Ok(Self {
                hwnd, what, from, subject: None, panel: make(bell), size, place, hits: Hits::default(), icons: Icons::start(bell, 32),
                selecting: false, half: 0, before, scale, core, layer, pane,
            })
        }
    }

    pub fn draw(&mut self, pal: Palette, view: &View) -> Result<()> {
        if let Some(size) = self.panel.size().filter(|s| *s != self.size) {
            self.size = size;
            let (x, y, w, h) = spread(size, self.place, self.scale);
            unsafe { SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER)? };
            self.layer.size = size;
            self.layer.set_scale(self.scale)?;
        }
        self.pane.fit(&self.core, pal, self.size, RADIUS, self.scale)?;
        let (panel, what, size) = (self.panel.as_mut(), self.what, self.size);
        self.hits = self.core.draw(&mut self.layer, pal, |p| paint(p, what, size, panel, view))?;
        Ok(())
    }

    /// Dock'tan yukarı kayarak belirir ve klavyeyi alır.
    pub fn show(&self) -> Result<()> {
        let (v, c) = (&self.pane.root, &self.core.compositor);
        let time = TimeSpan { duration: 160 * 10_000 };
        let ease = c.CreateCubicBezierEasingFunction(Vector2 { x: 0.2, y: 0.9 }, Vector2 { x: 0.3, y: 1.0 })?;
        v.SetOffset(Vector3 { x: 0.0, y: BAR_H / 2.0 * self.scale, z: 0.0 })?;
        v.SetOpacity(0.0)?;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
        }
        let a = c.CreateVector3KeyFrameAnimation()?;
        a.InsertKeyFrameWithEasingFunction(1.0, Vector3::default(), &ease)?;
        a.SetDuration(time)?;
        v.StartAnimation(h!("Offset"), &a)?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, 1.0)?;
        a.SetDuration(time)?;
        v.StartAnimation(h!("Opacity"), &a)
    }
}

impl Drop for Launcher {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Alt kenarı dock'un hemen üstünde durur; büyüyen pencere yukarı uzar.
fn spread(size: (f32, f32), (screen, top, side): (RECT, i32, Side), scale: f32) -> (i32, i32, i32, i32) {
    let (w, h) = (px(size.0, scale), px(size.1, scale));
    let (first, last) = (screen.left + 8, screen.right - w - 8);
    let x = match side {
        Side::Left(x) => x,
        Side::Middle => (screen.left + screen.right - w) / 2,
        Side::At(x) => (x - w / 2).clamp(first, last.max(first)),
    };
    (x, (top - px(GAP, scale) - h).max(screen.top), w, h)
}

pub fn paint(p: &Painter, what: What, size: (f32, f32), panel: &mut dyn Panel, view: &View) -> Result<()> {
    let c = p.pal;
    let r = Rect::new(0.5, 0.5, size.0 - 1.0, size.1 - 1.0);
    // Yazı her zeminde okunsun: önizlemeler gibi, seçilen saydamlıktan dolu.
    p.sheet(r, RADIUS, 0.92)?;
    panel.draw(p, Rect::new(0.0, 0.0, size.0, size.1), view)?;
    if what != What::Search {
        return Ok(());
    }
    let b = Rect::new(size.0 - 52.0, size.1 - 52.0, 40.0, 40.0);
    p.fill(b, 12.0, c.card)?;
    super::start(p, Rect::new(b.x + 12.0, b.y + 12.0, 16.0, 16.0))?;
    p.hit(b, Action::Panel(START));
    Ok(())
}
