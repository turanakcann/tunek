//! Kaydırılan liste: hangi satırlar görünür, hangisi seçili.

use std::ops::Range;

#[derive(Default)]
pub struct List {
    pub at: usize,
    top: usize,
}

impl List {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Klavyeyle gezinme; seçili satır görünür kalır.
    pub fn step(&mut self, by: isize, len: usize, room: usize) {
        self.at = self.at.saturating_add_signed(by).min(len.saturating_sub(1));
        self.top = self.top.clamp((self.at + 1).saturating_sub(room), self.at);
    }

    pub fn wheel(&mut self, steps: f32, len: usize, room: usize) {
        self.top = self.top.saturating_add_signed(-steps.round() as isize).min(len.saturating_sub(room));
    }

    pub fn shown(&mut self, len: usize, room: usize) -> Range<usize> {
        self.at = self.at.min(len.saturating_sub(1));
        self.top = self.top.min(len.saturating_sub(room));
        self.top..(self.top + room).min(len)
    }
}

/// Boyları farklı satırların kaydırılması; satır satır kayar.
#[derive(Default)]
pub struct Flow {
    top: usize,
}

impl Flow {
    /// Görünen satırlar ve yukarıdan uzaklıkları.
    pub fn shown(&mut self, tall: &[f32], room: f32) -> Vec<(usize, f32)> {
        // Son satır görününce daha aşağı kaymaz.
        let mut left = room;
        let last = tall.iter().rposition(|h| { left -= h; left < 0.0 }).map_or(0, |i| i + 1);
        self.top = self.top.min(last);
        let mut y = 0.0;
        let mut out = Vec::new();
        for (i, h) in tall.iter().enumerate().skip(self.top) {
            if y + h > room {
                break;
            }
            out.push((i, y));
            y += h;
        }
        out
    }

    pub fn wheel(&mut self, steps: f32) {
        self.top = self.top.saturating_add_signed(-steps.round() as isize);
    }
}

#[cfg(test)]
mod tests {
    use super::{Flow, List};

    #[test]
    fn farkli_boylar_sona_kadar_kayar() {
        let (mut f, tall) = (Flow::default(), [30.0, 60.0, 60.0, 30.0, 60.0]);
        assert_eq!(f.shown(&tall, 100.0), [(0, 0.0), (1, 30.0)]);
        f.wheel(-1.0);
        assert_eq!(f.shown(&tall, 125.0), [(1, 0.0), (2, 60.0)]);
        f.wheel(-50.0);
        assert_eq!(f.shown(&tall, 100.0), [(3, 0.0), (4, 30.0)]);
        assert_eq!(f.shown(&tall, 999.0).len(), 5);
        assert!(f.shown(&[], 100.0).is_empty());
    }

    #[test]
    fn secili_satir_gorunur_kalir() {
        let mut l = List::default();
        l.step(-1, 10, 4);
        assert_eq!((l.at, l.shown(10, 4)), (0, 0..4));
        (0..5).for_each(|_| l.step(1, 10, 4));
        assert_eq!((l.at, l.shown(10, 4)), (5, 2..6));
        l.wheel(-99.0, 10, 4);
        assert_eq!(l.shown(10, 4), 6..10);
        assert_eq!(l.shown(2, 4), 0..2);
        assert_eq!(l.at, 1);
        assert_eq!(l.shown(0, 4), 0..0);
    }
}

