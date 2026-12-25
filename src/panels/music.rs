//! "Müzik" sekmesi: kapak, parça, düğmeler ve zaman çubuğu.

use super::Panel;
use crate::action::{Action, Slider};
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::View;
use crate::services::media::Cmd;
use crate::ui::painter::{Align, Painter};
use crate::ui::widgets;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::core::Result;

pub struct Music;

pub fn minutes(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

impl Panel for Music {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let c = p.pal;
        let Some(track) = v.track else {
            p.icon('\u{E8D6}', Rect::new(area.x, area.y + 44.0, area.w, 40.0), 30.0, c.muted)?;
            let s = t("Çalan bir şey yok. Bir şarkı başlat, burada görünsün.", "Nothing is playing. Start a song and it shows up here.");
            return p.text(s, Rect::new(area.x, area.y + 92.0, area.w, 30.0), 15.0, false, Align::Center, c.muted);
        };
        let cover = Rect::new(28.0, area.y + 10.0, 124.0, 124.0);
        match &track.cover {
            Some(i) => p.image(i, cover, 16.0)?,
            None => {
                p.fill(cover, 16.0, c.card)?;
                p.icon('\u{E8D6}', cover, 36.0, c.muted)?;
            }
        }
        let x = 174.0;
        let w = area.w - x - 28.0;
        // Birden çok program varsa adı bir düğmedir ve sıradakine geçirir.
        let many = track.players > 1;
        let tag = Rect::new(area.w - 28.0 - 118.0, area.y + 12.0, 118.0, 26.0);
        if many {
            p.fill(tag, 13.0, c.card)?;
            p.text(&track.app, Rect::new(tag.x + 10.0, tag.y, tag.w - 32.0, tag.h - 1.0), 12.0, false, Align::Center, c.text)?;
            p.icon('\u{E76C}', Rect::new(tag.x + tag.w - 24.0, tag.y, 16.0, tag.h), 9.0, c.muted)?;
            p.hit(tag, Action::Media(Cmd::Cycle));
        } else {
            p.text(&track.app, tag, 12.0, false, Align::Right, c.muted)?;
        }
        let title = if track.title.is_empty() { t("Adsız parça", "Untitled") } else { &track.title };
        p.text(title, Rect::new(x, area.y + 8.0, w - 130.0, 32.0), 20.0, true, Align::Left, c.text)?;
        p.text(&track.artist, Rect::new(x, area.y + 40.0, w, 24.0), 14.0, false, Align::Left, c.muted)?;

        let mid = x + w / 2.0;
        let y = area.y + 78.0;
        let play = Rect::new(mid - 25.0, y, 50.0, 50.0);
        p.fill(play, 25.0, c.accent)?;
        p.icon(if track.playing { '\u{E769}' } else { '\u{E768}' }, play, 20.0, c.on_accent)?;
        p.hit(play, Action::Media(Cmd::Toggle));
        for (dx, glyph, can, cmd) in [
            (-88.0, '\u{E892}', track.can_previous, Cmd::Previous),
            (44.0, '\u{E893}', track.can_next, Cmd::Next),
        ] {
            let r = Rect::new(mid + dx, y + 3.0, 44.0, 44.0);
            p.icon(glyph, r, 18.0, if can { c.text } else { c.faint })?;
            if can {
                p.hit(r, Action::Media(cmd));
            }
        }

        let line = Rect::new(78.0, area.y + 152.0, area.w - 156.0, 30.0);
        let now = track.position_ms(unsafe { GetTickCount64() });
        if track.length_ms <= 0 {
            return p.text(t("Süre bilinmiyor", "Unknown length"), line, 12.0, false, Align::Center, c.muted);
        }
        let share = v.seek.unwrap_or(now as f32 / track.length_ms as f32);
        let shown = (share as f64 * track.length_ms as f64) as i64;
        widgets::slider(p, line, share, track.can_seek.then_some(Slider::Seek))?;
        p.text(&minutes(shown), Rect::new(22.0, line.y, 46.0, line.h), 12.0, false, Align::Right, c.muted)?;
        p.text(&minutes(track.length_ms), Rect::new(line.x + line.w + 10.0, line.y, 50.0, line.h), 12.0, false, Align::Left, c.muted)
    }

    fn every_ms(&self, v: &View) -> Option<u32> {
        v.track.is_some_and(|t| t.playing).then_some(1000)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sure_yazilir() {
        assert_eq!(super::minutes(83_400), "1:23");
        assert_eq!(super::minutes(3_723_000), "1:02:03");
        assert_eq!(super::minutes(-5), "0:00");
    }
}
