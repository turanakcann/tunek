//! Dock'taki saatin açtığı panel: saat, tarih ve takvim sekmesinin kendisi.

use super::calendar::Calendar;
use super::today::{clock, long_date};
use super::{Act, Ctx, Effect, Panel};
use crate::action::Action;
use crate::island::layout::Rect;
use crate::services::View;
use crate::ui::field::Key;
use crate::ui::painter::{Align, Painter};
use crate::ui::textbox::TextBox;
use chrono::{Datelike, Local};
use windows::core::Result;

pub struct ClockPanel(Calendar);

const SETTINGS: Act = Act::Button(200);
const HEAD: f32 = 66.0;

impl ClockPanel {
    pub fn new() -> Self {
        Self(Calendar::new())
    }
}

impl Panel for ClockPanel {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let c = p.pal;
        let now = Local::now().naive_local();
        p.text(&clock(now), Rect::new(28.0, 8.0, 130.0, 48.0), 34.0, true, Align::Left, c.text)?;
        let date = format!("{} {}", long_date(now), now.year());
        p.text(&date, Rect::new(158.0, 14.0, 340.0, 40.0), 15.0, false, Align::Left, c.muted)?;
        let gear = Rect::new(area.w - 48.0, 16.0, 32.0, 32.0);
        p.icon('\u{E713}', gear, 15.0, c.muted)?;
        p.hit(gear, Action::Panel(SETTINGS));
        p.fill(Rect::new(20.0, HEAD - 4.0, area.w - 40.0, 1.0), 0.0, c.faint)?;
        self.0.draw(p, Rect::new(0.0, HEAD, area.w, area.h - HEAD), v)
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        if a == SETTINGS {
            ctx.out.extend([Effect::Open("ms-settings:dateandtime".into(), String::new()), Effect::Close]);
        } else {
            self.0.act(a, ctx);
        }
    }

    fn key(&mut self, key: Key, ctx: &mut Ctx) -> bool {
        self.0.key(key, ctx)
    }

    fn text(&mut self) -> Option<&mut TextBox> {
        self.0.text()
    }

    fn wheel(&mut self, steps: f32, x: f32) {
        self.0.wheel(steps, x);
    }
}
