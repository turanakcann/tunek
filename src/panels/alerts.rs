//! Dock'taki zilin açtığı panel: Windows bildirimleri, uygulamaya göre.

use super::{Act, Ctx, Effect, Panel};
use crate::action::Action;
use crate::dock::apps::Id;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::alerts::{Access, Alerts, Cmd, State, when};
use crate::services::details::APPS;
use crate::services::{Bell, View};
use crate::ui::list::Flow;
use crate::ui::painter::{Align, Painter};
use crate::ui::widgets;
use windows::core::Result;

pub struct AlertPanel {
    alerts: Option<Alerts>,
    state: State,
    flow: Flow,
}

const CLEAR: Act = Act::Button(1);
const SETTINGS: Act = Act::Button(2);
/// Bir uygulamanın bütün bildirimleri; satırı `Act::Pin` taşır.
const HEAD: f32 = 34.0;

enum Row {
    App(usize),
    Alert(usize),
}

impl AlertPanel {
    pub fn new(bell: Bell) -> Self {
        Self { alerts: Some(Alerts::start(bell)), state: State::default(), flow: Flow::default() }
    }

    #[cfg(test)]
    pub fn sample(state: State) -> Self {
        Self { alerts: None, state, flow: Flow::default() }
    }

    fn rows(&self) -> Vec<Row> {
        let l = &self.state.items;
        (0..l.len()).flat_map(|i| [(i == 0 || l[i - 1].app != l[i].app).then_some(Row::App(i)), Some(Row::Alert(i))]).flatten().collect()
    }

    fn send(&self, c: Cmd) {
        if let Some(a) = &self.alerts {
            a.send(c);
        }
    }
}

impl Panel for AlertPanel {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        if let Some(a) = &self.alerts {
            self.state = a.state();
        }
        let c = p.pal;
        p.text(t("Bildirimler", "Notifications"), Rect::new(18.0, 10.0, 200.0, 32.0), 15.0, true, Align::Left, c.text)?;
        let gear = Rect::new(area.w - 44.0, 10.0, 32.0, 32.0);
        p.icon('\u{E713}', gear, 15.0, c.muted)?;
        p.hit(gear, Action::Panel(SETTINGS));
        let empty = match self.state.access {
            Access::Reading => Some(t("Okunuyor…", "Reading…")),
            Access::Denied => Some(t("Windows bildirimleri göstermeye izin vermiyor.\nDişliden bildirim erişimini açabilirsin.", "Windows does not allow reading notifications.\nTurn on notification access from the gear.")),
            Access::Ready if self.state.items.is_empty() => Some(t("Yeni bildirim yok", "No new notifications")),
            Access::Ready => None,
        };
        if let Some(s) = empty {
            p.icon('\u{EA8F}', Rect::new(0.0, area.h / 2.0 - 60.0, area.w, 40.0), 30.0, c.faint)?;
            for (i, s) in s.lines().enumerate() {
                p.text(s, Rect::new(16.0, area.h / 2.0 - 8.0 + i as f32 * 20.0, area.w - 32.0, 20.0), 13.0, false, Align::Center, c.muted)?;
            }
            return Ok(());
        }
        let clear = Rect::new(area.w - 146.0, 12.0, 98.0, 28.0);
        widgets::button(p, clear, t("Tümünü sil", "Clear all"), Action::Panel(CLEAR))?;

        let rows = self.rows();
        let l = &self.state.items;
        let tall = rows.iter().map(|r| Ok(match r {
            Row::App(_) => HEAD,
            Row::Alert(i) if l[*i].body.is_empty() => 40.0,
            // İkinci satıra taşıyorsa.
            Row::Alert(i) => if l[*i].body.contains('\n') || p.width(&l[*i].body, 12.5)? > area.w - 50.0 { 80.0 } else { 62.0 },
        })).collect::<Result<Vec<f32>>>()?;
        let (top, now) = (48.0, chrono::Local::now());
        for (n, y) in self.flow.shown(&tall, area.h - top - 10.0) {
            let r = Rect::new(12.0, top + y, area.w - 24.0, tall[n] - 6.0);
            let x = Rect::new(r.x + r.w - 32.0, r.y, 32.0, 28.0);
            match rows[n] {
                Row::App(i) => {
                    let a = &l[i];
                    let icon = Rect::new(r.x + 6.0, r.y + 5.0, 18.0, 18.0);
                    let own = v.own_icon(p, &Id { aumid: a.aumid.clone(), exe: String::new() }, icon);
                    match v.icons.get(&format!("{APPS}{}", a.aumid)).filter(|_| !a.aumid.is_empty() && !own) {
                        _ if own => {}
                        Some(m) => p.image(&m, icon, 0.0)?,
                        None => p.icon('\u{ECAA}', icon, 14.0, c.muted)?,
                    }
                    p.text(&a.app, Rect::new(r.x + 32.0, r.y, r.w - 70.0, 28.0), 12.5, true, Align::Left, c.muted)?;
                    p.icon('\u{E711}', x, 10.0, c.muted)?;
                    p.hit(x, Action::Panel(Act::Pin(i as u64)));
                }
                Row::Alert(i) => {
                    let a = &l[i];
                    p.fill(r, 12.0, c.card)?;
                    p.hit(r, Action::Panel(Act::Row(u64::from(a.id))));
                    let title = if a.title.is_empty() { &a.app } else { &a.title };
                    p.text(title, Rect::new(r.x + 12.0, r.y + 7.0, r.w - 100.0, 20.0), 13.5, true, Align::Left, c.text)?;
                    p.text(&when(a.at, now), Rect::new(r.x + r.w - 82.0, r.y + 7.0, 48.0, 20.0), 11.5, false, Align::Right, c.muted)?;
                    if !a.body.is_empty() {
                        p.lines(&a.body, Rect::new(r.x + 12.0, r.y + 29.0, r.w - 24.0, r.h - 35.0), 12.5, c.muted)?;
                    }
                    p.icon('\u{E711}', Rect::new(x.x, r.y + 3.0, 32.0, 28.0), 10.0, c.muted)?;
                    p.hit(Rect::new(x.x, r.y, 32.0, 30.0), Action::Panel(Act::Remove(u64::from(a.id))));
                }
            }
        }
        Ok(())
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        match a {
            CLEAR => self.send(Cmd::Clear),
            SETTINGS => {
                let page = if self.state.access == Access::Denied { "ms-settings:privacy-notifications" } else { "ms-settings:notifications" };
                ctx.out.extend([Effect::Open(page.into(), String::new()), Effect::Close]);
            }
            Act::Remove(id) => self.send(Cmd::Remove(vec![id as u32])),
            Act::Pin(i) => {
                if let Some(app) = self.state.items.get(i as usize).map(|a| &a.app) {
                    self.send(Cmd::Remove(self.state.items.iter().filter(|a| a.app == *app).map(|a| a.id).collect()));
                }
            }
            // Windows bildirimin kendi bağlantısını vermez; uygulaması açılır.
            Act::Row(id) => {
                let Some(a) = self.state.items.iter().find(|a| u64::from(a.id) == id) else { return };
                if !a.aumid.is_empty() {
                    ctx.out.extend([Effect::Open(format!("{APPS}{}", a.aumid), String::new()), Effect::Close]);
                }
                self.send(Cmd::Remove(vec![a.id]));
            }
            _ => {}
        }
    }

    fn wheel(&mut self, steps: f32, _: f32) {
        self.flow.wheel(steps);
    }
}
