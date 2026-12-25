//! Aramada seçili sonucun ayrıntısı: program dosyası, yönetici olarak
//! çalışıp çalışamayacağı ve programın Windows'a bildirdiği görevler
//! (görev çubuğunda sağ tıkla çıkan liste).

use super::Bell;
use super::media::Cover;
use crate::shell::{self, Com, take};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;
use windows::core::{GUID, HSTRING, Interface, Result};

pub const APPS: &str = "shell:AppsFolder\\";

/// Programın kendi önerdiği iş ("Yeni gizli pencere", son açılan klasör…).
#[derive(Clone, Debug)]
pub struct Job {
    pub title: String,
    pub target: String,
    pub args: String,
    pub admin: bool,
    pub icon: Option<Arc<Cover>>,
}

#[derive(Clone, Default)]
pub struct Detail {
    pub icon: Option<Arc<Cover>>,
    /// Program dosyası; mağaza uygulamasında boş.
    pub exe: String,
    pub args: String,
    pub admin: bool,
    pub jobs: Vec<Job>,
}

pub struct Details {
    ask: Option<Sender<String>>,
    answers: Receiver<(String, Arc<Detail>)>,
    known: RefCell<HashMap<String, Arc<Detail>>>,
    asked: RefCell<String>,
}

impl Details {
    pub fn start(bell: Bell) -> Self {
        let (ask, inbox) = channel::<String>();
        let (tx, answers) = channel();
        let _ = std::thread::Builder::new().name("ayrinti".into()).stack_size(1024 * 1024).spawn(move || {
            let _com = Com::new();
            while let Ok(mut name) = inbox.recv() {
                // Oklarla hızlı geçilirken yalnızca durulan satır okunur.
                while let Ok(newer) = inbox.try_recv() {
                    name = newer;
                }
                let d = Arc::new(load(&name));
                if tx.send((name, d)).is_err() {
                    return;
                }
                bell.ring(0);
            }
        });
        Self { ask: Some(ask), ..Self::none(answers) }
    }

    fn none(answers: Receiver<(String, Arc<Detail>)>) -> Self {
        Self { ask: None, answers, known: RefCell::default(), asked: RefCell::default() }
    }

    #[cfg(test)]
    pub fn sample(target: &str, d: Detail) -> Self {
        let s = Self::none(channel().1);
        s.known.borrow_mut().insert(target.into(), Arc::new(d));
        s
    }

    /// Okunmadıysa istenir; gelince zil çalar.
    pub fn get(&self, target: &str) -> Option<Arc<Detail>> {
        let mut known = self.known.borrow_mut();
        known.extend(self.answers.try_iter());
        if let Some(d) = known.get(target) {
            return Some(d.clone());
        }
        if *self.asked.borrow() != target {
            *self.asked.borrow_mut() = target.into();
            if let Some(a) = &self.ask {
                let _ = a.send(target.into());
            }
        }
        None
    }
}

/// Paketin kurulu olduğu klasör.
const PACKAGE_PATH: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 15 };
/// Mağaza uygulamasının görevi parametresini kısayolda değil burada tutar.
const CONTEXT: PROPERTYKEY = PROPERTYKEY { fmtid: PACKAGE_PATH.fmtid, pid: 20 };
const JOBS: usize = 7;

fn load(target: &str) -> Detail {
    let icon = |name: &str, side| shell::icon(name, side).map(Arc::new);
    let mut d = Detail { icon: icon(target, 48), ..Detail::default() };
    let Some(id) = target.strip_prefix(APPS) else {
        if !target.starts_with("ms-settings:") {
            d.admin = runs(target);
            d.exe = target.into();
        }
        return d;
    };
    unsafe {
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(target), None) {
            let text = |k| item.GetString(k).map(take).unwrap_or_default();
            d.exe = shell::expand(&text(&PKEY_Link_TargetParsingPath));
            d.args = text(&PKEY_Link_Arguments);
            d.admin = runs(&d.exe) || full_trust(&text(&PACKAGE_PATH));
        }
    }
    let file = std::env::var("APPDATA").map(|r| PathBuf::from(r).join(r"Microsoft\Windows\Recent\CustomDestinations").join(format!("{:x}.customDestinations-ms", hash(id))));
    d.jobs = file.ok().and_then(|f| std::fs::read(f).ok()).map(|b| jobs(&b)).unwrap_or_default();
    // Programı olduğu gibi yönetici açan görev, zaten kendi satırımızdır.
    d.jobs.retain(|j| !(j.admin && (j.args.is_empty() || j.args == d.args) && (j.target.eq_ignore_ascii_case(&d.exe) || j.target.to_lowercase().ends_with(".lnk"))));
    d.jobs.iter_mut().for_each(|j| j.target = home(&j.target, id));
    d.jobs.truncate(JOBS);
    let mut seen: HashMap<String, Option<Arc<Cover>>> = HashMap::new();
    for j in &mut d.jobs {
        j.icon = seen.entry(j.target.clone()).or_insert_with(|| icon(&j.target, 20)).clone();
    }
    d
}

/// Mağaza uygulamasının görevi dosyayla değil kimliğiyle açılır: yolundaki
/// sürüm numarası güncellenince değişir, bazılarında da dosya hiç yoktur.
fn home(target: &str, id: &str) -> String {
    match target.rsplit('\\').next() {
        Some(last) if last.contains('!') => format!("{APPS}{last}"),
        _ if target.to_lowercase().contains("\\windowsapps\\") => format!("{APPS}{id}"),
        _ => target.into(),
    }
}

/// Yönetici olarak başlatılabilen dosya mı?
fn runs(path: &str) -> bool {
    let p = path.to_lowercase();
    p.contains('\\') && [".exe", ".bat", ".cmd", ".msc"].iter().any(|e| p.ends_with(e))
}

/// Paketli ama klasik program mı? Asıl mağaza uygulamaları yönetici olamaz.
fn full_trust(dir: &str) -> bool {
    !dir.is_empty() && std::fs::read_to_string(PathBuf::from(dir).join("AppxManifest.xml")).is_ok_and(|s| s.contains("Windows.FullTrustApplication"))
}

/// Windows görev listesinin dosya adını uygulama kimliğinden böyle üretir:
/// büyük harfli UTF-16 metnin CRC-64'ü.
fn hash(id: &str) -> u64 {
    id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes).fold(u64::MAX, |c, b| {
        (0..8).fold(c ^ u64::from(b), |v, _| (v >> 1) ^ if v & 1 == 1 { 0x92C6_4265_D321_39A4 } else { 0 })
    })
}

/// Bozuk veya tanınmayan yerde durur; o ana kadar okunan kalır.
fn jobs(file: &[u8]) -> Vec<Job> {
    let (mut tasks, mut recent) = (Vec::new(), Vec::new());
    let _ = read_jobs(file, &mut tasks, &mut recent);
    tasks.append(&mut recent);
    tasks
}

fn read_jobs(file: &[u8], tasks: &mut Vec<Job>, recent: &mut Vec<Job>) -> Option<()> {
    let number = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
    let groups = number(4)?;
    let mut at = 12;
    for _ in 0..groups.min(20) {
        let kind = number(at)?;
        at += 4;
        match kind {
            // Windows'un kendi "sık kullanılan" grubu: içinde öğe yoktur.
            1 => {
                at += 4;
                at += usize::from(number(at)? == FOOTER) * 4;
                continue;
            }
            // Programın kendi grubunun adı.
            0 => at += 2 + 2 * usize::from(u16::from_le_bytes(file.get(at..at + 2)?.try_into().ok()?)),
            2 => {}
            _ => return None,
        }
        let count = number(at)?;
        at += 4;
        for _ in 0..count.min(60) {
            let id = file.get(at..at + 16)?;
            at += 16;
            if id != LINK {
                return None;
            }
            let (job, used) = unsafe { link(&file[at..]) }.ok()?;
            at += used;
            if let Some(j) = job {
                if kind == 2 { tasks.push(j) } else { recent.push(j) }
            }
        }
        at += usize::from(number(at)? == FOOTER) * 4;
    }
    Some(())
}

const FOOTER: u32 = 0xBABF_FBAB;
/// Kısayol nesnesinin kimliği, dosyadaki yazılışıyla.
const LINK: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];

/// Kısayolu ve dosyada tuttuğu yeri okur. Ayırıcı çizgi `None` döner.
unsafe fn link(from: &[u8]) -> Result<(Option<Job>, usize)> {
    unsafe {
        let s = SHCreateMemStream(Some(from)).ok_or_else(windows::core::Error::empty)?;
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.cast::<IPersistStream>()?.Load(&s)?;
        let mut used = 0;
        s.Seek(0, STREAM_SEEK_CUR, Some(&mut used))?;
        let read = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
        let (mut path, mut args) = ([0u16; 1024], [0u16; 2048]);
        let _ = l.GetPath(&mut path, std::ptr::null_mut(), 0);
        let _ = l.GetArguments(&mut args);
        let store: IPropertyStore = l.cast()?;
        let text = |k| store.GetValue(k).and_then(|v| PropVariantToStringAlloc(&v)).map(take).unwrap_or_default();
        let (title, args) = (text(&PKEY_Title), Some(read(&args)).filter(|a| !a.is_empty()).unwrap_or_else(|| text(&CONTEXT)));
        let admin = l.cast::<IShellLinkDataList>()?.GetFlags().is_ok_and(|f| f & SLDF_RUNAS_USER.0 as u32 != 0);
        let j = Job { title: words(title), target: shell::expand(&read(&path)), args, admin, icon: None };
        Ok(((!j.title.is_empty() && !j.target.is_empty()).then_some(j), used as usize))
    }
}

/// "@shell32.dll,-21786" gibi başka dosyada duran yazılar.
fn words(s: String) -> String {
    if !s.starts_with('@') {
        return s;
    }
    let mut b = [0u16; 512];
    match unsafe { SHLoadIndirectString(&HSTRING::from(&s), &mut b, None) } {
        Ok(()) => String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gorev_listesinin_adi() {
        assert_eq!(hash(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe"), 0x590a_ee7b_dd69_b59b);
        assert_eq!(hash("microsoft.visualstudiocode"), 0x1ced_32d7_4a95_c7bc);
    }

    #[test]
    fn bozuk_gorev_listesi_cokertmez() {
        for b in [&b""[..], &[2, 0, 0, 0], &[2, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0, 2, 0, 0, 0, 255, 255, 255, 255], &[0xFF; 60]] {
            assert!(jobs(b).is_empty());
        }
        // Adı dosyadan uzun olan grup.
        assert!(jobs(&[2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF]).is_empty());
    }

    #[test]
    fn magaza_gorevi_kimlikle_acilir() {
        assert_eq!(home(r"C:\Users\a\Desktop\Hesap_8wek!App", "Hesap_8wek!App"), r"shell:AppsFolder\Hesap_8wek!App");
        assert_eq!(home(r"C:\Program Files\WindowsApps\X_1.0_x64__y\x.exe", "X_y!X"), r"shell:AppsFolder\X_y!X");
        assert_eq!(home(r"C:\a\code.exe", "Code"), r"C:\a\code.exe");
    }

    #[test]
    fn yalnizca_programlar_yonetici_olur() {
        assert!(runs(r"C:\Windows\regedit.exe") && runs(r"C:\a\Kur.BAT"));
        assert!(!runs(r"C:\a\not.txt") && !runs("ms-settings:display") && !runs(""));
    }

    /// Bu bilgisayardaki gerçek uygulamalar: `cargo test gercek_ayrinti -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_ayrinti() {
        let _com = Com::new();
        for id in [
            r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe", "Microsoft.VisualStudioCode", "308046B0AF4A39CB",
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Claude_pzs8sxrjxfjjc!Claude", "MSEdge",
        ] {
            let d = load(&format!("{APPS}{id}"));
            println!("{id}\n  exe {:?} args {:?} yönetici {} simge {}", d.exe, d.args, d.admin, d.icon.is_some());
            // Son açılanların adı yazılmaz: kişiseldir.
            println!("  {} iş, ilk ikisi: {:?}", d.jobs.len(), d.jobs.iter().take(2).map(|j| (j.title.chars().take(12).collect::<String>(), &j.target, j.admin)).collect::<Vec<_>>());
        }
    }
}
