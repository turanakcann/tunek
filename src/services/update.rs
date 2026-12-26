//! Yeni sürüm: GitHub'daki son sürümün imzalı bildirimi okunur, kurucu iner,
//! doğrulanır ve `--kur` ile çalıştırılır. İmza anahtarının açık yarısı exe'nin
//! içindedir; GitHub hesabı ele geçse bile başka bir dosya kurulmaz.

use super::{Bell, web};
use crate::store;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::{fs, io};
use windows::Win32::Security::Cryptography::*;

/// `TUNEK_DENEME_*` yalnızca deneme derlemesinde verilir (betikler/dene_guncelleme.py).
pub const CURRENT: &str = match option_env!("TUNEK_DENEME_SURUM") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
const KEY: &str = match option_env!("TUNEK_DENEME_ANAHTAR") {
    Some(k) => k,
    None => include_str!("../../res/guncelleme-acik.txt"),
};
const HOST: &str = match option_env!("TUNEK_DENEME_ADRES") {
    Some(a) => a,
    None => "https://github.com/turanakcann/tunek/releases",
};
const NOTICE_LIMIT: usize = 16 * 1024;
/// Bildirim ne derse desin bundan büyük dosya indirilmez.
const FILE_LIMIT: usize = 64 * 1024 * 1024;

pub type Version = [u32; 3];

/// Bildirimdeki yeni sürüm. İmzası denetlenmeden oluşmaz.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub version: String,
    size: usize,
    sha256: [u8; 32],
    news: [String; 2],
}

impl Offer {
    pub fn news(&self) -> impl Iterator<Item = &str> {
        self.news[usize::from(crate::i18n::english())].split('|').map(str::trim).filter(|s| !s.is_empty())
    }

    #[cfg(test)]
    pub fn sample() -> Self {
        let news = ["Günün planları Bugün sekmesinde|Kurulumda tema ve dock seçimi|Tanıtım turu", "Plans on the Today tab|Choose theme and dock in setup|Guided tour"].map(String::from);
        Self { version: "1.9.0".into(), size: 1, sha256: [0; 32], news }
    }

    /// Kurulu olmayan kopyanın açacağı sayfa.
    pub fn page(&self) -> String {
        format!("{HOST}/tag/v{}", self.version)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Bağlantı yok veya yarıda kaldı.
    Offline,
    /// İmza ya da sağlama tutmuyor.
    Untrusted,
    /// Dosya yazılamadı veya kurucu çalışmadı.
    Broken,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Latest,
    Found(Offer),
    /// İnen yüzde.
    Loading(Offer, u8),
    Ready(Offer, PathBuf),
    Installing(Offer),
    Failed(Why, Option<Offer>),
}

impl State {
    pub fn offer(&self) -> Option<&Offer> {
        match self {
            Self::Found(o) | Self::Loading(o, _) | Self::Ready(o, _) | Self::Installing(o) | Self::Failed(_, Some(o)) => Some(o),
            _ => None,
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Loading(..) | Self::Installing(_))
    }
}

/// Açılışlar arasında hatırlananlar.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Memo {
    /// Haberi verilen son sürüm.
    haber: String,
    /// Kurulması denenen son sürüm; başarısızsa kendiliğinden yeniden denenmez.
    denenen: String,
    /// Deneme sürüyor: sonraki açılış sonucunu söyler.
    suruyor: bool,
}

pub struct Updater {
    pub state: State,
    /// Kullanıcı istedi: iner inmez kurulur.
    pub now: bool,
    dir: PathBuf,
    memo: Memo,
    bell: Bell,
    inbox: Option<Receiver<State>>,
}

impl Updater {
    pub fn new(dir: &Path, bell: Bell) -> Self {
        Self { state: State::Idle, now: false, memo: store::load(&memo_file(dir)), dir: dir.into(), bell, inbox: None }
    }

    /// Önceki açılışta başlayan kurulumun sonucu; bir kez söylenir.
    pub fn outcome(&mut self) -> Option<bool> {
        std::mem::take(&mut self.memo.suruyor).then(|| {
            self.keep();
            self.memo.denenen == CURRENT
        })
    }

    /// Bu sürümün haberi ilk kez mi veriliyor?
    pub fn first_told(&mut self, version: &str) -> bool {
        let new = self.memo.haber != version;
        if new {
            self.memo.haber = version.into();
            self.keep();
        }
        new
    }

    pub fn tried(&self, version: &str) -> bool {
        self.memo.denenen == version
    }

    fn keep(&self) {
        store::save(&memo_file(&self.dir), &self.memo);
    }

    /// Kurulumdan kalan dosyalar.
    pub fn sweep(&self) {
        if !self.state.busy() && !matches!(self.state, State::Ready(..)) {
            let _ = fs::remove_dir_all(self.dir.join(FOLDER));
        }
    }

    fn start(&mut self, first: State, work: impl FnOnce(&Sender<State>, Bell) -> State + Send + 'static) {
        let (tx, rx) = channel();
        let bell = self.bell;
        self.state = first;
        self.inbox = Some(rx);
        let made = std::thread::Builder::new().name("guncelleme".into()).stack_size(512 * 1024).spawn(move || {
            let end = work(&tx, bell);
            let _ = tx.send(end);
            bell.ring(0);
        });
        if made.is_err() {
            self.state = State::Failed(Why::Broken, None);
        }
    }

    /// Arkadan gelen son durum; değiştiyse `true`.
    pub fn poll(&mut self) -> bool {
        let Some(new) = self.inbox.as_ref().and_then(|i| i.try_iter().last()) else { return false };
        self.state = new;
        true
    }

    pub fn check(&mut self) {
        if !self.state.busy() {
            self.start(State::Checking, |_, _| look());
        }
    }

    pub fn load(&mut self, o: Offer) {
        if self.state.busy() {
            return;
        }
        let dir = self.dir.join(FOLDER);
        self.start(State::Loading(o.clone(), 0), move |tx, bell| {
            let mut last = 0;
            let done = download(&o, &dir, |percent| {
                // Her pakette değil, görünür bir fark olunca çizilir.
                if percent >= last + 5 {
                    last = percent;
                    let _ = tx.send(State::Loading(o.clone(), percent));
                    bell.ring(0);
                }
            });
            match done {
                Ok(f) => State::Ready(o, f),
                Err(w) => State::Failed(w, Some(o)),
            }
        });
    }

    /// İnen kurucuyu başlatır; kurucu bu kopyayı kapatıp yenisini açar.
    pub fn install(&mut self) {
        let State::Ready(o, file) = self.state.clone() else { return };
        self.now = false;
        (self.memo.denenen, self.memo.suruyor) = (o.version.clone(), true);
        self.keep();
        self.start(State::Installing(o.clone()), move |_, _| {
            // Dosya saatlerce beklemiş olabilir; çalışmadan önce yeniden bakılır.
            if !fs::read(&file).is_ok_and(|b| sha256(&b) == Some(o.sha256)) {
                return State::Failed(Why::Untrusted, Some(o));
            }
            let _ = Command::new(&file).arg("--kur").status();
            // Kurulum sürseydi bu süreç çoktan kapanmıştı.
            State::Failed(Why::Broken, Some(o))
        });
    }

    /// Kurulum bu süreç yaşarken başarısız oldu; sonraki açılış yeniden söylemesin.
    pub fn gave_up(&mut self) {
        if std::mem::take(&mut self.memo.suruyor) {
            self.keep();
        }
    }
}

const FOLDER: &str = "guncelleme";

fn memo_file(dir: &Path) -> PathBuf {
    dir.join("guncelleme.json")
}

fn look() -> State {
    match web::bytes(&format!("{HOST}/latest/download/guncelleme.txt"), NOTICE_LIMIT, |_| {}) {
        Some((200..=299, body)) => match read(&body, KEY) {
            Some(o) if newer(&o.version, CURRENT) => State::Found(o),
            Some(_) => State::Latest,
            None => State::Failed(Why::Untrusted, None),
        },
        // Son sürüm bildirimsiz yayınlanmış.
        Some((404, _)) => State::Latest,
        _ => State::Failed(Why::Offline, None),
    }
}

fn download(o: &Offer, dir: &Path, mut step: impl FnMut(u8)) -> Result<PathBuf, Why> {
    let address = format!("{HOST}/download/v{}/TunekKurulum.exe", o.version);
    let body = match web::bytes(&address, o.size, |n| step((n * 100 / o.size.max(1)).min(100) as u8)) {
        Some((200..=299, b)) => b,
        _ => return Err(Why::Offline),
    };
    if body.len() != o.size || sha256(&body) != Some(o.sha256) {
        return Err(Why::Untrusted);
    }
    let write = || -> io::Result<PathBuf> {
        let file = dir.join(format!("TunekKurulum-{}.exe", o.version));
        store::write(&file, &body)?;
        Ok(file)
    };
    write().map_err(|_| Why::Broken)
}

pub fn version(s: &str) -> Option<Version> {
    let mut parts = s.split('.').map(|p| p.parse::<u32>().ok().filter(|n| n.to_string() == p));
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

fn newer(offer: &str, current: &str) -> bool {
    matches!((version(offer), version(current)), (Some(a), Some(b)) if a > b)
}

/// İmzası tutmayan veya eksik bildirim yok sayılır.
fn read(body: &[u8], key: &str) -> Option<Offer> {
    let text = std::str::from_utf8(body).ok()?;
    let at = text.rfind("\nimza=")? + 1;
    let (signed, seal) = text.split_at(at);
    let seal = unhex(seal.strip_prefix("imza=")?.trim_end())?;
    if !signed_by(signed.as_bytes(), &seal, &unhex(key.trim())?) {
        return None;
    }
    let get = |k: &str| signed.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('='));
    let o = Offer {
        version: get("surum").filter(|v| version(v).is_some())?.into(),
        size: get("boyut")?.parse().ok().filter(|n| (1..=FILE_LIMIT).contains(n))?,
        sha256: unhex(get("sha256")?)?.try_into().ok()?,
        news: [get("tr")?.into(), get("en")?.into()],
    };
    (get("tunek-guncelleme") == Some("1")).then_some(o)
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.is_ascii() || !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut out) }.is_ok().then_some(out)
}

/// ECDSA P-256; `key` açık anahtarın x ve y'si.
fn signed_by(text: &[u8], seal: &[u8], key: &[u8]) -> bool {
    let Some(hash) = sha256(text).filter(|_| key.len() == 64 && seal.len() == 64) else { return false };
    let blob = [&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes()[..], &32u32.to_le_bytes(), key].concat();
    unsafe {
        let mut k = BCRYPT_KEY_HANDLE::default();
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut k, &blob, 0).is_err() {
            return false;
        }
        let ok = BCryptVerifySignature(k, None, &hash, seal, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(k);
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tek kullanımlık bir anahtarla `imzala.ps1`'in yazdığı bildirim.
    const SAMPLE_KEY: &str = "02044825de5f26ce63a9029183a1c3428fdec1eac476f2e57c006f020939c97e8f19e4cde8677e0a963dc215b8db0979f3300dad05a5e64a54a19948aaca8bde";
    const SAMPLE: &str = "tunek-guncelleme=1\n\
        surum=9.10.0\n\
        boyut=7\n\
        sha256=4c6bcdd55f3153e1939669ab1ec039e4059174dc25abdfcb2f58868849b4d61b\n\
        tr=Bir|İki\n\
        en=One|Two\n\
        imza=6f58b71e768a5e7a3b43c97777cd03d9e4b7fd68b1e46a1167a1f40cee01c462c20fcbd9d14ba179fe920c2326c187f7dbf8157f64b4be09656d137bd27aaf93\n";

    #[test]
    fn imzali_bildirim_okunur() {
        let o = read(SAMPLE.as_bytes(), SAMPLE_KEY).unwrap();
        assert_eq!((o.version.as_str(), o.size), ("9.10.0", 7));
        assert_eq!(sha256(b"merhaba"), Some(o.sha256));
        assert_eq!(o.news[0], "Bir|İki");
    }

    #[test]
    fn degisen_bildirim_ve_baska_anahtar_reddedilir() {
        for (a, b) in [("9.10.0", "9.11.0"), ("boyut=7", "boyut=8"), ("Bir", "Bar"), ("imza=6", "imza=7"), ("imza=", "imza=zz"), ("\nimza=", "\nx=1\nimza=")] {
            assert!(SAMPLE.contains(a));
            assert_eq!(read(SAMPLE.replacen(a, b, 1).as_bytes(), SAMPLE_KEY), None, "{b}");
        }
        assert_eq!(read(SAMPLE.as_bytes(), include_str!("../../res/guncelleme-acik.txt")), None);
        assert_eq!(read(b"", SAMPLE_KEY), None);
        assert_eq!(read("imza=\nimza=é".as_bytes(), SAMPLE_KEY), None);
    }

    #[test]
    fn yalnizca_daha_yeni_surum_onerilir() {
        assert!(newer("1.10.0", "1.9.9") && newer("2.0.0", "1.99.99"));
        assert!(!newer("1.8.0", "1.8.0") && !newer("1.7.9", "1.8.0"));
        for bad in ["", "1.8", "1.8.0.1", "v1.8.0", "1.08.0", "1.8.x", "../../1"] {
            assert_eq!(version(bad), None, "{bad}");
        }
        assert!(version(CURRENT).is_some());
    }

    #[test]
    fn kurulumun_sonucu_bir_kez_soylenir() {
        let t = store::Temp::new("guncelleme");
        let bell = Bell::new(Default::default(), 0);
        let mut u = Updater::new(&t.0, bell);
        assert_eq!(u.outcome(), None);
        assert!(u.first_told("9.0.0") && !u.first_told("9.0.0"));
        (u.memo.denenen, u.memo.suruyor) = (CURRENT.into(), true);
        u.keep();
        let mut u = Updater::new(&t.0, bell);
        assert!(u.tried(CURRENT) && !u.first_told("9.0.0"));
        assert_eq!((u.outcome(), u.outcome()), (Some(true), None));
        assert_eq!(Updater::new(&t.0, bell).outcome(), None);
    }

    /// Yayınlanacak dosyalar exe'nin içindeki anahtarla tutuyor mu?
    #[test]
    #[ignore = "dist klasörü ister; paketle.ps1 çalıştırır"]
    fn paketteki_bildirim_gecerli() {
        let o = read(&fs::read("dist/guncelleme.txt").unwrap(), KEY).unwrap();
        let exe = fs::read("dist/TunekKurulum.exe").unwrap();
        assert_eq!((o.version.as_str(), o.size, Some(o.sha256)), (CURRENT, exe.len(), sha256(&exe)));
    }
}
