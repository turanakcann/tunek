//! Adanın ölçüleri. Hepsi DIP; ekran ölçeği yalnızca `px` ile uygulanır.

use super::state::Mode;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    /// Her kenardan `d` kadar küçülmüş hali.
    pub fn inset(&self, d: f32) -> Self {
        Self::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// Pencerenin tamamı: açık hali ve yayın taşma payı.
pub const WINDOW_W: f32 = 700.0;
pub const WINDOW_H: f32 = 440.0;

pub const OPEN: (f32, f32) = (640.0, 262.0);
/// Listeli sekmelerde açık adanın boyu.
pub const TALL_H: f32 = 400.0;
pub const CLOSED_H: f32 = 30.0;
pub const CLOSED_W: f32 = 132.0;
/// Parça veya bildirim gösterirken.
pub const CLOSED_WIDE: f32 = 300.0;
pub const SLIM: (f32, f32) = (132.0, 5.0);

/// Ekranda görünen: durum ve kapalıyken geniş mi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub mode: Mode,
    pub wide: bool,
    /// Açıkken uzun mu.
    pub tall: bool,
}

/// Görünen şeklin boyutu.
pub fn size(f: Face) -> (f32, f32) {
    match f.mode {
        Mode::Open => (OPEN.0, if f.tall { TALL_H } else { OPEN.1 }),
        Mode::Closed => (if f.wide { CLOSED_WIDE } else { CLOSED_W }, CLOSED_H),
        Mode::Slim => SLIM,
        Mode::Hidden => (CLOSED_W, 0.0),
    }
}

pub fn radius(mode: Mode) -> f32 {
    match mode {
        Mode::Open => 28.0,
        Mode::Closed => 14.0,
        Mode::Slim | Mode::Hidden => 2.5,
    }
}

/// Pencere içinde şeklin yeri: üst kenara asılı ve ortada.
pub fn shape(f: Face) -> Rect {
    let (w, h) = size(f);
    Rect::new((WINDOW_W - w) / 2.0, 0.0, w, h)
}

const TAB_H: f32 = 32.0;
const TAB_W: f32 = 40.0;
const TAB_GAP: f32 = 6.0;
const TAB_TOP: f32 = 12.0;
/// Seçili sekme adını da gösterir, o yüzden geniştir.
const TAB_SELECTED_W: f32 = 148.0;

/// Sekmelere kalan genişlik: iki yanda ayar düğmesi kadar boşluk.
const TABS_W: f32 = 512.0;

/// Sekme satırının altı.
pub const fn content(tall: bool) -> Rect {
    Rect::new(0.0, 56.0, OPEN.0, if tall { TALL_H } else { OPEN.1 } - 56.0)
}
/// Ayarlar düğmesi.
pub const GEAR: Rect = Rect::new(OPEN.0 - 56.0, TAB_TOP, 32.0, TAB_H);

/// Sekme düğmelerinin yeri, şeklin sol üstüne göre.
pub fn tabs(count: usize, selected: usize) -> Vec<Rect> {
    let others = count.saturating_sub(1) as f32;
    // Çok sekme olunca aralar daralır; ayar düğmesine değmez.
    let step = (TAB_W + TAB_GAP).min((TABS_W - TAB_SELECTED_W) / others.max(1.0));
    let total = TAB_SELECTED_W + others * step;
    let mut x = (OPEN.0 - total) / 2.0;
    (0..count)
        .map(|i| {
            let w = if i == selected { TAB_SELECTED_W } else { step - TAB_GAP };
            let r = Rect::new(x, TAB_TOP, w, TAB_H);
            x += w + TAB_GAP;
            r
        })
        .collect()
}

pub fn px(dip: f32, scale: f32) -> i32 {
    (dip * scale).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_sekil_ortada_ve_pencerenin_icinde() {
        for m in [Mode::Hidden, Mode::Slim, Mode::Closed, Mode::Open] {
            for wide in [false, true] {
                let r = shape(Face { mode: m, wide, tall: wide });
                assert_eq!(r.x * 2.0 + r.w, WINDOW_W);
                assert!(r.x >= 0.0 && r.h <= WINDOW_H);
            }
        }
    }

    #[test]
    fn sekmeler_ust_uste_binmez_ve_sigar() {
        for n in 1..=crate::panels::PanelId::BUILTIN.len() + crate::services::custom::LIMIT {
            for s in 0..n {
                let t = tabs(n, s);
                assert!(t.windows(2).all(|p| p[0].x + p[0].w <= p[1].x));
                assert!(t[0].x >= 12.0);
                assert!(t[n - 1].x + t[n - 1].w <= GEAR.x);
            }
        }
    }

    #[test]
    fn olcek_yuvarlanir() {
        assert_eq!(px(5.0, 1.5), 8);
        assert_eq!(px(30.0, 1.25), 38);
    }
}
