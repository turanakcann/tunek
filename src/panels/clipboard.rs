//! "Pano" sekmesi: geçmişte arar, tıklananı yeniden kopyalar.

use super::{Act, Ctx, Env, Panel};
use crate::action::Action;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::View;
use crate::services::clips::Body;
use crate::ui::field::Key;
use crate::ui::painter::{Align, Painter};
use crate::ui::textbox::TextBox;
use crate::ui::{list::List, widgets};
use windows::core::Result;

pub struct Clipboard {
    text: TextBox,
    list: List,
    /// Son çizilen liste; klavye ve tekerlek bununla gezer.
    ids: Vec<u64>,
}

const ROW: f32 = 40.0;
const ROOM: usize = 7;

impl Clipboard {
    pub fn new() -> Self {
        Self { text: TextBox::line(15.0), list: List::default(), ids: Vec::new() }
    }
}

impl Panel for Clipboard {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let c = p.pal;
        widgets::search_box(p, Rect::new(28.0, area.y + 6.0, area.w - 56.0, 40.0), &mut self.text, v.typing, t("Kopyaladıklarında ara", "Search what you copied"))?;
        let q = self.text.field.text();
        let found = v.history.search(&q);
        self.ids = found.iter().map(|c| c.id).collect();
        let top = area.y + 54.0;
        if found.is_empty() {
            let s = match (v.recording, q.trim().is_empty()) {
                (false, true) => t("Pano geçmişi kapalı. Ayarlar > Arama ve pano'dan açabilirsin.", "Clipboard history is off. Turn it on in Settings > Search and clipboard."),
                (_, true) => t("Kopyaladığın yazı, resim ve dosyalar burada durur.", "Text, pictures and files you copy show up here."),
                _ => t("Bir şey bulunamadı.", "Nothing found."),
            };
            return p.text(s, Rect::new(area.x, top + 40.0, area.w, 40.0), 14.0, false, Align::Center, c.muted);
        }
        let rows = self.list.shown(found.len(), ROOM);
        for (n, i) in rows.enumerate() {
            let k = found[i];
            let r = Rect::new(28.0, top + n as f32 * ROW, area.w - 56.0, ROW - 2.0);
            if v.typing && i == self.list.at {
                p.fill(r, 10.0, c.card)?;
                p.fill(Rect::new(r.x, r.y + 10.0, 3.0, r.h - 20.0), 1.5, c.accent)?;
            }
            p.hit(r, Action::Panel(Act::Row(k.id)));
            let icon = Rect::new(r.x + 10.0, r.y + 5.0, 28.0, 28.0);
            match (&k.thumb, &k.body) {
                (Some(i), _) => p.image(i, icon, 5.0)?,
                (_, Body::Image { .. }) => p.icon('\u{E8B9}', icon, 16.0, c.muted)?,
                (_, Body::Files(_)) => p.icon('\u{E838}', icon, 16.0, c.muted)?,
                (_, Body::Text(_)) => p.icon('\u{E8E3}', icon, 16.0, c.muted)?,
            }
            p.text(&k.line(), Rect::new(r.x + 50.0, r.y, r.w - 50.0 - 84.0, r.h - 1.0), 14.0, false, Align::Left, c.text)?;
            let pin = Rect::new(r.x + r.w - 76.0, r.y, 36.0, r.h);
            p.icon(if k.pinned { '\u{E840}' } else { '\u{E718}' }, pin, 14.0, if k.pinned { c.accent } else { c.muted })?;
            p.hit(pin, Action::Panel(Act::Pin(k.id)));
            let x = Rect::new(r.x + r.w - 40.0, r.y, 36.0, r.h);
            p.icon('\u{E711}', x, 11.0, c.muted)?;
            p.hit(x, Action::Panel(Act::Remove(k.id)));
        }
        widgets::scrollbar(p, Rect::new(area.w - 20.0, top, 4.0, ROOM as f32 * ROW), self.list.shown(found.len(), ROOM), found.len())
    }

    fn open(&mut self, env: &Env) {
        env.clips.thumbs(true);
    }

    fn close(&mut self, ctx: &mut Ctx) {
        ctx.clips.thumbs(false);
        *self = Self::new();
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        match a {
            Act::Row(id) => ctx.clips.copy(id),
            Act::Pin(id) => ctx.clips.pin(id),
            Act::Remove(id) => ctx.clips.remove(id),
            _ => {}
        }
    }

    fn key(&mut self, key: Key, ctx: &mut Ctx) -> bool {
        match key {
            Key::Up => self.list.step(-1, self.ids.len(), ROOM),
            Key::Down => self.list.step(1, self.ids.len(), ROOM),
            Key::Enter => {
                if let Some(id) = self.ids.get(self.list.at) {
                    ctx.clips.copy(*id);
                }
            }
            _ => return false,
        }
        true
    }

    fn text(&mut self) -> Option<&mut TextBox> {
        Some(&mut self.text)
    }

    fn edited(&mut self, _: &mut Ctx) {
        self.list.reset();
    }

    fn wheel(&mut self, steps: f32, _: f32) {
        self.list.wheel(steps, self.ids.len(), ROOM);
    }
}
