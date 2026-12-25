//! Kullanıcının kendi sekmesi: bir adresten okunan kartlar ve düğmeler.

use super::{Act, Ctx, Effect, Env, Panel};
use crate::action::Action;
use crate::i18n::{english, t};
use crate::island::layout::{Rect, content};
use crate::services::View;
use crate::services::custom::{self, Spec, pick};
use crate::services::web::{Answer, Web};
use crate::shell;
use crate::ui::painter::{Align, Painter};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use windows::core::Result;

/// İlk açılışta `sekmeler\ornekler` içine yazılır.
pub const EXAMPLES: [(&str, &str); 3] = [
    ("yerel-sunucu", include_str!("../../ornekler/yerel-sunucu.toml")),
    ("hava", include_str!("../../ornekler/hava.toml")),
    ("ornek", include_str!("../../ornekler/ornek.toml")),
];

const COLS: usize = 4;
const CARD_H: f32 = 76.0;
const BUTTON_H: f32 = 38.0;
const GAP: f32 = 8.0;

fn height(s: &Spec) -> f32 {
    let lines = |n: usize| n.div_ceil(COLS) as f32;
    lines(s.cards.len()) * (CARD_H + GAP) + lines(s.buttons.len()) * (BUTTON_H + GAP)
}

/// Sığmayan sekme uzun ada ister.
pub fn tall(key: &str) -> bool {
    custom::get(key).is_some_and(|s| height(&s) > content(false).h - 14.0)
}

/// Sekme klasörünü örnekleriyle hazırlar.
pub fn prepare(dir: &Path) {
    let examples = dir.join("ornekler");
    if examples.exists() || std::fs::create_dir_all(&examples).is_err() {
        return;
    }
    for (name, text) in EXAMPLES {
        let _ = std::fs::write(examples.join(format!("{name}.toml")), text);
    }
}

pub struct Custom {
    spec: Option<Arc<Spec>>,
    web: Option<Web>,
}

impl Custom {
    pub fn new(key: &str) -> Self {
        Self { spec: custom::get(key), web: None }
    }

    #[cfg(test)]
    pub fn sample(spec: Spec) -> Self {
        Self { spec: Some(Arc::new(spec)), web: None }
    }
}

impl Panel for Custom {
    fn draw(&mut self, p: &Painter, area: Rect, _: &View) -> Result<()> {
        let c = p.pal;
        let Some(s) = &self.spec else { return Ok(()) };
        if let Some(e) = &s.error {
            p.icon('\u{E7BA}', Rect::new(area.x, area.y + 40.0, area.w, 40.0), 28.0, c.accent)?;
            return p.text(e, Rect::new(28.0, area.y + 90.0, area.w - 56.0, 40.0), 13.0, false, Align::Center, c.text);
        }
        let w = (area.w - 56.0 - GAP * (COLS - 1) as f32) / COLS as f32;
        let x = |i: usize| 28.0 + (i % COLS) as f32 * (w + GAP);
        let mut y = area.y + 6.0;
        for (i, k) in s.cards.iter().enumerate() {
            let r = Rect::new(x(i), y + (i / COLS) as f32 * (CARD_H + GAP), w, CARD_H);
            p.fill(r, 12.0, c.card)?;
            p.text(&k.name, Rect::new(r.x + 12.0, r.y + 9.0, r.w - 24.0, 20.0), 12.0, false, Align::Left, c.muted)?;
            let answer = self.web.as_ref().and_then(|w| w.answer(&k.address));
            let (text, good) = match &answer {
                None => ("…".to_string(), false),
                Some(Answer::Json(v)) => match pick(v, &k.path, !english()) {
                    Some(s) if k.unit.is_empty() => (s, true),
                    Some(s) => (format!("{s} {}", k.unit), true),
                    None => ("–".into(), false),
                },
                Some(Answer::Closed) => (t("Kapalı", "Offline").into(), false),
                Some(Answer::Status(n)) => (format!("{} {n}", t("Hata", "Error")), false),
                Some(Answer::Unreadable) => (t("Okunamadı", "Unreadable").into(), false),
            };
            // Uzun değer küçülür, sığmazsa üç noktayla biter.
            let size = if p.width(&text, 21.0)? > r.w - 24.0 { 14.0 } else { 21.0 };
            p.text(&text, Rect::new(r.x + 12.0, r.y + 32.0, r.w - 20.0, 32.0), size, good, Align::Left, if good { c.text } else { c.muted })?;
        }
        y += s.cards.len().div_ceil(COLS) as f32 * (CARD_H + GAP);
        for (i, b) in s.buttons.iter().enumerate() {
            let r = Rect::new(x(i), y + (i / COLS) as f32 * (BUTTON_H + GAP), w, BUTTON_H);
            p.outline(r, 12.0, 1.0, c.faint)?;
            let left = match b.glyph {
                Some(g) => {
                    p.icon(g, Rect::new(r.x + 10.0, r.y, 22.0, r.h), 14.0, c.accent)?;
                    36.0
                }
                None => 12.0,
            };
            p.text(&b.name, Rect::new(r.x + left, r.y, r.w - left - 8.0, r.h - 1.0), 13.0, false, Align::Left, c.text)?;
            p.hit(r, Action::Panel(Act::Row(i as u64)));
        }
        Ok(())
    }

    fn open(&mut self, env: &Env) {
        let Some(s) = self.spec.as_ref().filter(|s| s.error.is_none() && !s.cards.is_empty()) else { return };
        let addresses = s.cards.iter().map(|c| c.address.clone()).collect();
        self.web = Some(Web::start(addresses, Duration::from_secs(s.every_s), env.bell));
    }

    fn close(&mut self, _: &mut Ctx) {
        self.web = None;
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        let Act::Row(i) = a else { return };
        if let Some(b) = self.spec.as_ref().and_then(|s| s.buttons.get(i as usize)) {
            ctx.out.push(Effect::Open(shell::expand(&b.target), shell::expand(&b.args)));
            ctx.out.push(Effect::Close);
        }
    }
}
