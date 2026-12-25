//! Adanın durum makinesi: ne zaman gizli, ince, kapalı veya açık. Pencereye
//! dokunmaz; zamanı dışarıdan alır, böylece beklemeden test edilir.

/// İmleç üstünden geçip giderken ada açılmasın diye.
pub const OPEN_DELAY_MS: u64 = 110;
/// Büyütülmüş pencerede ada tarayıcı sekmelerinin üstündedir; daha çok bekler.
pub const OPEN_DELAY_SLIM_MS: u64 = 260;
/// İmleç bir an dışarı kayınca ada hemen kapanmasın diye.
pub const CLOSE_DELAY_MS: u64 = 320;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Hidden,
    Slim,
    Closed,
    Open,
}

/// Adanın ekranındaki en üst pencerenin durumu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cover {
    #[default]
    None,
    Maximized,
    Fullscreen,
}

#[derive(Debug, Default)]
pub struct Island {
    cover: Cover,
    hover: bool,
    open: bool,
    paused: bool,
    /// Yalnızca tıklama açar; imleç gidince yine kapanır.
    pub open_on_click: bool,
    /// Klavye adada veya üstünde dosya sürükleniyor: imleç gitse de kapanmaz.
    held: bool,
    /// Bekleyen açılma veya kapanmanın zamanı.
    due: Option<u64>,
}

impl Island {
    pub fn mode(&self) -> Mode {
        match (self.paused, self.cover, self.open) {
            (true, _, _) | (_, Cover::Fullscreen, _) => Mode::Hidden,
            (_, _, true) => Mode::Open,
            (_, Cover::Maximized, _) => Mode::Slim,
            _ => Mode::Closed,
        }
    }

    pub fn set_cover(&mut self, cover: Cover) {
        self.cover = cover;
        if cover == Cover::Fullscreen {
            self.shut();
        }
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.shut();
    }

    pub fn pointer(&mut self, inside: bool, now: u64) {
        if self.mode() == Mode::Hidden || self.hover == inside {
            return;
        }
        self.hover = inside;
        let open_delay = match self.cover {
            Cover::Maximized => OPEN_DELAY_SLIM_MS,
            _ => OPEN_DELAY_MS,
        };
        self.due = match (inside, self.open) {
            (true, false) if !self.open_on_click => Some(now + open_delay),
            (false, true) if !self.held => Some(now + CLOSE_DELAY_MS),
            _ => None,
        };
    }

    /// Tıklama beklemeden açar.
    pub fn click(&mut self) {
        if self.mode() != Mode::Hidden {
            self.hover = true;
            self.open = true;
            self.due = None;
        }
    }

    /// İmleç üstünde olmadan açar (kısayol, dosya sürükleme).
    pub fn summon(&mut self) {
        if self.mode() != Mode::Hidden {
            self.open = true;
            self.due = None;
        }
    }

    pub fn hold(&mut self, on: bool, now: u64) {
        self.held = on;
        if !on && self.open && !self.hover {
            self.due = Some(now + CLOSE_DELAY_MS);
        } else if on {
            self.due = None;
        }
    }

    /// Hemen kapatır; imleç üstündeyse çıkıp dönene kadar yeniden açılmaz.
    pub fn close(&mut self) {
        self.open = false;
        self.held = false;
        self.due = None;
    }

    /// Bekleyen iş varsa ne kadar kaldığı; yoksa zamanlayıcı gerekmez.
    pub fn wait(&self, now: u64) -> Option<u64> {
        self.due.map(|d| d.saturating_sub(now))
    }

    pub fn tick(&mut self, now: u64) {
        if self.due.is_some_and(|d| now >= d) {
            self.due = None;
            self.open = self.hover || self.held;
        }
    }

    fn shut(&mut self) {
        self.open = false;
        self.hover = false;
        self.held = false;
        self.due = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imlec_yeterince_durunca_acilir() {
        let mut i = Island::default();
        i.pointer(true, 0);
        i.tick(OPEN_DELAY_MS - 1);
        assert_eq!(i.mode(), Mode::Closed);
        i.tick(OPEN_DELAY_MS);
        assert_eq!(i.mode(), Mode::Open);
        assert_eq!(i.wait(500), None);
    }

    #[test]
    fn ustunden_gecen_imlec_acmaz() {
        let mut i = Island::default();
        i.pointer(true, 0);
        i.pointer(false, 50);
        i.tick(1000);
        assert_eq!(i.mode(), Mode::Closed);
    }

    #[test]
    fn hemen_geri_gelen_imlec_acik_tutar() {
        let mut i = Island::default();
        i.click();
        i.pointer(false, 0);
        i.pointer(true, CLOSE_DELAY_MS - 1);
        i.tick(5000);
        assert_eq!(i.mode(), Mode::Open);
        i.pointer(false, 6000);
        i.tick(6000 + CLOSE_DELAY_MS);
        assert_eq!(i.mode(), Mode::Closed);
    }

    #[test]
    fn tam_ekran_acik_adayi_da_gizler_ve_sonra_kapali_doner() {
        let mut i = Island::default();
        i.click();
        i.set_cover(Cover::Fullscreen);
        assert_eq!(i.mode(), Mode::Hidden);
        i.pointer(true, 0);
        i.click();
        i.tick(9999);
        assert_eq!(i.mode(), Mode::Hidden);
        i.set_cover(Cover::None);
        assert_eq!(i.mode(), Mode::Closed);
    }

    #[test]
    fn buyutulmus_pencerede_incelir_ama_yine_acilir() {
        let mut i = Island::default();
        i.set_cover(Cover::Maximized);
        assert_eq!(i.mode(), Mode::Slim);
        i.pointer(true, 0);
        i.tick(OPEN_DELAY_MS);
        assert_eq!(i.mode(), Mode::Slim);
        i.tick(OPEN_DELAY_SLIM_MS);
        assert_eq!(i.mode(), Mode::Open);
    }

    #[test]
    fn tikla_ac_secilince_imlec_acmaz() {
        let mut i = Island { open_on_click: true, ..Island::default() };
        i.pointer(true, 0);
        i.tick(9999);
        assert_eq!(i.mode(), Mode::Closed);
        i.click();
        i.pointer(false, 10_000);
        i.tick(10_000 + CLOSE_DELAY_MS);
        assert_eq!(i.mode(), Mode::Closed);
    }

    #[test]
    fn yazarken_imlec_gitse_de_acik_kalir() {
        let mut i = Island::default();
        i.summon();
        i.hold(true, 0);
        i.pointer(true, 10);
        i.pointer(false, 20);
        i.tick(9999);
        assert_eq!(i.mode(), Mode::Open);
        i.hold(false, 10_000);
        i.tick(10_000 + CLOSE_DELAY_MS);
        assert_eq!(i.mode(), Mode::Closed);
    }

    #[test]
    fn kapatilan_ada_imlec_ustundeyken_geri_acilmaz() {
        let mut i = Island::default();
        i.pointer(true, 0);
        i.tick(OPEN_DELAY_MS);
        i.close();
        i.pointer(true, 500);
        i.tick(9999);
        assert_eq!(i.mode(), Mode::Closed);
    }

    #[test]
    fn duraklatilinca_gizlenir() {
        let mut i = Island::default();
        i.set_paused(true);
        assert_eq!(i.mode(), Mode::Hidden);
        i.set_paused(false);
        assert_eq!(i.mode(), Mode::Closed);
    }
}
