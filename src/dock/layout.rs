//! Dock'un ölçüleri: görev çubuğunun küçüğü. Çubuk Windows'unki kadar ince,
//! ama yalnızca içindekiler kadar geniştir.
//! Yerler soldan sağa dizilir.

use crate::island::layout::Rect;

/// Görünen çubuğun boyu, altındaki boşluk ve yanındaki pay.
pub const BAR_H: f32 = 40.0;
pub const FOOT: f32 = 4.0;
pub const H: f32 = BAR_H + FOOT;
const PAD: f32 = 6.0;
const ITEM: f32 = 38.0;
const SMALL: f32 = 28.0;
const CLOCK: f32 = 64.0;
const LINE: f32 = 9.0;
const LANG: f32 = 38.0;
/// Masaüstünü gösteren ince uç.
const EDGE: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Start,
    Search,
    /// Açık pencerelerin genel görünümü.
    Tasks,
    App(usize),
    /// Başka programların simgeleri.
    Tray,
    Lang,
    Net,
    Sound,
    Battery,
    Clock,
    Notes,
    Desktop,
}

fn width(s: Spot) -> f32 {
    match s {
        Spot::Start | Spot::Search | Spot::Tasks | Spot::App(_) => ITEM,
        Spot::Clock => CLOCK,
        Spot::Lang => LANG,
        Spot::Desktop => EDGE,
        _ => SMALL,
    }
}

pub struct Plan {
    pub width: f32,
    pub spots: Vec<(Spot, Rect)>,
    /// Ayırıcı çizgilerin yeri.
    pub lines: Vec<f32>,
}

/// Sığmayınca simgeler daralır, daha da çoksa sondakiler gösterilmez.
pub fn plan(left: &[Spot], apps: usize, right: &[Spot], most: f32) -> Plan {
    let gaps = f32::from(u8::from(apps > 0) + u8::from(!right.is_empty()));
    let fixed = 2.0 * PAD + left.iter().chain(right).map(|s| width(*s)).sum::<f32>() + LINE * gaps;
    let step = if apps == 0 { ITEM } else { ((most - fixed) / apps as f32).clamp(30.0, ITEM) };
    let apps = apps.min(((most - fixed) / step).max(0.0) as usize);

    let (mut spots, mut lines, mut x) = (Vec::new(), Vec::new(), PAD);
    let mut put = |spot: Spot, w: f32, x: &mut f32| {
        spots.push((spot, Rect::new(*x, 0.0, w, BAR_H)));
        *x += w;
    };
    let mut line = |x: &mut f32| {
        lines.push(*x + LINE / 2.0);
        *x += LINE;
    };
    left.iter().for_each(|s| put(*s, width(*s), &mut x));
    if apps > 0 {
        line(&mut x);
        (0..apps).for_each(|i| put(Spot::App(i), step, &mut x));
    }
    if !right.is_empty() {
        line(&mut x);
        right.iter().for_each(|s| put(*s, width(*s), &mut x));
    }
    Plan { width: x + PAD, spots, lines }
}

pub fn at(spots: &[(Spot, Rect)], x: f32, y: f32) -> Option<(Spot, Rect)> {
    spots.iter().find(|(_, r)| r.contains(x, y)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yerler_ust_uste_binmez_ve_sigar() {
        let all = [Spot::Tray, Spot::Lang, Spot::Net, Spot::Sound, Spot::Battery, Spot::Clock, Spot::Notes, Spot::Desktop];
        for apps in [0, 1, 8, 25, 200] {
            for right in [&all[..], &all[..1], &[]] {
                let p = plan(&[Spot::Start, Spot::Tasks], apps, right, 1400.0);
                assert!(p.width <= 1400.5, "{apps}: {}", p.width);
                for w in p.spots.windows(2) {
                    assert!(w[0].1.x + w[0].1.w <= w[1].1.x + 0.01);
                }
                assert!(right.iter().all(|r| p.spots.iter().any(|(s, _)| s == r)));
                let last = p.spots.last().unwrap().1;
                assert!(last.x + last.w <= p.width);
            }
        }
        assert_eq!(plan(&[Spot::Start], 5, &all, 1400.0).spots.iter().filter(|(s, _)| matches!(s, Spot::App(_))).count(), 5);
    }
}
