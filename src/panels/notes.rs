//! "Notlar" sekmesi. Her not `data\notlar` içinde düz bir metin dosyasıdır;
//! yazarken kendiliğinden kaydedilir.

use super::today::clock;
use super::{Act, Ctx, Effect, Env, Panel};
use crate::action::Action;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::View;
use crate::ui::list::List;
use crate::ui::painter::{Align, Painter};
use crate::ui::textbox::TextBox;
use crate::ui::widgets;
use crate::{shell, store};
use chrono::{DateTime, Local, NaiveDateTime};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};
use std::{fs, io};
use windows::core::Result;

/// Bundan büyüğü veya metin olmayanı kendi programında açılır.
const LARGEST: u64 = 100_000;
/// Son harften sonra kaydetmek için bekleme.
const PAUSE_MS: u32 = 700;
const ROW: f32 = 46.0;
const ROOM: usize = 6;
const NEW: u8 = 1;

struct Note {
    path: PathBuf,
    title: String,
    at: SystemTime,
    /// Yalnızca başka programla açılabilir.
    foreign: bool,
}

pub struct Notes {
    dir: PathBuf,
    notes: Vec<Note>,
    /// Açık not; `None` henüz dosyası olmayan yeni not.
    now: Option<PathBuf>,
    body: TextBox,
    crlf: bool,
    changed: Option<Instant>,
    list: List,
}

fn title(text: &str) -> String {
    text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(60).collect()
}

fn read(path: PathBuf) -> Option<Note> {
    let m = fs::metadata(&path).ok().filter(|m| m.is_file())?;
    let text = if m.len() <= LARGEST { fs::read_to_string(&path).ok() } else { None };
    let name = path.file_stem()?.to_string_lossy().into_owned();
    let head = text.as_deref().map(title).filter(|s| !s.is_empty()).unwrap_or(name);
    Some(Note { title: head, at: m.modified().ok()?, foreign: text.is_none(), path })
}

/// Yeniden eskiye.
fn scan(dir: &Path) -> Vec<Note> {
    let mut all: Vec<Note> = fs::read_dir(dir).into_iter().flatten().flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")))
        .filter_map(read)
        .collect();
    all.sort_by_key(|n| std::cmp::Reverse(n.at));
    all
}

fn fresh(dir: &Path, now: NaiveDateTime) -> PathBuf {
    let base = now.format("%Y-%m-%d %H.%M").to_string();
    (1..).map(|i| dir.join(if i == 1 { format!("{base}.txt") } else { format!("{base} ({i}).txt") }))
        .find(|p| !p.exists()).unwrap_or_default()
}

impl Notes {
    pub fn new() -> Self {
        Self {
            dir: PathBuf::new(), notes: Vec::new(), now: None, body: TextBox::page("", 14.0),
            crlf: false, changed: None, list: List::default(),
        }
    }

    pub fn load(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.notes = scan(&self.dir);
        self.show(self.notes.iter().find(|n| !n.foreign).map(|n| n.path.clone()));
    }

    fn show(&mut self, path: Option<PathBuf>) {
        let text = path.as_ref().and_then(|p| fs::read_to_string(p).ok());
        // Okunamayan not boş görünüp üstüne yazılmasın.
        self.now = path.filter(|_| text.is_some());
        let text = text.unwrap_or_default();
        self.crlf = text.contains("\r\n");
        self.body = TextBox::page(&text, 14.0);
        self.changed = None;
    }

    fn save(&mut self) {
        if self.changed.take().is_none() {
            return;
        }
        let text = self.body.field.text();
        if self.now.is_none() && text.trim().is_empty() {
            return;
        }
        let path = self.now.clone().unwrap_or_else(|| fresh(&self.dir, Local::now().naive_local()));
        let out = if self.crlf { text.replace('\n', "\r\n") } else { text };
        let done: io::Result<()> = store::write(&path, out.as_bytes());
        if let Err(e) = done {
            eprintln!("not yazılamadı: {e}");
            // Bir sonraki fırsatta yeniden denenir.
            self.changed = Some(Instant::now());
            return;
        }
        self.now = Some(path);
        self.notes = scan(&self.dir);
    }
}

impl Panel for Notes {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        if self.changed.is_some_and(|c| c.elapsed().as_millis() >= u128::from(PAUSE_MS)) {
            self.save();
        }
        let c = p.pal;
        let (x, w, top) = (28.0, 190.0, area.y + 6.0);
        let new = Rect::new(x, top, w, 36.0);
        p.outline(new, 10.0, 1.0, c.faint)?;
        p.icon('\u{E710}', Rect::new(new.x + 10.0, new.y, 22.0, new.h), 12.0, c.accent)?;
        p.text(t("Yeni not", "New note"), Rect::new(new.x + 40.0, new.y, w - 50.0, new.h - 1.0), 13.0, true, Align::Left, c.text)?;
        p.hit(new, Action::Panel(Act::Button(NEW)));

        let rows = self.list.shown(self.notes.len(), ROOM);
        for (n, i) in rows.clone().enumerate() {
            let o = &self.notes[i];
            let r = Rect::new(x, top + 44.0 + n as f32 * (ROW + 2.0), w, ROW);
            if self.now.as_ref() == Some(&o.path) {
                p.fill(r, 10.0, c.card)?;
                p.fill(Rect::new(r.x, r.y + 13.0, 3.0, r.h - 26.0), 1.5, c.accent)?;
            }
            p.hit(r, Action::Panel(Act::Row(i as u64)));
            let at = DateTime::<Local>::from(o.at).naive_local();
            let side = if at.date() == Local::now().date_naive() { clock(at) } else { at.format("%d.%m.%Y").to_string() };
            p.text(&o.title, Rect::new(r.x + 12.0, r.y + 4.0, r.w - 44.0, 20.0), 13.0, false, Align::Left, c.text)?;
            p.text(&side, Rect::new(r.x + 12.0, r.y + 23.0, r.w - 44.0, 18.0), 11.0, false, Align::Left, c.muted)?;
            let b = Rect::new(r.x + r.w - 32.0, r.y, 30.0, r.h);
            p.icon('\u{E74D}', b, 12.0, c.muted)?;
            p.hit(b, Action::Panel(Act::Remove(i as u64)));
        }
        widgets::scrollbar(p, Rect::new(x + w + 4.0, top + 44.0, 4.0, ROOM as f32 * (ROW + 2.0)), rows, self.notes.len())?;

        let r = Rect::new(x + w + 14.0, top, area.w - 2.0 * x - w - 14.0, area.h - 22.0);
        p.fill(r, 12.0, c.card)?;
        if v.typing {
            p.outline(r, 12.0, 1.5, c.accent)?;
        }
        p.hit(r, Action::Text(0));
        self.body.draw(p, Rect::new(r.x + 14.0, r.y + 10.0, r.w - 26.0, r.h - 20.0), v.typing, 0, t("Buraya yaz; kendiliğinden kaydedilir.", "Write here; it saves itself."))
    }

    fn every_ms(&self, _: &View) -> Option<u32> {
        self.changed.map(|_| PAUSE_MS)
    }

    fn open(&mut self, env: &Env) {
        self.load(env.dir.join("notlar"));
    }

    fn close(&mut self, _: &mut Ctx) {
        self.save();
        *self = Self::new();
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        // Kaydetmek listeyi yeniden sıralar; önce hangi not olduğu bulunur.
        let at = |i: u64| self.notes.get(i as usize).map(|n| (n.path.clone(), n.foreign));
        match a {
            Act::Button(_) => {
                self.save();
                self.show(None);
            }
            Act::Row(i) => match at(i) {
                Some((path, true)) => ctx.out.push(Effect::Open(path.to_string_lossy().into_owned(), String::new())),
                Some((path, _)) => {
                    self.save();
                    self.show(Some(path));
                }
                None => {}
            },
            Act::Remove(i) => {
                let Some((path, _)) = at(i) else { return };
                if self.now.as_ref() == Some(&path) {
                    self.changed = None;
                } else {
                    self.save();
                }
                shell::recycle(&path);
                self.notes.retain(|n| n.path != path);
                if self.now.as_ref() == Some(&path) {
                    self.show(self.notes.iter().find(|n| !n.foreign).map(|n| n.path.clone()));
                }
            }
            Act::Pin(_) => {}
        }
    }

    fn text(&mut self) -> Option<&mut TextBox> {
        Some(&mut self.body)
    }

    fn edited(&mut self, _: &mut Ctx) {
        self.changed = Some(Instant::now());
    }

    fn wheel(&mut self, steps: f32, x: f32) {
        if x < 230.0 {
            self.list.wheel(steps, self.notes.len(), ROOM);
        } else {
            self.body.wheel(steps);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_kaydedilir_ve_satir_sonlari_korunur() {
        let d = store::Temp::new("notlar");
        let mut n = Notes::new();
        n.load(d.0.clone());
        assert!(n.now.is_none());
        n.changed = Some(Instant::now());
        n.save();
        assert_eq!(fs::read_dir(&d.0).unwrap().count(), 0, "boş not dosya açmaz");

        n.body.paste("\n Alışveriş \nsüt");
        n.changed = Some(Instant::now());
        n.save();
        assert_eq!(n.notes[0].title, "Alışveriş");
        n.show(None);
        assert!(n.body.field.is_empty());

        let f = d.0.join("dis.txt");
        fs::write(&f, "bir\r\niki").unwrap();
        n.show(Some(f.clone()));
        n.body.insert('!');
        n.changed = Some(Instant::now());
        n.save();
        let s = fs::read_to_string(&f).unwrap();
        assert!(s.contains("bir\r\n") && s.contains('!'), "{s:?}");
    }

    #[test]
    fn metin_olmayan_dosya_uzerine_yazilmaz() {
        let d = store::Temp::new("yabanci");
        fs::write(d.0.join("eski.txt"), [0xE7, 0xFF, 0x41]).unwrap();
        let mut n = Notes::new();
        n.load(d.0.clone());
        assert!(n.notes[0].foreign && n.now.is_none());
        assert_eq!(n.notes[0].title, "eski");
    }
}
