//! Sekmeler. Kapalı sekme hiçbir şey tüketmez: ne istediğini `Panel` söyler,
//! `App` da yalnızca o sekme açıkken sağlar.

pub mod alerts;
pub mod calendar;
pub mod clipboard;
pub mod clock;
pub mod controls;
pub mod custom;
pub mod links;
pub mod menu;
pub mod music;
pub mod notes;
pub mod power;
pub mod search;
pub mod shelf;
pub mod sound;
pub mod today;

use crate::action::Action;
use crate::dock::apps::Pin;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::clips::Clips;
use crate::services::custom as specs;
use crate::services::reminders::Reminders;
use crate::services::shelf::Shelf;
use crate::services::{Bell, View};
use crate::ui::field::Key;
use crate::ui::painter::{Align, Painter};
use crate::ui::textbox::TextBox;
use std::path::Path;
use windows::core::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelId {
    Today,
    Music,
    Search,
    Clipboard,
    Shelf,
    Notes,
    Calendar,
    Controls,
    /// `data\sekmeler` içindeki dosya: "ozel:dosya-adi".
    Custom(&'static str),
}

impl PanelId {
    pub const BUILTIN: [Self; 8] = [
        Self::Today, Self::Music, Self::Search, Self::Clipboard, Self::Shelf, Self::Notes, Self::Calendar, Self::Controls,
    ];

    pub fn all() -> Vec<Self> {
        Self::BUILTIN.into_iter().chain(specs::all().iter().map(|s| Self::Custom(s.key))).collect()
    }

    /// Ayar dosyasındaki adı.
    pub fn key(self) -> &'static str {
        match self {
            Self::Today => "bugun",
            Self::Music => "muzik",
            Self::Search => "arama",
            Self::Clipboard => "pano",
            Self::Shelf => "raf",
            Self::Notes => "notlar",
            Self::Calendar => "takvim",
            Self::Controls => "kontroller",
            Self::Custom(k) => k,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::all().into_iter().find(|i| i.key() == key)
    }

    pub fn glyph(self) -> char {
        match self {
            Self::Today => '\u{E80F}',
            Self::Music => '\u{E8D6}',
            Self::Search => '\u{E721}',
            Self::Clipboard => '\u{E77F}',
            Self::Shelf => '\u{E838}',
            Self::Notes => '\u{E70B}',
            Self::Calendar => '\u{E787}',
            Self::Controls => '\u{E9E9}',
            Self::Custom(k) => specs::get(k).map_or('\u{E71D}', |s| s.glyph),
        }
    }

    /// Listeli sekmeler adayı uzatır.
    pub fn tall(self) -> bool {
        match self {
            Self::Search | Self::Clipboard | Self::Notes | Self::Calendar => true,
            Self::Custom(k) => custom::tall(k),
            _ => false,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Today => t("Bugün", "Today"),
            Self::Music => t("Müzik", "Music"),
            Self::Search => t("Arama", "Search"),
            Self::Clipboard => t("Pano", "Clipboard"),
            Self::Shelf => t("Dosya rafı", "File shelf"),
            Self::Notes => t("Notlar", "Notes"),
            Self::Calendar => t("Takvim", "Calendar"),
            Self::Controls => t("Kontroller", "Controls"),
            Self::Custom(k) => specs::get(k).map_or(k, |s| s.name),
        }
    }
}

/// Sekmenin içinde tıklanan yer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Row(u64),
    Pin(u64),
    Remove(u64),
    Button(u8),
}

/// Sekmenin kendi yapamadığı işler.
#[derive(Clone)]
pub enum Effect {
    /// Dosya, adres veya uygulama; ikincisi parametreleri.
    Open(String, String),
    Admin(String, String),
    /// Dosyayı klasöründe gösterir.
    Show(String),
    Copy(String),
    /// Dock'a sabitler veya çıkarır.
    Pin(Pin),
    /// Adayı kapat.
    Close,
    /// Dock menüsünde seçilen satır.
    Menu(usize),
}

pub struct Env<'a> {
    /// Arkadaki işler bitince çalınır; sekme yeniden çizilir.
    pub bell: Bell,
    pub clips: &'a Clips,
    /// Verilerin klasörü.
    pub dir: &'a Path,
}

pub struct Ctx<'a> {
    pub clips: &'a Clips,
    pub shelf: &'a mut Shelf,
    pub reminders: &'a mut Reminders,
    pub out: Vec<Effect>,
}

pub trait Panel {
    /// `area`: sekme satırının altında kalan yer.
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()>;
    /// Açıkken kendiliğinden ne sıklıkla yeniden çizilsin?
    fn every_ms(&self, _: &View) -> Option<u32> {
        None
    }
    /// Parlaklık ve radyolar okunsun mu? Yalnızca sekme açıkken okunur.
    fn needs_devices(&self) -> bool {
        false
    }
    /// Ada açıldı ve bu sekme görünüyor.
    fn open(&mut self, _: &Env) {}
    /// Ada kapandı veya başka sekmeye geçildi; kaydedilecek varsa kaydet.
    fn close(&mut self, _: &mut Ctx) {}
    fn act(&mut self, _: Act, _: &mut Ctx) {}
    /// İçeriğe göre değişen boy; dock'un üstündeki pencere buna uyar.
    fn size(&mut self) -> Option<(f32, f32)> {
        None
    }
    /// İmlecin altındaki yer; `true`: yeniden çiz.
    fn hover(&mut self, _: Option<Act>) -> bool {
        false
    }
    /// Sekmenin kendi çubuğu çekildi (0-1).
    fn slide(&mut self, _: u64, _: f32) {}
    /// Metin kutusundan önce sorulur; `true`: tuş kullanıldı.
    fn key(&mut self, _: Key, _: &mut Ctx) -> bool {
        false
    }
    /// Yazılan metin kutusu.
    fn text(&mut self) -> Option<&mut TextBox> {
        None
    }
    /// Birden çok kutu varsa tıklanana geçer.
    fn focus(&mut self, _: u8) {}
    fn edited(&mut self, _: &mut Ctx) {}
    /// `x`: imlecin sekme içindeki yeri.
    fn wheel(&mut self, _: f32, _x: f32) {}
    /// Bu yerden dışarı sürüklenecek dosyalar.
    fn drag(&self, _: Act, _: &[String]) -> Vec<String> {
        Vec::new()
    }
}

/// Dock panellerinin başlığı ve sağında ayar düğmesi.
fn header(p: &Painter, area: Rect, name: &str, settings: Act) -> Result<()> {
    p.text(name, Rect::new(18.0, 10.0, area.w - 70.0, 32.0), 15.0, true, Align::Left, p.pal.text)?;
    let gear = Rect::new(area.w - 44.0, 10.0, 32.0, 32.0);
    p.icon('\u{E713}', gear, 15.0, p.pal.muted)?;
    p.hit(gear, Action::Panel(settings));
    Ok(())
}

pub fn make(id: PanelId) -> Box<dyn Panel> {
    match id {
        PanelId::Today => Box::new(today::Today::default()),
        PanelId::Music => Box::new(music::Music),
        PanelId::Controls => Box::new(controls::Controls),
        PanelId::Search => Box::new(search::Search::new()),
        PanelId::Clipboard => Box::new(clipboard::Clipboard::new()),
        PanelId::Shelf => Box::new(shelf::ShelfPanel::default()),
        PanelId::Notes => Box::new(notes::Notes::new()),
        PanelId::Custom(k) => Box::new(custom::Custom::new(k)),
        PanelId::Calendar => Box::new(calendar::Calendar::new()),
    }
}
