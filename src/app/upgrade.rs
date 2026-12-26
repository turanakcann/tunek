//! Güncellemeyi yürüten taraf: ne zaman bakılacağı, haber verme ve kurma.

use super::*;
use crate::config::Update;
use crate::services::update::{State, Why};
use crate::setup;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

/// Açılışın yoğun anı geçsin.
const FIRST_MS: u32 = if option_env!("TUNEK_DENEME_ADRES").is_some() { 2_000 } else { 45_000 };
const DAY_MS: u32 = 24 * 60 * 60 * 1000;
/// Bağlantı yoksa bir gün beklenmez.
const RETRY_MS: u32 = 60 * 60 * 1000;
const LOOK_IDLE_MS: u32 = if option_env!("TUNEK_DENEME_ADRES").is_some() { 500 } else { 30_000 };
const IDLE_MS: u32 = if option_env!("TUNEK_DENEME_ADRES").is_some() { 0 } else { 5 * 60 * 1000 };

/// Klavye ve fareye son dokunuştan bu yana.
fn idle_ms() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if !GetLastInputInfo(&mut i).as_bool() {
            return 0;
        }
        (GetTickCount64() as u32).wrapping_sub(i.dwTime)
    }
}

impl App {
    pub(super) fn begin_updates(&mut self) {
        match self.updater.outcome() {
            Some(true) => {
                let title = format!("{} {}", t("Tünek güncellendi:", "Tünek updated:"), crate::services::update::CURRENT);
                self.tell_update(&title, t("Ayarların ve notların yerinde.", "Your settings and notes are kept."));
            }
            Some(false) => self.tell_update(
                t("Güncelleme kurulamadı", "The update did not install"),
                t("Eski sürüm çalışıyor. Yeniden denemek için tıkla.", "The current version keeps running. Click to try again."),
            ),
            None => {}
        }
        self.timer(TIMER_UPDATE, FIRST_MS);
    }

    fn tell_update(&mut self, title: &str, text: &str) {
        self.told_update = true;
        tray::say(self.hwnd, title, text);
    }

    pub(super) fn check_updates(&mut self) {
        self.updater.sweep();
        self.timer(TIMER_UPDATE, DAY_MS);
        // İnmiş bir sürüm kurulmayı bekliyorsa önce o biter.
        if self.config.update != Update::Off && !matches!(self.updater.state, State::Ready(..)) {
            self.updater.check();
            self.draw_settings();
        }
    }

    pub(super) fn open_updates(&mut self) {
        self.open_settings();
        self.act(Action::Page(settings::UPDATE));
    }

    pub(super) fn update_pressed(&mut self) {
        match self.updater.state.clone() {
            State::Found(o) | State::Failed(_, Some(o)) => {
                if setup::installed() {
                    self.updater.now = true;
                    self.updater.load(o);
                } else {
                    shell::open(&o.page(), "", Bell::new(self.hwnd, WM_FAILED));
                }
            }
            State::Ready(..) => self.updater.install(),
            _ => self.updater.check(),
        }
        self.draw_settings();
    }

    /// Arkadaki iş ilerledi veya bitti.
    pub(super) fn update_moved(&mut self) {
        if !self.updater.poll() {
            return;
        }
        match self.updater.state.clone() {
            State::Found(o) => {
                let auto = self.config.update == Update::Auto && setup::installed();
                if auto && !self.updater.tried(&o.version) {
                    self.updater.load(o);
                } else {
                    let seen = self.settings.as_ref().is_some_and(|w| w.page == settings::UPDATE);
                    if self.updater.first_told(&o.version) && !seen {
                        let title = format!("Tünek {} {}", o.version, t("hazır", "is available"));
                        self.tell_update(&title, t("Yenilikleri görmek ve kurmak için tıkla.", "Click to see what is new and install it."));
                    }
                }
            }
            State::Ready(..) if self.updater.now => self.updater.install(),
            State::Ready(..) => self.timer(TIMER_IDLE, LOOK_IDLE_MS),
            State::Failed(why, _) => {
                self.updater.now = false;
                self.updater.gave_up();
                if why == Why::Offline {
                    self.timer(TIMER_UPDATE, RETRY_MS);
                }
            }
            _ => {}
        }
        self.draw_settings();
    }

    /// Kendiliğinden kurulum: kimse bilgisayarı kullanmazken, film veya oyun yokken.
    pub(super) fn install_if_idle(&mut self) {
        let ready = matches!(self.updater.state, State::Ready(..)) && self.config.update == Update::Auto;
        if !ready {
            return self.stop(TIMER_IDLE);
        }
        if idle_ms() >= IDLE_MS && self.island.mode() != Mode::Hidden && self.tour.is_none() {
            self.stop(TIMER_IDLE);
            self.updater.install();
            self.draw_settings();
        }
    }
}
