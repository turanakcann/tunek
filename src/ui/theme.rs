//! Renkler ve yazı tipleri.
//!
//! Vurgu renkleri iki temada da aynı tondur ve iki zeminde de en az 3:1
//! kontrast verir (WCAG 1.4.11); testler bunu korur. Tonlar Radix Colors'tan
//! (MIT). Kehribar ayrıdır: açık zeminde seçilmediği için orada koyulaşır.
//!
//! Liquid Glass'ta zemin arkadaki pencereye göre değişir; aynı renklerin koyuda
//! açık, açıkta koyu tonu kullanılır (`glass_accent`).

use crate::config::{Accent, CLEAREST, Config, Glass, Theme};
use crate::winver;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::w;

const DARK_GLASS: u32 = 0x10161B;
const LIGHT_GLASS: u32 = 0xF7F6F3;
const DARK_INK: u32 = 0x10161B;
const LIGHT_INK: u32 = 0xFFFFFF;

pub const fn rgba(hex: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 255) as f32 / 255.0,
        g: ((hex >> 8) & 255) as f32 / 255.0,
        b: (hex & 255) as f32 / 255.0,
        a,
    }
}

pub fn accent(a: Accent, light: bool) -> u32 {
    match a {
        Accent::Amber if light => 0xB07208,
        Accent::Amber => 0xF2B84B,
        Accent::Blue => 0x0588F0,
        Accent::Green => 0x2B9A66,
        Accent::Purple => 0x8E4EC6,
        Accent::Orange => 0xEF5F00,
    }
}

/// Camın üstünde: arkada bembeyaz veya simsiyah bir pencere varken de 3:1.
fn glass_accent(a: Accent, light: bool) -> u32 {
    match (a, light) {
        (Accent::Amber, false) => 0xFFCA16,
        (Accent::Blue, false) => 0x70B8FF,
        (Accent::Green, false) => 0x3DD68C,
        (Accent::Purple, false) => 0xD19DFF,
        (Accent::Orange, false) => 0xFFA057,
        (Accent::Amber, true) => 0x874F00,
        (Accent::Blue, true) => 0x0A5DA6,
        (Accent::Green, true) => 0x1A6946,
        (Accent::Purple, true) => 0x7941AA,
        (Accent::Orange, true) => 0x9F3D00,
    }
}

/// Liquid Glass'ın en saydam ve en dolu hali. Alt sınır renk testinden gelir.
const LIQUID: (f32, f32) = (0.78, 0.96);
/// Camın üstünden vuran ışık.
pub const SHEEN: f32 = 0.04;

fn luminance(hex: u32) -> f32 {
    let f = |shift: u32| {
        let v = ((hex >> shift) & 255) as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
}

pub fn contrast(a: u32, b: u32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Bu rengin üstünde daha iyi okunan yazı rengi.
pub fn ink_on(color: u32) -> u32 {
    if contrast(color, DARK_INK) >= contrast(color, LIGHT_INK) { DARK_INK } else { LIGHT_INK }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub light: bool,
    /// Zemin, arkası bulanık cam mı?
    pub liquid: bool,
    pub glass: u32,
    pub glass_alpha: f32,
    pub text: D2D1_COLOR_F,
    pub muted: D2D1_COLOR_F,
    /// Boş çubuk ve kullanılamayan düğme.
    pub faint: D2D1_COLOR_F,
    pub accent: D2D1_COLOR_F,
    pub on_accent: D2D1_COLOR_F,
    pub card: D2D1_COLOR_F,
    /// Seçili yazının arkası.
    pub selection: D2D1_COLOR_F,
}

impl Palette {
    pub fn new(c: &Config) -> Self {
        Self::build(c, c.glass == Glass::Liquid && crate::render::glass::allowed())
    }

    pub fn build(c: &Config, liquid: bool) -> Self {
        let light = match c.theme {
            Theme::Dark => false,
            Theme::Light => true,
            Theme::System => windows_is_light(),
        };
        let a = if liquid { glass_accent(c.accent, light) } else { accent(c.accent, light) };
        let (glass, text) = if light { (LIGHT_GLASS, 0x1B2127) } else { (DARK_GLASS, 0xF5EFE2) };
        Self {
            light,
            liquid,
            glass,
            glass_alpha: if liquid {
                LIQUID.1 - (LIQUID.1 - LIQUID.0) * f32::from(c.liquid_clear) / f32::from(CLEAREST)
            } else {
                f32::from(c.opacity) / 100.0
            },
            text: rgba(text, 1.0),
            muted: rgba(text, if liquid { 0.86 } else if light { 0.72 } else { 0.62 }),
            faint: rgba(text, 0.3),
            accent: rgba(a, 1.0),
            selection: rgba(a, 0.4),
            on_accent: rgba(ink_on(a), 1.0),
            card: if light { rgba(0x000000, 0.06) } else { rgba(0xFFFFFF, 0.07) },
        }
    }

    /// Bir vurgu renginin bu görünümdeki tonu.
    pub fn tone(&self, a: Accent) -> u32 {
        if self.liquid { glass_accent(a, self.light) } else { accent(a, self.light) }
    }
}

fn windows_is_light() -> bool {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe {
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD, None, Some((&raw mut v).cast()), Some(&mut n),
        );
    }
    v == 1
}

pub fn text_font() -> &'static str {
    if winver::is_11() { "Segoe UI Variable Text" } else { "Segoe UI" }
}

pub fn icon_font() -> &'static str {
    if winver::is_11() { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_vurgu_iki_zeminde_de_secilir() {
        for &a in Accent::ALL {
            for (light, glass) in [(false, DARK_GLASS), (true, LIGHT_GLASS)] {
                let c = accent(a, light);
                assert!(contrast(c, glass) >= 3.0, "{a:?} açık={light}: {}", contrast(c, glass));
                assert!(contrast(c, ink_on(c)) >= 4.5, "{a:?} yazı: {}", contrast(c, ink_on(c)));
            }
        }
    }

    fn over(top: D2D1_COLOR_F, under: [f32; 3]) -> [f32; 3] {
        let mix = |t: f32, u: f32| t * top.a + u * (1.0 - top.a);
        [mix(top.r, under[0]), mix(top.g, under[1]), mix(top.b, under[2])]
    }

    fn hex(c: [f32; 3]) -> u32 {
        c.iter().fold(0, |h, v| h << 8 | (v * 255.0).round() as u32)
    }

    /// Camın arkasında olabilecek her uç renk; doygunlaşan zemin de bunların arasında kalır.
    #[test]
    fn camda_her_renk_en_kotu_zeminde_okunur() {
        for theme in [Theme::Dark, Theme::Light] {
            for &accent in Accent::ALL {
                let p = Palette::build(&Config { theme, accent, ..Config::default() }, true);
                let mut worst = [99.0f32; 3];
                for i in 0..125 {
                    let behind = [i / 25, i / 5 % 5, i % 5].map(|v| v as f32 / 4.0);
                    let glass = over(rgba(p.glass, p.glass_alpha), behind);
                    let lit = over(rgba(0xFFFFFF, SHEEN), glass);
                    for ground in [glass, lit, over(p.card, glass), over(p.card, lit)] {
                        for (w, c) in worst.iter_mut().zip([p.text, p.muted, p.accent]) {
                            *w = w.min(contrast(hex(over(c, ground)), hex(ground)));
                        }
                    }
                }
                println!("{:5} {:9} yazı {:.2} soluk {:.2} vurgu {:.2}", theme.key(), accent.key(), worst[0], worst[1], worst[2]);
                assert!(worst[0] >= 4.5 && worst[1] >= 4.5 && worst[2] >= 3.0, "{theme:?} {accent:?} {worst:?}");
                let a = p.tone(accent);
                assert!(contrast(a, ink_on(a)) >= 4.5, "{accent:?} düğme yazısı");
            }
        }
    }

    #[test]
    fn dort_ortak_renk_temayla_degismez() {
        for a in [Accent::Blue, Accent::Green, Accent::Purple, Accent::Orange] {
            assert_eq!(accent(a, false), accent(a, true));
        }
    }
}
