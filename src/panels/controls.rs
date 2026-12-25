//! "Kontroller" sekmesi: ses, mikrofon, parlaklık, Wi-Fi ve Bluetooth.

use super::Panel;
use crate::action::{Action, Slider};
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::View;
use crate::services::devices::RadioId;
use crate::ui::painter::{Align, Painter};
use crate::ui::widgets;
use windows::core::Result;

pub struct Controls;

const ROW: f32 = 46.0;

pub fn speaker(value: f32, muted: bool) -> char {
    match value {
        _ if muted => '\u{E74F}',
        v if v <= 0.0 => '\u{E992}',
        v if v < 0.34 => '\u{E993}',
        v if v < 0.67 => '\u{E994}',
        _ => '\u{E995}',
    }
}

pub fn microphone(muted: bool) -> char {
    if muted { '\u{F781}' } else { '\u{E720}' }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Row {
    Normal,
    Muted,
    /// Monitör komutu alıp uygulamadı; çubuk gerçek değere döndü.
    Locked,
}

pub fn sound(muted: bool) -> Row {
    if muted { Row::Muted } else { Row::Normal }
}

/// Simge, çubuk ve yüzde. Sessizdeyken çubuk soluktur ama yine çekilebilir.
pub fn row(p: &Painter, r: Rect, glyph: char, mute: Option<Action>, value: Option<f32>, state: Row, id: Slider) -> Result<()> {
    let c = p.pal;
    let off = state == Row::Muted;
    let icon = Rect::new(r.x, r.y + 4.0, 38.0, 38.0);
    if let Some(a) = mute.filter(|_| value.is_some()) {
        p.fill(icon, 19.0, if off { c.accent } else { c.card })?;
        p.hit(icon, a);
    }
    p.icon(glyph, icon, 16.0, if off { c.on_accent } else { c.text })?;
    let line = Rect::new(r.x + 54.0, r.y + 8.0, r.w - 54.0 - 56.0, 30.0);
    let Some(v) = value else {
        return p.text(t("Aygıt yok", "No device"), line, 13.0, false, Align::Left, c.muted);
    };
    widgets::slider(p, line, v, Some(id))?;
    if state == Row::Locked {
        return p.text(t("kilitli", "locked"), Rect::new(line.x + line.w + 8.0, r.y, 48.0, ROW), 12.0, false, Align::Right, c.muted);
    }
    let n = (v * 100.0).round() as u32;
    p.text(&n.to_string(), Rect::new(line.x + line.w + 12.0, r.y, 40.0, ROW), 14.0, true, Align::Right, if off { c.muted } else { c.text })
}

impl Panel for Controls {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let c = p.pal;
        let d = v.devices;
        // İki monitörden fazlası sığmaz; ilk ikisi gösterilir.
        let screens = &d.screens[..d.screens.len().min(2)];
        let rows = 2 + screens.len().max(1);
        let left = Rect::new(28.0, area.y + (area.h - 12.0 - rows as f32 * ROW) / 2.0, 384.0, ROW);
        let at = |i: usize| Rect::new(left.x, left.y + i as f32 * ROW, left.w, ROW);

        let (value, muted) = v.volume.map_or((None, false), |l| (Some(l.value), l.muted));
        row(p, at(0), speaker(value.unwrap_or(0.0), muted), Some(Action::Mute(false)), value, sound(muted), Slider::Volume)?;
        let (value, muted) = v.mic.map_or((None, false), |l| (Some(l.value), l.muted));
        row(p, at(1), microphone(muted), Some(Action::Mute(true)), value, sound(muted), Slider::Mic)?;
        for (i, s) in screens.iter().enumerate() {
            let state = if d.locked.get(i) == Some(&true) { Row::Locked } else { Row::Normal };
            row(p, at(2 + i), '\u{E706}', None, Some(*s), state, Slider::Brightness(i))?;
        }
        if screens.is_empty() {
            let r = at(2);
            p.icon('\u{E706}', Rect::new(r.x, r.y + 4.0, 38.0, 38.0), 16.0, c.muted)?;
            let s = if d.ready { t("Bu ekranın parlaklığı buradan değişmiyor", "This screen's brightness can't be set here") } else { t("Ekranlar soruluyor…", "Asking the screens…") };
            p.text(s, Rect::new(r.x + 54.0, r.y, r.w - 54.0, r.h), 13.0, false, Align::Left, c.muted)?;
        }

        for (i, (id, glyph, name, on)) in [
            (RadioId::Wifi, '\u{E701}', "Wi-Fi", d.wifi),
            (RadioId::Bluetooth, '\u{E702}', "Bluetooth", d.bluetooth),
        ].into_iter().enumerate() {
            let r = Rect::new(area.w - 28.0 - 160.0, area.y + 14.0 + i as f32 * 84.0, 160.0, 74.0);
            let lit = on == Some(true);
            let (ink, small) = if lit { (c.on_accent, c.on_accent) } else if on.is_some() { (c.text, c.muted) } else { (c.faint, c.faint) };
            p.fill(r, 16.0, if lit { c.accent } else { c.card })?;
            p.icon(glyph, Rect::new(r.x + 14.0, r.y, 28.0, r.h), 20.0, ink)?;
            p.text(name, Rect::new(r.x + 54.0, r.y + 14.0, r.w - 60.0, 24.0), 14.0, true, Align::Left, ink)?;
            let state = match on {
                Some(true) => t("Açık", "On"),
                Some(false) => t("Kapalı", "Off"),
                None if d.ready => t("Yok", "None"),
                None => "…",
            };
            p.text(state, Rect::new(r.x + 54.0, r.y + 36.0, r.w - 60.0, 20.0), 12.0, false, Align::Left, small)?;
            if let Some(now) = on {
                p.hit(r, Action::Radio(id, !now));
            }
        }
        Ok(())
    }

    fn needs_devices(&self) -> bool {
        true
    }
}
