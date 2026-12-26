//! Tanıtım turunu yürüten taraf: anlatılan yeri açar, kartı yanına koyar.

use super::*;
use crate::tour::{self, Edge, Near, Tour};

impl App {
    pub(super) fn near(&self) -> Option<Near> {
        let all = tour::steps(&self.config);
        self.tour.as_ref().and_then(|t| all.get(t.at)).map(|s| s.near(&self.config))
    }

    /// `n`. adıma geçer; adımlar bittiyse turu kapatır.
    pub(super) fn tour_to(&mut self, n: usize) {
        let before = self.near();
        if n >= tour::steps(&self.config).len() {
            self.tour = None;
        } else if let Some(t) = &mut self.tour {
            t.at = n;
        } else {
            match Tour::new(self.core.clone(), Some(tour_proc)) {
                Ok(t) => self.tour = Some(t),
                Err(e) => return report::<()>(Err(e)),
            }
        }
        let now = self.near();
        let time = unsafe { GetTickCount64() };
        if let Some(Near::Island(tab)) = now {
            if self.tab != tab {
                self.pick(tab);
            }
            self.island.summon();
            // İmleç kartın üstündeyken ada açık kalsın.
            self.island.hold(true, time);
            self.apply();
            self.redraw();
        } else if matches!(before, Some(Near::Island(_))) {
            self.shut(false);
        }
        if now == Some(Near::Dock) {
            if let Some(d) = &mut self.dock {
                d.state.summon();
                d.state.hold(true, time);
            }
            self.apply_dock();
        } else if before == Some(Near::Dock) && self.launcher.is_none() {
            self.let_dock_go();
        }
        self.draw_tour();
    }

    pub(super) fn draw_tour(&mut self) {
        let near = self.near();
        let edge = match near {
            Some(Near::Island(tab)) => {
                let face = Face { mode: Mode::Open, wide: false, tall: tab.tall() };
                Some(Edge::Under(self.monitor.top + px(layout::size(face).1, self.scale)))
            }
            Some(Near::Dock) => self.dock.as_ref().map(|d| {
                let (m, (left, top)) = (d.monitor(), d.corner());
                Edge::Over(top, if d.left { left } else { (m.left + m.right) / 2 })
            }),
            _ => None,
        };
        // Dock hep ana ekrandadır, ada farenin ekranında olabilir.
        let (screen, scale) = match (near, &self.dock) {
            (Some(Near::Dock), Some(d)) => (d.monitor(), super::screen(Screen::Main).1),
            _ => (self.monitor, self.scale),
        };
        if let Some(t) = &mut self.tour {
            report(t.draw(&self.config, self.pal, scale));
            t.place(screen, edge);
        }
    }
}

unsafe extern "system" fn tour_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONUP => {
            with(|a| {
                let Some(t) = &a.tour else { return };
                let (x, y) = point(lp, t.scale);
                if let Some((_, action)) = t.hits.at(x, y) {
                    a.act(action);
                }
            });
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}
