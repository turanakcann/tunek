//! Dock'un üstündeki pencere (arama, paneller, menü): açma, klavye ve fare.

use super::*;
use crate::dock::launcher::{self, Make, Side, What};
use crate::dock::layout::Spot;
use crate::dock::taskbar;
use crate::panels::search;
use crate::panels::{Act, Ctx, Effect};
use crate::services::clips::History;

/// Arama bitti veya bir simge geldi.
const WM_FOUND: u32 = WM_APP + 30;

impl App {
    /// Windows tuşu veya Başlat düğmesi: açıksa kapatır.
    pub(super) fn toggle_launcher(&mut self) {
        self.toggle_over(What::Search, Spot::Start);
    }

    /// `from`: dock'ta tıklanan yer. Aynısı açıksa kapatır, başkası açıksa onun yerine açar.
    pub(super) fn toggle_over(&mut self, what: What, from: Spot) {
        self.open_over(what, from, None, launcher::make(what));
    }

    /// `x`: düğmesi olmayan yere tıklandıysa ekrandaki yeri.
    pub(super) fn open_over(&mut self, what: What, from: Spot, x: Option<i32>, make: Make) {
        let mut before = None;
        if let Some(l) = &self.launcher {
            if l.what == what && (what != What::Menu || l.from == from) {
                return self.close_launcher(true);
            }
            before = Some(l.before);
            self.close_launcher(false);
        }
        let Some(d) = self.dock.as_mut().filter(|d| d.state.mode() != Mode::Hidden) else { return };
        // "^" ile gelmiş Windows çubuğu aynı yerde durur; dock geri gelir.
        if std::mem::take(&mut d.away) {
            taskbar::conceal();
        }
        d.preview.hide();
        d.state.summon();
        d.state.hold(true, unsafe { GetTickCount64() });
        let (screen, corner, scale) = (d.monitor(), d.corner(), d.ui());
        let side = match d.spots.iter().find(|s| s.0 == from) {
            Some((_, r)) if what != What::Search => Side::At(d.anchor(*r).0),
            _ if what == What::Search && d.left => Side::Left(corner.0),
            _ => x.map_or(Side::Middle, Side::At),
        };
        match Launcher::new(self.core.clone(), what, from, make, Some(launch_proc), WM_FOUND, (screen, corner.1, side), scale) {
            Ok(mut l) => {
                l.before = before.unwrap_or(l.before);
                self.launcher = Some(l);
            }
            Err(e) => {
                report::<()>(Err(e));
                return self.close_launcher(false);
            }
        }
        self.apply_dock();
        self.serve();
        self.draw_launcher();
        if let Some(l) = &self.launcher {
            report(l.show());
        }
    }

    /// `back`: klavye önceki pencereye dönsün.
    pub(super) fn close_launcher(&mut self, back: bool) {
        if let Some(l) = self.launcher.take() {
            unsafe {
                if back && GetForegroundWindow() == l.hwnd && IsWindow(Some(l.before)).as_bool() {
                    let _ = SetForegroundWindow(l.before);
                }
            }
            // Yarım kalan sürükleme kapanan pencereye aitti.
            self.drag = None;
            drop(l);
            self.serve();
            self.timer(TIMER_REST, REST_MS);
        }
        self.let_dock_go();
    }

    /// Saati veya gücü gösteren panel dakikada bir tazelenir.
    pub(super) fn tick_launcher(&mut self) {
        if self.launcher.as_ref().is_some_and(|l| matches!(l.what, What::Clock | What::Power)) {
            self.draw_launcher();
        }
    }

    pub(super) fn draw_launcher(&mut self) {
        let state = self.devices.as_ref().map(Devices::state).unwrap_or_default();
        let Some(l) = &mut self.launcher else { return };
        let icons = std::mem::replace(&mut l.icons, Icons::none());
        let view = View {
            track: None, seek: None, typing: true, devices: &state,
            volume: self.audio.as_ref().and_then(|a| a.level(false)), mic: self.audio.as_ref().and_then(|a| a.level(true)),
            history: &History::default(), recording: false, shelf: &[], icons: &icons, reminders: &self.reminders, art: self.dock.as_ref().filter(|d| d.own_art).map(|d| &d.art), pins: self.dock.as_ref().map_or(&[], |d| &d.apps.pins), dropping: false,
        };
        report(l.draw(self.pal, &view));
        l.icons = icons;
    }

    /// Aramaya bir iş yaptırır; `Effect::Close` pencereyi kapatır.
    fn ask_launcher<R>(&mut self, f: impl FnOnce(&mut dyn Panel, &mut Ctx) -> R) -> Option<R> {
        let l = self.launcher.as_mut()?;
        let mut ctx = Ctx { clips: &self.clips, shelf: &mut self.shelf, reminders: &mut self.reminders, out: Vec::new() };
        let r = f(l.panel.as_mut(), &mut ctx);
        let out = ctx.out;
        for e in out {
            match e {
                Effect::Close => self.close_launcher(false),
                Effect::Menu(id) => {
                    let subject = self.launcher.as_mut().and_then(|l| l.subject.take());
                    // Dock'u düzenleyen satırlar klavyeyi eski yerine bırakır.
                    self.close_launcher(matches!(id, 2..=4));
                    self.menu_pick(id, subject);
                }
                e => self.carry(e),
            }
        }
        self.draw_launcher();
        Some(r)
    }

    fn launch_key(&mut self, vk: u16) {
        let Some(l) = &mut self.launcher else { return };
        let changed = if let Some(c) = input::clip_key(l.hwnd, l.panel.text(), vk) {
            c
        } else {
            let Some(key) = input::translate(vk) else { return };
            // Windows aramasındaki gibi: Ctrl+Shift+Enter yönetici olarak açar.
            if key == Key::Enter && l.what == What::Search && input::held(VK_CONTROL) && input::held(VK_SHIFT) {
                self.ask_launcher(|p, c| p.act(search::ADMIN, c));
                return;
            }
            if self.ask_launcher(|p, c| p.key(key, c)) != Some(false) {
                return;
            }
            if key == Key::Escape {
                return self.close_launcher(true);
            }
            let text = self.launcher.as_mut().and_then(|l| l.panel.text());
            text.is_some_and(|b| b.key(key, input::held(VK_SHIFT)))
        };
        self.launch_typed(changed);
    }

    fn launch_typed(&mut self, changed: bool) {
        self.ask_launcher(|p, c| {
            if changed {
                p.edited(c);
            }
        });
    }

    fn launch_char(&mut self, unit: u16) {
        let Some(l) = &mut self.launcher else { return };
        let Some(c) = input::join(&mut l.half, unit) else { return };
        if l.panel.text().is_some_and(|b| b.insert(c)) {
            self.launch_typed(true);
        }
    }

    fn launch_down(&mut self, x: f32, y: f32) {
        let Some(l) = &mut self.launcher else { return };
        let hit = l.hits.at(x, y);
        if let Some((_, Action::Slide(_))) = hit {
            let hwnd = l.hwnd;
            return self.press(hwnd, hit, x);
        }
        if let Some((_, Action::Text(_))) = hit {
            if let Some(b) = l.panel.text() {
                b.point(x, y, input::held(VK_SHIFT));
            }
            l.selecting = true;
            unsafe { SetCapture(l.hwnd) };
            self.draw_launcher();
        }
    }

    fn launch_move(&mut self, x: f32, y: f32) {
        if self.slide(x, false) {
            return;
        }
        let Some(l) = &mut self.launcher else { return };
        if !l.selecting {
            let on = match l.hits.at(x, y) {
                Some((_, Action::Panel(a))) => Some(a),
                _ => None,
            };
            return self.hover_launcher(on);
        }
        if let Some(b) = l.panel.text() {
            b.point(x, y, true);
        }
        self.draw_launcher();
    }

    fn hover_launcher(&mut self, on: Option<Act>) {
        if self.launcher.as_mut().is_some_and(|l| l.panel.hover(on)) {
            self.draw_launcher();
        }
    }

    fn launch_up(&mut self, x: f32, y: f32) {
        if self.slide(x, true) {
            return;
        }
        let Some(l) = &mut self.launcher else { return };
        if std::mem::take(&mut l.selecting) {
            unsafe {
                let _ = ReleaseCapture();
            }
            return;
        }
        match l.hits.at(x, y) {
            Some((_, Action::Panel(launcher::START))) => {
                self.close_launcher(false);
                taskbar::start_menu();
            }
            Some((_, Action::Panel(a))) => {
                self.ask_launcher(|p, c| p.act(a, c));
            }
            Some((_, a @ Action::Mute(_))) => self.act(a),
            _ => {}
        }
    }
}

unsafe extern "system" fn launch_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = |a: &App| point(lp, a.launcher.as_ref().map_or(1.0, |l| l.scale));
    match msg {
        WM_KEYDOWN => {
            with(|a| a.launch_key(wp.0 as u16));
        }
        WM_CHAR => {
            with(|a| a.launch_char(wp.0 as u16));
        }
        WM_LBUTTONDOWN => {
            with(|a| {
                let (x, y) = at(a);
                a.launch_down(x, y);
            });
        }
        WM_MOUSELEAVE => {
            with(|a| a.hover_launcher(None));
        }
        WM_MOUSEMOVE => {
            bar::leave(hwnd);
            with(|a| {
                let (x, y) = at(a);
                a.launch_move(x, y);
            });
        }
        WM_LBUTTONUP => {
            with(|a| {
                let (x, y) = at(a);
                a.launch_up(x, y);
            });
        }
        WM_CAPTURECHANGED => {
            with(|a| {
                a.drag = None;
                a.launcher.as_mut().map(|l| l.selecting = false)
            });
        }
        // Sağ tık satırı açmadan seçer.
        WM_RBUTTONUP => {
            with(|a| {
                let (x, y) = at(a);
                let hit = a.launcher.as_ref().filter(|l| l.what == What::Search).and_then(|l| l.hits.at(x, y));
                if let Some((_, Action::Panel(Act::Row(i)))) = hit {
                    a.ask_launcher(|p, c| p.act(Act::Remove(i), c));
                }
            });
        }
        WM_MOUSEWHEEL => {
            // Tekerlek iletisi ekran yerini verir.
            let mut to = POINT { x: i32::from(lp.0 as i16), y: i32::from((lp.0 >> 16) as i16) };
            unsafe {
                let _ = ScreenToClient(hwnd, &mut to);
            }
            with(|a| {
                if let Some(l) = &mut a.launcher {
                    l.panel.wheel(f32::from((wp.0 >> 16) as i16) / 120.0, to.x as f32 / l.scale);
                }
                a.draw_launcher();
            });
        }
        WM_FOUND => {
            with(App::draw_launcher);
        }
        // Başka bir yere tıklandı veya geçildi.
        WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE => {
            with(|a| a.close_launcher(false));
        }
        WM_CLOSE => {
            with(|a| a.close_launcher(true));
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}
