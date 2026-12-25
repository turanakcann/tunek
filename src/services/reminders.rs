//! Hatırlatıcılar: `data\hatirlatici.json`. Dakika başı bakılır; vakti gelen
//! kullanıcı kaldırana kadar listede "çaldı" olarak durur.

use crate::store;
use chrono::{Duration, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reminder {
    pub id: u64,
    #[serde(with = "minute")]
    pub at: NaiveDateTime,
    pub text: String,
    #[serde(default)]
    pub rung: bool,
}

/// Dosyada elle de okunup yazılabilsin: "2026-12-24 09:30".
mod minute {
    use chrono::NaiveDateTime;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    const FORM: &str = "%Y-%m-%d %H:%M";

    pub fn serialize<S: Serializer>(t: &NaiveDateTime, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&t.format(FORM))
    }
    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<NaiveDateTime, D::Error> {
        NaiveDateTime::parse_from_str(&String::deserialize(d)?, FORM).map_err(D::Error::custom)
    }
}

#[derive(Default)]
pub struct Reminders {
    /// Zamana göre sıralı.
    pub items: Vec<Reminder>,
    file: PathBuf,
}

impl Reminders {
    pub fn load(dir: &Path) -> Self {
        let file = dir.join("hatirlatici.json");
        let mut s = Self { items: store::load(&file), file };
        s.items.sort_by_key(|r| r.at);
        s
    }

    pub fn add(&mut self, at: NaiveDateTime, text: String) {
        let id = self.items.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        self.items.push(Reminder { id, at, text, rung: false });
        self.save();
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|r| r.id != id);
        self.save();
    }

    /// Çalanı on dakika sonraya kurar.
    pub fn snooze(&mut self, id: u64, now: NaiveDateTime) {
        if let Some(r) = self.items.iter_mut().find(|r| r.id == id) {
            (r.at, r.rung) = (now + Duration::minutes(10), false);
            self.save();
        }
    }

    /// Vakti yeni gelenler; hepsi "çaldı" olur.
    pub fn due(&mut self, now: NaiveDateTime) -> Vec<Reminder> {
        let new: Vec<Reminder> = self.items.iter_mut().filter(|r| !r.rung && r.at <= now).map(|r| {
            r.rung = true;
            r.clone()
        }).collect();
        if !new.is_empty() {
            self.save();
        }
        new
    }

    pub fn next(&self) -> Option<&Reminder> {
        self.items.iter().find(|r| !r.rung)
    }

    pub fn on(&self, day: NaiveDate) -> bool {
        self.items.iter().any(|r| r.at.date() == day)
    }

    fn save(&mut self) {
        self.items.sort_by_key(|r| r.at);
        store::save(&self.file, &self.items);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vakti_gelen_bir_kez_calar_ve_ertelenir() {
        let t = store::Temp::new("hatirlatici");
        let at = |h, m| NaiveDate::from_ymd_opt(2026, 12, 23).unwrap().and_hms_opt(h, m, 0).unwrap();
        let mut r = Reminders::load(&t.0);
        r.add(at(15, 0), "geç".into());
        r.add(at(14, 0), "erken".into());
        assert_eq!(r.next().unwrap().text, "erken");
        assert!(r.due(at(13, 59)).is_empty());
        // Program kapalıyken kaçan da açılışta çalar.
        let mut r = Reminders::load(&t.0);
        assert_eq!(r.due(at(14, 30)).len(), 1);
        assert!(r.due(at(14, 31)).is_empty());
        let id = r.items[0].id;
        r.snooze(id, at(14, 31));
        assert_eq!(r.due(at(14, 41))[0].text, "erken");
        r.remove(id);
        assert_eq!(Reminders::load(&t.0).items.len(), 1);
        assert!(r.on(at(0, 0).date()));
    }
}
