//! Tek arayüz iş parçacığı: pencere, zamanlayıcılar ve olaylar.

mod bar;
mod icons;
mod input;
mod launch;
mod guide;
mod upgrade;

use crate::island::cover;
use crate::action::{Action, Slider};
use crate::config::{self, CLEAREST, Config, Lang, OpenOn, Screen};
use crate::dock::{Dock, launcher::Launcher, tray::Tray};
use crate::i18n::{self, t};
use crate::island::layout::{self, Face, Rect, WINDOW_H, WINDOW_W, px};
use crate::island::state::{Cover, Island, Mode};
use crate::panels::calendar::when_text;
use crate::panels::{self, Env, Panel, PanelId, controls};
use crate::render::core::Core;
use crate::render::visual::Visuals;
use crate::services::audio::{self, Audio};
use crate::services::devices::{self, Devices};
use crate::services::media::{Cmd, Media, Track};
use crate::services::clips::{self, Clips};
use crate::services::custom;
use crate::services::icons::Icons;
use crate::services::reminders::Reminders;
use crate::services::shelf::Shelf;
use crate::services::update::Updater;
use crate::services::{Bell, View, caps};
use crate::settings::{self, window::SettingsWindow};
use crate::tour::Tour;
use crate::tray::{self, Choice, WM_TRAY};
use crate::ui::painter::Hits;
use crate::ui::closed::{self, Popup};
use crate::ui::field::{Field, Key};
use crate::ui::tabs;
use crate::render::glass;
use crate::ui::theme::Palette;
use windows::System::DispatcherQueueController;
use windows::UI::ViewManagement::UISettings;
use crate::ui::widgets;
use crate::winkey::{self, WinKey};
use crate::{drag, shell, watch, welcome};
use chrono::{Local, NaiveDateTime, Timelike};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::SystemServices::GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const TIMER_POINTER: usize = 1;
const TIMER_CLOCK: usize = 2;
const TIMER_COVER: usize = 3;
const TIMER_SETTLE: usize = 4;
const TIMER_REST: usize = 5;
const TIMER_SCREEN: usize = 6;
const TIMER_PANEL: usize = 7;
const TIMER_POPUP: usize = 8;
const TIMER_ICON: usize = 9;
const TIMER_UPDATE: usize = 10;
const TIMER_IDLE: usize = 11;

const WM_CONFIG: u32 = WM_APP + 2;
const WM_SETTINGS: u32 = WM_APP + 3;
const WM_MEDIA: u32 = WM_APP + 4;
const WM_AUDIO: u32 = WM_APP + 5;
const WM_DEVICES: u32 = WM_APP + 6;
const WM_CLIPS: u32 = WM_APP + 7;
/// Sekmenin arkadaki işi bitti veya bir simge geldi.
const WM_PANEL: u32 = WM_APP + 8;
const WM_FAILED: u32 = WM_APP + 9;
const WM_CAPS: u32 = WM_APP + 10;
const WM_UPDATE: u32 = WM_APP + 11;

/// Bildirimin ekranda kalma süresi.
const POPUP_MS: u32 = 1600;

/// Açılma animasyonunun bitmesi için yeterli süre.
const SETTLE_MS: u32 = 450;
const REST_MS: u32 = 10_000;
/// Tam ekran pencere hâlâ orada mı diye bakma aralığı.
const HIDDEN_LOOK_MS: u32 = 1500;
/// "Farenin olduğu ekran" seçiliyken imlece bakma aralığı.
const SCREEN_MS: u32 = 400;
/// Özel sekmelerin klasörü.
const TABS: &str = "sekmeler";
const CLASS: PCWSTR = w!("TunekAda");

struct App {
    hwnd: HWND,
    visuals: Visuals,
    island: Island,
    /// Ekranda en son gösterilen hal.
    shown: Option<Face>,
    tab: PanelId,
    panel: Box<dyn Panel>,
    hits: Hits,
    settings: Option<SettingsWindow>,
    core: Rc<Core>,
    dir: PathBuf,
    media: Media,
    track: Option<Track>,
    audio: Option<Audio>,
    /// Yalnızca isteyen sekme açıkken yaşar.
    devices: Option<Devices>,
    popup: Option<Popup>,
    drag: Option<Drag>,
    /// Zaman çubuğu bırakılana kadar istenen yer.
    seek: Option<f32>,
    /// Dizüstü ekranının son bilinen parlaklığı; ilk haber bildirim değildir.
    panel_light: Option<u32>,
    clips: Clips,
    shelf: Shelf,
    icons: Icons,
    reminders: Reminders,
    /// Çalan hatırlatıcı; kullanıcı adayı açana kadar kapalı adada durur.
    alarm: Option<Popup>,
    updater: Updater,
    /// Son Windows bildirimi güncellemeyle ilgiliydi.
    told_update: bool,
    /// Tanıtım turu; yalnızca sürerken.
    tour: Option<Tour>,
    /// Klavye adada mı; ondan önce hangi pencere öndeydi.
    typing: bool,
    before: HWND,
    /// Emojinin gelen ilk yarısı.
    half: u16,
    /// Fareyle yazı seçiliyor.
    selecting: bool,
    pull: Option<input::Pull>,
    dropping: bool,
    /// Kısayolu başka bir program almış (arama, pano).
    taken: [bool; 2],
    /// Açık sekmeye "açıldın" dendi.
    opened: bool,
    config: Config,
    pal: Palette,
    /// Saydamlık efektleri kapanınca haber verir; bırakılırsa susar.
    _effects: Option<UISettings>,
    monitor: RECT,
    scale: f32,
    /// Yalnızca öndeki programın pencere hareketleri dinlenir.
    follow: Option<(u32, HWINEVENTHOOK)>,
    dock: Option<Dock>,
    /// Dock'un üstündeki arama; yalnızca açıkken.
    launcher: Option<Launcher>,
    /// Program simgeleri penceresi; yalnızca açıkken.
    icon_box: Option<Tray>,
    win_key: Option<WinKey>,
    /// Windows çubuğu gizliyken onu izleyen kanca.
    bar_watch: Option<HWINEVENTHOOK>,
    /// Geçici gösterilen çubuğun en son kullanıldığı an.
    bar_used: u64,
    bar_front: HWND,
    /// Gözcü süreç başlatıldı.
    guarded: bool,
    /// Dock'ta sürüklenen sabit simge.
    bar_pull: Option<bar::BarPull>,
}

fn playing<'a>(track: &'a Option<Track>, c: &Config) -> Option<&'a Track> {
    track.as_ref().filter(|t| t.playing && c.closed_music)
}

/// Sürüklenen çubuk ve pencere içindeki yeri.
#[derive(Clone, Copy)]
struct Drag {
    id: Slider,
    bar: Rect,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static MAIN: RefCell<HWND> = const { RefCell::new(HWND(std::ptr::null_mut())) };
}

/// `App` zaten kullanımdaysa (iç içe mesaj) hiçbir şey yapmaz.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Pencere açacak iş parçacığının hazırlığı; dönen değer pencerelerle yaşamalı.
pub fn prepare() -> Result<DispatcherQueueController> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        // Composition bu iş parçacığında bir dağıtıcı ister.
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        })
    }
}

/// `tour`: açılınca tanıtım turu başlasın.
pub fn run(mut tour: bool) -> Result<()> {
    let _queue = prepare()?;
    let dir = config::data_dir();
    if !dir.join("config.toml").exists() {
        // Kurulmadan açılan kopya: seçenekler ilk açılışta sorulur.
        i18n::set_english(!i18n::windows_is_turkish());
        let Some(c) = welcome::choose(Config::fresh(), welcome::Kind::Start)? else { return Ok(()) };
        if let Err(e) = c.save(&dir) {
            eprintln!("ayar yazılamadı: {e}");
        }
        tour = true;
    }
    unsafe {
        let me: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: me,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            CLASS, w!("Tünek"), WS_POPUP, 0, 0, 10, 10, None, None, Some(me), None,
        )?;
        cover::stay_in_peek(hwnd);
        MAIN.set(hwnd);
        let tabs_dir = dir.join(TABS);
        let _ = std::fs::create_dir_all(&tabs_dir);
        // Ayarlar özel sekmelerin adını anar; önce onlar okunur.
        custom::load(&tabs_dir);
        let config = Config::load(&dir).unwrap_or_default();
        watch::start(&dir, hwnd, WM_CONFIG);
        watch::start(&tabs_dir, hwnd, WM_CONFIG);
        let core = Rc::new(Core::new()?);
        let clips = Clips::start(&dir, hwnd, Bell::new(hwnd, WM_CLIPS));
        let shelf = Shelf::load(&dir);
        let reminders = Reminders::load(&dir);
        let updater = Updater::new(&dir, Bell::new(hwnd, WM_UPDATE));
        let (monitor, scale) = screen(config.screen);
        let tab = config.tabs[0];
        let mut app = App {
            hwnd,
            visuals: Visuals::new(core.clone(), hwnd, scale)?,
            island: Island::default(),
            shown: None,
            tab,
            panel: panels::make(tab),
            hits: Hits::default(),
            settings: None,
            core,
            dir,
            media: Media::start(Bell::new(hwnd, WM_MEDIA)),
            track: None,
            audio: Audio::new(Bell::new(hwnd, WM_AUDIO)).ok(),
            devices: None,
            popup: None,
            drag: None,
            seek: None,
            panel_light: None,
            clips,
            shelf,
            reminders,
            alarm: None,
            updater,
            told_update: false,
            tour: None,
            icons: Icons::start(Bell::new(hwnd, WM_PANEL), 32),
            typing: false,
            before: HWND::default(),
            half: 0,
            selecting: false,
            pull: None,
            dropping: false,
            taken: [false; 2],
            opened: false,
            pal: Palette::new(&config),
            _effects: glass::watch(hwnd).ok(),
            config,
            monitor,
            scale,
            follow: None,
            dock: None,
            launcher: None,
            icon_box: None,
            win_key: None,
            bar_watch: None,
            bar_used: 0,
            bar_front: HWND::default(),
            guarded: false,
            bar_pull: None,
        };
        // Açılışta çalan hatırlatıcı simgeden seslenir.
        app.add_icon();
        std::thread::spawn(crate::services::tray_icons::sweep);
        app.adopt();
        app.place()?;
        app.look();
        if tour {
            app.tour_to(0);
        }
        app.begin_updates();
        APP.set(Some(app));
        report(AddClipboardFormatListener(hwnd));
        report(drag::accept(hwnd, input::on_drag));
        if devices::has_panel() {
            let _ = RegisterPowerSettingNotification(HANDLE(hwnd.0), &GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS, DEVICE_NOTIFY_WINDOW_HANDLE);
        }
        for (from, to) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        ] {
            SetWinEventHook(from, to, None, Some(on_event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.set(None);
    }
    Ok(())
}

/// Çalışan kopyaya ayarları açtırır.
pub fn show_running() {
    unsafe {
        if let Ok(h) = FindWindowW(CLASS, None) {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            let _ = PostMessageW(Some(h), WM_SETTINGS, WPARAM(0), LPARAM(0));
        }
    }
}

fn screen(which: Screen) -> (RECT, f32) {
    unsafe {
        let mut at = POINT::default();
        if which == Screen::Pointer {
            let _ = GetCursorPos(&mut at);
        }
        let m = MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut info);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (info.rcMonitor, x as f32 / 96.0)
    }
}

impl App {
    /// Explorer meşgulse simge biraz sonra yeniden denenir.
    fn add_icon(&mut self) {
        self.stop(TIMER_ICON);
        if !tray::add(self.hwnd) {
            self.timer(TIMER_ICON, 2000);
        }
    }

    fn timer(&self, id: usize, ms: u32) {
        unsafe { SetTimer(Some(self.hwnd), id, ms, None) };
    }

    fn stop(&self, id: usize) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), id);
        }
    }

    /// Pencereyi ekranın üst ortasına koyar ve her şeyi yeniden çizer.
    fn place(&mut self) -> Result<()> {
        let (w, h) = (px(WINDOW_W, self.scale), px(WINDOW_H, self.scale));
        let x = (self.monitor.left + self.monitor.right - w) / 2;
        unsafe {
            SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, self.monitor.top, w, h, SWP_NOACTIVATE)?;
        }
        self.visuals.set_scale(self.scale)?;
        self.shown = None;
        self.draw_clock();
        self.apply();
        Ok(())
    }

    fn moved_screens(&mut self) {
        let (monitor, scale) = screen(self.config.screen);
        if monitor != self.monitor || scale != self.scale {
            self.monitor = monitor;
            self.scale = scale;
            report(self.place());
        }
        self.look();
    }

    /// Saati çizer ve bir sonraki dakika başına kurar.
    fn draw_clock(&mut self) {
        let now = Local::now().naive_local();
        self.ring(now);
        let (track, popup) = (playing(&self.track, &self.config), self.popup.as_ref().or(self.alarm.as_ref()));
        report(self.visuals.draw(false, self.pal, |p| closed::draw(p, now, track, popup)));
        if self.island.mode() == Mode::Open {
            self.draw_open();
        }
        self.refresh_dock();
        self.tick_launcher();
        self.timer(TIMER_CLOCK, (60 - now.second().min(59)) * 1000 + 50);
    }

    /// Vakti gelen hatırlatıcılar. Kapalıyken kaçırılanlar açılışta çalar.
    fn ring(&mut self, now: NaiveDateTime) {
        let due = self.reminders.due(now);
        let Some(last) = due.last() else { return };
        self.told_update = false;
        for r in &due {
            tray::say(self.hwnd, &r.text, &when_text(r.at, now));
        }
        unsafe {
            let _ = PlaySoundW(w!("Notification.Reminder"), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT);
        }
        if self.island.mode() != Mode::Open {
            self.alarm = Some(Popup { glyph: '\u{EA8F}', text: last.text.clone(), level: None });
            self.apply();
        }
    }

    /// Çalan hatırlatıcının sekmesini açar.
    fn see_alarm(&mut self) {
        if self.alarm.take().is_some() && self.config.tabs.contains(&PanelId::Calendar) && self.tab != PanelId::Calendar {
            self.pick(PanelId::Calendar);
        }
    }

    /// Kapalı adada gösterilecek parça: yalnızca çalarken.
    fn closed_track(&self) -> Option<&Track> {
        playing(&self.track, &self.config)
    }

    /// Ekranda ne görünmeli? Bildirim ince adayı da kısa süre büyütür.
    fn face(&self) -> Face {
        let mode = self.island.mode();
        match mode {
            Mode::Slim | Mode::Closed if self.popup.is_some() || self.alarm.is_some() => Face { mode: Mode::Closed, wide: true, tall: false },
            _ => Face {
                mode,
                wide: mode == Mode::Closed && self.closed_track().is_some(),
                tall: mode == Mode::Open && self.tab.tall(),
            },
        }
    }

    fn draw_open(&mut self) {
        let state = self.devices.as_ref().map(Devices::state).unwrap_or_default();
        let view = View {
            track: self.track.as_ref(),
            seek: self.seek,
            volume: self.audio.as_ref().and_then(|a| a.level(false)),
            mic: self.audio.as_ref().and_then(|a| a.level(true)),
            devices: &state,
            typing: self.typing,
            history: &self.clips.history(),
            recording: self.config.clip_history,
            shelf: &self.shelf.items,
            icons: &self.icons,
            reminders: &self.reminders,
            art: self.dock.as_ref().filter(|d| d.own_art).map(|d| &d.art),
            pins: &[],
            dropping: self.dropping,
        };
        let (list, tab, panel) = (&self.config.tabs, self.tab, &mut self.panel);
        let drawn = self.visuals.draw(true, self.pal, |p| {
            tabs::draw(p, list, tab)?;
            panel.draw(p, layout::content(tab.tall()), &view)
        });
        let every = panel.every_ms(&view);
        match drawn {
            Ok(hits) => self.hits = hits,
            Err(e) => report::<()>(Err(e)),
        }
        match every {
            Some(ms) => self.timer(TIMER_PANEL, ms),
            None => self.stop(TIMER_PANEL),
        }
    }

    /// Açık sekmenin istediği hizmetleri başlatır, istemediklerini bırakır.
    fn serve(&mut self) {
        let open = self.island.mode() == Mode::Open;
        if open && !self.opened {
            let env = Env { bell: Bell::new(self.hwnd, WM_PANEL), clips: &self.clips, dir: &self.dir };
            self.panel.open(&env);
        } else if !open && self.opened {
            self.ask(|p, c| p.close(c));
        }
        self.opened = open;
        let over = self.launcher.as_ref().is_some_and(|l| l.panel.needs_devices());
        let wanted = over || open && self.panel.needs_devices();
        if !wanted {
            self.devices = None;
        } else if self.devices.is_none() {
            self.devices = Some(Devices::start(Bell::new(self.hwnd, WM_DEVICES)));
        }
    }

    fn notify(&mut self, popup: Popup) {
        if self.island.mode() == Mode::Open {
            return self.draw_open();
        }
        if !self.config.popups || self.island.mode() == Mode::Hidden {
            return;
        }
        self.popup = Some(popup);
        self.timer(TIMER_POPUP, POPUP_MS);
        self.draw_clock();
        self.apply();
    }

    fn media_changed(&mut self) {
        let new = self.media.track();
        let same = match (&self.track, &new) {
            (Some(a), Some(b)) => a.same_face(b),
            (None, None) => true,
            _ => false,
        };
        self.track = new;
        if !same {
            self.draw_clock();
            self.apply();
        } else if self.island.mode() == Mode::Open && self.tab == PanelId::Music {
            self.draw_open();
        }
    }

    fn audio_changed(&mut self, what: usize) {
        if what == audio::RING_DEVICE {
            if let Some(a) = &mut self.audio {
                a.reconnect();
            }
            self.refresh_dock();
            return self.redraw();
        }
        self.refresh_dock();
        self.draw_launcher();
        let mic = what == audio::RING_MIC;
        let Some(l) = self.audio.as_ref().and_then(|a| a.level(mic)) else { return };
        let glyph = if mic { controls::microphone(l.muted) } else { controls::speaker(l.value, l.muted) };
        let popup = if l.muted {
            let text = if mic { t("Mikrofon kapalı", "Microphone off") } else { t("Ses kapalı", "Sound off") };
            Popup { glyph, text: text.into(), level: None }
        } else {
            Popup { glyph, text: format!("{:.0}", l.value * 100.0), level: Some(l.value) }
        };
        self.notify(popup);
    }

    /// Dizüstünün parlaklık tuşları.
    fn light_changed(&mut self, percent: u32) {
        let before = self.panel_light.replace(percent);
        if before.is_some_and(|b| b != percent) {
            self.notify(Popup { glyph: '\u{E706}', text: percent.to_string(), level: Some(percent as f32 / 100.0) });
        }
    }

    fn caps_changed(&mut self) {
        let text = if caps::is_on() { t("Caps Lock açık", "Caps Lock on") } else { t("Caps Lock kapalı", "Caps Lock off") };
        self.notify(Popup { glyph: '\u{E84B}', text: text.into(), level: None });
    }

    fn draw_settings(&mut self) {
        if let Some(w) = &mut self.settings {
            report(w.draw(&self.config, self.pal, self.taken, &self.updater.state));
        }
    }

    /// Ayarların çizim dışındaki etkileri.
    fn adopt(&mut self) {
        let c = &self.config;
        i18n::set_english(match c.lang {
            Lang::System => !i18n::windows_is_turkish(),
            Lang::Turkish => false,
            Lang::English => true,
        });
        self.pal = Palette::new(c);
        self.island.open_on_click = c.open_on == OpenOn::Click;
        report(self.visuals.set_glass(self.pal));
        match c.screen {
            Screen::Main => self.stop(TIMER_SCREEN),
            Screen::Pointer => self.timer(TIMER_SCREEN, SCREEN_MS),
        }
        self.clips.record(c.clip_history);
        self.hotkeys(true);
        if !self.config.tabs.contains(&self.tab) {
            self.pick(self.config.tabs[0]);
        }
        self.adopt_dock();
        caps::listen(self.hwnd, self.config.popups && self.win_key.is_none());
    }

    fn pick(&mut self, tab: PanelId) {
        if self.opened {
            self.ask(|p, c| p.close(c));
            self.opened = false;
        }
        self.pull = None;
        self.tab = tab;
        self.panel = panels::make(tab);
        self.serve();
    }

    /// Özel sekme dosyaları değişti: açık olan yeniden kurulur.
    fn tabs_changed(&mut self) {
        if matches!(self.tab, PanelId::Custom(_)) {
            self.pick(self.tab);
        }
        self.draw_clock();
        self.draw_settings();
        self.apply();
    }

    fn configure(&mut self, config: Config) {
        if config == self.config {
            return;
        }
        self.config = config;
        self.adopt();
        self.draw_clock();
        self.draw_settings();
        // Açık sekme ve dock'un üstündeki panel de yeni rengi alsın.
        self.redraw();
        self.moved_screens();
        self.apply();
        self.draw_tour();
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Tab(id) if id != self.tab && self.config.tabs.contains(&id) => {
                self.pick(id);
                self.draw_open();
                self.apply();
            }
            Action::Tab(_) => {}
            Action::Settings => self.open_settings(),
            Action::Tour(n) => self.tour_to(n),
            Action::Update => self.update_pressed(),
            Action::Finish(_) => {}
            Action::Slide(_) | Action::Text(_) => {}
            Action::Panel(a) => {
                self.ask(|p, c| p.act(a, c));
                if self.island.mode() == Mode::Open {
                    self.draw_open();
                }
            }
            Action::ClearClips => {
                self.clips.clear();
                self.notify(Popup { glyph: '\u{E74D}', text: t("Pano geçmişi silindi", "Clipboard history deleted").into(), level: None });
            }
            Action::TabsFolder => {
                let dir = self.dir.join(TABS);
                panels::custom::prepare(&dir);
                shell::open(&dir.to_string_lossy(), "", Bell::new(self.hwnd, WM_FAILED));
            }
            Action::Startup(on) => {
                crate::setup::set_startup(on);
                self.draw_settings();
            }
            Action::Capture(n) => {
                self.hotkeys(false);
                if let Some(w) = &mut self.settings {
                    w.capture = Some(n);
                }
                self.draw_settings();
            }
            Action::Media(c) => self.media.send(c),
            Action::Mute(mic) => {
                if let Some(a) = &self.audio {
                    a.toggle_mute(mic);
                }
                self.refresh_dock();
                self.redraw();
            }
            Action::Radio(id, on) => {
                if let Some(d) = &self.devices {
                    d.send(devices::Cmd::Radio(id, on));
                }
            }
            Action::Edit => {
                let clear = self.config.clear().into();
                if let Some(w) = self.settings.as_mut().filter(|w| w.edit.is_none()) {
                    w.edit = Some(Field::number(clear, 3));
                }
                self.draw_settings();
            }
            Action::Page(n) => {
                if let Some(w) = &mut self.settings {
                    w.page = n;
                }
                self.draw_settings();
            }
            Action::Set(c) => {
                self.save(&c);
                self.configure(c);
            }
        }
    }

    fn save(&self, c: &Config) {
        if let Err(e) = c.save(&self.dir) {
            eprintln!("ayar yazılamadı: {e}");
        }
    }

    /// Yazılan saydamlığı uygular; boş kutu eskisini bırakır.
    fn finish_edit(&mut self, keep: bool) {
        let Some(f) = self.settings.as_mut().and_then(|w| w.edit.take()) else { return };
        if let Some(n) = f.text().parse().ok().filter(|_| keep) {
            let mut c = self.config.clone();
            c.set_clear(n);
            self.save(&c);
            self.configure(c);
        }
        self.draw_settings();
    }

    fn type_key(&mut self, key: Key, shift: bool) {
        if let Some(f) = self.settings.as_mut().and_then(|w| w.edit.as_mut()) {
            f.key(key, shift);
            self.draw_settings();
        }
    }

    /// Bir çubuğa basıldıysa sürüklemeyi başlatır.
    fn press(&mut self, hwnd: HWND, hit: Option<(Rect, Action)>, x: f32) {
        if let Some((bar, Action::Slide(id))) = hit {
            self.drag = Some(Drag { id, bar });
            unsafe { SetCapture(hwnd) };
            self.slide(x, false);
        }
    }

    /// Başka bir pencere fareyi alınca: görünen değer kalıcı olur, istenen yer unutulur.
    fn drop_drag(&mut self) {
        self.seek = None;
        self.selecting = false;
        if self.drag.take().is_some_and(|d| d.id == Slider::Clear) {
            self.save(&self.config);
        }
    }

    /// Sürükleme sürüyorsa `true`.
    fn slide(&mut self, x: f32, done: bool) -> bool {
        let Some(d) = self.drag else { return false };
        if done {
            self.drag = None;
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        let v = widgets::slider_value(d.bar, x);
        match d.id {
            Slider::Clear => {
                self.config.set_clear((v * f32::from(CLEAREST)).round() as u32);
                self.pal = Palette::new(&self.config);
                report(self.visuals.set_glass(self.pal));
                self.refresh_dock();
                if done {
                    self.save(&self.config);
                }
                self.draw_settings();
                return true;
            }
            Slider::Volume | Slider::Mic => {
                if let Some(a) = &self.audio {
                    a.set(d.id == Slider::Mic, v);
                }
            }
            Slider::Brightness(i) => {
                if let Some(s) = &self.devices {
                    s.set_brightness(i, v);
                }
            }
            Slider::Voice(key) => {
                if let Some(l) = &mut self.launcher {
                    l.panel.slide(key, v);
                }
            }
            Slider::Seek => {
                self.seek = (!done).then_some(v);
                if let Some(t) = self.track.as_mut().filter(|_| done) {
                    let ms = (f64::from(v) * t.length_ms as f64) as i64;
                    // Program yanıtlayana kadar çubuk eski yerine sıçramasın.
                    t.jump(ms, unsafe { GetTickCount64() });
                    self.media.send(Cmd::Seek(ms));
                }
            }
        }
        self.redraw();
        true
    }

    /// Açık olan ada ve dock paneli.
    fn redraw(&mut self) {
        if self.island.mode() == Mode::Open {
            self.draw_open();
        }
        self.draw_launcher();
    }

    fn open_settings(&mut self) {
        if self.settings.is_none() {
            match SettingsWindow::open(self.core.clone(), self.monitor, Some(settings_proc), settings::window::CLASS, settings::SIZE) {
                Ok(w) => self.settings = Some(w),
                Err(e) => return report::<()>(Err(e)),
            }
            self.draw_settings();
        }
        if let Some(w) = &self.settings {
            w.show();
        }
    }

    /// Durum makinesinin söylediğini ekrana taşır.
    fn apply(&mut self) {
        let now = unsafe { GetTickCount64() };
        match self.island.wait(now) {
            Some(ms) => self.timer(TIMER_POINTER, ms.max(10) as u32),
            None => self.stop(TIMER_POINTER),
        }
        let face = self.face();
        let mode = face.mode;
        let last = self.shown.replace(face);
        if last == Some(face) {
            return;
        }
        let before = last.map(|f| f.mode);
        if mode == Mode::Open {
            self.stop(TIMER_REST);
            if self.alarm.is_some() {
                self.see_alarm();
                self.draw_clock();
                // Sekme değişince adanın boyu da değişebilir; baştan uygulanır.
                self.shown = last;
                return self.apply();
            }
            self.serve();
            self.draw_open();
        } else if before == Some(Mode::Open) {
            self.release(true);
            self.serve();
            self.stop(TIMER_PANEL);
            self.timer(TIMER_REST, REST_MS);
        }
        report(self.visuals.morph(face));
        if mode == Mode::Hidden {
            // Oyunun veya videonun üstünde bir kare bile kalmasın.
            self.stop(TIMER_SETTLE);
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            return;
        }
        // Animasyon sürerken iki hale de yer olsun; bitince şekle daraltılır.
        let area = |f: &Face| layout::size(*f).0 * layout::size(*f).1;
        let big = last.filter(|l| area(l) > area(&face)).unwrap_or(face);
        self.region(big, 14.0);
        self.timer(TIMER_SETTLE, SETTLE_MS);
        self.raise();
    }

    fn raise(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        }
    }

    /// Bölgenin dışındaki tıklamalar alttaki pencereye gider.
    fn region(&self, face: Face, room: f32) {
        let r = layout::shape(face);
        let s = self.scale;
        unsafe {
            let rgn = CreateRectRgn(
                px(r.x - room, s).max(0), 0, px(r.x + r.w + room, s), px(r.h + room, s),
            );
            // Bölgenin sahibi artık penceredir, silinmez.
            SetWindowRgn(self.hwnd, Some(rgn), true);
        }
    }

    /// Ekranı kaplayan pencereye bakar ve öndeki programı izlemeye alır.
    fn look(&mut self) {
        self.stop(TIMER_COVER);
        let cover = cover::look(self.monitor);
        self.island.set_cover(cover);
        if self.cover_dock() || cover == Cover::Fullscreen {
            // Önde olmayan bir tam ekran pencere kapanınca olay gelmez.
            self.timer(TIMER_COVER, HIDDEN_LOOK_MS);
        }
        self.apply();
        // `apply` yalnızca hal değişince dokunur; dışarıdan gizlenen ada burada geri gelir.
        if self.island.mode() != Mode::Hidden && cover::lost(self.hwnd) {
            self.raise();
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
        if self.follow.is_some_and(|(p, _)| p == pid) {
            return;
        }
        unsafe {
            if let Some((_, hook)) = self.follow.take() {
                let _ = UnhookWinEvent(hook);
            }
            if pid != 0 {
                let e = EVENT_OBJECT_LOCATIONCHANGE;
                let hook = SetWinEventHook(e, e, None, Some(on_event), pid, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
                self.follow = Some((pid, hook));
            }
        }
    }

    fn pointer(&mut self, at: Option<(f32, f32)>) {
        // Çubuğu tutan imleç dışarı taşsa da ada kapanmaz.
        if self.drag.is_some() || self.selecting {
            return;
        }
        let r = layout::shape(self.face());
        let inside = at.is_some_and(|(x, y)| r.contains(x, y));
        self.island.pointer(inside, unsafe { GetTickCount64() });
        self.apply();
    }

    fn click(&mut self, x: f32, y: f32) {
        let r = layout::shape(self.face());
        if !r.contains(x, y) {
            return;
        }
        if self.island.mode() != Mode::Open {
            self.island.click();
            return self.apply();
        }
        if let Some((_, a)) = self.hits.at(x - r.x, y) {
            self.act(a);
        }
    }

    /// Yarım kalan yazı diske insin.
    fn finish(&mut self) {
        self.tour = None;
        if std::mem::take(&mut self.opened) {
            self.ask(|p, c| p.close(c));
        }
        self.end_dock();
    }

    fn on_timer(&mut self, id: usize) {
        match id {
            TIMER_POINTER => {
                self.island.tick(unsafe { GetTickCount64() });
                self.apply();
            }
            TIMER_CLOCK => self.draw_clock(),
            TIMER_PANEL if self.island.mode() == Mode::Open => self.draw_open(),
            TIMER_PANEL => self.stop(TIMER_PANEL),
            TIMER_POPUP => {
                self.stop(TIMER_POPUP);
                self.popup = None;
                self.draw_clock();
                self.apply();
            }
            TIMER_ICON => self.add_icon(),
            TIMER_UPDATE => self.check_updates(),
            TIMER_IDLE => self.install_if_idle(),
            TIMER_COVER => self.look(),
            TIMER_SETTLE => {
                self.stop(TIMER_SETTLE);
                self.region(self.face(), 0.0);
            }
            // Açıkken ekran değiştirmek adayı elinden kaçırır.
            TIMER_SCREEN if self.island.mode() != Mode::Open => {
                if screen(self.config.screen).0 != self.monitor {
                    self.moved_screens();
                }
            }
            TIMER_REST => {
                self.stop(TIMER_REST);
                if self.island.mode() == Mode::Open {
                    return;
                }
                report(self.visuals.rest());
            }
            _ => {}
        }
    }
}

fn report<T>(r: Result<T>) {
    if let Err(e) = r {
        eprintln!("çizim: {e}");
    }
}

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, event: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    if event == EVENT_OBJECT_LOCATIONCHANGE && (object != OBJID_WINDOW.0 || child != 0 || hwnd != unsafe { GetForegroundWindow() })
    {
        return;
    }
    // Pencereler yerleşene kadar kısa bekleme; peş peşe olaylar tek bakış olur.
    unsafe { SetTimer(Some(MAIN.with(|m| *m.borrow())), TIMER_COVER, 120, None) };
}

/// Fare mesajındaki yer, DIP olarak.
fn point(lp: LPARAM, scale: f32) -> (f32, f32) {
    (lp.0 as i16 as f32 / scale, (lp.0 >> 16) as i16 as f32 / scale)
}

unsafe extern "system" fn settings_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            with(|a| {
                let Some(w) = &a.settings else { return };
                let (x, y) = point(lp, w.scale);
                let hit = w.hits.at(x, y);
                // Kutunun dışına tıklamak yazılanı uygular.
                if !matches!(hit, Some((_, Action::Edit))) {
                    a.finish_edit(true);
                }
                a.end_capture();
                a.press(hwnd, hit, x);
            });
        }
        WM_MOUSEMOVE => {
            with(|a| {
                let scale = a.settings.as_ref().map_or(1.0, |w| w.scale);
                a.slide(point(lp, scale).0, false)
            });
        }
        WM_LBUTTONUP => {
            with(|a| {
                let Some(w) = &a.settings else { return };
                let (x, y) = point(lp, w.scale);
                let hit = w.hits.at(x, y);
                if a.slide(x, true) {
                    return;
                }
                if let Some((_, action)) = hit {
                    a.act(action);
                }
            });
        }
        WM_CAPTURECHANGED => {
            with(App::drop_drag);
        }
        WM_KILLFOCUS => {
            with(|a| {
                a.finish_edit(true);
                a.end_capture();
            });
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if with(|a| a.capture(wp.0 as u16)) == Some(true) => {}
        WM_CHAR => {
            with(|a| {
                let c = char::from_u32(wp.0 as u32).unwrap_or('\0');
                if let Some(f) = a.settings.as_mut().and_then(|w| w.edit.as_mut()) {
                    f.insert(c);
                    a.draw_settings();
                }
            });
        }
        WM_KEYDOWN if with(|a| a.settings.as_ref().is_some_and(|w| w.edit.is_some())) == Some(true) => {
            with(|a| match input::translate(wp.0 as u16) {
                Some(Key::Enter | Key::Tab) => a.finish_edit(true),
                Some(Key::Escape) => a.finish_edit(false),
                Some(k) => a.type_key(k, unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0),
                None => {}
            });
        }
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        },
        WM_DPICHANGED => {
            let r = unsafe { *(lp.0 as *const RECT) };
            with(|a| {
                if let Some(w) = &mut a.settings {
                    report(w.rescale(wp.0 as u32 & 0xffff, r));
                }
                a.draw_settings();
            });
        }
        WM_CLOSE => {
            with(|a| {
                a.finish_edit(true);
                a.end_capture();
                a.settings = None;
                a.timer(TIMER_REST, REST_MS);
            });
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                let _ = TrackMouseEvent(&mut t);
            }
            let files = with(|a| {
                let (x, y) = point(lp, a.scale);
                let inner = x - layout::shape(a.face()).x;
                if !a.slide(inner, false) {
                    a.pointer(Some((x, y)));
                }
                a.moved(inner, y)
            });
            if let Some(f) = files.filter(|f| !f.is_empty()) {
                input::drag_out(hwnd, f);
            }
        }
        WM_MOUSELEAVE => {
            with(|a| a.pointer(None));
        }
        WM_LBUTTONDOWN => {
            with(|a| {
                if a.island.mode() == Mode::Open {
                    let (x, y) = point(lp, a.scale);
                    let x = x - layout::shape(a.face()).x;
                    a.press_open(x, y);
                }
            });
        }
        WM_LBUTTONUP => {
            with(|a| {
                let (x, y) = point(lp, a.scale);
                a.pull = None;
                if std::mem::take(&mut a.selecting) {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    a.pointer(Some((x, y)));
                } else if a.slide(x - layout::shape(a.face()).x, true) {
                    a.pointer(Some((x, y)));
                } else {
                    a.click(x, y);
                }
            });
        }
        WM_CAPTURECHANGED => {
            with(App::drop_drag);
        }
        WM_MEDIA => {
            with(App::media_changed);
        }
        WM_MOUSEWHEEL => {
            let mut at = POINT { x: i32::from(lp.0 as i16), y: i32::from((lp.0 >> 16) as i16) };
            unsafe {
                let _ = ScreenToClient(hwnd, &mut at);
            }
            with(|a| a.wheel(f32::from((wp.0 >> 16) as i16) / 120.0, at.x as f32 / a.scale - layout::shape(a.face()).x));
        }
        WM_KEYDOWN => {
            with(|a| a.key(wp.0 as u16));
        }
        WM_CHAR => {
            with(|a| a.char(wp.0 as u16));
        }
        WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE => {
            with(App::unfocused);
        }
        // Alt+F4 yalnızca adayı kapatır; çıkış simge menüsündedir.
        WM_SYSCOMMAND if wp.0 as u32 & 0xfff0 == SC_CLOSE => {
            with(|a| a.shut(true));
        }
        WM_HOTKEY if wp.0 as i32 == input::HOTKEY_WIN => {
            with(App::toggle_launcher);
        }
        WM_HOTKEY => {
            let tab = if wp.0 as i32 == input::HOTKEY_SEARCH { PanelId::Search } else { PanelId::Clipboard };
            with(|a| a.summon(tab));
        }
        WM_CLIPBOARDUPDATE => {
            with(|a| a.clips.changed());
        }
        WM_CLIPS => {
            with(|a| {
                if wp.0 == clips::RING_COPIED {
                    a.shut(true);
                    a.notify(Popup { glyph: '\u{E8C8}', text: t("Kopyalandı", "Copied").into(), level: None });
                } else if a.island.mode() == Mode::Open && a.tab == PanelId::Clipboard {
                    a.draw_open();
                }
            });
        }
        WM_FAILED => {
            with(|a| a.notify(Popup { glyph: '\u{E783}', text: t("Açılamadı", "Could not open").into(), level: None }));
        }
        WM_AUDIO => {
            with(|a| a.audio_changed(wp.0));
        }
        WM_DEVICES | WM_PANEL => {
            with(App::redraw);
        }
        WM_UPDATE => {
            with(App::update_moved);
        }
        WM_CAPS => {
            with(App::caps_changed);
        }
        WM_INPUT => {
            if caps::released(lp) {
                with(App::caps_changed);
            }
            // Ham girdiyi Windows'un bırakması için.
            return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => {
            with(|a| a.on_timer(wp.0));
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            with(App::moved_screens);
            with(App::settle_dock);
        }
        // Saat veya saat dilimi elle değişti ya da bilgisayar uyandı.
        WM_TIMECHANGE => {
            with(App::draw_clock);
        }
        WM_POWERBROADCAST if wp.0 == PBT_POWERSETTINGCHANGE as usize => {
            let s = unsafe { &*(lp.0 as *const POWERBROADCAST_SETTING) };
            if s.PowerSetting == GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS && s.DataLength == 4 {
                let percent = u32::from(s.Data[0]);
                with(|a| a.light_changed(percent));
            }
            return LRESULT(1);
        }
        WM_POWERBROADCAST => {
            with(App::draw_clock);
            return LRESULT(1);
        }
        WM_TRAY if lp.0 as u32 == tray::BALLOON_CLICK => {
            with(|a| {
                // Hatırlatıcı bildirimi takvimi, sürüm bildirimi kendi sayfasını açar.
                if a.told_update {
                    return a.open_updates();
                }
                a.alarm = None;
                a.summon(PanelId::Calendar);
            });
        }
        WM_TRAY if matches!(lp.0 as u32, WM_RBUTTONUP | WM_LBUTTONUP) => {
            let paused = with(|a| a.island.paused()).unwrap_or(false);
            let update = with(|a| a.updater.state.offer().map(|o| o.version.clone())).flatten();
            match tray::menu(hwnd, paused, update.as_deref()) {
                Some(Choice::Update) => {
                    with(App::open_updates);
                }
                Some(Choice::Pause) => {
                    with(|a| {
                        a.island.set_paused(!paused);
                        a.adopt_dock();
                        a.apply()
                    });
                }
                Some(Choice::Settings) => {
                    with(App::open_settings);
                }
                Some(Choice::Tour) => {
                    with(|a| a.tour_to(0));
                }
                Some(Choice::Quit) => unsafe {
                    let _ = DestroyWindow(hwnd);
                },
                None => {}
            }
        }
        WM_CONFIG => {
            with(|a| {
                let tabs = custom::load(&a.dir.join(TABS));
                // Yarım yazılmış dosya yok sayılır; son iyi ayar kalır.
                if let Some(c) = Config::load(&a.dir) {
                    a.configure(c);
                }
                if tabs {
                    a.tabs_changed();
                }
            });
        }
        WM_SETTINGS => {
            with(App::open_settings);
        }
        // Windows'un açık/koyu teması değişmiş olabilir.
        WM_SETTINGCHANGE if wp.0 as u32 == SPI_SETWORKAREA.0 => {
            with(App::settle_dock);
        }
        WM_SETTINGCHANGE => {
            with(|a| {
                let before = (a.pal.light, a.pal.liquid);
                a.adopt();
                if (a.pal.light, a.pal.liquid) != before {
                    a.draw_clock();
                    a.draw_settings();
                    a.redraw();
                    a.refresh_dock();
                }
            });
        }
        // Windows kapanıyor; süreç buradan sonra yaşamayabilir.
        WM_ENDSESSION if wp.0 != 0 => {
            with(App::finish);
        }
        WM_DESTROY => {
            with(App::finish);
            tray::remove(hwnd);
            unsafe { PostQuitMessage(0) };
        }
        _ => {
            // Explorer yeniden başlayınca simge kaybolur.
            if msg != 0 && msg == taskbar_created() {
                with(App::add_icon);
                with(App::bar_reborn);
            }
            return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
        }
    }
    LRESULT(0)
}

fn taskbar_created() -> u32 {
    use std::sync::OnceLock;
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}
