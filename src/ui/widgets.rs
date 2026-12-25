//! Ayarlar penceresinin parçaları.

use super::painter::{Align, Painter};
use super::theme::rgba;
use super::field::Field;
use super::textbox::TextBox;
use crate::action::{Action, Slider};
use crate::island::layout::Rect;
use std::ops::Range;
use windows::core::Result;

/// Yan yana seçenekler; biri seçili.
pub fn segments(p: &Painter, r: Rect, items: &[(&str, bool, Action)]) -> Result<()> {
    p.fill(r, 10.0, p.pal.card)?;
    let w = r.w / items.len() as f32;
    for (i, (label, on, action)) in items.iter().enumerate() {
        let b = Rect::new(r.x + i as f32 * w, r.y, w, r.h);
        if *on {
            p.fill(Rect::new(b.x + 3.0, b.y + 3.0, b.w - 6.0, b.h - 6.0), 8.0, p.pal.accent)?;
        }
        let ink = if *on { p.pal.on_accent } else { p.pal.text };
        p.text(label, Rect::new(b.x, b.y, b.w, b.h - 1.0), 13.0, *on, Align::Center, ink)?;
        p.hit(b, action.clone());
    }
    Ok(())
}

pub fn switch(p: &Painter, r: Rect, on: bool, action: Action) -> Result<()> {
    let t = Rect::new(r.x + (r.w - 40.0) / 2.0, r.y + (r.h - 22.0) / 2.0, 40.0, 22.0);
    let (back, knob, x) = if on { (p.pal.accent, p.pal.on_accent, 21.0) } else { (p.pal.card, p.pal.muted, 3.0) };
    p.fill(t, 11.0, back)?;
    if !on {
        p.outline(t, 11.0, 1.0, p.pal.muted)?;
    }
    p.fill(Rect::new(t.x + x, t.y + 3.0, 16.0, 16.0), 8.0, knob)?;
    p.hit(r, action);
    Ok(())
}

pub fn swatch(p: &Painter, r: Rect, color: u32, name: &str, on: bool, action: Action) -> Result<()> {
    let c = Rect::new(r.x + (r.w - 34.0) / 2.0, r.y + 5.0, 34.0, 34.0);
    p.fill(c, 17.0, rgba(color, 1.0))?;
    if on {
        p.outline(Rect::new(c.x - 4.0, c.y - 4.0, 42.0, 42.0), 21.0, 2.0, p.pal.text)?;
        p.icon('\u{E73E}', c, 15.0, rgba(super::theme::ink_on(color), 1.0))?;
    }
    let ink = if on { p.pal.text } else { p.pal.muted };
    p.text(name, Rect::new(r.x, r.y + 46.0, r.w, 20.0), 12.0, on, Align::Center, ink)?;
    p.hit(r, action);
    Ok(())
}

/// İnce çizgi ve dik, yuvarlak tutamaç. `id` yoksa yalnızca gösterir.
pub fn slider(p: &Painter, r: Rect, value: f32, id: Option<Slider>) -> Result<()> {
    let v = value.clamp(0.0, 1.0);
    let y = r.y + r.h / 2.0;
    let x = r.x + r.w * v;
    p.fill(Rect::new(r.x, y - 1.5, r.w, 3.0), 1.5, p.pal.faint)?;
    p.fill(Rect::new(r.x, y - 1.5, r.w * v, 3.0), 1.5, p.pal.accent)?;
    if let Some(id) = id {
        p.fill(Rect::new(x - 4.0, y - 12.0, 8.0, 24.0), 4.0, p.pal.accent)?;
        p.hit(r, Action::Slide(id));
    }
    Ok(())
}

/// Çubuğun neresine basıldığı, 0-1.
pub fn slider_value(r: Rect, x: f32) -> f32 {
    ((x - r.x) / r.w).clamp(0.0, 1.0)
}

/// Kısa sayı kutusu; `unit` sayının yanında durur ama yazılmaz.
pub fn number_box(p: &Painter, r: Rect, value: u32, unit: &str, edit: Option<&Field>, action: Action) -> Result<()> {
    const SIZE: f32 = 14.0;
    p.fill(r, 10.0, p.pal.card)?;
    p.outline(r, 10.0, if edit.is_some() { 2.0 } else { 1.0 }, if edit.is_some() { p.pal.accent } else { p.pal.faint })?;
    p.text(unit, Rect::new(r.x + 10.0, r.y, 16.0, r.h - 1.0), SIZE, false, Align::Left, p.pal.muted)?;
    let inner = Rect::new(r.x + 28.0, r.y, r.w - 34.0, r.h);
    let text = edit.map_or_else(|| value.to_string(), Field::text);
    if let Some(f) = edit {
        let upto = |n: usize| p.width(&text.chars().take(n).collect::<String>(), SIZE);
        let (a, b) = f.selection();
        if a != b {
            let (x0, x1) = (upto(a)?, upto(b)?);
            p.fill(Rect::new(inner.x + x0 - 1.0, r.y + 9.0, x1 - x0 + 2.0, r.h - 18.0), 3.0, p.pal.selection)?;
        } else {
            p.fill(Rect::new(inner.x + upto(f.caret())?, r.y + 10.0, 1.5, r.h - 20.0), 0.0, p.pal.accent)?;
        }
    }
    p.text(&text, Rect::new(inner.x, r.y, inner.w, r.h - 1.0), SIZE, false, Align::Left, p.pal.text)?;
    p.hit(r, action);
    Ok(())
}

/// Bir satırda ad ve anahtar.
pub fn switch_row(p: &Painter, r: Rect, name: &str, on: bool, action: Action) -> Result<()> {
    p.fill(r, 10.0, p.pal.card)?;
    p.text(name, Rect::new(r.x + 14.0, r.y, r.w - 80.0, r.h - 1.0), 14.0, false, Align::Left, p.pal.text)?;
    switch(p, Rect::new(r.x + r.w - 60.0, r.y, 56.0, r.h), on, action)
}

pub fn button(p: &Painter, r: Rect, name: &str, action: Action) -> Result<()> {
    p.fill(r, r.h.min(32.0) / 2.0, p.pal.card)?;
    p.text(name, Rect::new(r.x + 8.0, r.y, r.w - 16.0, r.h - 1.0), 13.0, false, Align::Center, p.pal.text)?;
    p.hit(r, action);
    Ok(())
}

pub fn search_box(p: &Painter, r: Rect, b: &mut TextBox, typing: bool, hint: &str) -> Result<()> {
    input_box(p, r, b, typing, '\u{E721}', hint)
}

/// Başında simge olan tek satır kutu; kutunun kimliği hep 0'dır.
pub fn input_box(p: &Painter, r: Rect, b: &mut TextBox, typing: bool, glyph: char, hint: &str) -> Result<()> {
    p.fill(r, 12.0, p.pal.card)?;
    if typing {
        p.outline(r, 12.0, 1.5, p.pal.accent)?;
    }
    p.hit(r, Action::Text(0));
    p.icon(glyph, Rect::new(r.x + 12.0, r.y, 20.0, r.h), 14.0, p.pal.muted)?;
    b.draw(p, Rect::new(r.x + 44.0, r.y + 4.0, r.w - 58.0, r.h - 8.0), typing, 0, hint)
}

/// Yalnızca yer gösterir; liste tekerlekle ve oklarla kayar.
pub fn scrollbar(p: &Painter, r: Rect, shown: Range<usize>, len: usize) -> Result<()> {
    if shown.len() >= len {
        return Ok(());
    }
    let (n, part) = (len as f32, shown.len() as f32 / len as f32);
    let h = (r.h * part).max(24.0);
    let y = r.y + (r.h - h) * shown.start as f32 / (n - shown.len() as f32);
    p.fill(Rect::new(r.x, y, r.w, h), r.w / 2.0, p.pal.faint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubuk_disina_tasan_imlec_uca_oturur() {
        let r = Rect::new(100.0, 0.0, 200.0, 30.0);
        assert_eq!(slider_value(r, 150.0), 0.25);
        assert_eq!(slider_value(r, 20.0), 0.0);
        assert_eq!(slider_value(r, 900.0), 1.0);
    }
}
