//! Dock'un uygulamaya bağlandığı yer: fare, menü, görev çubuğu.

use super::*;
use crate::dock::apps::{Id, Win};
use crate::panels::menu::{self, Line, Menu, Subject};
use crate::services::details::Details;
use crate::dock::layout::Spot;
use crate::dock::launcher::What;
use crate::dock::{Dock, Look, preview, taskbar};
use windows::Win32::UI::Shell::ABN_POSCHANGED;
use crate::config::DockSide;
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION};

/// Dock penceresinin mesajları.
const WM_ICON: u32 = WM_APP + 20;
const WM_NET: u32 = WM_APP + 21;
pub(super) const WM_BAR: u32 = WM_APP + 22;
/// Explorer çubuğu kendiliğinden geri gösterdi.
const WM_BACK: u32 = WM_APP + 23;

const TIMER_STATE: usize = 1;
const TIMER_TUCK: usize = 2;
const TIMER_SCAN: usize = 3;
const TIMER_TIP: usize = 4;
const TIMER_TIP_OUT: usize = 5;
pub(super) const TIMER_AWAY: usize = 6;

const TIP_MS: u32 = 380;
/// "^" ile gelen çubuk, imleç gelmezse bu kadar durur.
const AWAY_MS: u64 = 4000;
const TIP_OUT_MS: u32 = 260;

/// Yerini değiştirmek için basılı tutulan sabit simge.
#[derive(Clone, Copy)]
pub(super) struct BarPull {
    app: usize,
    from: f32,
    moved: bool,
}

/// Menünün boş yere tıklanınca açıldığı; dock'ta karşılığı yoktur.
const NOWHERE: Spot = Spot::App(usize::MAX);

/// Dock penceresi; görev çubuğunu izleyen kanca bunu arar.
static BAR: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

impl App {
    /// Dock'u ayarlara uydurur. Windows çubuğu yalnızca dock ekrandayken gizlenir.
    pub(super) fn adopt_dock(&mut self) {
        if !self.config.dock || self.island.paused() {
            self.close_tray(false);
            self.close_launcher(false);
        }
        let c = &self.config;
        let alone = c.dock && c.dock_alone && !self.island.paused();
        if c.dock && self.dock.is_none() {
            match Dock::new(self.core.clone(), &self.dir, Some(dock_proc), WM_ICON, WM_NET, WM_BAR) {
                Ok(d) => self.dock = Some(d),
                Err(e) => return report::<()>(Err(e)),
            }
        } else if !c.dock {
            self.dock = None;
        }
        if alone && self.bar_watch.is_none() {
            // Gözcü, çubuğa dokunulmadan önce ayakta olmalı.
            if !std::mem::replace(&mut self.guarded, true) {
                taskbar::guard(&self.dir);
            }
            taskbar::hide(&self.dir);
            self.bar_watch = watch_bar(self.dock.as_ref().map(|d| d.hwnd));
        } else if !alone {
            if let Some(h) = self.bar_watch.take() {
                unsafe {
                    let _ = UnhookWinEvent(h);
                }
            }
            // Önceki çalışmadan yarım kalmış gizleme de burada düzelir.
            taskbar::restore(&self.dir);
        }
        if !c.dock || !c.dock_win {
            self.win_key = None;
        } else if self.win_key.is_none() {
            self.win_key = WinKey::start(self.hwnd, input::HOTKEY_WIN, WM_CAPS);
        }
        let (auto, wins, paused) = (c.dock_auto, c.dock_win, self.island.paused());
        if let Some(d) = &mut self.dock {
            (d.auto, d.alone, d.wins) = (auto, alone, wins);
            d.left = self.config.dock_side == DockSide::Left;
            d.off.clone_from(&self.config.dock_off);
            d.own_art = self.config.dock_art;
            if d.state.paused() != paused {
                d.state.set_paused(paused);
            }
            if !alone {
                d.away = false;
            }
        }
        self.arm_win();
        self.settle_dock();
    }

    /// Tam ekranda veya duraklatılmışken Windows tuşu Windows'undur.
    fn arm_win(&self) {
        let on = self.dock.as_ref().is_some_and(|d| d.state.mode() != Mode::Hidden);
        winkey::set_ready(on && self.win_key.is_some());
    }

    /// Explorer yeniden başladı: çubuk yeni bir pencere.
    pub(super) fn bar_reborn(&mut self) {
        if let Some(h) = self.bar_watch.take() {
            unsafe {
                let _ = UnhookWinEvent(h);
            }
            taskbar::hide(&self.dir);
            self.bar_watch = watch_bar(self.dock.as_ref().map(|d| d.hwnd));
        }
        if let Some(d) = &mut self.dock {
            d.forgotten();
        }
        self.settle_dock();
    }

    /// Çıkarken görev çubuğu geri gelir.
    pub(super) fn end_dock(&mut self) {
        self.launcher = None;
        self.icon_box = None;
        self.win_key = None;
        self.dock = None;
        if let Some(h) = self.bar_watch.take() {
            unsafe {
                let _ = UnhookWinEvent(h);
            }
        }
        taskbar::restore(&self.dir);
    }

    /// Ekran veya ayar değişti.
    pub(super) fn settle_dock(&mut self) {
        let Some(d) = &mut self.dock else { return };
        let (monitor, scale) = screen(Screen::Main);
        d.settle(monitor, scale, self.config.dock_size.factor());
        d.state.set_cover(cover::look(monitor));
        d.apps.scan();
        self.draw_dock();
    }

    pub(super) fn draw_dock(&mut self) {
        let volume = self.audio.as_ref().and_then(|a| a.level(false));
        if let Some(d) = &mut self.dock {
            report(d.draw(&Look { pal: self.pal, now: Local::now().naive_local(), volume }));
        }
    }

    /// İçindeki bir şey değişti; gizliyken çizilmez, açılınca çizilir.
    pub(super) fn refresh_dock(&mut self) {
        if self.dock.as_ref().is_some_and(Dock::visible) {
            self.draw_dock();
        }
    }

    /// Durum makinesinin söylediğini dock'a uygular.
    pub(super) fn apply_dock(&mut self) {
        let Some(d) = &mut self.dock else { return };
        let wait = d.state.wait(unsafe { GetTickCount64() });
        unsafe {
            match wait {
                Some(ms) => {
                    SetTimer(Some(d.hwnd), TIMER_STATE, ms.max(10) as u32, None);
                }
                None => {
                    let _ = KillTimer(Some(d.hwnd), TIMER_STATE);
                }
            }
        }
        if d.changed() {
            if d.visible() {
                d.apps.scan();
                self.draw_dock();
            } else {
                d.preview.hide();
                d.place();
                unsafe { SetTimer(Some(d.hwnd), TIMER_TUCK, 260, None) };
            }
        }
    }

    pub(super) fn cover_dock(&mut self) -> bool {
        let Some(d) = &mut self.dock else { return false };
        let monitor = d.monitor();
        let c = cover::look(monitor);
        d.state.set_cover(c);
        self.apply_dock();
        if let Some(d) = &mut self.dock {
            d.mend();
        }
        self.arm_win();
        if c == Cover::Fullscreen {
            self.close_launcher(false);
            self.close_tray(false);
        }
        c == Cover::Fullscreen
    }

    fn dock_pointer(&mut self, at: Option<(f32, f32)>) {
        let Some(d) = &mut self.dock else { return };
        d.state.pointer(at.is_some(), unsafe { GetTickCount64() });
        let hover = at.filter(|_| d.visible()).and_then(|(x, y)| d.spot(x, y)).map(|s| s.0);
        let changed = hover != d.hover;
        d.hover = hover;
        if changed {
            unsafe {
                if hover.is_some() {
                    let _ = KillTimer(Some(d.hwnd), TIMER_TIP_OUT);
                    // Biri açıkken yandakine geçince beklenmez.
                    SetTimer(Some(d.hwnd), TIMER_TIP, if d.preview.open { 60 } else { TIP_MS }, None);
                } else {
                    let _ = KillTimer(Some(d.hwnd), TIMER_TIP);
                    SetTimer(Some(d.hwnd), TIMER_TIP_OUT, TIP_OUT_MS, None);
                }
            }
            self.refresh_dock();
        }
        self.apply_dock();
    }

    fn show_tip(&mut self) {
        // Aramanın üstünü örtmesin.
        if self.launcher.is_some() || self.icon_box.is_some() || self.bar_pull.is_some_and(|p| p.moved) {
            return;
        }
        let volume = self.audio.as_ref().and_then(|a| a.level(false));
        let pal = self.pal;
        let Some(d) = self.dock.as_mut().filter(|d| d.visible()) else { return };
        let Some((spot, r)) = d.hover.and_then(|h| d.spots.iter().find(|s| s.0 == h).copied()) else { return };
        let name = d.tip(spot, volume);
        let wins = match spot {
            Spot::App(i) => d.apps.entries.get(i).map(|e| e.wins.clone()).unwrap_or_default(),
            _ => Vec::new(),
        };
        let (at, screen, scale) = (d.anchor(r), d.monitor(), d.ui());
        report(d.preview.show(&wins, &name, at, screen, scale, pal));
    }

    fn dock_click(&mut self, spot: Spot, fresh: bool) {
        if self.launcher.as_ref().is_some_and(|l| l.what == What::Menu) {
            self.close_launcher(false);
        }
        let Some(d) = &mut self.dock else { return };
        unsafe {
            let _ = KillTimer(Some(d.hwnd), TIMER_TIP);
        }
        d.preview.hide();
        let failed = Bell::new(self.hwnd, WM_FAILED);
        match spot {
            Spot::Start if !d.wins => taskbar::start_menu(),
            Spot::Start | Spot::Search => self.toggle_launcher(),
            Spot::App(i) => {
                let Some(e) = d.apps.entries.get(i) else { return };
                if fresh || e.wins.is_empty() {
                    if let Some((target, args)) = d.apps.launch(i) {
                        shell::open(&target, &args, failed);
                    }
                    return;
                }
                let front = Win(unsafe { GetForegroundWindow() }.0 as isize);
                match (e.wins.contains(&front), e.wins.len()) {
                    (true, 1) => unsafe {
                        let _ = ShowWindowAsync(front.hwnd(), SW_MINIMIZE);
                    },
                    // Pencereler üstten alta sıralıdır: en alttaki öne gelir, böylece hepsi dolaşılır.
                    (true, _) => activate(e.wins[e.wins.len() - 1]),
                    _ => activate(e.wins[0]),
                }
            }
            Spot::Tray => {
                let Some(r) = d.spots.iter().find(|s| s.0 == Spot::Tray).map(|s| s.1) else { return };
                let at = (d.anchor(r).0, d.corner().1);
                self.toggle_tray(at);
            }
            Spot::Tasks => {
                // Önde yönetici haklı pencere varken Windows bizim tuşlarımızı yutar.
                if guarded(unsafe { GetForegroundWindow() }) {
                    unsafe {
                        let _ = SetForegroundWindow(d.hwnd);
                    }
                }
                winkey::task_view();
            }
            Spot::Notes => self.toggle_over(What::Alerts, spot),
            Spot::Desktop => taskbar::show_desktop(),
            Spot::Lang => {
                crate::dock::status::next_language(unsafe { GetForegroundWindow() });
                unsafe { SetTimer(Some(d.hwnd), TIMER_SCAN, 200, None) };
            }
            Spot::Net => self.toggle_over(What::Links, spot),
            Spot::Battery => self.toggle_over(What::Power, spot),
            Spot::Sound => self.toggle_over(What::Sound, spot),
            Spot::Clock => self.toggle_over(What::Clock, spot),
        }
    }

    /// Sabit simge yan simgenin üstüne gelince onunla yer değiştirir.
    fn pull_app(&mut self, x: f32) {
        let (Some(d), Some(p)) = (&mut self.dock, &mut self.bar_pull) else { return };
        if (x - p.from).abs() > 8.0 && !std::mem::replace(&mut p.moved, true) {
            d.preview.hide();
        }
        let Some((Spot::App(to), _)) = d.spot(x, 0.0).filter(|_| p.moved) else { return };
        if to == p.app || to >= d.apps.pins.len() {
            return;
        }
        let by = if to > p.app { 1 } else { -1 };
        d.apps.shift(p.app, by);
        p.app = p.app.saturating_add_signed(by);
        d.hover = Some(Spot::App(p.app));
        self.draw_dock();
    }

    fn dock_timer(&mut self, id: usize) {
        let Some(d) = &mut self.dock else { return };
        let stop = |id| unsafe {
            let _ = KillTimer(Some(d.hwnd), id);
        };
        match id {
            TIMER_STATE => {
                d.state.tick(unsafe { GetTickCount64() });
                self.apply_dock();
            }
            TIMER_TUCK => {
                stop(id);
                d.region();
            }
            TIMER_SCAN => {
                stop(id);
                d.apps.scan();
                let wins = &d.apps.entries;
                d.calling.retain(|w| wins.iter().any(|e| e.wins.contains(w)));
                self.refresh_dock();
            }
            TIMER_TIP => {
                stop(id);
                self.show_tip();
            }
            TIMER_TIP_OUT => {
                stop(id);
                d.preview.hide();
            }
            TIMER_AWAY => {
                let now = unsafe { GetTickCount64() };
                match taskbar::usage(self.bar_front) {
                    taskbar::Use::Busy => {
                        self.bar_used = now;
                        return;
                    }
                    taskbar::Use::Idle if now - self.bar_used < AWAY_MS => return,
                    _ => {}
                }
                stop(id);
                d.away = false;
                taskbar::conceal();
                self.apply_dock();
            }
            _ => {}
        }
    }

    /// Kabuk haberi: pencere açıldı, kapandı, öne geldi veya dikkat istiyor.
    fn shell_event(&mut self, what: u32, w: Win) {
        let Some(d) = &mut self.dock else { return };
        match what {
            HSHELL_FLASH => {
                if !d.calling.contains(&w) {
                    d.calling.push(w);
                }
            }
            // Başlık değişmesi sık olur ve dock'ta görünmez.
            HSHELL_REDRAW => return,
            HSHELL_WINDOWACTIVATED | HSHELL_RUDEAPPACTIVATED => d.calling.retain(|c| *c != w),
            _ => {}
        }
        if d.visible() {
            unsafe { SetTimer(Some(d.hwnd), TIMER_SCAN, 120, None) };
        }
    }
}

const RUN_BOX: &str = "shell:::{2559A1F3-21D7-11D4-BDAF-00C04F60B9F0}";

/// Menüde seçilince açılanlar.
fn target(id: usize) -> Option<&'static str> {
    Some(match id {
        6 => "taskmgr.exe",
        20 => "ms-settings:",
        21 => "explorer.exe",
        23 => "devmgmt.msc",
        24 => "powershell.exe",
        40 => "sndvol.exe",
        41 => "ms-settings:sound",
        42 => "ms-settings:network-status",
        43 => "ms-settings:dateandtime",
        44 => "ms-settings:notifications",
        45 => "ms-settings:regionlanguage",
        46 => "ms-actioncenter:",
        47 => "ms-availablenetworks:",
        48 => "ms-settings:bluetooth",
        49 => "ms-settings:batterysaver",
        _ => return None,
    })
}

fn power(id: usize, failed: Bell) {
    match id {
        30 => unsafe {
            let _ = LockWorkStation();
        },
        // Uyku bu çağrıda bekler; arayüz beklemesin.
        31 => {
            std::thread::spawn(|| unsafe { SetSuspendState(0, 0, 0) });
        }
        32 => shell::open("shutdown.exe", "/r /t 0", failed),
        33 => shell::open("shutdown.exe", "/s /hybrid /t 0", failed),
        _ => {}
    }
}

/// `HSHELL_REDRAW | HSHELL_HIGHBIT`.
const HSHELL_FLASH: u32 = 0x8006;
const HSHELL_RUDEAPPACTIVATED: u32 = 0x8004;

/// Pencerenin süreci bizden yetkili mi (yönetici olarak çalışan program)?
fn guarded(h: HWND) -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let limited = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map(|p| CloseHandle(p));
        let full = OpenProcess(PROCESS_QUERY_INFORMATION, false, pid).map(|p| CloseHandle(p));
        limited.is_ok() && full.is_err()
    }
}

fn activate(w: Win) {
    unsafe {
        if IsIconic(w.hwnd()).as_bool() {
            let _ = ShowWindowAsync(w.hwnd(), SW_RESTORE);
        }
        let _ = SetForegroundWindow(w.hwnd());
    }
}

fn close(w: Win) {
    unsafe {
        let _ = PostMessageW(Some(w.hwnd()), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
    }
}

/// Explorer gizli çubuğu bazı olaylarda yeniden gösterir; yoklamadan duyulur.
fn watch_bar(dock: Option<HWND>) -> Option<HWINEVENTHOOK> {
    BAR.store(dock?.0 as isize, std::sync::atomic::Ordering::Relaxed);
    let mut pid = 0;
    unsafe {
        let thread = GetWindowThreadProcessId(taskbar::bar()?, Some(&mut pid));
        Some(SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(on_bar), pid, thread, WINEVENT_OUTOFCONTEXT))
    }
}

unsafe extern "system" fn on_bar(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && taskbar::is_bar(hwnd) {
        let dock = HWND(BAR.load(std::sync::atomic::Ordering::Relaxed) as _);
        unsafe {
            let _ = PostMessageW(Some(dock), WM_BACK, WPARAM(0), LPARAM(0));
        }
    }
}

pub(super) fn leave(hwnd: HWND) {
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
    unsafe {
        let _ = TrackMouseEvent(&mut t);
    }
}

impl App {
    /// Sağ tık menüsü. `x`: imlecin ekrandaki yeri.
    fn dock_menu(&mut self, spot: Option<Spot>, x: i32) {
        let Some(d) = &mut self.dock else { return };
        let mut l: Vec<Line> = Vec::new();
        let mut add = |id, glyph, s: &str| l.push(Line { id, glyph, text: s.into() });
        let mut app = None;
        if let Some(Spot::App(i)) = spot {
            let Some(e) = d.apps.entries.get(i).cloned() else { return };
            let target = d.apps.launch(i).map(|l| l.0).unwrap_or_default();
            app = Some(Subject { name: d.apps.name(i), id: e.id, target });
            let wins = e.wins.len();
            add(menu::FRESH, '\u{E8A7}', if wins == 0 { t("Aç", "Open") } else { t("Yeni pencere", "New window") });
            match e.pin {
                Some(_) => add(2, '\u{E77A}', t("Dock'tan çıkar", "Unpin from dock")),
                None => add(2, '\u{E718}', t("Dock'a sabitle", "Pin to dock")),
            }
            if e.pin.is_some_and(|p| p > 0) {
                add(3, '\u{E72B}', t("Sola taşı", "Move left"));
            }
            if e.pin.is_some_and(|p| p + 1 < d.apps.pins.len()) {
                add(4, '\u{E72A}', t("Sağa taşı", "Move right"));
            }
            if wins > 0 {
                add(menu::GAP, ' ', "");
                add(5, '\u{E711}', if wins == 1 { t("Pencereyi kapat", "Close window") } else { t("Bütün pencereleri kapat", "Close all windows") });
            }
        }
        match spot {
            Some(Spot::Start) => {
                add(8, '\u{E782}', t("Windows Başlat menüsü", "Windows Start menu"));
                add(menu::GAP, ' ', "");
                add(20, '\u{E713}', t("Windows ayarları", "Windows settings"));
                add(21, '\u{E838}', t("Dosya Gezgini", "File Explorer"));
                add(22, '\u{E7AC}', t("Çalıştır…", "Run…"));
                add(23, '\u{E772}', t("Aygıt Yöneticisi", "Device Manager"));
                add(24, '\u{E756}', "PowerShell");
                add(34, '\u{E706}', t("Güç kipi ve parlaklık", "Power mode and brightness"));
                add(menu::POWER, '\u{E7E8}', t("Güç", "Power"));
                for (i, (glyph, s)) in [
                    ('\u{E72E}', t("Kilitle", "Lock")), ('\u{E708}', t("Uyku", "Sleep")),
                    ('\u{E72C}', t("Yeniden başlat", "Restart")), ('\u{E7E8}', t("Bilgisayarı kapat", "Shut down")),
                ].into_iter().enumerate() {
                    add(menu::POWERS.start + i, glyph, s);
                }
            }
            Some(Spot::Sound) => {
                add(40, '\u{E9E9}', t("Windows karıştırıcısı", "Windows volume mixer"));
                add(41, '\u{E713}', t("Ses ayarları", "Sound settings"));
            }
            Some(Spot::Net) => {
                add(42, '\u{E713}', t("Ağ ayarları", "Network settings"));
                add(48, '\u{E702}', t("Bluetooth ayarları", "Bluetooth settings"));
                add(47, '\u{E774}', t("Windows ağ penceresi", "Windows network window"));
            }
            Some(Spot::Clock) => add(43, '\u{E713}', t("Tarih ve saat ayarları", "Date and time settings")),
            Some(Spot::Battery) => add(49, '\u{E713}', t("Pil ayarları", "Battery settings")),
            Some(Spot::Notes) => {
                add(44, '\u{E713}', t("Bildirim ayarları", "Notification settings"));
                add(46, '\u{E91C}', t("Windows işlem merkezi", "Windows action centre"));
            }
            Some(Spot::Lang) => add(45, '\u{E713}', t("Dil ayarları", "Language settings")),
            _ => {}
        }
        if !l.is_empty() {
            l.push(Line { id: menu::GAP, glyph: ' ', text: String::new() });
        }
        let mut add = |id, glyph, s: &str| l.push(Line { id, glyph, text: s.into() });
        // Uygulamanın menüsü kendi görevleriyle uzar; genel satırlar boş yere tıklayınca çıkar.
        if app.is_none() {
            add(10, '\u{E7F4}', t("Masaüstünü göster", "Show desktop"));
            if d.alone {
                add(9, '\u{E90E}', t("Windows görev çubuğunu göster", "Show the Windows taskbar"));
            }
            add(6, '\u{E9D9}', t("Görev Yöneticisi", "Task Manager"));
        }
        add(7, '\u{E713}', t("Dock ayarları", "Dock settings"));

        let subject = app.as_ref().map(|a| a.id.clone());
        let make = Box::new(move |bell| -> Box<dyn crate::panels::Panel> {
            let details = app.is_some().then(|| Details::start(bell));
            Box::new(Menu::new(l, app, details))
        });
        self.open_over(What::Menu, spot.unwrap_or(NOWHERE), Some(x), make);
        if let Some(w) = self.launcher.as_mut().filter(|w| w.what == What::Menu) {
            w.subject = subject;
        }
    }

    /// Menü açıkken dock değişmiş olabilir; uygulama yerinden değil kimliğinden bulunur.
    pub(super) fn menu_pick(&mut self, id: usize, subject: Option<Id>) {
        let failed = Bell::new(self.hwnd, WM_FAILED);
        let app = subject.and_then(|s| self.dock.as_ref()?.apps.entries.iter().position(|e| e.id.same(&s)));
        if let (Some(i), Some(d)) = (app, &mut self.dock) {
            match id {
                menu::FRESH => self.dock_click(Spot::App(i), true),
                2 => d.apps.toggle_pin(i),
                3 => d.apps.shift(i, -1),
                4 => d.apps.shift(i, 1),
                5 => d.apps.entries.get(i).into_iter().flat_map(|e| &e.wins).for_each(|w| close(*w)),
                _ => {}
            }
        }
        match id {
            8 => taskbar::start_menu(),
            9 => self.show_taskbar(),
            10 => taskbar::show_desktop(),
            7 => {
                self.open_settings();
                self.act(Action::Page(crate::settings::DOCK));
            }
            34 => self.toggle_over(What::Power, Spot::Start),
            id if menu::POWERS.contains(&id) => power(id, failed),
            // Doğrudan açılınca kutu görünmeyebiliyor.
            22 => shell::open("explorer.exe", RUN_BOX, failed),
            id => {
                if let Some(what) = target(id) {
                    shell::open(what, "", failed);
                }
            }
        }
        self.refresh_dock();
        self.apply_dock();
    }
}

unsafe extern "system" fn dock_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if hwnd != HWND::default() && with(|a| a.dock.as_ref().is_some_and(|d| d.preview.hwnd == hwnd)) == Some(true) {
        return preview_proc(hwnd, msg, wp, lp);
    }
    let at = || with(|a| a.dock.as_ref().and_then(|d| {
        let (x, y) = point(lp, d.scale());
        d.spot(x, y).map(|s| s.0)
    })).flatten();
    match msg {
        WM_MOUSEMOVE => {
            leave(hwnd);
            with(|a| {
                let at = point(lp, a.dock.as_ref().map_or(1.0, Dock::scale));
                a.dock_pointer(Some(at));
                a.pull_app(at.0);
            });
        }
        WM_MOUSELEAVE => {
            with(|a| a.dock_pointer(None));
        }
        WM_LBUTTONDOWN => {
            let from = point(lp, with(|a| a.dock.as_ref().map(Dock::scale)).flatten().unwrap_or(1.0)).0;
            if let Some(Spot::App(app)) = at() {
                with(|a| {
                    if a.dock.as_ref().is_some_and(|d| app < d.apps.pins.len()) {
                        a.bar_pull = Some(BarPull { app, from, moved: false });
                        unsafe { SetCapture(hwnd) };
                    }
                });
            }
        }
        WM_CAPTURECHANGED => {
            with(|a| a.bar_pull = None);
        }
        WM_LBUTTONUP | WM_MBUTTONUP => {
            let pulled = with(|a| a.bar_pull.take()).flatten();
            if pulled.is_some() {
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            if let Some(s) = at().filter(|_| !pulled.is_some_and(|p| p.moved)) {
                // Shift ile tıklamak da yeni pencere açar.
                let fresh = msg == WM_MBUTTONUP || input::held(VK_SHIFT);
                with(|a| a.dock_click(s, fresh));
            }
        }
        WM_RBUTTONUP => {
            let spot = at();
            let mut to = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut to);
            }
            with(|a| a.dock_menu(spot, to.x));
        }
        WM_MOUSEWHEEL => {
            with(|a| {
                let over = a.dock.as_ref().is_some_and(|d| d.hover == Some(Spot::Sound));
                if let Some(audio) = a.audio.as_ref().filter(|_| over)
                    && let Some(l) = audio.level(false)
                {
                    audio.set(false, (l.value + f32::from((wp.0 >> 16) as i16) / 120.0 * 0.02).clamp(0.0, 1.0));
                }
            });
        }
        WM_TIMER => {
            with(|a| a.dock_timer(wp.0));
        }
        WM_ICON | WM_NET => {
            with(App::refresh_dock);
        }
        WM_BACK => {
            with(|a| {
                if a.bar_watch.is_some() && a.dock.as_ref().is_some_and(|d| !d.away) {
                    taskbar::conceal();
                }
            });
        }
        // Başka bir çubuk yer değiştirdi.
        WM_BAR if wp.0 as u32 == ABN_POSCHANGED => {
            with(|a| {
                if a.dock.as_mut().is_some_and(Dock::reserve) {
                    a.draw_dock();
                }
            });
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        _ => {
            if msg != 0 && msg == shell_hook() {
                with(|a| a.shell_event(wp.0 as u32, Win(lp.0)));
                return LRESULT(0);
            }
            return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
        }
    }
    LRESULT(0)
}

fn preview_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            leave(hwnd);
            with(|a| {
                if let Some(d) = &mut a.dock {
                    unsafe {
                        let _ = KillTimer(Some(d.hwnd), TIMER_TIP_OUT);
                    }
                    d.state.pointer(true, unsafe { GetTickCount64() });
                }
                a.apply_dock();
            });
        }
        WM_MOUSELEAVE => {
            with(|a| a.dock_pointer(None));
            with(|a| a.dock.as_ref().map(|d| unsafe { SetTimer(Some(d.hwnd), TIMER_TIP_OUT, TIP_OUT_MS, None) }));
        }
        WM_LBUTTONUP | WM_MBUTTONUP => {
            with(|a| {
                let Some(d) = &mut a.dock else { return };
                let (x, y) = point(lp, d.preview.scale());
                let Some((i, x)) = preview::hit(d.preview.wins.len(), x, y) else { return };
                let w = d.preview.wins[i];
                if x || msg == WM_MBUTTONUP {
                    close(w);
                } else {
                    activate(w);
                }
                d.preview.hide();
            });
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

fn shell_hook() -> u32 {
    use std::sync::OnceLock;
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) })
}
