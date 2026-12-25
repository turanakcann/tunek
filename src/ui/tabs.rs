//! Açık adanın üst satırı: sekmeler ve ayar düğmesi.

use super::painter::{Align, Painter};
use crate::action::Action;
use crate::island::layout::{self, GEAR, Rect};
use crate::panels::PanelId;
use windows::core::Result;

pub fn draw(p: &Painter, tabs: &[PanelId], selected: PanelId) -> Result<()> {
    let at = tabs.iter().position(|t| *t == selected).unwrap_or(0);
    for (r, &id) in layout::tabs(tabs.len(), at).into_iter().zip(tabs) {
        if id == selected {
            p.fill(r, r.h / 2.0, p.pal.accent)?;
            p.icon(id.glyph(), Rect::new(r.x + 12.0, r.y, 22.0, r.h), 15.0, p.pal.on_accent)?;
            let name = Rect::new(r.x + 42.0, r.y, r.w - 50.0, r.h - 1.0);
            p.text(id.name(), name, 14.0, true, Align::Left, p.pal.on_accent)?;
        } else {
            p.icon(id.glyph(), r, 16.0, p.pal.muted)?;
        }
        p.hit(r, Action::Tab(id));
    }
    p.icon('\u{E713}', GEAR, 16.0, p.pal.muted)?;
    p.hit(GEAR, Action::Settings);
    Ok(())
}
