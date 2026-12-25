//! Dock'taki ses simgesinin açtığı panel: ana ses, mikrofon, aygıt seçimi ve
//! uygulamaların ayrı ayrı sesi.

use super::controls::{self, row};
use super::{Act, Ctx, Effect, Panel};
use crate::action::{Action, Slider};
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::mixer::{Cmd, Mixer, Port, State};
use crate::services::{Bell, View};
use crate::ui::field::Key;
use crate::ui::list::Flow;
use crate::ui::painter::{Align, Painter};
use crate::ui::widgets;
use windows::core::Result;

pub struct SoundPanel {
    mixer: Option<Mixer>,
    state: State,
    flow: Flow,
    /// Aygıt listesi açık.
    choosing: bool,
}

const SETTINGS: Act = Act::Button(1);
const CHOOSE: Act = Act::Button(2);
const TOP: f32 = 48.0;
const LINE: f32 = 46.0;
const PORT: f32 = 42.0;
const VOICE: f32 = 54.0;
/// Giriş aygıtlarının satır numarası buradan başlar.
const INPUT: u64 = 1000;

fn glyph(form: u32) -> char {
    match form {
        3 | 5 => '\u{E7F6}',
        8 | 9 => '\u{E7F4}',
        2 | 4 => '\u{E720}',
        _ => '\u{E7F5}',
    }
}

impl SoundPanel {
    pub fn new(bell: Bell) -> Self {
        Self { mixer: Some(Mixer::start(bell)), ..Self::blank() }
    }

    fn blank() -> Self {
        Self { mixer: None, state: State::default(), flow: Flow::default(), choosing: false }
    }

    #[cfg(test)]
    pub fn sample(state: State, choosing: bool) -> Self {
        Self { state, choosing, ..Self::blank() }
    }

    fn send(&self, c: Cmd) {
        if let Some(m) = &self.mixer {
            m.send(c);
        }
    }

    fn port(p: &Painter, r: Rect, o: &Port, act: Act) -> Result<()> {
        let c = p.pal;
        if o.on {
            p.fill(r, 10.0, c.card)?;
        }
        p.icon(glyph(o.form), Rect::new(r.x + 8.0, r.y, 24.0, r.h), 15.0, if o.on { c.accent } else { c.muted })?;
        p.text(&o.name, Rect::new(r.x + 44.0, r.y, r.w - 80.0, r.h), 13.0, o.on, Align::Left, c.text)?;
        if o.on {
            p.icon('\u{E73E}', Rect::new(r.x + r.w - 32.0, r.y, 24.0, r.h), 12.0, c.accent)?;
        } else {
            p.hit(r, Action::Panel(act));
        }
        Ok(())
    }

    fn ports(&mut self, p: &Painter, area: Rect) -> Result<()> {
        let c = p.pal;
        let s = &self.state;
        // Başlık satırı da listenin bir parçasıdır; uzun listede birlikte kayar.
        let mut rows: Vec<(Option<&Port>, Act, &str)> = Vec::new();
        for (name, list, from) in [(t("Çıkış", "Output"), &s.outs, 0), (t("Giriş", "Input"), &s.ins, INPUT)] {
            if !list.is_empty() {
                rows.push((None, CHOOSE, name));
                rows.extend(list.iter().enumerate().map(|(i, o)| (Some(o), Act::Row(from + i as u64), "")));
            }
        }
        let tall: Vec<f32> = rows.iter().map(|r| if r.0.is_some() { PORT } else { 26.0 }).collect();
        for (i, y) in self.flow.shown(&tall, area.h) {
            let (o, act, name) = rows[i];
            match o {
                Some(o) => Self::port(p, Rect::new(area.x, area.y + y, area.w, PORT - 4.0), o, act)?,
                None => p.text(name, Rect::new(area.x + 4.0, area.y + y, area.w, 24.0), 12.0, true, Align::Left, c.muted)?,
            }
        }
        Ok(())
    }

    fn voices(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let c = p.pal;
        p.text(t("Uygulamalar", "Apps"), Rect::new(area.x + 4.0, area.y, area.w, 24.0), 12.0, true, Align::Left, c.muted)?;
        let area = Rect::new(area.x, area.y + 28.0, area.w, area.h - 28.0);
        let s = &self.state;
        if s.apps.is_empty() {
            let s = if s.ready { t("Şu an ses çıkaran uygulama yok", "No app is using sound") } else { t("Sesler okunuyor…", "Reading sounds…") };
            return p.text(s, Rect::new(area.x, area.y + 30.0, area.w, 24.0), 13.0, false, Align::Center, c.muted);
        }
        let tall = vec![VOICE; s.apps.len()];
        for (i, y) in self.flow.shown(&tall, area.h) {
            let a = &s.apps[i];
            let r = Rect::new(area.x, area.y + y, area.w, VOICE - 4.0);
            let icon = Rect::new(r.x + 7.0, r.y + 12.0, 26.0, 26.0);
            if a.system {
                p.icon('\u{E770}', icon, 18.0, c.muted)?;
            } else if !v.own_icon(p, &a.id, icon) {
                match v.icons.get(&a.id.target()) {
                    Some(m) => p.image(&m, icon, 0.0)?,
                    None => p.icon('\u{ECAA}', icon, 18.0, c.muted)?,
                }
            }
            p.text(&a.name, Rect::new(r.x + 48.0, r.y + 1.0, r.w - 100.0, 20.0), 12.5, false, Align::Left, if a.muted { c.muted } else { c.text })?;
            widgets::slider(p, Rect::new(r.x + 48.0, r.y + 21.0, r.w - 48.0 - 82.0, 26.0), a.value, Some(Slider::Voice(a.key)))?;
            let n = (a.value * 100.0).round() as u32;
            p.text(&n.to_string(), Rect::new(r.x + r.w - 76.0, r.y + 22.0, 34.0, 24.0), 12.5, true, Align::Right, if a.muted { c.muted } else { c.text })?;
            let mute = Rect::new(r.x + r.w - 36.0, r.y + 18.0, 32.0, 32.0);
            if a.muted {
                p.fill(mute, 16.0, c.accent)?;
            }
            p.icon(controls::speaker(a.value, a.muted), mute, 14.0, if a.muted { c.on_accent } else { c.muted })?;
            p.hit(mute, Action::Panel(Act::Pin(a.key)));
        }
        Ok(())
    }
}

impl Panel for SoundPanel {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        if let Some(m) = &self.mixer {
            self.state = m.state();
        }
        let c = p.pal;
        super::header(p, area, t("Ses", "Sound"), SETTINGS)?;
        let at = |i: usize| Rect::new(14.0, TOP + i as f32 * LINE, area.w - 28.0, LINE);
        let (value, muted) = v.volume.map_or((None, false), |l| (Some(l.value), l.muted));
        row(p, at(0), controls::speaker(value.unwrap_or(0.0), muted), Some(Action::Mute(false)), value, controls::sound(muted), Slider::Volume)?;
        let (value, muted) = v.mic.map_or((None, false), |l| (Some(l.value), l.muted));
        row(p, at(1), controls::microphone(muted), Some(Action::Mute(true)), value, controls::sound(muted), Slider::Mic)?;

        let r = Rect::new(12.0, TOP + 2.0 * LINE + 6.0, area.w - 24.0, 40.0);
        p.fill(r, 12.0, c.card)?;
        if self.choosing {
            p.outline(r, 12.0, 1.5, c.accent)?;
        }
        let now = self.state.outs.iter().find(|o| o.on);
        p.icon(now.map_or('\u{E7F5}', |o| glyph(o.form)), Rect::new(r.x + 10.0, r.y, 24.0, r.h), 16.0, c.accent)?;
        let name = match now {
            _ if self.state.refused => t("Aygıt değiştirilemedi", "Could not switch device"),
            Some(o) => &o.name,
            None if self.state.ready => t("Ses aygıtı yok", "No sound device"),
            None => "…",
        };
        p.text(name, Rect::new(r.x + 46.0, r.y, r.w - 84.0, r.h - 1.0), 13.0, true, Align::Left, c.text)?;
        p.icon(if self.choosing { '\u{E70E}' } else { '\u{E70D}' }, Rect::new(r.x + r.w - 34.0, r.y, 24.0, r.h), 11.0, c.muted)?;
        p.hit(r, Action::Panel(CHOOSE));

        let y = r.y + r.h + 10.0;
        let body = Rect::new(12.0, y, area.w - 24.0, area.h - y - 10.0);
        if self.choosing { self.ports(p, body) } else { self.voices(p, body, v) }
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        match a {
            SETTINGS => ctx.out.extend([Effect::Open("ms-settings:sound".into(), String::new()), Effect::Close]),
            CHOOSE => {
                self.choosing = !self.choosing;
                self.flow = Flow::default();
            }
            Act::Row(i) => {
                let from = if i >= INPUT { self.state.ins.get((i - INPUT) as usize) } else { self.state.outs.get(i as usize) };
                if let Some(o) = from {
                    self.send(Cmd::Use(o.id.clone()));
                }
            }
            Act::Pin(key) => {
                if let Some(a) = self.state.apps.iter().find(|a| a.key == key) {
                    self.send(Cmd::Mute(key, !a.muted));
                }
            }
            _ => {}
        }
    }

    fn slide(&mut self, key: u64, value: f32) {
        self.send(Cmd::Level(key, value));
    }

    fn key(&mut self, key: Key, _: &mut Ctx) -> bool {
        // Esc önce aygıt listesini kapatır.
        key == Key::Escape && std::mem::take(&mut self.choosing)
    }

    fn wheel(&mut self, steps: f32, _: f32) {
        self.flow.wheel(steps);
    }
}
