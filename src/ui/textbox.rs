//! Metin kutusunun çizimi ve fareyle imleç bulma. Satır kaydırma ve harf
//! ölçüsü DirectWrite'tan gelir.

use super::field::{Field, Key};
use super::painter::Painter;
use crate::action::Action;
use crate::island::layout::Rect;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{BOOL, Result};

pub struct TextBox {
    pub field: Field,
    size: f32,
    lines: bool,
    /// Son çizimdeki yerleşim; fare ve yukarı/aşağı bunu kullanır.
    layout: Option<IDWriteTextLayout>,
    view: Rect,
    scroll: f32,
    /// İmleç oynadı: bir sonraki çizimde görünür yere kaydır.
    follow: bool,
    /// Parola: harflerin yerine nokta çizilir.
    pub secret: bool,
}

impl TextBox {
    pub fn line(size: f32) -> Self {
        Self::with(Field::new("", false, 300), size, false)
    }

    pub fn page(text: &str, size: f32) -> Self {
        Self::with(Field::new(text, true, 200_000), size, true)
    }

    fn with(field: Field, size: f32, lines: bool) -> Self {
        Self { field, size, lines, layout: None, view: Rect::new(0.0, 0.0, 0.0, 0.0), scroll: 0.0, follow: true, secret: false }
    }

    pub fn set(&mut self, text: &str) {
        self.field = Field::new(text, self.lines, if self.lines { 200_000 } else { 300 });
        self.field.key(Key::All, false);
        self.field.key(Key::Right, false);
        self.scroll = 0.0;
        self.follow = true;
    }

    fn caret(&self, l: &IDWriteTextLayout) -> (f32, f32, f32) {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        unsafe {
            let _ = l.HitTestTextPosition(self.field.to_utf16(self.field.caret()), false, &mut x, &mut y, &mut m);
        }
        (x, m.top, m.height)
    }

    pub fn draw(&mut self, p: &Painter, r: Rect, typing: bool, id: u8, hint: &str) -> Result<()> {
        p.hit(r, Action::Text(id));
        let mut text: Vec<u16> = self.field.text().encode_utf16().collect();
        if self.secret {
            text.fill(0x2022);
        }
        let format = p.format(self.size, self.lines)?;
        let (w, h) = if self.lines { (r.w, 1.0e6) } else { (1.0e5, r.h) };
        let layout = unsafe { p.write.CreateTextLayout(&text, &format, w, h)? };
        self.view = r;
        let (cx, cy, ch) = self.caret(&layout);
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { layout.GetMetrics(&mut m)? };
        let (at, long, all, room) = if self.lines { (cy, ch, m.height, r.h) } else { (cx, 2.0, m.widthIncludingTrailingWhitespace + 2.0, r.w) };
        if self.follow {
            self.scroll = self.scroll.min(at).max(at + long - room);
            self.follow = false;
        }
        self.scroll = self.scroll.clamp(0.0, (all - room).max(0.0));
        let (ox, oy) = if self.lines { (r.x, r.y - self.scroll) } else { (r.x - self.scroll, r.y) };
        p.clipped(r, || {
            if self.field.is_empty() && !hint.is_empty() {
                p.text(hint, Rect::new(r.x, r.y, r.w, if self.lines { self.size * 1.5 } else { r.h }), self.size, false, super::painter::Align::Left, p.pal.muted)?;
            }
            let (a, b) = self.field.selection();
            if a != b && typing {
                let (a, b) = (self.field.to_utf16(a), self.field.to_utf16(b));
                let mut n = 0;
                unsafe {
                    // İlk çağrı yalnızca kaç parça gerektiğini söyler ve hata döner.
                    let _ = layout.HitTestTextRange(a, b - a, ox, oy, None, &mut n);
                    let mut spots = vec![DWRITE_HIT_TEST_METRICS::default(); n as usize];
                    layout.HitTestTextRange(a, b - a, ox, oy, Some(&mut spots), &mut n)?;
                    for s in spots {
                        p.fill(Rect::new(s.left, s.top, s.width.max(4.0), s.height), 2.0, p.pal.selection)?;
                    }
                }
            }
            p.layout(&layout, ox, oy, p.pal.text)?;
            if typing {
                p.fill(Rect::new(ox + cx - 0.5, oy + cy + 1.0, 1.5, ch - 2.0), 0.0, p.pal.accent)?;
            }
            Ok(())
        })?;
        self.layout = Some(layout);
        Ok(())
    }

    /// Fareyle: imleci (x, y)'ye koyar veya seçimi oraya uzatır.
    pub fn point(&mut self, x: f32, y: f32, extend: bool) {
        let Some(l) = &self.layout else { return };
        let (dx, dy) = if self.lines { (0.0, self.scroll) } else { (self.scroll, 0.0) };
        let to = self.at(l, x - self.view.x + dx, y - self.view.y + dy);
        self.field.go(to, extend);
        self.follow = true;
    }

    fn at(&self, l: &IDWriteTextLayout, x: f32, y: f32) -> usize {
        let (mut after, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        unsafe {
            let _ = l.HitTestPoint(x, y, &mut after, &mut inside, &mut m);
        }
        self.field.at_utf16(m.textPosition + if after.as_bool() { m.length } else { 0 })
    }

    pub fn wheel(&mut self, steps: f32) {
        self.scroll -= steps * 48.0;
    }

    /// Yazı değiştiyse `true`.
    pub fn key(&mut self, key: Key, shift: bool) -> bool {
        self.follow = true;
        if self.lines && matches!(key, Key::Up | Key::Down) {
            if let Some(l) = &self.layout {
                let (x, y, h) = self.caret(l);
                let to = self.at(l, x, if key == Key::Up { y - h / 2.0 } else { y + h * 1.5 });
                self.field.go(to, shift);
            }
            return false;
        }
        if self.lines && key == Key::Enter {
            return self.field.paste("\n");
        }
        self.field.key(key, shift)
    }

    pub fn insert(&mut self, c: char) -> bool {
        self.follow = true;
        self.field.insert(c)
    }

    pub fn paste(&mut self, s: &str) -> bool {
        self.follow = true;
        self.field.paste(s)
    }
}
