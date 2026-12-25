//! Metin kutusunun içi: yazı, imleç, seçim ve geri alma. Çizim `textbox.rs`
//! içindedir.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    Home,
    End,
    Backspace,
    /// Soldaki sözcüğü siler.
    BackWord,
    Delete,
    All,
    Undo,
    Redo,
    Enter,
    Escape,
    Tab,
}

type Past = (Vec<char>, usize);

#[derive(Clone, Debug, Default)]
pub struct Field {
    chars: Vec<char>,
    caret: usize,
    /// Seçimin öteki ucu; imleçle aynıysa seçim yoktur.
    anchor: usize,
    max: usize,
    digits: bool,
    lines: bool,
    undo: Vec<Past>,
    redo: Vec<Past>,
    /// Peş peşe yazılan harfler tek adımda geri alınır.
    typing: bool,
}

const UNDO: usize = 60;

impl Field {
    /// Yalnızca rakam alan kutu; içindeki seçili gelir, yazınca yerine geçer.
    pub fn number(value: u32, max: usize) -> Self {
        let chars: Vec<char> = value.to_string().chars().collect();
        Self { caret: chars.len(), chars, max, digits: true, ..Self::default() }
    }

    pub fn new(text: &str, lines: bool, max: usize) -> Self {
        Self { chars: text.chars().filter(|c| *c != '\r').collect(), max, lines, ..Self::default() }
    }

    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn selected(&self) -> String {
        let (a, b) = self.selection();
        self.chars[a..b].iter().collect()
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    /// DirectWrite yerleri UTF-16 birimiyle sayar.
    pub fn to_utf16(&self, at: usize) -> u32 {
        self.chars[..at].iter().map(|c| c.len_utf16() as u32).sum()
    }

    pub fn at_utf16(&self, units: u32) -> usize {
        let mut n = 0;
        self.chars.iter().position(|c| {
            let here = n >= units;
            n += c.len_utf16() as u32;
            here
        }).unwrap_or(self.chars.len())
    }

    pub fn insert(&mut self, c: char) -> bool {
        self.put(c.encode_utf8(&mut [0; 4]), true)
    }

    /// Yapıştırma: istenmeyen harfler atılır, sığdığı kadarı girer.
    pub fn paste(&mut self, s: &str) -> bool {
        self.put(s, false)
    }

    fn put(&mut self, s: &str, typed: bool) -> bool {
        let (a, b) = self.selection();
        let room = self.max - (self.chars.len() - (b - a));
        let new: Vec<char> = s.chars()
            .map(|c| if !self.lines && !typed && matches!(c, '\n' | '\t') { ' ' } else { c })
            .filter(|c| match c {
                '\n' => self.lines,
                '\t' => self.lines && !typed,
                c if self.digits => c.is_ascii_digit(),
                c => !c.is_control(),
            })
            .take(room)
            .collect();
        if new.is_empty() {
            return false;
        }
        self.remember(typed && a == b && !new[0].is_whitespace());
        let end = a + new.len();
        self.chars.splice(a..b, new);
        self.go(end, false);
        true
    }

    /// Yazı değiştiyse `true`.
    pub fn key(&mut self, key: Key, shift: bool) -> bool {
        let (a, b) = self.selection();
        let some = a != b;
        let len = self.chars.len();
        if !matches!(key, Key::Backspace | Key::Delete) {
            self.typing = false;
        }
        match key {
            Key::Left if some && !shift => self.go(a, false),
            Key::Right if some && !shift => self.go(b, false),
            Key::Left => self.go(self.caret.saturating_sub(1), shift),
            Key::Right => self.go((self.caret + 1).min(len), shift),
            Key::WordLeft => self.go(self.word(false), shift),
            Key::WordRight => self.go(self.word(true), shift),
            Key::Home => {
                let line = self.chars[..self.caret].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
                self.go(line, shift);
            }
            Key::End => {
                let line = self.chars[self.caret..].iter().position(|c| *c == '\n').map_or(len, |i| self.caret + i);
                self.go(line, shift);
            }
            Key::All => (self.anchor, self.caret) = (0, len),
            Key::Backspace | Key::Delete | Key::BackWord if some => return self.cut(a, b),
            Key::Backspace if self.caret > 0 => return self.cut(self.caret - 1, self.caret),
            Key::BackWord if self.caret > 0 => return self.cut(self.word(false), self.caret),
            Key::Delete if self.caret < len => return self.cut(self.caret, self.caret + 1),
            Key::Undo => return self.travel(true),
            Key::Redo => return self.travel(false),
            _ => {}
        }
        false
    }

    /// İmleci fareyle koyar; `keep` seçimi uzatır.
    pub fn go(&mut self, to: usize, keep: bool) {
        self.caret = to.min(self.chars.len());
        if !keep {
            self.anchor = self.caret;
        }
    }

    fn cut(&mut self, a: usize, b: usize) -> bool {
        self.remember(false);
        self.chars.drain(a..b);
        self.go(a, false);
        true
    }

    fn word(&self, right: bool) -> usize {
        let blank = |i: usize| self.chars[i].is_whitespace();
        let mut i = self.caret;
        if right {
            while i < self.chars.len() && !blank(i) { i += 1 }
            while i < self.chars.len() && blank(i) { i += 1 }
        } else {
            while i > 0 && blank(i - 1) { i -= 1 }
            while i > 0 && !blank(i - 1) { i -= 1 }
        }
        i
    }

    fn remember(&mut self, typed: bool) {
        if !(typed && self.typing) {
            self.undo.push((self.chars.clone(), self.caret));
            if self.undo.len() > UNDO {
                self.undo.remove(0);
            }
        }
        self.typing = typed;
        self.redo.clear();
    }

    fn travel(&mut self, back: bool) -> bool {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some((chars, caret)) = from.pop() else { return false };
        to.push((std::mem::replace(&mut self.chars, chars), self.caret));
        self.go(caret, false);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ilk_rakam_eski_degerin_yerine_gecer() {
        let mut f = Field::number(7, 3);
        for c in "4a2".chars() {
            f.insert(c);
        }
        assert_eq!(f.text(), "42");
        f.insert('1');
        f.insert('9');
        assert_eq!(f.text(), "421");
    }

    #[test]
    fn silme_ve_secim() {
        let mut f = Field::number(123, 3);
        f.key(Key::Left, false);
        f.key(Key::Delete, false);
        assert_eq!((f.text().as_str(), f.caret()), ("23", 0));
        f.key(Key::Backspace, false);
        f.key(Key::Right, true);
        assert_eq!(f.selection(), (0, 1));
        f.key(Key::Backspace, false);
        assert_eq!(f.text(), "3");
        f.key(Key::All, false);
        f.key(Key::Delete, false);
        f.key(Key::Left, false);
        assert_eq!(f.text(), "");
    }

    #[test]
    fn yazilan_sozcuk_tek_adimda_geri_alinir() {
        let mut f = Field::new("", false, 50);
        "iki söz".chars().for_each(|c| { f.insert(c); });
        f.key(Key::BackWord, false);
        assert_eq!(f.text(), "iki ");
        f.key(Key::Undo, false);
        assert_eq!(f.text(), "iki söz");
        f.key(Key::Undo, false);
        f.key(Key::Undo, false);
        assert_eq!(f.text(), "iki");
        f.key(Key::Redo, false);
        assert_eq!(f.text(), "iki ");
    }

    #[test]
    fn yapistirma_siniri_ve_satirlari_bilir() {
        let mut one = Field::new("", false, 5);
        one.paste("a\r\nbcdefg");
        assert_eq!(one.text(), "a bcd");
        let mut many = Field::new("ilk\nson", true, 50);
        many.key(Key::End, false);
        assert_eq!(many.caret(), 3);
        many.paste("\r\nara");
        assert_eq!(many.text(), "ilk\nara\nson");
        many.key(Key::Home, false);
        assert_eq!(many.caret(), 4);
    }

    #[test]
    fn utf16_yerleri_ifadede_kaymaz() {
        let f = Field::new("a😀b", false, 9);
        assert_eq!(f.to_utf16(2), 3);
        assert_eq!(f.at_utf16(3), 2);
        assert_eq!(f.at_utf16(99), 3);
    }
}
