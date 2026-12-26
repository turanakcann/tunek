//! Windows'tan gelen canlı bilgiler. Yavaş olan her şey kendi iş
//! parçacığındadır ve adaya mesajla haber verir.

pub mod alerts;
pub mod audio;
pub mod caps;
pub mod clips;
pub mod details;
pub mod devices;
pub mod custom;
pub mod find;
pub mod icons;
pub mod links;
pub mod media;
pub mod mixer;
pub mod power;
pub mod reminders;
pub mod shelf;
pub mod tray_icons;
pub mod update;
pub mod web;
pub mod when;

use crate::dock::apps::{Id, Pin};
use crate::dock::art::{self, Shelf};
use crate::island::layout::Rect;
use crate::ui::painter::Painter;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Başka iş parçacıklarından pencereye mesaj yollar.
#[derive(Clone, Copy)]
pub struct Bell {
    hwnd: isize,
    msg: u32,
}

impl Bell {
    pub fn new(hwnd: HWND, msg: u32) -> Self {
        Self { hwnd: hwnd.0 as isize, msg }
    }

    pub fn ring(self, what: usize) {
        unsafe {
            let _ = PostMessageW(Some(HWND(self.hwnd as _)), self.msg, WPARAM(what), LPARAM(0));
        }
    }
}

/// Sekmelerin çizerken gördüğü her şey.
pub struct View<'a> {
    pub track: Option<&'a media::Track>,
    /// Zaman çubuğu sürüklenirken istenen yer.
    pub seek: Option<f32>,
    pub volume: Option<audio::Level>,
    pub mic: Option<audio::Level>,
    pub devices: &'a devices::State,
    /// Klavye adada; metin kutusu imleç gösterir.
    pub typing: bool,
    pub history: &'a clips::History,
    /// Pano geçmişi tutuluyor mu?
    pub recording: bool,
    pub shelf: &'a [String],
    pub icons: &'a icons::Icons,
    pub reminders: &'a reminders::Reminders,
    /// Tünek simgeleri; ayardan kapatılmışsa yoktur.
    pub art: Option<&'a Shelf>,
    /// Dock'a sabitlenenler.
    pub pins: &'a [Pin],
    /// Adanın üstünde sürüklenen dosya var.
    pub dropping: bool,
}

impl View<'_> {
    /// Uygulamanın Tünek simgesini çizer; yoksa `false`.
    pub fn own_icon(&self, p: &Painter, id: &Id, r: Rect) -> bool {
        self.art.is_some_and(|s| art::find(id).is_some_and(|a| s.draw(p, a, r).is_ok()))
    }
}
