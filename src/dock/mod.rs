//! Dock: ekranın altında sabitlenen ve açık uygulamalar. Başta kapalıdır.

pub mod apps;
pub mod art;
pub mod launcher;
pub mod layout;
pub mod preview;
pub mod status;
pub mod taskbar;
pub mod tray;

use crate::i18n::t;
use crate::island::cover::{lost, stay_in_peek};
use crate::island::layout::{Rect, px};
use crate::island::state::{Island, Mode};
use crate::panels::controls::speaker;
use crate::panels::today::{SHORT, clock, pick};
use crate::render::core::{Core, Layer};
use crate::render::glass::Pane;
use crate::services::Bell;
use crate::services::audio::Level;
use crate::services::icons::Icons;
use crate::ui::painter::{Align, Painter};
use crate::ui::theme::Palette;
use apps::{Apps, Win};
use chrono::{Datelike, NaiveDateTime};
use crate::config::Item;
use layout::{BAR_H, FOOT, H, Spot};
use preview::Preview;
use status::Network;
use std::path::Path;
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, h, w};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

pub const CLASS: PCWSTR = w!("TunekDock");
/// Gizliyken imleci bekleyen kenar.
const EDGE: i32 = 2;
const RADIUS: f32 = 13.0;

/// Ekrandaki hali.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Show {
    /// Tam ekranda veya duraklatılmış: pencere yok.
    Gone,
    /// Kenarda bekliyor.
    Tucked,
    Up,
}

pub struct Dock {
    pub hwnd: HWND,
    pub apps: Apps,
    /// Ada ile aynı kurallar: üstüne gelince açılır, tam ekranda gizlenir.
    pub state: Island,
    pub preview: Preview,
    pub hover: Option<Spot>,
    pub spots: Vec<(Spot, Rect)>,
    pub network: Network,
    /// Dikkat isteyen pencereler.
    pub calling: Vec<Win>,
    /// Kendiliğinden gizlenir mi; Windows'un çubuğu gizli mi.
    pub auto: bool,
    pub alone: bool,
    /// Windows tuşu ve Başlat düğmesi dock aramasını açar; ayrı arama düğmesi gerekmez.
    pub wins: bool,
    /// Kapatılan düğmeler; dock solda mı.
    pub off: Vec<Item>,
    pub left: bool,
    /// Ekranın kendi ölçeği; `scale` buna seçilen boyu da katar.
    ui: f32,
    /// Windows'un çubuğu geçici açıldı.
    pub away: bool,
    icons: Icons,
    pub art: art::Shelf,
    /// Tünek'in kendi simge takımı kullanılsın mı?
    pub own_art: bool,
    core: Rc<Core>,
    layer: Layer,
    pane: Pane,
    scale: f32,
    width: f32,
    monitor: RECT,
    shown: Option<Show>,
    /// Yüzey yeni; henüz yerine konmadı.
    fresh: bool,
    bar_msg: u32,
    /// Ekranın altında yer ayrıldı.
    reserved: Option<RECT>,
}

pub struct Look {
    pub pal: Palette,
    pub now: NaiveDateTime,
    pub volume: Option<Level>,
}

impl Dock {
    pub fn new(core: Rc<Core>, dir: &Path, proc: WNDPROC, icon_msg: u32, net_msg: u32, bar_msg: u32) -> Result<Self> {
        unsafe {
            let me = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: proc, hInstance: me, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                CLASS, w!("Tünek Dock"), WS_POPUP, 0, 0, 10, 10, None, None, Some(me), None,
            )?;
            let pane = Pane::new(&core, hwnd)?;
            let layer = core.layer((100.0, H))?;
            stay_in_peek(hwnd);
            let _ = RegisterShellHookWindow(hwnd);
            Ok(Self {
                hwnd,
                apps: Apps::load(dir),
                state: Island::default(),
                preview: Preview::new(core.clone(), proc)?,
                hover: None,
                spots: Vec::new(),
                network: Network::start(Bell::new(hwnd, net_msg)),
                calling: Vec::new(),
                auto: true,
                alone: false,
                wins: true,
                away: false,
                off: Vec::new(),
                left: false,
                ui: 1.0,
                icons: Icons::start(Bell::new(hwnd, icon_msg), 48),
                art: art::Shelf::default(),
                own_art: true,
                core,
                layer,
                pane,
                scale: 1.0,
                width: 0.0,
                monitor: RECT::default(),
                shown: None,
                fresh: true,
                bar_msg,
                reserved: None,
            })
        }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Üstünde açılan pencerelerin ölçeği.
    pub fn ui(&self) -> f32 {
        self.ui
    }

    fn wanted(&self) -> Show {
        match self.state.mode() {
            Mode::Hidden => Show::Gone,
            _ if self.away => Show::Gone,
            Mode::Open => Show::Up,
            _ if self.auto => Show::Tucked,
            _ => Show::Up,
        }
    }

    pub fn visible(&self) -> bool {
        self.wanted() == Show::Up
    }

    /// Ekrandaki hal istenenden farklı mı?
    pub fn changed(&self) -> bool {
        self.shown != Some(self.wanted())
    }

    /// Ekran, ölçek veya ayar değişti: baştan yerleşir.
    pub fn settle(&mut self, monitor: RECT, ui: f32, factor: f32) {
        (self.monitor, self.ui, self.scale) = (monitor, ui, ui * factor);
        self.width = 0.0;
        self.reserve();
    }

    /// Sürekli görünen dock pencerelerin altında kalmasın diye yer ayırır.
    /// Yer değiştiyse `true`.
    pub fn reserve(&mut self) -> bool {
        let before = self.reserved;
        let mut d = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, uCallbackMessage: self.bar_msg, ..Default::default()
        };
        unsafe {
            if self.auto {
                if self.reserved.take().is_some() {
                    SHAppBarMessage(ABM_REMOVE, &mut d);
                }
                return before.is_some();
            }
            if self.reserved.is_none() {
                SHAppBarMessage(ABM_NEW, &mut d);
            }
            let h = px(H + 2.0, self.scale);
            d.uEdge = ABE_BOTTOM;
            d.rc = RECT { top: self.monitor.bottom - h, ..self.monitor };
            SHAppBarMessage(ABM_QUERYPOS, &mut d);
            d.rc.top = d.rc.bottom - h;
            SHAppBarMessage(ABM_SETPOS, &mut d);
            self.reserved = Some(d.rc);
        }
        let moved = self.reserved != before;
        self.fresh |= moved;
        moved
    }

    /// Explorer yeniden başladı; ayırdığımız yeri unuttu, baştan istenmeli.
    pub fn forgotten(&mut self) {
        self.reserved = None;
        self.fresh = true;
    }

    /// Pencere bizden habersiz gizlendiyse veya alta atıldıysa geri getirir.
    pub fn mend(&mut self) {
        if self.shown.is_some_and(|s| s != Show::Gone) && lost(self.hwnd) {
            self.fresh = true;
            self.place();
        }
    }

    fn start_x(&self, w: i32) -> i32 {
        if self.left { self.monitor.left + px(FOOT, self.scale) } else { (self.monitor.left + self.monitor.right - w) / 2 }
    }

    /// Çubuğun ekrandaki sol üst köşesi.
    pub fn corner(&self) -> (i32, i32) {
        (self.start_x(px(self.width, self.scale)), self.floor() - px(H, self.scale))
    }

    /// Dock'un oturduğu alt kenar.
    fn floor(&self) -> i32 {
        if let Some(r) = self.reserved {
            return r.bottom;
        }
        if self.alone {
            return self.monitor.bottom;
        }
        // Windows'un çubuğu duruyor: onun üstünde.
        unsafe {
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromRect(&self.monitor, MONITOR_DEFAULTTOPRIMARY), &mut info);
            info.rcWork.bottom
        }
    }

    pub fn draw(&mut self, look: &Look) -> Result<()> {
        let battery = status::battery();
        let most = (self.monitor.right - self.monitor.left) as f32 / self.scale - 24.0;
        let front = unsafe { GetForegroundWindow() };
        let lang = if self.off.contains(&Item::Lang) { None } else { status::language(front) };
        let on = |list: &[(bool, Item, Spot)]| -> Vec<Spot> {
            list.iter().filter(|(have, i, _)| *have && !self.off.contains(i)).map(|x| x.2).collect()
        };
        let mut first = vec![Spot::Start];
        if !self.wins {
            first.push(Spot::Search);
        }
        first.extend(on(&[(true, Item::Tasks, Spot::Tasks)]));
        let last = on(&[
            (true, Item::Tray, Spot::Tray), (lang.is_some(), Item::Lang, Spot::Lang), (true, Item::Net, Spot::Net),
            (true, Item::Sound, Spot::Sound), (battery.is_some(), Item::Battery, Spot::Battery), (true, Item::Clock, Spot::Clock),
            (true, Item::Notes, Spot::Notes), (true, Item::Desktop, Spot::Desktop),
        ]);
        let plan = layout::plan(&first, self.apps.entries.len(), &last, most);
        if plan.width != self.width {
            self.width = plan.width;
            self.layer = self.core.layer((plan.width, H))?;
            self.layer.set_scale(self.scale)?;
            self.pane.hold(&self.layer)?;
            self.fresh = true;
        }
        self.spots = plan.spots;
        let c = look.pal;
        self.pane.fit(&self.core, c, (plan.width, BAR_H), RADIUS, self.scale)?;
        let (entries, icons, hover) = (&self.apps.entries, &self.icons, self.hover);
        let (art, own) = (&self.art, self.own_art);
        let front = Win(front.0 as isize);
        let (net, calling, spots) = (self.network.now(), &self.calling, &self.spots);
        self.core.draw(&mut self.layer, c, |p| {
            let bar = Rect::new(0.5, 0.5, plan.width - 1.0, BAR_H - 1.0);
            p.sheet(bar, RADIUS, 0.0)?;
            for x in &plan.lines {
                p.fill(Rect::new(x - 0.5, 11.0, 1.0, BAR_H - 22.0), 0.0, c.faint)?;
            }
            for (s, r) in spots {
                if hover == Some(*s) {
                    p.fill(Rect::new(r.x + 1.0, 3.0, r.w - 2.0, BAR_H - 6.0), 9.0, c.card)?;
                }
                let small = Rect::new(r.x, 0.0, r.w, BAR_H);
                match *s {
                    Spot::Start => start(p, Rect::new(r.x + r.w / 2.0 - 8.0, BAR_H / 2.0 - 8.0, 16.0, 16.0))?,
                    Spot::Search => p.icon('\u{E721}', small, 15.0, c.text)?,
                    Spot::App(i) => {
                        let e = &entries[i];
                        if e.wins.iter().any(|w| calling.contains(w)) {
                            p.fill(Rect::new(r.x + 1.0, 3.0, r.w - 2.0, BAR_H - 6.0), 9.0, c.selection)?;
                        }
                        let at = Rect::new(r.x + r.w / 2.0 - 12.0, 6.0, 24.0, 24.0);
                        let drawn = own.then(|| art::find(&e.id)).flatten().is_some_and(|a| art.draw(p, a, at).is_ok());
                        if !drawn {
                            match icons.get(&e.id.target()) {
                                Some(i) => p.image(&i, at, 0.0)?,
                                None => p.icon('\u{ECAA}', at, 18.0, c.muted)?,
                            }
                        }
                        dots(p, r.x + r.w / 2.0, e.wins.len(), e.wins.contains(&front))?;
                    }
                    Spot::Tasks => p.icon('\u{E7C4}', small, 16.0, c.text)?,
                    Spot::Lang => p.text(lang.as_deref().unwrap_or(""), small, 12.0, false, Align::Center, c.text)?,
                    Spot::Notes => p.icon('\u{E91C}', small, 14.0, c.text)?,
                    Spot::Desktop => p.fill(Rect::new(r.x + r.w / 2.0 - 2.0, 11.0, 4.0, BAR_H - 22.0), 2.0, c.faint)?,
                    Spot::Tray => p.icon('\u{E70E}', small, 12.0, c.muted)?,
                    Spot::Net => p.icon(status::net_glyph(net), small, 14.0, c.text)?,
                    Spot::Sound => {
                        let l = look.volume.unwrap_or(Level { value: 0.0, muted: true });
                        p.icon(speaker(l.value, l.muted), small, 14.0, c.text)?;
                    }
                    Spot::Battery => {
                        if let Some(b) = battery {
                            p.icon(status::battery_glyph(b), small, 16.0, c.text)?;
                        }
                    }
                    Spot::Clock => {
                        let d = look.now;
                        p.text(&clock(d), Rect::new(r.x, 4.0, r.w, 17.0), 13.0, true, Align::Center, c.text)?;
                        let day = pick(SHORT[d.weekday().num_days_from_monday() as usize]);
                        let s = format!("{:02}.{:02} {day}", d.day(), d.month());
                        p.text(&s, Rect::new(r.x, 20.0, r.w, 15.0), 10.5, false, Align::Center, c.muted)?;
                    }
                }
            }
            Ok(())
        })?;
        self.place();
        Ok(())
    }

    /// Pencereyi yerine koyar ve istenen hale geçirir.
    pub fn place(&mut self) {
        let want = self.wanted();
        if self.width == 0.0 || (self.shown == Some(want) && !self.fresh) {
            return;
        }
        let before = self.shown.replace(want);
        if want == Show::Gone {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            return;
        }
        let (w, h) = (px(self.width, self.scale), px(H, self.scale));
        let x = self.start_x(w);
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, self.floor() - h, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        let still = before == Some(want) || before.is_none();
        // Açılırken yer hemen açılır, gizlenirken animasyondan sonra daralır.
        if want == Show::Up || still {
            self.region();
        }
        let at = |s: Show| Vector3 { x: 0.0, y: if s == Show::Up { 0.0 } else { h as f32 }, z: 0.0 };
        let fresh = std::mem::take(&mut self.fresh);
        let slide = || -> Result<()> {
            if still {
                return self.layer.visual.SetOffset(at(want));
            }
            if fresh || before == Some(Show::Gone) {
                self.layer.visual.SetOffset(at(Show::Tucked))?;
            }
            let c = &self.core.compositor;
            let ease = c.CreateCubicBezierEasingFunction(Vector2 { x: 0.2, y: 0.9 }, Vector2 { x: 0.3, y: 1.0 })?;
            let a = c.CreateVector3KeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, at(want), &ease)?;
            a.SetDuration(TimeSpan { duration: 220 * 10_000 })?;
            self.layer.visual.StartAnimation(h!("Offset"), &a)
        };
        if let Err(e) = slide() {
            eprintln!("dock: {e}");
        }
    }

    /// Gizliyken yalnızca ince alt kenar fareyi görür.
    pub fn region(&self) {
        let (w, h) = (px(self.width, self.scale), px(H, self.scale));
        unsafe {
            let r = if self.visible() {
                // Çubuk ile ekran kenarı arasındaki boşluk da dock'a aittir; imleç orada kaybolmaz.
                CreateRectRgn(0, 0, w, h)
            } else {
                CreateRectRgn(0, h - EDGE, w, h)
            };
            SetWindowRgn(self.hwnd, Some(r), true);
        }
    }

    pub fn spot(&self, x: f32, y: f32) -> Option<(Spot, Rect)> {
        // Kenara dayanan imleç de simgeyi seçer.
        layout::at(&self.spots, x, y.min(BAR_H - 1.0))
    }

    /// Simgenin ekrandaki orta noktası ve dock'un üstü.
    pub fn anchor(&self, r: Rect) -> (i32, i32) {
        let mut w = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut w);
        }
        (w.left + px(r.x + r.w / 2.0, self.scale), w.top - px(FOOT, self.scale))
    }

    pub fn monitor(&self) -> RECT {
        self.monitor
    }

    pub fn tip(&mut self, s: Spot, volume: Option<Level>) -> String {
        match s {
            Spot::Start if self.wins => t("Ara ve başlat", "Search and start").into(),
            Spot::Start => t("Başlat", "Start").into(),
            Spot::Search => t("Ara", "Search").into(),
            Spot::App(i) => self.apps.name(i),
            Spot::Tray => t("Program simgeleri", "App icons").into(),
            Spot::Tasks => t("Görev görünümü", "Task view").into(),
            Spot::Lang => t("Klavye dilini değiştir", "Switch keyboard language").into(),
            Spot::Notes => t("Bildirimler", "Notifications").into(),
            Spot::Desktop => t("Masaüstünü göster", "Show desktop").into(),
            Spot::Net => match self.network.now() {
                status::Net::None => t("İnternet yok", "No internet"),
                status::Net::Wired => t("Kablolu bağlantı", "Wired connection"),
                status::Net::Wifi(_) => "Wi-Fi",
            }.into(),
            Spot::Sound => volume.map_or(String::new(), |l| format!("{} %{:.0}", t("Ses", "Volume"), l.value * 100.0)),
            Spot::Battery => status::battery().map_or(String::new(), |b| format!("%{}{}", b.percent, if b.charging { t(", şarj oluyor", ", charging") } else { "" })),
            Spot::Clock => t("Takvim", "Calendar").into(),
        }
    }
}

impl Drop for Dock {
    fn drop(&mut self) {
        unsafe {
            if self.reserved.is_some() {
                let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, lParam: LPARAM(0), ..Default::default() };
                SHAppBarMessage(ABM_REMOVE, &mut d);
            }
            let _ = DeregisterShellHookWindow(self.hwnd);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Başlat düğmesi: dört küçük kare.
pub fn start(p: &Painter, r: Rect) -> Result<()> {
    let s = (r.w - 2.0) / 2.0;
    for (i, j) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        p.fill(Rect::new(r.x + i * (s + 2.0), r.y + j * (s + 2.0), s, s), 2.0, p.pal.accent)?;
    }
    Ok(())
}

/// Açık pencereler: öndeki için uzun çizgi, ötekiler için en çok üç nokta.
fn dots(p: &Painter, x: f32, n: usize, front: bool) -> Result<()> {
    let y = BAR_H - 6.0;
    if front {
        return p.fill(Rect::new(x - 7.0, y, 14.0, 3.0), 1.5, p.pal.accent);
    }
    let n = n.min(3);
    let left = x - (n as f32 * 6.0 - 3.0) / 2.0;
    for i in 0..n {
        p.fill(Rect::new(left + i as f32 * 6.0, y, 3.0, 3.0), 1.5, p.pal.muted)?;
    }
    Ok(())
}
