//! "Bugün" sekmesi: saat, tarih ve hafta.

use super::Panel;
use crate::i18n::{english, t};
use crate::island::layout::Rect;
use crate::services::View;
use crate::ui::painter::{Align, Painter};
use chrono::{Datelike, Days, Local, NaiveDateTime, Timelike};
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

/// Pazartesiden başlayan haftanın günleri ve bugünün sırası.
pub fn week(at: NaiveDateTime) -> ([u32; 7], usize) {
    let today = at.weekday().num_days_from_monday();
    let monday = at.date() - Days::new(today.into());
    (std::array::from_fn(|i| (monday + Days::new(i as u64)).day()), today as usize)
}

pub struct Today;

impl Panel for Today {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let now = Local::now().naive_local();
        let c = p.pal;
        p.text(&clock(now), Rect::new(32.0, area.y + 2.0, 300.0, 92.0), 72.0, true, Align::Left, c.text)?;
        // Yakındaki hatırlatıcı tarihin altına girer; yoksa tarih saatle aynı hizada.
        let soon = v.reminders.next().filter(|r| (r.at.date() - now.date()).num_days() <= 1);
        let y = area.y + if soon.is_some() { 14.0 } else { 28.0 };
        p.text(&long_date(now), Rect::new(330.0, y, 280.0, 44.0), 18.0, false, Align::Left, c.muted)?;
        if let Some(r) = soon {
            p.icon('\u{EA8F}', Rect::new(328.0, y + 40.0, 20.0, 24.0), 13.0, c.accent)?;
            let s = format!("{}  {}", super::calendar::when_text(r.at, now), r.text);
            p.text(&s, Rect::new(354.0, y + 40.0, 256.0, 23.0), 13.0, false, Align::Left, c.text)?;
        }

        let (days, today) = week(now);
        let (gap, left) = (8.0, 28.0);
        let w = (area.w - 2.0 * left - 6.0 * gap) / 7.0;
        for i in 0..7 {
            let r = Rect::new(left + i as f32 * (w + gap), area.y + 114.0, w, 66.0);
            let (back, small, big) =
                if i == today { (c.accent, c.on_accent, c.on_accent) } else { (c.card, c.muted, c.text) };
            p.fill(r, 14.0, back)?;
            p.text(pick(SHORT[i]), Rect::new(r.x, r.y + 8.0, r.w, 18.0), 12.0, false, Align::Center, small)?;
            p.text(&days[i].to_string(), Rect::new(r.x, r.y + 26.0, r.w, 32.0), 20.0, true, Align::Center, big)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(y: i32, m: u32, d: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(9, 5, 0).unwrap()
    }

    #[test]
    fn saat_ve_tarih_turkce_yazilir() {
        assert_eq!(clock(at(2026, 12, 23)), "09:05");
        assert_eq!(long_date(at(2026, 12, 23)), "23 Aralık Çarşamba");
    }

    #[test]
    fn hafta_yil_basini_asar() {
        assert_eq!(week(at(2027, 1, 1)), ([28, 29, 30, 31, 1, 2, 3], 4));
    }
}
