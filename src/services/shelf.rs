//! Dosya rafı: yalnızca yolları tutar. Dosyayı kopyalamaz, taşımaz, silmez.

use crate::store;
use std::path::{Path, PathBuf};

pub const LIMIT: usize = 50;

#[derive(Default)]
pub struct Shelf {
    pub items: Vec<String>,
    file: PathBuf,
}

impl Shelf {
    pub fn load(dir: &Path) -> Self {
        let file = dir.join("raf.json");
        Self { items: store::load(&file), file }
    }

    /// Yeniler öne gelir; aynı dosya iki kez durmaz.
    pub fn add(&mut self, files: Vec<String>) {
        self.items.retain(|i| !files.contains(i));
        self.items.splice(0..0, files);
        self.items.truncate(LIMIT);
        self.save();
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.items.len() {
            self.items.remove(i);
            self.save();
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.save();
    }

    fn save(&self) {
        store::save(&self.file, &self.items);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raf_tekrar_tutmaz_ve_kalicidir() {
        let t = store::Temp::new("raf");
        let mut s = Shelf::load(&t.0);
        s.add(vec!["a".into(), "b".into()]);
        s.add(vec!["b".into(), "c".into()]);
        s.remove(1);
        s.remove(9);
        assert_eq!(Shelf::load(&t.0).items, ["b", "a"]);
        s.add((0..99).map(|i| i.to_string()).collect());
        assert_eq!(s.items.len(), LIMIT);
    }
}
