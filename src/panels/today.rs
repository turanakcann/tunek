//! "Bugün" sekmesi: saat, günün planları ve hafta.

use super::{Act, Ctx, Panel, PanelId};
use crate::action::Action;
use crate::i18n::{english, t};
use crate::island::layout::Rect;
use crate::services::View;
use crate::services::reminders::Reminder;
use crate::ui::painter::{Align, Painter};
use chrono::{Datelike, Days, Local, NaiveDate, NaiveDateTime, Timelike};
use windows::core::Result;

pub const MONTHS: [(&str, &str); 12] = [
    ("Ocak", "January"), ("Şubat", "February"), ("Mart", "March"), ("Nisan", "April"),
    ("Mayıs", "May"), ("Haziran", "June"), ("Temmuz", "July"), ("Ağustos", "August"),
    ("Eylül", "September"), ("Ekim", "October"), ("Kasım", "November"), ("Aralık", "December"),
];
pub const DAYS: [(&str, &str); 7] = [
    ("Pazartesi", "Monday"), ("Salı", "Tuesday"), ("Çarşamba", "Wednesday"),
    ("Perşembe", "Thursday"), ("Cuma", "Friday"), ("Cumartesi", "Saturday"), ("Pazar", "Sunday"),
];
pub const SHORT: [(&str, &str); 7] = [
    ("Pzt", "Mon"), ("Sal", "Tue"), ("Çar", "Wed"), ("Per", "Thu"), ("Cum", "Fri"),
    ("Cmt", "Sat"), ("Paz", "Sun"),
];

pub fn pick(pair: (&'static str, &'static str)) -> &'static str {
    t(pair.0, pair.1)
}

pub fn clock(at: NaiveDateTime) -> String {
    format!("{:02}:{:02}", at.hour(), at.minute())
}

pub fn long_date(at: NaiveDateTime) -> String {
    let day = pick(DAYS[at.weekday().num_days_from_monday() as usize]);
    let month = pick(MONTHS[at.month0() as usize]);
    if english() {
        format!("{day}, {month} {}", at.day())
    } else {
        format!("{} {month} {day}", at.day())
    }
}

/// `day` gününün haftası, pazartesiden başlayarak.
pub fn week(day: NaiveDate) -> [NaiveDate; 7] {
    let monday = day - Days::new(day.weekday().num_days_from_monday().into());
    std::array::from_fn(|i| monday + Days::new(i as u64))
}

/// Gösterilecek planlar: seçili günün, seçili gün yoksa bugünün; bugün boşsa
/// yarının. Çalıp geçenler, yer daralınca en son kalsın diye sondadır.
fn agenda(items: &[Reminder], today: NaiveDate, chosen: Option<NaiveDate>) -> Vec<&Reminder> {
    let on = |d: NaiveDate| {
        let mut l: Vec<_> = items.iter().filter(|r| r.at.date() == d).collect();
        l.sort_by_key(|r| (r.rung, r.at));
        l
    };
    let now = on(chosen.unwrap_or(today));
    if now.is_empty() && chosen.is_none() { on(today + Days::new(1)) } else { now }
}

/// Tarihin altına sığan satır.
const ROOM: usize = 3;
const ROW: f32 = 24.0;

#[derive(Default)]
pub struct Today {
    /// Haftadan seçilen gün; bugünse `None`.
    chosen: Option<NaiveDate>,
}

impl Today {
    fn plans(&self, p: &Painter, area: Rect, v: &View, now: NaiveDateTime) -> Result<()> {
        let c = p.pal;
        let (x, w) = (330.0, 282.0);
        let shown = agenda(&v.reminders.items, now.date(), self.chosen);
        let bare = shown.is_empty();
        let top = area.y + if bare { 20.0 } else { 0.0 };
        let day = self.chosen.map_or(now, |d| d.and_time(now.time()));
        p.text(&long_date(day), Rect::new(x, top, w, 34.0), 18.0, false, Align::Left, c.muted)?;
        // Günün planları takvimde eklenir ve silinir.
        p.hit(Rect::new(x, area.y, w, 110.0), Action::Tab(PanelId::Calendar));
        if bare {
            let s = if self.chosen.is_some() { t("Bu günde plan yok", "Nothing planned this day") } else { t("Bugün plan yok", "Nothing planned today") };
            return p.text(s, Rect::new(x, top + 34.0, w, 22.0), 13.0, false, Align::Left, c.muted);
        }
        // Sığmayınca son satır kalanların sayısıdır.
        let rows = if shown.len() > ROOM { ROOM - 1 } else { shown.len() };
        for (i, r) in shown[..rows].iter().enumerate() {
            let y = top + 36.0 + i as f32 * ROW;
            let when = if self.chosen.is_none() && r.at.date() != now.date() { super::calendar::when_text(r.at, now) } else { clock(r.at) };
            let wide = p.width(&when, 13.0)? + 10.0;
            p.icon(if r.rung { '\u{EA8F}' } else { '\u{E823}' }, Rect::new(x - 2.0, y, 20.0, ROW), 12.0, c.accent)?;
            p.text(&when, Rect::new(x + 24.0, y, wide, ROW), 13.0, true, Align::Left, if r.rung { c.muted } else { c.text })?;
            p.text(&r.text, Rect::new(x + 24.0 + wide, y, w - 24.0 - wide, ROW), 13.0, false, Align::Left, if r.rung { c.muted } else { c.text })?;
        }
        if shown.len() > rows {
            let n = shown.len() - rows;
            let s = if english() { format!("{n} more") } else { format!("{n} plan daha") };
            p.text(&s, Rect::new(x + 24.0, top + 36.0 + rows as f32 * ROW, w - 24.0, ROW), 12.0, false, Align::Left, c.muted)?;
        }
        Ok(())
    }
}

impl Panel for Today {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let now = Local::now().naive_local();
        let c = p.pal;
        p.text(&clock(now), Rect::new(32.0, area.y + 2.0, 290.0, 92.0), 72.0, true, Align::Left, c.text)?;
        self.plans(p, area, v, now)?;

        let (gap, left) = (8.0, 28.0);
        let w = (area.w - 2.0 * left - 6.0 * gap) / 7.0;
        for (i, d) in week(now.date()).into_iter().enumerate() {
            let r = Rect::new(left + i as f32 * (w + gap), area.y + 114.0, w, 66.0);
            let (back, small, big) =
                if d == now.date() { (c.accent, c.on_accent, c.on_accent) } else { (c.card, c.muted, c.text) };
            p.fill(r, 14.0, back)?;
            if self.chosen == Some(d) {
                p.outline(r, 14.0, 1.5, c.accent)?;
            }
            p.text(pick(SHORT[i]), Rect::new(r.x, r.y + 6.0, r.w, 18.0), 12.0, false, Align::Center, small)?;
            p.text(&d.day().to_string(), Rect::new(r.x, r.y + 22.0, r.w, 30.0), 20.0, true, Align::Center, big)?;
            if v.reminders.on(d) {
                p.fill(Rect::new(r.x + r.w / 2.0 - 2.5, r.y + 54.0, 5.0, 5.0), 2.5, if d == now.date() { c.on_accent } else { c.accent })?;
            }
            p.hit(r, Action::Panel(Act::Row(d.num_days_from_ce() as u64)));
        }
        Ok(())
    }

    fn act(&mut self, a: Act, _: &mut Ctx) {
        if let Act::Row(n) = a {
            let d = NaiveDate::from_num_days_from_ce_opt(n as i32);
            self.chosen = d.filter(|_| d != self.chosen && d != Some(Local::now().date_naive()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn saat_ve_tarih_turkce_yazilir() {
        let at = day(2026, 12, 23).and_hms_opt(9, 5, 0).unwrap();
        assert_eq!(clock(at), "09:05");
        assert_eq!(long_date(at), "23 Aralık Çarşamba");
    }

    #[test]
    fn hafta_yil_basini_asar() {
        assert_eq!(week(day(2027, 1, 1)).map(|d| d.day()), [28, 29, 30, 31, 1, 2, 3]);
    }

    #[test]
    fn bugunun_planlari_once_bekleyenler_sonra_calanlar() {
        let d = day(2026, 12, 25);
        let r = |text: &str, d: NaiveDate, h, rung| Reminder { id: 0, at: d.and_hms_opt(h, 0, 0).unwrap(), text: text.into(), rung };
        let next = d + Days::new(1);
        let all = [r("geçti", d, 9, true), r("akşam", d, 20, false), r("öğle", d, 13, false), r("yarın", next, 8, false)];
        let names = |items, chosen| agenda(items, d, chosen).iter().map(|r| r.text.clone()).collect::<Vec<_>>();
        assert_eq!(names(&all, None), ["öğle", "akşam", "geçti"]);
        assert_eq!(names(&all, Some(next)), ["yarın"]);
        // Bugün boşsa yarın görünür; elle seçilen boş gün boş kalır.
        assert_eq!(names(&all[3..], None), ["yarın"]);
        assert!(names(&all[3..], Some(day(2026, 12, 21))).is_empty());
    }
}
