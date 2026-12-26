//! Bütün pencerelerin paylaştığı aygıt ve çizim yolu.

use super::device::Device;
use crate::ui::painter::{Hits, Painter};
use crate::ui::theme::Palette;
use std::cell::RefCell;
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Composition::*;
use windows::core::{Interface, Result};
use windows_numerics::{Matrix3x2, Vector2};

pub struct Core {
    pub compositor: Compositor,
    graphics: CompositionGraphicsDevice,
    device: Device,
}

/// Bir yüzey ve onu gösteren görsel. Yüzey ilk çizimde oluşur.
pub struct Layer {
    pub visual: SpriteVisual,
    pub size: (f32, f32),
    scale: f32,
    surface: Option<CompositionDrawingSurface>,
}

impl Layer {
    fn pixels(&self) -> (f32, f32) {
        ((self.size.0 * self.scale).ceil(), (self.size.1 * self.scale).ceil())
    }

    pub fn set_scale(&mut self, scale: f32) -> Result<()> {
        self.scale = scale;
        self.surface = None;
        let (x, y) = self.pixels();
        self.visual.SetSize(Vector2 { x, y })
    }

    pub fn release(&mut self) -> Result<()> {
        self.surface = None;
        self.visual.SetBrush(None::<&CompositionBrush>)
    }
}

impl Core {
    pub fn new() -> Result<Self> {
        let compositor = Compositor::new()?;
        let device = Device::new()?;
        let graphics = unsafe { compositor.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&device.d2d)? };
        Ok(Self { compositor, graphics, device })
    }

    pub fn target(&self, hwnd: HWND) -> Result<DesktopWindowTarget> {
        unsafe { self.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, true) }
    }

    pub fn layer(&self, size: (f32, f32)) -> Result<Layer> {
        Ok(Layer { visual: self.compositor.CreateSpriteVisual()?, size, scale: 1.0, surface: None })
    }

    pub fn draw(&self, l: &mut Layer, pal: Palette, f: impl FnOnce(&Painter) -> Result<()>) -> Result<Hits> {
        if l.surface.is_none() {
            let (w, h) = l.pixels();
            let s = self.graphics.CreateDrawingSurface(
                Size { Width: w, Height: h },
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                DirectXAlphaMode::Premultiplied,
            )?;
            l.visual.SetBrush(&self.compositor.CreateSurfaceBrushWithSurface(&s)?)?;
            l.surface = Some(s);
        }
        let interop: ICompositionDrawingSurfaceInterop = l.surface.as_ref().unwrap().cast()?;
        unsafe {
            let mut at = POINT::default();
            let dc: ID2D1DeviceContext = interop.BeginDraw(None, &mut at)?;
            let done = paint(&dc, &self.device, l.scale, (at.x as f32, at.y as f32), pal, f);
            // Çizim yarıda kalsa da kapatılmalı, yoksa yüzey kilitli kalır.
            interop.EndDraw()?;
            done
        }
    }

    pub fn rest(&self) {
        self.device.rest();
    }
}

/// Ekran ve test resimleri aynı yoldan çizilir.
fn paint(
    dc: &ID2D1DeviceContext, device: &Device, scale: f32, at: (f32, f32), pal: Palette,
    f: impl FnOnce(&Painter) -> Result<()>,
) -> Result<Hits> {
    unsafe {
        dc.SetDpi(96.0, 96.0);
        dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        dc.SetTransform(&Matrix3x2 { m11: scale, m12: 0.0, m21: 0.0, m22: scale, m31: at.0, m32: at.1 });
        dc.Clear(None);
    }
    let p = Painter { dc, write: &device.write, pal, hits: RefCell::default() };
    f(&p)?;
    Ok(p.hits.into_inner())
}

#[cfg(test)]
mod tests {
    //! Pencere açmadan her görünümü çizer. `TUNEK_RESIM` bir klasörse ham BGRA
    //! dosyaları oraya yazılır; `betikler/resim.py` onları PNG'ye çevirir.
    use super::*;
    use crate::config::*;
    use crate::island::layout::{self, CLOSED_H, CLOSED_WIDE, Rect};
    use crate::dock::{launcher, tray};
    use crate::services::tray_icons::TrayIcon;
    use crate::island::state::Mode;
    use crate::panels::{self, PanelId, calendar::Calendar, notes::Notes, search::Search};
    use crate::panels::{Panel, custom::{Custom, EXAMPLES}};
    use crate::services::custom;
    use crate::dock::{apps::Id, art::Shelf, launcher::What, status::Battery};
    use crate::panels::{Act, clock::ClockPanel, menu::{Line, Menu, Subject}, power::PowerPanel, sound::SoundPanel};
    use crate::services::{details::APPS, mixer::{self, Port, Voice}, power};
    use crate::panels::{alerts::AlertPanel, links::LinkPanel};
    use crate::services::{alerts::{self, Access, Alert}, details::{Detail, Details, Job}, links::{self, Gadget, Wifi}};
    use crate::services::update::{Offer, State as New, Why};
    use crate::services::{clips::{Body, Clip, History}, find::{Found, Hit, Kind}, icons::Icons, reminders::{Reminder, Reminders}};
    use crate::settings::Look;
    use crate::services::{View, audio::Level, devices::State, media::{Cover, Track}};
    use crate::ui::closed::{self, Popup};
    use crate::ui::field::Field;
    use crate::{i18n, settings, tour, welcome::{self, Kind as Setup}, ui::{painter::Align, tabs, widgets}};
    use std::sync::Arc;
    use windows::Win32::Graphics::Direct2D::Common::*;
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

    fn picture(d: &Device, name: &str, size: (f32, f32), scale: f32, pal: Palette, f: impl FnOnce(&Painter) -> Result<()>) {
        let (w, h) = ((size.0 * scale).ceil() as u32, (size.1 * scale).ceil() as u32);
        unsafe {
            let dc = d.d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).unwrap();
            let make = |options| {
                let props = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0, dpiY: 96.0, bitmapOptions: options, ..Default::default()
                };
                dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props).unwrap()
            };
            let canvas = make(D2D1_BITMAP_OPTIONS_TARGET);
            dc.SetTarget(&canvas);
            dc.BeginDraw();
            paint(&dc, d, scale, (0.0, 0.0), pal, |p| {
                p.clear(pal.glass);
                if pal.liquid {
                    behind(p, size)?;
                }
                f(p)
            }).unwrap();
            dc.EndDraw(None, None).unwrap();
            let copy = make(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW);
            copy.CopyFromBitmap(None, &canvas, None).unwrap();
            let m = copy.Map(D2D1_MAP_OPTIONS_READ).unwrap();
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                out.extend_from_slice(std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), (w * 4) as usize));
            }
            assert!(out.chunks(4).any(|c| c != &out[..4]), "{name} boş çizildi");
            if let Some(dir) = std::env::var_os("TUNEK_RESIM") {
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}_{w}x{h}.bgra")), out).unwrap();
            }
        }
    }

    /// Camın arkasında durabilecek renkler: beyaz sayfa, siyah pencere, resim.
    fn behind(p: &Painter, size: (f32, f32)) -> Result<()> {
        let w = size.0 / 5.0;
        (if std::env::var_os("TUNEK_SADE").is_some() { [0x4A6A8A; 5] } else { [0xFFFFFF, 0x000000, 0xFF2D55, 0x34C759, 0x007AFF] }).into_iter().enumerate()
            .try_for_each(|(i, c)| p.fill(Rect::new(i as f32 * w, 0.0, w, size.1), 0.0, crate::ui::theme::rgba(c, 1.0)))
    }

    #[test]
    fn liquid_glass_her_renkte_cizilir() {
        let d = Device::new().unwrap();
        for &theme in &[Theme::Dark, Theme::Light] {
            for &accent in Accent::ALL {
                let c = Config { theme, accent, ..Config::default() };
                let pal = Palette::build(&c, true);
                let key = format!("{}-{}", theme.key(), accent.key());
                picture(&d, &format!("cam-{key}"), (360.0, 240.0), 1.0, pal, |p| {
                    p.sheet(Rect::new(8.5, 8.5, 343.0, 223.0), 18.0, 0.92)?;
                    p.text("Liquid Glass", Rect::new(24.0, 18.0, 200.0, 24.0), 15.0, true, Align::Left, pal.text)?;
                    p.text("Soluk açıklama yazısı", Rect::new(24.0, 42.0, 200.0, 20.0), 12.0, false, Align::Left, pal.muted)?;
                    widgets::slider(p, Rect::new(24.0, 70.0, 312.0, 30.0), 0.7, None)?;
                    let item = |s, on| (s, on, crate::action::Action::Page(0));
                    widgets::segments(p, Rect::new(24.0, 112.0, 312.0, 34.0), &[item("Tasarruf", false), item("Dengeli", true), item("Başarım", false)])?;
                    for (i, g) in ['\u{E701}', '\u{E702}', '\u{E767}', '\u{E713}', '\u{E73E}', '\u{E7E8}'].into_iter().enumerate() {
                        p.icon(g, Rect::new(24.0 + i as f32 * 52.0, 160.0, 52.0, 40.0), 20.0, pal.accent)?;
                    }
                    Ok(())
                });
                picture(&d, &format!("cam-ayar-{key}"), settings::SIZE, 1.0, pal, |p| {
                    p.clear(pal.glass);
                    settings::draw(p, &c, &Look::default())
                });
            }
        }
    }

    #[test]
    fn simge_takimi_cizilir() {
        use crate::dock::art;
        let d = Device::new().unwrap();
        let rows = art::ALL.len().div_ceil(10) as f32;
        for (theme, name) in [(Theme::Dark, "koyu"), (Theme::Light, "acik")] {
            let pal = Palette::new(&Config { theme, ..Config::default() });
            let shelf = art::Shelf::default();
            let at = std::time::Instant::now();
            picture(&d, &format!("takim-{name}"), (600.0, rows * 60.0), 2.0, pal, |p| {
                art::ALL.iter().enumerate().try_for_each(|(i, a)| shelf.draw(p, a, Rect::new((i % 10) as f32 * 60.0 + 6.0, (i / 10) as f32 * 60.0 + 6.0, 48.0, 48.0)))
            });
            println!("büyük {:?}", at.elapsed());
            let at = std::time::Instant::now();
            picture(&d, &format!("takim-dock-{name}"), (20.0 * 38.0, rows / 2.0 * 40.0 + 20.0), 1.0, pal, |p| {
                art::ALL.iter().enumerate().try_for_each(|(i, a)| shelf.draw(p, a, Rect::new((i % 20) as f32 * 38.0 + 7.0, (i / 20) as f32 * 40.0 + 8.0, 24.0, 24.0)))
            });
            println!("dock {:?}", at.elapsed());
        }
    }

    #[test]
    fn her_gorunum_iki_temada_ve_olcekte_cizilir() {
        let d = Device::new().unwrap();
        let clip = |id, pinned, body| Clip { id, pinned, body, thumb: None };
        let mut history = History::default();
        history.items = vec![
            clip(1, false, Body::Text("Toplantı yarın 14:00'te, bağlantıyı ben göndereceğim. Notları da ekle.".into())),
            clip(2, false, Body::Image { w: 1920, h: 1080, hash: 1 }),
            clip(3, true, Body::Text("TR00 0000 0000 örnek".into())),
            clip(4, false, Body::Files(vec![r"C:\a\rapor.pdf".into(), r"C:\a\tablo.xlsx".into()])),
        ];
        history.items.extend((5..12).map(|i| clip(i, false, Body::Text(format!("kopya {i}")))));
        let shelf: Vec<String> = [r"C:\Windows\notepad.exe", r"C:\yok\silinmiş dosya.docx", r"C:\Windows"].map(String::from).to_vec();
        let icons = Icons::none();
        let art = Shelf::default();
        let mut reminders = Reminders::default();
        let today = chrono::Local::now().date_naive();
        reminders.items = [(0, 9, 5, "Fırını kapat", true), (0, 23, 58, "Dişçi randevusu", false), (3, 9, 0, "Kargoyu teslim al, faturayı da yanına koy", false)]
            .into_iter().enumerate().map(|(i, (d, h, m, text, rung))| Reminder {
                id: i as u64, at: (today + chrono::Days::new(d)).and_hms_opt(h, m, 0).unwrap(), text: text.into(), rung,
            }).collect();
        let notes = crate::store::Temp::new("resim");
        std::fs::write(notes.0.join("a.txt"), "Alışveriş listesi\n\n- süt\n- ekmek\n- filament (siyah PETG)\n\nUzun bir satır kutunun sonuna gelince alta geçer; böylece yatay kaydırma gerekmez.").unwrap();
        std::fs::write(notes.0.join("b.txt"), "Toplantı notları").unwrap();
        let hit = |kind, name: &str, detail: &str| Hit { kind, name: name.into(), detail: detail.into(), target: String::new(), icon: None, id: Id { aumid: String::new(), exe: match kind { Kind::App => "mspaint.exe", Kind::Setting => "systemsettings.exe", Kind::File => "" }.into() } };
        let found = Found {
            ready: true,
            apps: vec![hit(Kind::App, "Paint", ""), hit(Kind::Setting, "Pano ayarları", "")],
            files: vec![hit(Kind::File, "parça listesi.xlsx", r"C:\Users\Örnek\Belgeler\İş")],
            ..Found::default()
        };
        let pixels = (0..160 * 120u32).flat_map(|i| [200, (i / 160 * 2) as u8, (i % 160) as u8, 255]).collect();
        let cover = Arc::new(Cover { w: 160, h: 120, pixels });
        for scale in [1.0, 1.5] {
            for &theme in &[Theme::Dark, Theme::Light] {
                for &accent in Accent::ALL {
                    let c = Config { theme, accent, dock: true, ..Config::default() };
                    let pal = Palette::new(&c);
                    let name = |s: &str| format!("{s}-{}-{}-{}", theme.key(), accent.key(), (scale * 100.0) as u32);
                    let track = Track::sample(Some(cover.clone()));
                    let devices = State { wifi: Some(true), bluetooth: Some(false), screens: vec![0.8, 0.35], locked: vec![false, true], ready: true };
                    let view = View {
                        track: Some(&track), seek: None, devices: &devices,
                        typing: true, history: &history, recording: true, shelf: &shelf, icons: &icons, reminders: &reminders, art: Some(&art), pins: &[], dropping: false,
                        volume: Some(Level { value: 0.5, muted: false }), mic: Some(Level { value: 0.9, muted: true }),
                    };
                    for (tab, s) in [
                        (PanelId::Today, "ada"), (PanelId::Music, "muzik"), (PanelId::Controls, "kontrol"),
                        (PanelId::Search, "arama"), (PanelId::Clipboard, "pano"), (PanelId::Shelf, "raf"), (PanelId::Calendar, "takvim"), (PanelId::Notes, "notlar"),
                    ] {
                        let size = layout::size(layout::Face { mode: Mode::Open, wide: false, tall: tab.tall() });
                        picture(&d, &name(s), size, scale, pal, |p| {
                            tabs::draw(p, &c.tabs, tab)?;
                            let mut panel: Box<dyn panels::Panel> = match tab {
                                PanelId::Search => Box::new(Search::sample("pa", found.clone(), false, None)),
                                PanelId::Calendar => Box::new(Calendar::sample("yarın 9:30 dişçi")),
                                PanelId::Notes => {
                                    let mut n = Notes::new();
                                    n.load(notes.0.clone());
                                    Box::new(n)
                                }
                                _ => panels::make(tab),
                            };
                            panel.draw(p, layout::content(tab.tall()), &view)
                        });
                    }
                    let spec = custom::parse("yerel-sunucu", EXAMPLES[0].1);
                    for (s, spec) in [("ozel", spec), ("ozel-hata", custom::parse("bozuk", "ad = = 1"))] {
                        picture(&d, &name(s), (layout::OPEN.0, layout::TALL_H), scale, pal, |p| {
                            Custom::sample(spec).draw(p, layout::content(true), &view)
                        });
                    }
                    picture(&d, &name("dock-simgeler"), tray::size(3), scale, pal, |p| tray::paint(p, &TrayIcon::samples(cover.clone()), Some(1)));
                    let over = |name: &str, what, panel: &mut dyn Panel| picture(&d, name, panel.size().unwrap_or(launcher::size(what)), scale, pal, |p| { let s = panel.size().unwrap_or(launcher::size(what)); launcher::paint(p, what, s, panel, &view) });
                    for (s, q) in [("dock-arama", "pa"), ("dock-arama-bos", "")] {
                        let job = |title: &str, admin| Job { title: title.into(), target: String::new(), args: String::new(), admin, icon: Some(cover.clone()) };
                        let detail = Detail {
                            exe: r"C:\Windows\mspaint.exe".into(), admin: true, icon: Some(cover.clone()),
                            jobs: vec![job("Yeni pencere", false), job("Çok uzun adlı, satıra sığmayan son açılan klasör", false)], ..Detail::default()
                        };
                        over(&name(s), What::Search, &mut Search::sample(q, found.clone(), true, Some(Details::sample("", detail))));
                    }
                    let alert = |id, app: &str, title: &str, body: &str| Alert { id, app: app.into(), title: title.into(), body: body.into(), at: 134_000_000_000_000_000, ..Alert::default() };
                    let items = vec![
                        alert(1, "Alıntı ve Taslak", "Ekran alıntısı panoya kaydedildi", "Görüntüyü işaretlemek ve paylaşmak için burayı seçin"),
                        alert(2, "Claude", "Tünek hazır", "Testler geçti."), alert(3, "Claude", "Yalnızca başlık", ""), alert(4, "Posta", "Uzun", &"Çok uzun bir ileti metni. ".repeat(12)),
                    ];
                    over(&name("dock-bildirim"), What::Alerts, &mut AlertPanel::sample(alerts::State { access: Access::Ready, items }));
                    over(&name("dock-bildirim-yok"), What::Alerts, &mut AlertPanel::sample(alerts::State { access: Access::Denied, items: Vec::new() }));
                    let links = links::State {
                        ready: true, wired: true, wifi: Some(true), bluetooth: Some(false), hotspot: Some(false),
                        nets: vec![Wifi::sample("Ev Ağı", 90, true, true), Wifi::sample("Komşunun çok uzun adlı ağı 2.4GHz", 60, false, false), Wifi::sample("Kafe", 30, false, true), Wifi::sample("Uzak", 10, false, false)],
                        gadgets: vec![Gadget { name: "Kulaklık".into(), connected: true }, Gadget { name: "Fare".into(), connected: false }], ..links::State::default()
                    };
                    let net = "Komşunun çok uzun adlı ağı 2.4GHz";
                    over(&name("dock-ag"), What::Links, &mut LinkPanel::sample(links.clone(), false, Some("Ev Ağı"), false));
                    over(&name("dock-ag-parola"), What::Links, &mut LinkPanel::sample(links::State { wired: false, ..links.clone() }, false, Some(net), true));
                    over(&name("dock-bluetooth"), What::Links, &mut LinkPanel::sample(links::State { bluetooth: Some(true), ..links.clone() }, true, None, false));
                    over(&name("dock-bluetooth-yok"), What::Links, &mut LinkPanel::sample(links::State { bluetooth: None, ..links }, true, None, false));
                    let port = |name: &str, form, on| Port { id: name.into(), name: name.into(), form, on };
                    let voice = |key, name: &str, exe: &str, value, muted| Voice { key, name: name.into(), id: Id { aumid: String::new(), exe: exe.into() }, system: exe.is_empty(), value, muted };
                    let sound = mixer::State {
                        ready: true, refused: false,
                        outs: vec![port("Hoparlör (Realtek Audio)", 1, true), port("Kulaklık (USB)", 3, false), port("Çok uzun adlı monitör çıkışı (High Definition Audio)", 9, false)],
                        ins: vec![port("Mikrofon (Realtek Audio)", 4, true)],
                        apps: vec![voice(1, "Firefox", "firefox.exe", 0.8, false), voice(2, "Spotify", "spotify.exe", 0.45, true), voice(3, "Bilinmeyen program", "x.exe", 1.0, false), voice(4, "Sistem sesleri", "", 0.6, false)],
                    };
                    over(&name("dock-ses"), What::Sound, &mut SoundPanel::sample(sound.clone(), false));
                    over(&name("dock-ses-aygit"), What::Sound, &mut SoundPanel::sample(sound, true));
                    over(&name("dock-saat"), What::Clock, &mut ClockPanel::new());
                    let full = power::State { battery: Some(Battery { percent: 64, charging: false }), left: Some(9300), plugged: false, saver: false, mode: Some(power::Mode::Balanced) };
                    over(&name("dock-pil"), What::Power, &mut PowerPanel::sample(full));
                    over(&name("dock-guc"), What::Power, &mut PowerPanel::sample(power::State { battery: None, plugged: true, ..full }));
                    let line = |id, glyph, text: &str| Line { id, glyph, text: text.into() };
                    let subject = Subject { name: "Firefox".into(), id: Id { aumid: "308".into(), exe: r"C:\f\firefox.exe".into() }, target: String::new() };
                    let job = |title: &str| Job { title: title.into(), target: "firefox.exe".into(), args: String::new(), admin: false, icon: None };
                    let detail = Detail { exe: r"C:\f\firefox.exe".into(), admin: true, jobs: vec![job("Yeni sekme aç"), job("Yeni gizli pencere")], ..Detail::default() };
                    let lines = vec![line(1, '\u{E8A7}', "Yeni pencere"), line(2, '\u{E77A}', "Dock'tan çıkar"), line(0, ' ', ""), line(5, '\u{E711}', "Pencereyi kapat"), line(0, ' ', ""), line(7, '\u{E713}', "Dock ayarları")];
                    let mut m = Menu::new(lines, Some(subject), Some(Details::sample(&format!("{APPS}308"), detail)));
                    m.hover(Some(Act::Row(5)));
                    over(&name("dock-menu"), What::Menu, &mut m);
                    let lines = vec![line(29, '\u{E7E8}', "Güç"), line(30, '\u{E72E}', "Kilitle"), line(31, '\u{E708}', "Uyku"), line(32, '\u{E72C}', "Yeniden başlat"), line(33, '\u{E7E8}', "Bilgisayarı kapat")];
                    over(&name("dock-menu-guc"), What::Menu, &mut Menu::new(lines, None, None).paged());
                    let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 23).unwrap().and_hms_opt(9, 41, 0).unwrap();
                    let level = Popup { glyph: '\u{E994}', text: "50".into(), level: Some(0.5) };
                    let caps = Popup { glyph: '\u{E84B}', text: "Caps Lock açık".into(), level: None };
                    for (s, track, popup) in [("kapali-saat", None, None), ("kapali-muzik", Some(&track), None), ("kapali-ses", None, Some(&level)), ("kapali-caps", None, Some(&caps))] {
                        picture(&d, &name(s), (CLOSED_WIDE, CLOSED_H), scale, pal, |p| closed::draw(p, now, track, popup));
                    }
                    let edit = Field::number(42, 3);
                    picture(&d, &name("ayar-yaz"), settings::SIZE, scale, pal, |p| settings::draw(p, &c, &Look { edit: Some(&edit), ..Look::default() }));
                    for kind in [Setup::Install, Setup::Update, Setup::Start] {
                        let c = Config { theme, accent, ..Config::fresh() };
                        let c = if kind == Setup::Start { Config { dock: false, ..c } } else { c };
                        picture(&d, &name(&format!("kurulum-{kind:?}")), welcome::SIZE, scale, pal, |p| { p.clear(pal.glass); welcome::draw(p, &c, kind) });
                    }
                    for at in 0..8 {
                        picture(&d, &name(&format!("tur{at}")), tour::SIZE, scale, pal, |p| tour::paint(p, &Config { theme, accent, ..Config::fresh() }, at));
                    }
                    let o = || Offer::sample();
                    let states = [
                        New::Idle, New::Checking, New::Latest, New::Found(o()), New::Loading(o(), 45), New::Installing(o()),
                        New::Failed(Why::Offline, None), New::Failed(Why::Untrusted, Some(o())), New::Failed(Why::Broken, Some(o())),
                    ];
                    for (i, s) in states.iter().enumerate() {
                        let c = Config { theme, accent, update: Update::ALL[i % 3], ..Config::fresh() };
                        picture(&d, &name(&format!("guncelleme{i}")), settings::SIZE, scale, pal, |p| {
                            p.clear(pal.glass);
                            settings::draw(p, &c, &Look { page: settings::UPDATE, update: Some(s), portable: i == 7, ..Look::default() })
                        });
                    }
                    for page in 0..6 {
                        picture(&d, &name(&format!("ayar{page}")), settings::SIZE, scale, pal, |p| settings::draw(p, &c, &Look { page, taken: [true, false], ..Look::default() }));
                    }
                }
            }
        }
        assert!(!i18n::english());
    }
}
