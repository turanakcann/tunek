//! "Dosya rafı": bırakılan dosyalar durur, başka yere sürüklenir.

use super::{Act, Ctx, Effect, Panel};
use crate::action::Action;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::View;
use crate::ui::list::List;
use crate::ui::painter::{Align, Painter};
use crate::ui::widgets;
use std::path::Path;
use windows::core::Result;

#[derive(Default)]
pub struct ShelfPanel {
    list: List,
    len: usize,
}

const COLS: usize = 6;
const LINES: usize = 2;
/// Bütün rafı sürükleyen tutamaç.
const ALL: u8 = 1;
const CLEAR: u8 = 2;

impl Panel for ShelfPanel {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let c = p.pal;
        self.len = v.shelf.len();
        if v.shelf.is_empty() {
            let r = Rect::new(28.0, area.y + 10.0, area.w - 56.0, area.h - 28.0);
            p.outline(r, 16.0, 1.5, if v.dropping { c.accent } else { c.faint })?;
            p.icon('\u{E838}', Rect::new(r.x, r.y + 44.0, r.w, 36.0), 28.0, if v.dropping { c.accent } else { c.muted })?;
            let s = t("Dosyaları adaya sürükle; başka yere götürene kadar burada dursun.", "Drag files onto the island; they wait here until you take them elsewhere.");
            return p.text(s, Rect::new(r.x + 10.0, r.y + 90.0, r.w - 20.0, 30.0), 14.0, false, Align::Center, c.muted);
        }
        let lines = self.len.div_ceil(COLS);
        let shown = self.list.shown(lines, LINES);
        let (w, h) = ((area.w - 56.0) / COLS as f32, 82.0);
        for (i, path) in v.shelf.iter().enumerate().skip(shown.start * COLS).take(COLS * LINES) {
            let (col, line) = (i % COLS, i / COLS - shown.start);
            let r = Rect::new(28.0 + col as f32 * w + 3.0, area.y + 4.0 + line as f32 * h, w - 6.0, h - 6.0);
            let file = Path::new(path);
            let here = file.exists();
            p.fill(r, 12.0, c.card)?;
            p.hit(r, Action::Panel(Act::Row(i as u64)));
            let icon = Rect::new(r.x + (r.w - 32.0) / 2.0, r.y + 10.0, 32.0, 32.0);
            match v.icons.get(path).filter(|_| here) {
                Some(i) => p.image(&i, icon, 0.0)?,
                None => p.icon(if here { '\u{E8A5}' } else { '\u{E7BA}' }, icon, 22.0, c.muted)?,
            }
            let name = file.file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned());
            p.text(&name, Rect::new(r.x + 6.0, r.y + 48.0, r.w - 12.0, 22.0), 12.0, false, Align::Center, if here { c.text } else { c.muted })?;
            let x = Rect::new(r.x + r.w - 24.0, r.y, 24.0, 24.0);
            p.icon('\u{E711}', x, 9.0, c.muted)?;
            p.hit(x, Action::Panel(Act::Remove(i as u64)));
        }
        let y = area.y + 4.0 + LINES as f32 * h;
        let all = Rect::new(28.0, y, 210.0, 28.0);
        let s = if self.len == 1 { t("Sürükleyip bırak veya tıklayıp aç", "Drag it out, or click to open").to_string() } else { format!("{} ({})", t("Hepsini sürükle", "Drag all"), self.len) };
        if self.len > 1 {
            p.fill(all, 14.0, c.card)?;
            p.hit(all, Action::Panel(Act::Button(ALL)));
        }
        p.text(&s, Rect::new(all.x + 14.0, all.y, all.w - 20.0, all.h - 1.0), 12.0, false, Align::Left, c.muted)?;
        let clear = Rect::new(area.w - 28.0 - 96.0, y, 96.0, 28.0);
        widgets::button(p, clear, t("Temizle", "Clear"), Action::Panel(Act::Button(CLEAR)))?;
        widgets::scrollbar(p, Rect::new(area.w - 20.0, area.y + 4.0, 4.0, LINES as f32 * h - 6.0), shown, lines)
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        match a {
            Act::Row(i) => {
                if let Some(f) = ctx.shelf.items.get(i as usize) {
                    ctx.out.push(Effect::Open(f.clone(), String::new()));
                }
            }
            Act::Remove(i) => ctx.shelf.remove(i as usize),
            Act::Button(CLEAR) => ctx.shelf.clear(),
            _ => {}
        }
    }

    fn drag(&self, a: Act, shelf: &[String]) -> Vec<String> {
        match a {
            Act::Row(i) => shelf.get(i as usize).cloned().into_iter().collect(),
            Act::Button(ALL) => shelf.to_vec(),
            _ => Vec::new(),
        }
    }

    fn wheel(&mut self, steps: f32, _: f32) {
        self.list.wheel(steps, self.len.div_ceil(COLS), LINES);
    }
}
