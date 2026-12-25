//! Dock'taki pilin açtığı panel: doluluk, kalan süre, güç kipi, parlaklık.
//! Pilsiz bilgisayarda yalnızca son ikisi görünür.

use super::controls::{Row, row};
use super::{Act, Ctx, Effect, Panel};
use crate::action::{Action, Slider};
use crate::dock::status::battery_glyph;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::View;
use crate::services::power::{self, Mode, State};
use crate::ui::painter::{Align, Painter};
use crate::ui::widgets;
use windows::core::Result;

pub struct PowerPanel {
    #[cfg(test)]
    fixed: Option<State>,
    /// Windows kipi değiştirmedi.
    refused: bool,
}

const SETTINGS: Act = Act::Button(1);
const MODES: [Mode; 3] = [Mode::Saver, Mode::Balanced, Mode::Fast];

/// "2 sa 5 dk".
fn span(seconds: u32) -> String {
    let (h, m) = (seconds / 3600, seconds % 3600 / 60);
    let (hour, minute) = (t("sa", "h"), t("dk", "min"));
    if h == 0 { format!("{m} {minute}") } else { format!("{h} {hour} {m} {minute}") }
}

fn status(s: &State) -> String {
    match (s.battery, s.left) {
        (Some(b), _) if s.plugged && b.percent >= 100 => t("Dolu, prize takılı", "Full, plugged in").into(),
        (Some(_), _) if s.plugged => t("Prize takılı", "Plugged in").into(),
        (_, Some(n)) => format!("{} {}", t("Kalan süre:", "Time left:"), span(n)),
        _ if s.saver => t("Pil tasarrufu açık", "Battery saver is on").into(),
        _ => t("Pilden çalışıyor", "On battery").into(),
    }
}

impl PowerPanel {
    pub fn new() -> Self {
        Self {
            #[cfg(test)]
            fixed: None,
            refused: false,
        }
    }

    #[cfg(test)]
    pub fn sample(s: State) -> Self {
        Self { fixed: Some(s), refused: false }
    }

    fn state(&self) -> State {
        #[cfg(test)]
        if let Some(s) = self.fixed {
            return s;
        }
        power::read()
    }
}

impl Panel for PowerPanel {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let (c, s) = (p.pal, self.state());
        super::header(p, area, if s.battery.is_some() { t("Pil", "Battery") } else { t("Güç ve parlaklık", "Power and brightness") }, SETTINGS)?;
        let mut y = 50.0;
        if let Some(b) = s.battery {
            let r = Rect::new(12.0, y, area.w - 24.0, 84.0);
            p.fill(r, 14.0, c.card)?;
            p.icon(battery_glyph(b), Rect::new(r.x + 14.0, r.y + 8.0, 44.0, 44.0), 34.0, if b.charging { c.accent } else { c.text })?;
            p.text(&format!("%{}", b.percent), Rect::new(r.x + 72.0, r.y + 8.0, 90.0, 44.0), 26.0, true, Align::Left, c.text)?;
            p.text(&status(&s), Rect::new(r.x + 150.0, r.y + 8.0, r.w - 164.0, 44.0), 12.5, false, Align::Right, c.muted)?;
            widgets::slider(p, Rect::new(r.x + 16.0, r.y + 56.0, r.w - 32.0, 16.0), f32::from(b.percent) / 100.0, None)?;
            y += 96.0;
        }
        if let Some(m) = s.mode {
            let note = if self.refused { t("Güç kipi değiştirilemedi", "Could not change power mode") } else { t("Güç kipi", "Power mode") };
            p.text(note, Rect::new(16.0, y, area.w - 32.0, 22.0), 12.0, true, Align::Left, c.muted)?;
            let names = [t("Tasarruf", "Saver"), t("Dengeli", "Balanced"), t("Başarım", "Fast")];
            let items: Vec<_> = MODES.iter().enumerate().map(|(i, x)| (names[i], *x == m, Action::Panel(Act::Row(i as u64)))).collect();
            widgets::segments(p, Rect::new(12.0, y + 24.0, area.w - 24.0, 36.0), &items)?;
            y += 72.0;
        }
        let d = v.devices;
        p.text(t("Parlaklık", "Brightness"), Rect::new(16.0, y, area.w - 32.0, 22.0), 12.0, true, Align::Left, c.muted)?;
        y += 24.0;
        for (i, b) in d.screens.iter().take(2).enumerate() {
            let state = if d.locked.get(i) == Some(&true) { Row::Locked } else { Row::Normal };
            row(p, Rect::new(14.0, y, area.w - 28.0, 46.0), '\u{E706}', None, Some(*b), state, Slider::Brightness(i))?;
            y += 46.0;
        }
        if d.screens.is_empty() {
            let s = if d.ready { t("Bu ekranın parlaklığı buradan değişmiyor", "This screen's brightness can't be set here") } else { t("Ekranlar soruluyor…", "Asking the screens…") };
            p.text(s, Rect::new(16.0, y, area.w - 32.0, 40.0), 12.5, false, Align::Left, c.muted)?;
        }
        Ok(())
    }

    fn size(&mut self) -> Option<(f32, f32)> {
        let s = self.state();
        Some((340.0, 180.0 + if s.battery.is_some() { 96.0 } else { 0.0 } + if s.mode.is_some() { 72.0 } else { 0.0 }))
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        match a {
            SETTINGS => ctx.out.extend([Effect::Open("ms-settings:powersleep".into(), String::new()), Effect::Close]),
            Act::Row(i) => {
                if let Some(m) = MODES.get(i as usize) {
                    self.refused = !power::set(*m);
                }
            }
            _ => {}
        }
    }

    fn needs_devices(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock::status::Battery;

    #[test]
    fn pil_yazisi() {
        let s = |percent, plugged, left| State { battery: Some(Battery { percent, charging: plugged }), plugged, left, ..State::default() };
        assert_eq!(status(&s(60, false, Some(7500))), "Kalan süre: 2 sa 5 dk");
        assert_eq!(status(&s(60, false, Some(300))), "Kalan süre: 5 dk");
        assert_eq!(status(&s(100, true, None)), "Dolu, prize takılı");
        assert_eq!(status(&s(60, false, None)), "Pilden çalışıyor");
    }
}
