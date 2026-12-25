//! Özel sekmeler: `data\sekmeler\*.toml`. Dosya adı sekmenin kimliğidir.
//! Bozuk dosya sekmeyi silmez, hatasını sekmede gösterir.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};
use toml::{Table, Value};

pub const LIMIT: usize = 6;
pub const CARDS: usize = 12;
pub const BUTTONS: usize = 8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub name: String,
    pub address: String,
    pub path: String,
    pub unit: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Button {
    pub name: String,
    pub glyph: Option<char>,
    pub target: String,
    pub args: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// "ozel:dosya-adi"
    pub key: &'static str,
    pub name: &'static str,
    pub glyph: char,
    pub every_s: u64,
    pub cards: Vec<Card>,
    pub buttons: Vec<Button>,
    pub error: Option<String>,
}

static ALL: RwLock<Vec<Arc<Spec>>> = RwLock::new(Vec::new());

/// Sekme kimliği kopyalanabilsin diye adlar program boyunca durur; aynı ad bir kez.
pub fn intern(s: &str) -> &'static str {
    static KNOWN: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut k = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = k.get(s) {
        return s;
    }
    let s: &'static str = String::from(s).leak();
    k.insert(s);
    s
}

pub fn all() -> Vec<Arc<Spec>> {
    ALL.read().map(|a| a.clone()).unwrap_or_default()
}

pub fn get(key: &str) -> Option<Arc<Spec>> {
    ALL.read().ok()?.iter().find(|s| s.key == key).cloned()
}

/// Klasörü yeniden okur; bir şey değiştiyse `true`.
pub fn load(dir: &Path) -> bool {
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .map(|f| f.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("toml")))
        .collect();
    files.sort();
    let new: Vec<Arc<Spec>> = files.iter().take(LIMIT).filter_map(|p| {
        let stem = p.file_stem()?.to_str()?;
        // Not Defteri'nin koyabildiği baştaki işaret (BOM) hata sayılmasın.
        let text = std::fs::read_to_string(p).unwrap_or_else(|e| format!("# {e}\nad ="));
        Some(Arc::new(parse(stem, text.trim_start_matches('\u{FEFF}'))))
    }).collect();
    let Ok(mut all) = ALL.write() else { return false };
    let changed = *all != new;
    *all = new;
    changed
}

/// "E7F8" gibi bir simge kodu veya tek bir harf/emoji.
fn glyph(s: &str) -> Option<char> {
    let code = u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 4);
    code.and_then(char::from_u32).or_else(|| s.chars().next())
}

pub fn parse(stem: &str, text: &str) -> Spec {
    let key = intern(&format!("ozel:{stem}"));
    let mut spec = Spec {
        key, name: intern(stem), glyph: '\u{E71D}', every_s: 10, cards: Vec::new(), buttons: Vec::new(), error: None,
    };
    let t: Table = match text.parse() {
        Ok(t) => t,
        Err(e) => {
            let e: toml::de::Error = e;
            let line = e.span().map_or(1, |s| text[..s.start.min(text.len())].lines().count().max(1));
            spec.error = Some(format!("{stem}.toml, {line}. satır: {}", e.message()));
            return spec;
        }
    };
    let word = |t: &Table, k: &str| match t.get(k) {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    };
    let rows = |k: &str| t.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_table);
    if let Some(n) = t.get("ad").and_then(Value::as_str).filter(|n| !n.trim().is_empty()) {
        spec.name = intern(n.trim());
    }
    spec.glyph = glyph(&word(&t, "simge")).unwrap_or(spec.glyph);
    spec.every_s = t.get("yenile").and_then(Value::as_integer).map_or(spec.every_s, |n| n.clamp(2, 3600) as u64);
    spec.cards = rows("kart").take(CARDS).map(|r| Card {
        name: word(r, "ad"), address: word(r, "adres"), path: word(r, "yol"), unit: word(r, "birim"),
    }).collect();
    spec.buttons = rows("dugme").take(BUTTONS).map(|r| Button {
        name: word(r, "ad"), glyph: glyph(&word(r, "simge")), target: word(r, "ac"), args: word(r, "parametre"),
    }).collect();
    if let Some(c) = spec.cards.iter().find(|c| !["http://", "https://"].iter().any(|h| c.address.starts_with(h))) {
        spec.error = Some(format!("{stem}.toml: \"{}\" kartının adresi http:// veya https:// ile başlamalı.", c.name));
    } else if spec.cards.is_empty() && spec.buttons.is_empty() {
        spec.error = Some(format!("{stem}.toml: hiç [[kart]] veya [[dugme]] yok."));
    }
    spec
}

/// "by_printer.0.name" yolundaki değer; `#` listenin uzunluğudur.
pub fn pick(v: &serde_json::Value, path: &str, turkish: bool) -> Option<String> {
    use serde_json::Value as J;
    let mut v = v;
    for part in path.split('.').filter(|p| !p.is_empty()) {
        if part == "#" {
            return v.as_array().map(|a| a.len().to_string());
        }
        v = match v {
            J::Array(a) => a.get(part.parse::<usize>().ok()?)?,
            _ => v.get(part)?,
        };
    }
    Some(match v {
        J::Null => return None,
        J::Bool(b) => match (b, turkish) {
            (true, true) => "Evet",
            (false, true) => "Hayır",
            (true, false) => "Yes",
            (false, false) => "No",
        }.into(),
        J::String(s) => s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect(),
        J::Number(n) if n.is_f64() => {
            let s = format!("{:.2}", n.as_f64()?);
            let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
            if turkish { s.replace('.', ",") } else { s }
        }
        J::Number(n) => n.to_string(),
        J::Array(a) => a.len().to_string(),
        J::Object(_) => "…".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ornek_dosyalar_gecerli() {
        for (name, text) in crate::panels::custom::EXAMPLES {
            let s = parse(name, text);
            assert_eq!(s.error, None, "{name}");
            assert!(!s.buttons.is_empty());
        }
        let s = parse("yerel-sunucu", crate::panels::custom::EXAMPLES[0].1);
        assert_eq!((s.key, s.name), ("ozel:yerel-sunucu", "Yerel sunucu"));
    }

    #[test]
    fn bozuk_dosya_sekmeyi_silmez() {
        let s = parse("x", "ad = \"A\"\nyenile = = 3");
        assert!(s.error.unwrap().contains("2. satır"));
        assert!(parse("x", "[[kart]]\nad = \"a\"\nadres = \"file:///c:/x\"").error.unwrap().contains("http"));
        assert!(parse("x", "").error.is_some());
        assert_eq!(parse("x", "yenile = 0\nsimge = \"🖨\"\n[[dugme]]\nad = \"a\"\nac = \"b\"").every_s, 2);
    }

    #[test]
    fn json_yolu() {
        let v = serde_json::json!({"a": {"b": [{"c": 92.50}, 3]}, "ok": true, "yok": null, "s": "iki  kelime"});
        let p = |s| pick(&v, s, true);
        assert_eq!(p("a.b.0.c").unwrap(), "92,5");
        assert_eq!(p("a.b.#").unwrap(), "2");
        assert_eq!(p("a.b.1").unwrap(), "3");
        assert_eq!(p("ok").unwrap(), "Evet");
        assert_eq!(p("s").unwrap(), "iki kelime");
        assert_eq!((p("yok"), p("a.x"), p("a.b.9")), (None, None, None));
    }
}
