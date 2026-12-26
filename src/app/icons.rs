//! Dock'taki okun simge penceresi: açma, klavye ve fare.

use super::*;
use crate::dock::tray::{self as grid, Tray};
use crate::dock::taskbar;
use crate::services::tray_icons::Click;

/// Liste okundu veya değişti.
const WM_LIST: u32 = WM_APP + 40;
/// Açıkken simgelerin değişip değişmediğine bakma aralığı.
const LOOK_MS: u32 = 1200;
const TIMER_LOOK: usize = 1;

impl App {
    /// `at`: okun ortası ve dock'un üstü.
    pub(super) fn toggle_tray(&mut self, at: (i32, i32)) {
        if self.icon_box.is_some() {
            return self.close_tray(true);
        }
        let Some(d) = &mut self.dock else { return };
        d.preview.hide();
        match Tray::new(self.core.clone(), Some(tray_proc), WM_LIST, at, d.monitor(), d.ui()) {
            Ok(b) => {
                unsafe { SetTimer(Some(b.hwnd), TIMER_LOOK, LOOK_MS, None) };
                self.icon_box = Some(b);
                d.state.hold(true, unsafe { GetTickCount64() });
            }
            Err(e) => report::<()>(Err(e)),
        }
    }

    pub(super) fn close_tray(&mut self, back: bool) {
        let Some(b) = self.icon_box.take() else { return };
        unsafe {
            if back && GetForegroundWindow() == b.hwnd && IsWindow(Some(b.before)).as_bool() {
                let _ = SetForegroundWindow(b.before);
            }
        }
        drop(b);
        self.let_dock_go();
    }

    /// Dock'un üstünde açılan bir pencere kapandı; dock yine gizlenebilir.
    pub(super) fn let_dock_go(&mut self) {
        let busy = self.launcher.is_some() || self.icon_box.is_some() || self.near() == Some(crate::tour::Near::Dock);
        if let Some(d) = self.dock.as_mut().filter(|_| !busy) {
            d.state.hold(false, unsafe { GetTickCount64() });
        }
        self.apply_dock();
    }

    fn tray_listed(&mut self) {
        let Some(b) = &mut self.icon_box else { return };
        let Some(answer) = b.reader.answers.try_iter().last() else { return };
        let Some(icons) = answer else {
            // Bu Windows'ta simgeler okunamıyor: eskisi gibi asıl çubuk gelir.
            self.close_tray(true);
            return self.show_taskbar();
        };
        report(b.fill(icons));
        report(b.draw(self.pal));
        b.place();
    }

    fn tray_hover(&mut self, at: Option<usize>) {
        if let Some(b) = self.icon_box.as_mut().filter(|b| b.hover != at) {
            b.hover = at;
            report(b.draw(self.pal));
        }
    }

    fn tray_key(&mut self, vk: u16) {
        let Some(b) = &self.icon_box else { return };
        let go = |by| grid::step(b.hover, by, b.icons.len());
        match VIRTUAL_KEY(vk) {
            VK_ESCAPE => self.close_tray(true),
            VK_LEFT => self.tray_hover(go(-1)),
            VK_RIGHT => self.tray_hover(go(1)),
            VK_UP => self.tray_hover(go(-grid::DOWN)),
            VK_DOWN => self.tray_hover(go(grid::DOWN)),
            VK_RETURN | VK_SPACE => self.tray_click(b.hover, Click::Left),
            VK_APPS => self.tray_click(b.hover, Click::Right),
            _ => {}
        }
    }

    /// Pencere kapatılmaz: program öne geçince kendiliğinden kapanır.
    fn tray_click(&self, i: Option<usize>, c: Click) {
        let Some(b) = &self.icon_box else { return };
        let Some((i, icon)) = i.and_then(|i| Some((i, b.icons.get(i)?))) else { return };
        let r = grid::cell(i);
        let mut at = POINT { x: px(r.x + r.w / 2.0, b.scale), y: px(r.y + r.h / 2.0, b.scale) };
        unsafe {
            let _ = ClientToScreen(b.hwnd, &mut at);
        }
        icon.click(c, at);
    }

    /// Windows'un çubuğunu geçici gösterir.
    pub(super) fn show_taskbar(&mut self) {
        let Some(d) = self.dock.as_mut().filter(|d| d.alone) else { return };
        d.away = true;
        d.place();
        self.bar_front = unsafe { GetForegroundWindow() };
        taskbar::reveal();
        self.bar_used = unsafe { GetTickCount64() };
        unsafe { SetTimer(Some(d.hwnd), bar::TIMER_AWAY, 300, None) };
    }
}

unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = |a: &App| a.icon_box.as_ref().and_then(|b| {
        let (x, y) = point(lp, b.scale);
        grid::hit(b.icons.len(), x, y)
    });
    match msg {
        WM_LIST => {
            with(App::tray_listed);
        }
        WM_TIMER => {
            with(|a| a.icon_box.as_ref().map(|b| b.reader.again()));
        }
        WM_MOUSEMOVE => {
            bar::leave(hwnd);
            with(|a| {
                let i = at(a);
                a.tray_hover(i);
            });
        }
        WM_MOUSELEAVE => {
            with(|a| a.tray_hover(None));
        }
        WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONUP => {
            let c = match msg {
                WM_LBUTTONUP => Click::Left,
                WM_LBUTTONDBLCLK => Click::Double,
                _ => Click::Right,
            };
            with(|a| {
                let Some(b) = &mut a.icon_box else { return };
                let second = std::mem::replace(&mut b.twice, c == Click::Double);
                if !(second && c == Click::Left) {
                    a.tray_click(at(a), c);
                }
            });
        }
        WM_KEYDOWN => {
            with(|a| a.tray_key(wp.0 as u16));
        }
        // Hemen yok edilirse Windows önceliği menüsünü açan programa değil,
        // sıradaki pencereye verir; menü klavyesiz kalır.
        WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE => unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        },
        WM_CLOSE => {
            with(|a| a.close_tray(true));
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}
