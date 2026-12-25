//! "Takvim" sekmesi: ay görünümü ve yazarak eklenen hatırlatıcılar.

use super::today::{MONTHS, SHORT, clock, long_date, pick};
use super::{Act, Ctx, Panel};
use crate::action::Action;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::View;
use crate::services::reminders::Reminder;
use crate::services::when::{self, Plan};
use crate::ui::field::Key;
use crate::ui::painter::{Align, Painter};
use crate::ui::textbox::TextBox;
use crate::ui::{list::List, widgets};
use chrono::{Datelike, Days, Local, Months, NaiveDate, NaiveDateTime};
use windows::core::Result;

pub struct Calendar {
    text: TextBox,
    list: List,
    /// Gösterilen ayın ilk günü.
    month: NaiveDate,
    chosen: Option<NaiveDate>,
    len: usize,
}

const ROW: f32 = 44.0;
const ROOM: usize = 5;
const BACK: u8 = 1;
const NEXT: u8 = 2;
const NOW: u8 = 3;

/// Ay ızgarasının ilk günü: ayın ilk haftasının pazartesisi.
fn first(month: NaiveDate) -> NaiveDate {
    month - Days::new(month.weekday().num_days_from_monday().into())
}

fn start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

/// "Bugün 14:30", "Yarın 09:00", "25 Aralık Cuma 09:00".
pub fn when_text(at: NaiveDateTime, now: NaiveDateTime) -> String {
    let day = match (at.date() - now.date()).num_days() {
        0 => t("Bugün", "Today").to_string(),
        1 => t("Yarın", "Tomorrow").to_string(),
        -1 => t("Dün", "Yesterday").to_string(),
        _ => long_date(at),
    };
    format!("{day} {}", clock(at))
}

impl Calendar {
    pub fn new() -> Self {
        let today = Local::now().date_naive();
        Self { text: TextBox::line(14.0), list: List::default(), month: start(today), chosen: None, len: 0 }
    }

    #[cfg(test)]
    pub fn sample(text: &str) -> Self {
        let mut s = Self::new();
        s.text.set(text);
        s
    }

    fn plan(&self) -> Option<Plan> {
        when::parse(&self.text.field.text(), Local::now().naive_local(), self.chosen)
    }

    fn grid(&self, p: &Painter, area: Rect, v: &View, today: NaiveDate) -> Result<()> {
        let c = p.pal;
        let (left, w) = (28.0, 38.0);
        let top = area.y + 6.0;
        let name = format!("{} {}", pick(MONTHS[self.month.month0() as usize]), self.month.year());
        let head = Rect::new(left + 38.0, top, 5.0 * w, 32.0);
        p.text(&name, head, 15.0, true, Align::Center, c.text)?;
        p.hit(head, Action::Panel(Act::Button(NOW)));
        for (x, glyph, b) in [(left, '\u{E76B}', BACK), (left + 6.0 * w, '\u{E76C}', NEXT)] {
            let r = Rect::new(x, top, w, 32.0);
            p.icon(glyph, r, 12.0, c.muted)?;
            p.hit(r, Action::Panel(Act::Button(b)));
        }
        for (i, s) in SHORT.iter().enumerate() {
            p.text(pick(*s), Rect::new(left + i as f32 * w, top + 36.0, w, 20.0), 11.0, false, Align::Center, c.muted)?;
        }
        for i in 0..42u64 {
            let d = first(self.month) + Days::new(i);
            let r = Rect::new(left + (i % 7) as f32 * w + 2.0, top + 60.0 + (i / 7) as f32 * 44.0, w - 4.0, 40.0);
            let ink = if self.chosen == Some(d) {
                p.fill(r, 10.0, c.accent)?;
                c.on_accent
            } else {
                if d == today {
                    p.outline(r, 10.0, 1.5, c.accent)?;
                }
                if d.month() == self.month.month() { c.text } else { c.faint }
            };
            p.text(&d.day().to_string(), Rect::new(r.x, r.y, r.w, r.h - 6.0), 14.0, d == today, Align::Center, ink)?;
            if v.reminders.on(d) {
                let dot = if self.chosen == Some(d) { c.on_accent } else { c.accent };
                p.fill(Rect::new(r.x + r.w / 2.0 - 2.5, r.y + r.h - 10.0, 5.0, 5.0), 2.5, dot)?;
            }
            p.hit(r, Action::Panel(Act::Row(d.num_days_from_ce() as u64)));
        }
        Ok(())
    }
}

impl Panel for Calendar {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let c = p.pal;
        let now = Local::now().naive_local();
        self.grid(p, area, v, now.date())?;

        let (x, w) = (318.0, area.w - 318.0 - 28.0);
        widgets::input_box(p, Rect::new(x, area.y + 6.0, w, 40.0), &mut self.text, v.typing, '\u{E710}', t("yarın 9:30 dişçi", "tomorrow 9:30 dentist"))?;
        let hint = match (self.text.field.is_empty(), self.plan()) {
            (true, _) => match self.chosen {
                Some(d) => long_date(d.and_time(now.time())),
                None => t("Yaz ve Enter'a bas", "Type and press Enter").into(),
            },
            (false, Some(o)) => format!("↵ {}", when_text(o.at, now)),
            (false, None) => t("Ne zaman? Örneğin: yarın 9:30, 5 dk sonra", "When? E.g. tomorrow 9:30, in 5 min").into(),
        };
        p.text(&hint, Rect::new(x + 4.0, area.y + 50.0, w - 8.0, 20.0), 12.0, false, Align::Left, c.muted)?;

        let shown: Vec<&Reminder> = v.reminders.items.iter().filter(|r| self.chosen.is_none_or(|d| r.at.date() == d)).collect();
        self.len = shown.len();
        let top = area.y + 80.0;
        if shown.is_empty() {
            let s = if self.chosen.is_some() { t("Bu günde hatırlatıcı yok.", "Nothing on this day.") } else { t("Hatırlatıcı yok.", "No reminders.") };
            return p.text(s, Rect::new(x, top + 60.0, w, 24.0), 13.0, false, Align::Center, c.muted);
        }
        let rows = self.list.shown(shown.len(), ROOM);
        for (n, i) in rows.clone().enumerate() {
            let o = shown[i];
            let r = Rect::new(x, top + n as f32 * (ROW + 6.0), w, ROW);
            p.fill(r, 10.0, c.card)?;
            let bell = Rect::new(r.x + 8.0, r.y, 24.0, r.h);
            p.icon(if o.rung { '\u{EA8F}' } else { '\u{E823}' }, bell, 14.0, if o.rung { c.accent } else { c.muted })?;
            let room = r.w - 40.0 - if o.rung { 100.0 } else { 36.0 };
            p.text(&o.text, Rect::new(r.x + 40.0, r.y + 3.0, room, 20.0), 13.0, true, Align::Left, c.text)?;
            p.text(&when_text(o.at, now), Rect::new(r.x + 40.0, r.y + 22.0, room, 18.0), 11.0, false, Align::Left, c.muted)?;
            if o.rung {
                let b = Rect::new(r.x + r.w - 96.0, r.y + 8.0, 60.0, r.h - 16.0);
                p.outline(b, 8.0, 1.0, c.faint)?;
                p.text(t("+10 dk", "+10 min"), b, 11.0, false, Align::Center, c.text)?;
                p.hit(b, Action::Panel(Act::Pin(o.id)));
            }
            let b = Rect::new(r.x + r.w - 34.0, r.y, 32.0, r.h);
            p.icon(if o.rung { '\u{E73E}' } else { '\u{E711}' }, b, 11.0, if o.rung { c.accent } else { c.muted })?;
            p.hit(b, Action::Panel(Act::Remove(o.id)));
        }
        widgets::scrollbar(p, Rect::new(area.w - 20.0, top, 4.0, ROOM as f32 * (ROW + 6.0) - 6.0), rows, shown.len())
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        match a {
            Act::Button(BACK) => self.month = self.month - Months::new(1),
            Act::Button(NEXT) => self.month = self.month + Months::new(1),
            Act::Button(_) => {
                self.month = start(Local::now().date_naive());
                self.chosen = None;
            }
            Act::Row(n) => {
                let d = NaiveDate::from_num_days_from_ce_opt(n as i32);
                self.chosen = d.filter(|_| d != self.chosen);
                self.month = d.map_or(self.month, start);
                self.list.reset();
            }
            Act::Pin(id) => ctx.reminders.snooze(id, Local::now().naive_local()),
            Act::Remove(id) => ctx.reminders.remove(id),
        }
    }

    fn key(&mut self, key: Key, ctx: &mut Ctx) -> bool {
        if key != Key::Enter {
            return false;
        }
        if let Some(o) = self.plan().filter(|_| !self.text.field.is_empty()) {
            let text = if o.text.is_empty() { t("Hatırlatıcı", "Reminder").to_string() } else { o.text };
            ctx.reminders.add(o.at, text);
            self.text.set("");
        }
        true
    }

    fn text(&mut self) -> Option<&mut TextBox> {
        Some(&mut self.text)
    }

    fn wheel(&mut self, steps: f32, x: f32) {
        if x < 310.0 {
            self.month = if steps > 0.0 { self.month - Months::new(1) } else { self.month + Months::new(1) };
        } else {
            self.list.wheel(steps, self.len, ROOM);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn izgara_pazartesiden_baslar() {
        let d = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        assert_eq!(first(d(2026, 12, 1)), d(2026, 11, 30));
        assert_eq!(first(d(2027, 2, 1)), d(2027, 2, 1));
        let at = d(2026, 12, 23).and_hms_opt(23, 50, 0).unwrap();
        assert_eq!(when_text(d(2026, 12, 24).and_hms_opt(0, 5, 0).unwrap(), at), "Yarın 00:05");
        assert_eq!(when_text(d(2026, 12, 26).and_hms_opt(9, 0, 0).unwrap(), at), "26 Aralık Cumartesi 09:00");
    }
}
