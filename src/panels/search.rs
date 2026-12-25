//! "Arama" sekmesi: uygulama, Windows ayarı ve dosya bulur. Dock'un üstünde
//! seçili sonucun yapılabilecekleri de yanında durur.

use super::{Act, Ctx, Effect, Env, Panel};
use crate::action::Action;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::dock::apps::{Id, Pin};
use crate::services::details::{APPS, Detail, Details};
use crate::services::media::Cover;
use crate::services::{Bell, View};
use crate::services::find::{self, Finder, Found, Hit, Kind};
use crate::ui::field::Key;
use crate::ui::painter::{Align, Painter};
use crate::ui::textbox::TextBox;
use crate::ui::{list::List, widgets};
use std::sync::Arc;
use windows::core::Result;

pub struct Search {
    text: TextBox,
    list: List,
    finder: Option<Finder>,
    found: Found,
    /// Dock'un üstünde: kutu altta, dock'a yakın; boşken bütün uygulamalar.
    low: bool,
    details: Option<Details>,
    /// Seçili sonuç için yapılabilecekler; çizerken hazırlanır.
    deeds: Vec<Deed>,
    /// Klavye sağdaki bölmede: seçili işlem.
    deed: Option<usize>,
}

/// Sağdaki bölmenin bir satırı.
struct Deed {
    glyph: char,
    icon: Option<Arc<Cover>>,
    /// Tünek simgesi için.
    id: Id,
    name: String,
    does: Effect,
}

const ROW: f32 = 40.0;
/// Yönetici olarak çalıştırma; Ctrl+Shift+Enter da bunu yapar.
pub const ADMIN: Act = Act::Button(1);
/// Dock'un üstünde sağdaki bölmenin eni.
pub const SIDE: f32 = 278.0;
const DEEDS: usize = 9;
const DEED_H: f32 = 32.0;

impl Search {
    pub fn new() -> Self {
        Self { text: TextBox::line(16.0), list: List::default(), finder: None, found: Found::default(), low: false, details: None, deeds: Vec::new(), deed: None }
    }

    pub fn browse(bell: Bell) -> Self {
        Self { finder: Some(Finder::start(bell, true)), details: Some(Details::start(bell)), low: true, ..Self::new() }
    }

    #[cfg(test)]
    pub fn sample(query: &str, found: Found, low: bool, details: Option<Details>) -> Self {
        let mut s = Self { found, low, details, ..Self::new() };
        s.text.set(query);
        s
    }

    fn hits(&self) -> Vec<&Hit> {
        self.found.apps.iter().chain(&self.found.files).collect()
    }

    fn run(&self, i: usize, ctx: &mut Ctx) {
        if let Some(h) = self.hits().get(i) {
            ctx.out.push(Effect::Open(h.target.clone(), String::new()));
            ctx.out.push(Effect::Close);
        }
    }

    /// Görünen satır sayısı.
    fn room(&self) -> usize {
        if self.low { 9 } else { 7 }
    }

    fn len(&self) -> usize {
        self.found.apps.len() + self.found.files.len()
    }

    fn list_key(&mut self, key: Key, len: usize, room: usize, ctx: &mut Ctx) -> bool {
        match key {
            Key::Up => self.list.step(-1, len, room),
            Key::Down => self.list.step(1, len, room),
            Key::Enter => self.run(self.list.at, ctx),
            _ => return false,
        }
        true
    }

    fn does(&self, i: usize, ctx: &mut Ctx) {
        let Some(d) = self.deeds.get(i) else { return };
        ctx.out.push(d.does.clone());
        // Sabitlerken arama açık kalır; sonucu dock'ta görünür.
        if !matches!(d.does, Effect::Pin(_)) {
            ctx.out.push(Effect::Close);
        }
    }

    fn side(&mut self, p: &Painter, r: Rect, v: &View) -> Result<()> {
        let c = p.pal;
        let Some(h) = self.hits().get(self.list.at).map(|h| (*h).clone()) else { return Ok(()) };
        let d = self.details.as_ref().and_then(|d| d.get(&h.target));
        self.deeds = deeds(&h, d.as_deref(), v.pins);
        self.deed = self.deed.map(|i| i.min(self.deeds.len().saturating_sub(1)));
        p.fill(r, 14.0, c.card)?;
        let icon = Rect::new(r.x + 16.0, r.y + 16.0, 40.0, 40.0);
        match (d.as_ref().and_then(|d| d.icon.as_ref()).or(h.icon.as_ref()), h.kind) {
            _ if v.own_icon(p, &h.id, icon) => {}
            (Some(i), _) => p.image(i, icon, 0.0)?,
            (_, Kind::Setting) => p.icon('\u{E713}', icon, 30.0, c.muted)?,
            (_, Kind::App) => p.icon('\u{ECAA}', icon, 30.0, c.muted)?,
            (_, Kind::File) => p.icon('\u{E8A5}', icon, 30.0, c.muted)?,
        }
        p.text(&h.name, Rect::new(r.x + 68.0, r.y + 15.0, r.w - 80.0, 22.0), 15.0, true, Align::Left, c.text)?;
        let kind = match h.kind {
            Kind::App => t("Uygulama", "App"),
            Kind::Setting => t("Windows ayarı", "Windows setting"),
            Kind::File => t("Dosya", "File"),
        };
        p.text(kind, Rect::new(r.x + 68.0, r.y + 37.0, r.w - 80.0, 18.0), 12.0, false, Align::Left, c.muted)?;
        p.fill(Rect::new(r.x + 16.0, r.y + 70.0, r.w - 32.0, 1.0), 0.0, c.faint)?;
        for (i, d) in self.deeds.iter().enumerate() {
            let l = Rect::new(r.x + 8.0, r.y + 78.0 + i as f32 * DEED_H, r.w - 16.0, DEED_H - 2.0);
            if self.deed == Some(i) {
                p.fill(l, 9.0, c.card)?;
                p.fill(Rect::new(l.x, l.y + 8.0, 3.0, l.h - 16.0), 1.5, c.accent)?;
            }
            let g = Rect::new(l.x + 11.0, l.y + 7.0, 16.0, 16.0);
            // Aynı ailenin uygulamalarında simge listeden gelir.
            let own = v.own_icon(p, &d.id, g);
            let listed = match &d.does {
                Effect::Open(t, _) if !own && i > 0 && d.icon.is_none() && t.starts_with(APPS) => v.icons.get(t),
                _ => None,
            };
            match d.icon.as_ref().or(listed.as_ref()) {
                _ if own => {}
                Some(m) => p.image(m, g, 0.0)?,
                None => p.icon(d.glyph, g, 14.0, c.accent)?,
            }
            p.text(&d.name, Rect::new(l.x + 38.0, l.y, l.w - 46.0, l.h - 1.0), 13.0, false, Align::Left, c.text)?;
            p.hit(l, Action::Panel(Act::Pin(i as u64)));
        }
        Ok(())
    }
}

/// Görevin açtığı program; mağaza uygulamasında görevin sahibi.
fn named(target: &str, owner: &Id) -> Id {
    if target.starts_with(APPS) { owner.clone() } else { Id { aumid: String::new(), exe: target.into() } }
}

/// Dock'taki karşılığı. Windows'un kendi ürettiği kimlikler pencerede
/// görünmez; onlarda program dosyası eşleşir.
fn pin(h: &Hit, d: &Detail) -> Option<Pin> {
    let id = h.target.strip_prefix(APPS)?;
    let made = id.contains('\\') || id.starts_with("Microsoft.AutoGenerated.");
    let id = Id { aumid: if made { String::new() } else { id.into() }, exe: if d.exe.to_lowercase().ends_with(".exe") { d.exe.clone() } else { String::new() } };
    (id != Id::default()).then(|| Pin { name: h.name.clone(), target: h.target.clone(), args: String::new(), id })
}

fn deeds(h: &Hit, d: Option<&Detail>, pins: &[Pin]) -> Vec<Deed> {
    let deed = |glyph, name: &str, does| Deed { glyph, icon: None, id: Id::default(), name: name.into(), does };
    let mut l = vec![deed('\u{E8A7}', t("Aç", "Open"), Effect::Open(h.target.clone(), String::new()))];
    let Some(d) = d else { return l };
    if d.admin {
        let (target, args) = if d.exe.is_empty() { (&h.target, "") } else { (&d.exe, d.args.as_str()) };
        l.push(deed('\u{E7EF}', t("Yönetici olarak çalıştır", "Run as administrator"), Effect::Admin(target.clone(), args.into())));
    }
    if d.exe.contains('\\') {
        l.push(deed('\u{E838}', t("Dosya konumunu aç", "Open file location"), Effect::Show(d.exe.clone())));
    }
    if h.kind == Kind::File {
        l.push(deed('\u{E8C8}', t("Yolu kopyala", "Copy path"), Effect::Copy(h.target.clone())));
    }
    if let Some(p) = pin(h, d) {
        let has = pins.iter().any(|o| o.id.same(&p.id));
        l.push(deed(if has { '\u{E77A}' } else { '\u{E718}' }, if has { t("Dock'tan çıkar", "Unpin from dock") } else { t("Dock'a sabitle", "Pin to dock") }, Effect::Pin(p)));
    }
    if h.kind == Kind::App {
        for j in &d.jobs {
            let (target, args) = (j.target.clone(), j.args.clone());
            l.push(Deed { icon: j.icon.clone(), id: named(&j.target, &h.id), ..deed('\u{E8A7}', &j.title, if j.admin { Effect::Admin(target, args) } else { Effect::Open(target, args) }) });
        }
        // Görevlerde zaten olan sürüm ikinci kez yazılmaz.
        for k in find::kin(&h.name, 4) {
            if !l.iter().any(|d| d.name == k.name) {
                l.push(Deed { id: k.id, ..deed('\u{ECAA}', &k.name, Effect::Open(k.target, String::new())) });
            }
        }
    }
    l.truncate(DEEDS);
    l
}

impl Panel for Search {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        if let Some(f) = &self.finder {
            self.found = f.found();
        }
        let c = p.pal;
        let hint = t("Uygulama, ayar veya dosya ara", "Search apps, settings or files");
        // Alttaki kutunun sağında Başlat düğmesine yer kalır.
        let (side, top, input) = if self.low {
            (12.0, area.y + 12.0, Rect::new(12.0, area.y + area.h - 52.0, area.w - 72.0, 40.0))
        } else {
            (28.0, area.y + 54.0, Rect::new(28.0, area.y + 6.0, area.w - 56.0, 40.0))
        };
        widgets::search_box(p, input, &mut self.text, v.typing, hint)?;
        // Bölme sağda; liste ona kadar uzanır.
        let area = if self.low { Rect::new(area.x, area.y, area.w - SIDE - 10.0, area.h) } else { area };
        let (len, room) = (self.len(), self.room());
        let rows = self.list.shown(len, room);
        if len == 0 {
            let s = match (self.text.field.text().trim().is_empty(), self.found.ready || self.finder.is_none()) {
                (true, _) => t("Yazmaya başla. Enter açar, Esc kapatır.", "Start typing. Enter opens, Esc closes."),
                (false, false) => t("Uygulamalar okunuyor…", "Reading apps…"),
                (false, true) => t("Bir şey bulunamadı.", "Nothing found."),
            };
            return p.text(s, Rect::new(area.x, top + 40.0, area.w, 40.0), 14.0, false, Align::Center, c.muted);
        }
        let at = self.list.at;
        if self.low {
            widgets::scrollbar(p, Rect::new(area.w - 9.0, top, 3.0, room as f32 * ROW - 2.0), rows.clone(), len)?;
        }
        // Listede okun yeri.
        let more = if self.low { 24.0 } else { 0.0 };
        let hits = self.hits();
        for (n, i) in rows.enumerate() {
            let h = hits[i];
            let r = Rect::new(side, top + n as f32 * ROW, area.w - 2.0 * side, ROW - 2.0);
            if i == at {
                p.fill(r, 10.0, c.card)?;
                p.fill(Rect::new(r.x, r.y + 10.0, 3.0, r.h - 20.0), 1.5, c.accent)?;
            }
            let icon = Rect::new(r.x + 12.0, r.y + 7.0, 24.0, 24.0);
            // Bütün uygulamalar listelenirken simgeler görünen satırlar için istenir.
            let own = v.own_icon(p, &h.id, icon);
            let listed = (!own && self.low && h.kind == Kind::App && self.found.query.is_empty()).then(|| v.icons.get(&h.target)).flatten();
            match (h.icon.as_ref().or(listed.as_ref()), h.kind) {
                _ if own => {}
                (Some(i), _) => p.image(i, icon, 0.0)?,
                (_, Kind::Setting) => p.icon('\u{E713}', icon, 17.0, c.muted)?,
                (_, Kind::App) => p.icon('\u{ECAA}', icon, 17.0, c.muted)?,
                (_, Kind::File) => p.icon('\u{E8A5}', icon, 17.0, c.muted)?,
            }
            let note = match h.kind {
                Kind::App => t("Uygulama", "App"),
                Kind::Setting => t("Ayar", "Setting"),
                Kind::File => &h.detail,
            };
            let wide = if h.kind == Kind::File { if self.low { 170.0 } else { 250.0 } } else { 90.0 };
            p.text(&h.name, Rect::new(r.x + 48.0, r.y, r.w - 48.0 - wide - 24.0 - more, r.h - 1.0), 14.0, false, Align::Left, c.text)?;
            p.text(note, Rect::new(r.x + r.w - wide - 12.0 - more, r.y, wide, r.h - 1.0), 12.0, false, Align::Right, c.muted)?;
            p.hit(r, Action::Panel(Act::Row(i as u64)));
            if self.low {
                let b = Rect::new(r.x + r.w - 34.0, r.y, 34.0, r.h);
                p.icon('\u{E76C}', b, 11.0, if i == at { c.accent } else { c.muted })?;
                p.hit(b, Action::Panel(Act::Remove(i as u64)));
            }
        }
        if self.low {
            self.side(p, Rect::new(area.w + 2.0, top, SIDE - 6.0, room as f32 * ROW - 2.0), v)?;
        }
        Ok(())
    }

    fn open(&mut self, env: &Env) {
        self.finder = Some(Finder::start(env.bell, false));
    }

    /// Kapanınca listeler ve iş parçacıkları da gider.
    fn close(&mut self, _: &mut Ctx) {
        *self = Self::new();
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        match a {
            Act::Row(i) => self.run(i as usize, ctx),
            // Satırın oku: açmadan seçer, işlemleri sağda görünür.
            Act::Remove(i) => {
                self.list.at = i as usize;
                self.deed = None;
            }
            Act::Pin(i) => self.does(i as usize, ctx),
            ADMIN => {
                if let Some(i) = self.deeds.iter().position(|d| matches!(d.does, Effect::Admin(..))) {
                    self.does(i, ctx);
                }
            }
            _ => {}
        }
    }

    fn key(&mut self, key: Key, ctx: &mut Ctx) -> bool {
        let (len, room, last) = (self.len(), self.room(), self.deeds.len().saturating_sub(1));
        match (key, self.deed) {
            // Tab sağdaki bölmeye geçer; Tab, sol ok veya Esc geri döner.
            (Key::Tab, None) if self.low && !self.deeds.is_empty() => self.deed = Some(0),
            (Key::Tab | Key::Left | Key::Escape, Some(_)) => self.deed = None,
            (Key::Up, Some(i)) => self.deed = Some(i.saturating_sub(1)),
            (Key::Down, Some(i)) => self.deed = Some((i + 1).min(last)),
            (Key::Enter, Some(i)) => self.does(i, ctx),
            (k, _) => return self.list_key(k, len, room, ctx),
        }
        true
    }

    fn text(&mut self) -> Option<&mut TextBox> {
        Some(&mut self.text)
    }

    fn edited(&mut self, _: &mut Ctx) {
        self.list.reset();
        self.deed = None;
        if let Some(f) = &self.finder {
            f.ask(&self.text.field.text());
        }
    }

    fn wheel(&mut self, steps: f32, _: f32) {
        self.list.wheel(steps, self.len(), self.room());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::details::Job;

    fn hit(kind: Kind, name: &str, target: &str) -> Hit {
        Hit { kind, name: name.into(), detail: String::new(), target: target.into(), icon: None, id: Id::default() }
    }

    fn names(l: &[Deed]) -> Vec<&str> {
        l.iter().map(|d| d.name.as_str()).collect()
    }

    #[test]
    fn uygulamanin_islemleri() {
        let h = hit(Kind::App, "Windows PowerShell", r"shell:AppsFolder\{1AC1}\powershell.exe");
        let exe = r"C:\Windows\powershell.exe".to_string();
        let ise = Job { title: "Windows PowerShell ISE".into(), target: r"C:\Windows\ise.exe".into(), args: String::new(), admin: false, icon: None };
        let d = Detail { exe: exe.clone(), admin: true, jobs: vec![Job { title: "ISE yönetici".into(), admin: true, ..ise.clone() }, ise], ..Detail::default() };
        let l = deeds(&h, Some(&d), &[]);
        assert_eq!(names(&l), ["Aç", "Yönetici olarak çalıştır", "Dosya konumunu aç", "Dock'a sabitle", "ISE yönetici", "Windows PowerShell ISE"]);
        assert!(matches!(&l[1].does, Effect::Admin(t, _) if *t == exe) && matches!(&l[4].does, Effect::Admin(..)) && matches!(&l[5].does, Effect::Open(..)));
        // Üretilmiş kimlik değil, program dosyası eşleşir.
        let p = pin(&h, &d).unwrap();
        assert_eq!((p.id.aumid.as_str(), p.id.exe.as_str()), ("", exe.as_str()));
        assert!(names(&deeds(&h, Some(&d), &[p])).contains(&"Dock'tan çıkar"));
    }

    #[test]
    fn magaza_uygulamasi_dosya_ve_ayar() {
        let store = hit(Kind::App, "Hesap", r"shell:AppsFolder\Hesap_8wek!App");
        assert_eq!(names(&deeds(&store, Some(&Detail::default()), &[])), ["Aç", "Dock'a sabitle"]);
        let file = hit(Kind::File, "a.txt", r"C:\b\a.txt");
        assert_eq!(names(&deeds(&file, Some(&Detail { exe: r"C:\b\a.txt".into(), ..Detail::default() }), &[])), ["Aç", "Dosya konumunu aç", "Yolu kopyala"]);
        assert_eq!(names(&deeds(&hit(Kind::Setting, "Ses", "ms-settings:sound"), Some(&Detail::default()), &[])), ["Aç"]);
        // Ayrıntı gelene kadar yalnızca açılır.
        assert_eq!(deeds(&store, None, &[]).len(), 1);
    }
}
