//! Kapalı ada: saat, çalan parça veya kısa bir bildirim.

use super::painter::{Align, Painter};
use crate::island::layout::{CLOSED_H, CLOSED_WIDE, CLOSED_W, Rect};
use crate::panels::today::clock;
use crate::services::media::Track;
use chrono::NaiveDateTime;
use windows::core::Result;

/// Ses, parlaklık, mikrofon veya Caps Lock değişince görünen.
#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    pub glyph: char,
    pub text: String,
    /// Doluysa yazının yerine çubuk.
    pub level: Option<f32>,
}

/// Yüzey hep geniş boydadır; dar hali ortasına çizilir.
pub fn draw(p: &Painter, at: NaiveDateTime, track: Option<&Track>, popup: Option<&Popup>) -> Result<()> {
    let c = p.pal;
    let h = CLOSED_H - 1.0;
    if let Some(o) = popup {
        p.icon(o.glyph, Rect::new(12.0, 0.0, 24.0, h), 14.0, c.accent)?;
        let Some(level) = o.level else {
            return p.text(&o.text, Rect::new(36.0, 0.0, CLOSED_WIDE - 72.0, h), 13.0, true, Align::Center, c.text);
        };
        let line = Rect::new(46.0, h / 2.0 - 2.0, CLOSED_WIDE - 46.0 - 56.0, 4.0);
        p.fill(line, 2.0, c.faint)?;
        p.fill(Rect::new(line.x, line.y, (line.w * level).max(4.0), 4.0), 2.0, c.accent)?;
        return p.text(&o.text, Rect::new(CLOSED_WIDE - 52.0, 0.0, 38.0, h), 13.0, true, Align::Right, c.text);
    }
    if let Some(t) = track {
        let cover = Rect::new(12.0, 5.0, 20.0, 20.0);
        match &t.cover {
            Some(i) => p.image(i, cover, 5.0)?,
            None => p.icon('\u{E8D6}', cover, 13.0, c.accent)?,
        }
        p.text(&t.title, Rect::new(42.0, 0.0, CLOSED_WIDE - 42.0 - 66.0, h), 13.0, false, Align::Left, c.text)?;
        return p.text(&clock(at), Rect::new(CLOSED_WIDE - 62.0, 0.0, 48.0, h), 13.0, true, Align::Right, c.muted);
    }
    let x = (CLOSED_WIDE - CLOSED_W) / 2.0;
    p.fill(Rect::new(x + 25.0, 12.0, 6.0, 6.0), 3.0, c.accent)?;
    p.text(&clock(at), Rect::new(x + 8.0, 0.0, CLOSED_W - 8.0, h), 14.0, true, Align::Center, c.text)
}
