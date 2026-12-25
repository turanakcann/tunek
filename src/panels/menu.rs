//! Dock'un sağ tık menüsü. Uygulamanın kendi görevleri ("Yeni gizli pencere",
//! son açılanlar) sonradan gelir ve üste eklenir: menü alttan sabittir, imlecin
//! altındaki satır yerinden oynamaz.

use super::{Act, Ctx, Effect, Panel};
use crate::action::Action;
use crate::dock::apps::Id;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::View;
use crate::services::details::{APPS, Detail, Details};
use crate::services::media::Cover;
use crate::ui::field::Key;
use crate::ui::painter::{Align, Painter};
use std::sync::Arc;
use windows::core::Result;

/// Menünün sabit bir satırı.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: usize,
    pub glyph: char,
    pub text: String,
}

/// Ayırıcı.
pub const GAP: usize = 0;
/// "Güç" sayfası ve içindekiler. Kapatma bir tık daha uzakta: yanlışlıkla seçilmesin.
pub const POWER: usize = 29;
pub const POWERS: std::ops::Range<usize> = 30..34;
/// "Yeni pencere"; yönetici ve konum bunun altına girer.
pub const FRESH: usize = 1;

const W: f32 = 268.0;
const EDGE: f32 = 7.0;

#[derive(Clone)]
enum Does {
    Nothing,
    Pick(usize),
    Run(Effect),
    Page(bool),
}

struct Row {
    glyph: char,
    icon: Option<Arc<Cover>>,
    id: Id,
    text: String,
    does: Does,
    head: bool,
}

impl Row {
    fn new(glyph: char, text: &str, does: Does) -> Self {
        Self { glyph, icon: None, id: Id::default(), text: text.into(), does, head: false }
    }

    fn gap() -> Self {
        Self::new(' ', "", Does::Nothing)
    }

    fn tall(&self) -> f32 {
        match (self.head, self.text.is_empty()) {
            (true, _) => 36.0,
            (_, true) => 9.0,
            _ => 32.0,
        }
    }

    fn live(&self) -> bool {
        !matches!(self.does, Does::Nothing)
    }
}

/// Üstünde tıklanan uygulama.
#[derive(Clone, Default)]
pub struct Subject {
    pub name: String,
    pub id: Id,
    /// Açma adresi.
    pub target: String,
}

pub struct Menu {
    lines: Vec<Line>,
    app: Option<Subject>,
    details: Option<Details>,
    power: bool,
    /// Seçili satır, sondan sayılır: üste satır eklenince kaymaz.
    at: Option<usize>,
}

/// Görevler Windows'un verdiği kimlikle bulunur; yoksa program dosyasıyla yetinilir.
fn address(a: &Subject) -> String {
    if a.id.aumid.is_empty() { a.id.target() } else { format!("{APPS}{}", a.id.aumid) }
}

fn rows(lines: &[Line], app: Option<&Subject>, d: Option<&Detail>, power: bool) -> Vec<Row> {
    let fixed = |l: &Line| match l.id {
        GAP => Row::gap(),
        POWER => Row::new(l.glyph, &l.text, Does::Page(true)),
        id => Row::new(l.glyph, &l.text, Does::Pick(id)),
    };
    if power {
        let back = Row::new('\u{E76B}', t("Güç", "Power"), Does::Page(false));
        return [back, Row::gap()].into_iter().chain(lines.iter().filter(|l| POWERS.contains(&l.id)).map(fixed)).collect();
    }
    let mut out = Vec::new();
    let mut extra = Vec::new();
    if let Some(a) = app {
        out.push(Row { id: a.id.clone(), head: true, ..Row::new('\u{ECAA}', &a.name, Does::Nothing) });
        if let Some(d) = d {
            for j in &d.jobs {
                let (target, args) = (j.target.clone(), j.args.clone());
                let does = if j.admin { Effect::Admin(target, args) } else { Effect::Open(target, args) };
                let id = if j.target.starts_with(APPS) { a.id.clone() } else { Id { aumid: String::new(), exe: j.target.clone() } };
                out.push(Row { icon: j.icon.clone(), id, ..Row::new('\u{E8A7}', &j.title, Does::Run(does)) });
            }
            if !d.jobs.is_empty() {
                out.push(Row::gap());
            }
            let exe = if d.exe.is_empty() && !a.id.packaged() { &a.id.exe } else { &d.exe };
            if d.admin || exe.to_lowercase().ends_with(".exe") {
                let (target, args) = if exe.is_empty() { (&a.target, "") } else { (exe, d.args.as_str()) };
                extra.push(Row::new('\u{E7EF}', t("Yönetici olarak çalıştır", "Run as administrator"), Does::Run(Effect::Admin(target.clone(), args.into()))));
            }
            if exe.contains('\\') {
                extra.push(Row::new('\u{E838}', t("Dosya konumunu aç", "Open file location"), Does::Run(Effect::Show(exe.clone()))));
            }
        }
    }
    for l in lines.iter().filter(|l| !POWERS.contains(&l.id)) {
        out.push(fixed(l));
        if l.id == FRESH {
            out.append(&mut extra);
        }
    }
    out
}

impl Menu {
    pub fn new(lines: Vec<Line>, app: Option<Subject>, details: Option<Details>) -> Self {
        Self { lines, app, details, power: false, at: None }
    }

    #[cfg(test)]
    pub fn paged(mut self) -> Self {
        (self.power, self.at) = (true, Some(1));
        self
    }

    fn rows(&self) -> Vec<Row> {
        let d = self.app.as_ref().zip(self.details.as_ref()).and_then(|(a, d)| d.get(&address(a)));
        rows(&self.lines, self.app.as_ref(), d.as_deref(), self.power)
    }

    fn step(&mut self, down: bool) {
        let live: Vec<usize> = self.rows().iter().rev().enumerate().filter(|(_, r)| r.live()).map(|(i, _)| i).collect();
        let Some(last) = live.len().checked_sub(1) else { return };
        // Sondan sayıldığı için aşağısı küçük sayıdır.
        let now = self.at.and_then(|a| live.iter().position(|i| *i == a));
        self.at = Some(live[match (now, down) {
            (None | Some(0), true) => last,
            (Some(i), true) => i - 1,
            (None, false) => 0,
            (Some(i), false) => if i == last { 0 } else { i + 1 },
        }]);
    }

    fn run(&mut self, back: usize, ctx: &mut Ctx) {
        let Some(r) = self.rows().into_iter().rev().nth(back) else { return };
        match r.does {
            Does::Nothing => {}
            Does::Page(on) => {
                (self.power, self.at) = (on, None);
            }
            Does::Pick(id) => ctx.out.push(Effect::Menu(id)),
            Does::Run(e) => ctx.out.extend([Effect::Close, e]),
        }
    }
}

impl Panel for Menu {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let c = p.pal;
        let rows = self.rows();
        let (n, mut y) = (rows.len(), area.y + EDGE);
        for (i, o) in rows.iter().enumerate() {
            let back = n - 1 - i;
            let r = Rect::new(area.x + EDGE, y, area.w - 2.0 * EDGE, o.tall());
            y += r.h;
            if o.text.is_empty() {
                p.fill(Rect::new(r.x + 8.0, r.y + 4.0, r.w - 16.0, 1.0), 0.0, c.faint)?;
                continue;
            }
            if o.live() {
                if self.at == Some(back) {
                    p.fill(r, 9.0, c.card)?;
                }
                p.hit(r, Action::Panel(Act::Row(back as u64)));
            }
            let side = if o.head { 22.0 } else { 16.0 };
            let g = Rect::new(r.x + 20.0 - side / 2.0, r.y + (r.h - side) / 2.0, side, side);
            if !v.own_icon(p, &o.id, g) {
                let listed = (o.head && o.icon.is_none()).then(|| v.icons.get(&self.app.as_ref().map(|a| a.target.clone()).unwrap_or_default())).flatten();
                match o.icon.as_ref().or(listed.as_ref()) {
                    Some(m) => p.image(m, g, 0.0)?,
                    None => p.icon(o.glyph, g, 15.0, if o.head { c.muted } else { c.accent })?,
                }
            }
            let more = matches!(o.does, Does::Page(true));
            p.text(&o.text, Rect::new(r.x + 42.0, r.y, r.w - 50.0 - if more { 20.0 } else { 0.0 }, r.h - 1.0), 13.0, o.head, Align::Left, c.text)?;
            if more {
                p.icon('\u{E76C}', Rect::new(r.x + r.w - 26.0, r.y, 18.0, r.h), 10.0, c.muted)?;
            }
        }
        Ok(())
    }

    fn size(&mut self) -> Option<(f32, f32)> {
        Some((W, 2.0 * EDGE + self.rows().iter().map(Row::tall).sum::<f32>()))
    }

    fn hover(&mut self, a: Option<Act>) -> bool {
        let at = match a {
            Some(Act::Row(i)) => Some(i as usize),
            _ => None,
        };
        std::mem::replace(&mut self.at, at) != at
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        if let Act::Row(i) = a {
            self.run(i as usize, ctx);
        }
    }

    fn key(&mut self, key: Key, ctx: &mut Ctx) -> bool {
        match key {
            Key::Down | Key::Tab => self.step(true),
            Key::Up => self.step(false),
            Key::Enter => {
                if let Some(i) = self.at {
                    self.run(i, ctx);
                    // Klavyeyle açılan sayfanın ilk satırı hazır olsun.
                    if self.at.is_none() {
                        self.step(true);
                    }
                }
            }
            Key::Right if self.at.is_some_and(|i| self.rows().iter().rev().nth(i).is_some_and(|r| matches!(r.does, Does::Page(true)))) => {
                (self.power, self.at) = (true, None);
                self.step(true);
            }
            Key::Left | Key::Escape if self.power => (self.power, self.at) = (false, None),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::details::Job;

    fn line(id: usize, text: &str) -> Line {
        Line { id, glyph: 'x', text: text.into() }
    }
    fn names(r: &[Row]) -> Vec<&str> {
        r.iter().map(|r| r.text.as_str()).collect()
    }

    #[test]
    fn gorevler_ustte_yonetici_yeni_pencerenin_altinda() {
        let app = Subject { name: "Firefox".into(), id: Id { aumid: "308".into(), exe: r"C:\f\firefox.exe".into() }, target: r"C:\f\firefox.exe".into() };
        let lines = [line(FRESH, "Yeni pencere"), line(2, "Sabitle"), line(GAP, ""), line(6, "Görev Yöneticisi")];
        assert_eq!(names(&rows(&lines, Some(&app), None, false)), ["Firefox", "Yeni pencere", "Sabitle", "", "Görev Yöneticisi"]);
        let job = Job { title: "Gizli pencere".into(), target: "firefox.exe".into(), args: "-p".into(), admin: false, icon: None };
        let d = Detail { jobs: vec![job], ..Detail::default() };
        assert_eq!(names(&rows(&lines, Some(&app), Some(&d), false)), ["Firefox", "Gizli pencere", "", "Yeni pencere", "Yönetici olarak çalıştır", "Dosya konumunu aç", "Sabitle", "", "Görev Yöneticisi"]);
        // Mağaza uygulamasının dosyası gösterilmez, yönetici olarak da açılmaz.
        let app = Subject { id: Id { aumid: "a!b".into(), exe: r"C:\Program Files\WindowsApps\x\a.exe".into() }, ..app };
        assert!(!names(&rows(&lines, Some(&app), Some(&Detail::default()), false)).contains(&"Dosya konumunu aç"));
    }

    #[test]
    fn oklar_ayiriciyi_atlar_guc_ayri_sayfada() {
        let mut m = Menu::new(vec![line(8, "Başlat"), line(GAP, ""), line(POWER, "Güç"), line(33, "Kapat")], None, None);
        let on = |m: &Menu| m.rows().iter().rev().nth(m.at.unwrap()).unwrap().text.clone();
        assert!(!names(&m.rows()).contains(&"Kapat"));
        m.step(true);
        assert_eq!(on(&m), "Başlat");
        m.step(true);
        assert_eq!(on(&m), "Güç");
        m.step(true);
        assert_eq!(on(&m), "Başlat");
        m.step(false);
        assert_eq!(on(&m), "Güç");
        m.power = true;
        assert_eq!(names(&m.rows()), ["Güç", "", "Kapat"]);
    }
}
