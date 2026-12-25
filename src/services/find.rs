//! Arama: uygulamalar, Windows ayarları ve dizindeki dosyalar. Yalnızca arama
//! sekmesi açıkken yaşar.

use super::Bell;
use super::media::Cover;
use crate::dock::apps::Id;
use crate::i18n::t;
use crate::shell::{self, Com, take};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Storage::EnhancedStorage::{PKEY_ItemNameDisplay, PKEY_Link_Arguments, PKEY_Link_TargetParsingPath};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Search::Common::COP_VALUE_CONTAINS;
use windows::Win32::System::Search::*;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, Interface, Result, w};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    App,
    Setting,
    File,
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub kind: Kind,
    pub name: String,
    /// Dosyanın klasörü; uygulama ve ayarda yalnızca aranan ek sözcükler.
    pub detail: String,
    pub target: String,
    pub icon: Option<Arc<Cover>>,
    /// Tünek simgesini bulmak için.
    pub id: Id,
}

#[derive(Clone, Default)]
pub struct Found {
    pub query: String,
    pub apps: Vec<Hit>,
    pub files: Vec<Hit>,
    /// Uygulama listesi okundu mu?
    pub ready: bool,
}

pub struct Finder {
    apps: Sender<String>,
    files: Sender<String>,
    found: Arc<Mutex<Found>>,
}

const APPS: usize = 6;
const FILES: usize = 6;

impl Finder {
    /// `browse`: bir şey yazılmadan bütün uygulamalar listelenir.
    pub fn start(bell: Bell, browse: bool) -> Self {
        let found = Arc::new(Mutex::new(Found::default()));
        let (apps, a) = channel();
        let (files, f) = channel();
        let (one, two) = (found.clone(), found.clone());
        let spawn = |name: &str, run: Box<dyn FnOnce() + Send>| {
            let _ = std::thread::Builder::new().name(name.into()).stack_size(1024 * 1024).spawn(run);
        };
        spawn("uygulamalar", Box::new(move || {
            let _com = Com::new();
            app_worker(&a, &one, bell, browse);
        }));
        spawn("dosyalar", Box::new(move || {
            let _com = Com::new();
            file_worker(&f, &two, bell);
        }));
        let _ = apps.send(String::new());
        Self { apps, files, found }
    }

    pub fn ask(&self, query: &str) {
        let q = query.trim().to_string();
        let _ = self.apps.send(q.clone());
        let _ = self.files.send(q);
    }

    pub fn found(&self) -> Found {
        self.found.lock().map(|f| f.clone()).unwrap_or_default()
    }
}

fn last(inbox: &Receiver<String>) -> Option<String> {
    let mut q = inbox.recv().ok()?;
    while let Ok(newer) = inbox.try_recv() {
        q = newer;
    }
    Some(q)
}

fn app_worker(inbox: &Receiver<String>, out: &Mutex<Found>, bell: Bell, browse: bool) {
    let (mut all, mut stale) = remembered();
    all.extend(settings());
    let mut icons: HashMap<String, Option<Arc<Cover>>> = HashMap::new();
    while let Some(q) = last(inbox) {
        let listing = browse && q.is_empty();
        let mut hits = if listing { browsed(&all) } else { rank(&all, &q, APPS) };
        for h in &mut hits {
            h.icon = icons.get(&h.target).cloned().flatten();
        }
        let publish = |hits: &[Hit]| {
            if let Ok(mut f) = out.lock() {
                f.query = q.clone();
                f.apps = hits.to_vec();
                f.ready = true;
            }
            bell.ring(0);
        };
        publish(&hits);
        // İlk istek hep boş yazıdır; eski liste onunla birlikte tazelenir.
        if std::mem::take(&mut stale) {
            let count = all.len();
            all = reread().0;
            all.extend(settings());
            if listing && all.len() != count {
                publish(&browsed(&all));
            }
        }
        if listing {
            // Uzun listede yalnızca görünen satırların simgesi okunur; onu sekme ister.
            continue;
        }
        // Yazı hemen görünür, simgeler ardından gelir.
        let mut new = false;
        for h in hits.iter_mut().filter(|h| h.kind == Kind::App && h.icon.is_none()) {
            h.icon = icons.entry(h.target.clone()).or_insert_with(|| shell::icon(&h.target, 32).map(Arc::new)).clone();
            new |= h.icon.is_some();
        }
        if new {
            publish(&hits);
        }
    }
}

fn file_worker(inbox: &Receiver<String>, out: &Mutex<Found>, bell: Bell) {
    while let Some(q) = last(inbox) {
        let mut hits = if q.chars().count() >= 3 { files(&q).unwrap_or_default() } else { Vec::new() };
        for h in &mut hits {
            h.icon = shell::icon(&h.target, 32).map(Arc::new);
        }
        if let Ok(mut f) = out.lock() {
            f.files = hits;
        }
        bell.ring(0);
    }
}

/// Son okunan uygulama listesi ve zamanı. Simgesizdir, birkaç on KB tutar.
static KNOWN: Mutex<Option<(Instant, Vec<Hit>)>> = Mutex::new(None);
const FRESH: Duration = Duration::from_secs(60);

/// Liste ve yeniden okunması gerekip gerekmediği.
fn remembered() -> (Vec<Hit>, bool) {
    match KNOWN.lock().ok().and_then(|k| k.clone()) {
        Some((at, l)) => (l, at.elapsed() > FRESH),
        None => reread(),
    }
}

fn reread() -> (Vec<Hit>, bool) {
    let l = apps().unwrap_or_default();
    if let Ok(mut k) = KNOWN.lock().map_err(|_| ()) && !l.is_empty() {
        *k = Some((Instant::now(), l.clone()));
    }
    (l, false)
}

/// Aynı ailenin öteki uygulamaları: "Windows PowerShell" için "… ISE", "… (x86)".
pub fn kin(name: &str, max: usize) -> Vec<Hit> {
    KNOWN.lock().ok().and_then(|k| k.as_ref().map(|(_, l)| family(l, name, max))).unwrap_or_default()
}

fn family(all: &[Hit], name: &str, max: usize) -> Vec<Hit> {
    let base = fold(name) + " ";
    all.iter().filter(|h| fold(&h.name).starts_with(&base)).take(max).cloned().collect()
}

/// Başlat menüsündeki her şey; mağaza uygulamaları da.
fn apps() -> Result<Vec<Hit>> {
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = Vec::new();
        while let Some(i) = next(&list) {
            let (Ok(name), Ok(id)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) else { continue };
            let (name, id) = (take(name), take(id));
            // "notepad" yazan Not Defteri'ni de bulsun: program dosyasının adı.
            let detail = id.rsplit('\\').next().and_then(|f| f.to_lowercase().strip_suffix(".exe").map(String::from)).unwrap_or_default();
            let target = format!("shell:AppsFolder\\{id}");
            if !name.is_empty() {
                let id = known_as(&i, &id);
                out.push(Hit { kind: Kind::App, name, detail, target, icon: None, id });
            }
        }
        Ok(out)
    }
}

/// Kimliği çoğu programda anlamsızdır ("308046B0AF4A39CB"); dosyası da okunur.
unsafe fn known_as(i: &IShellItem, id: &str) -> Id {
    let mut out = Id { aumid: id.into(), exe: String::new() };
    if id.contains('!') {
        return out;
    }
    unsafe {
        if let Ok(i) = i.cast::<IShellItem2>() {
            let text = |k| i.GetString(k).map(take).unwrap_or_default();
            out.exe = text(&PKEY_Link_TargetParsingPath);
            // "explorer.exe shell:..." Dosya Gezgini değildir.
            if out.exe.to_lowercase().ends_with("\\explorer.exe") && !text(&PKEY_Link_Arguments).is_empty() {
                out = Id::default();
            }
        }
    }
    out
}

unsafe fn next(list: &IEnumShellItems) -> Option<IShellItem> {
    let mut one = [None];
    unsafe { list.Next(&mut one, None).ok()? };
    one[0].take()
}

/// Kullanıcı klasöründe, adında bu geçen dosyalar. Dizini Windows tutar.
fn files(q: &str) -> Result<Vec<Hit>> {
    unsafe {
        let make: ISearchFolderItemFactory = CoCreateInstance(&SearchFolderItemFactory, None, CLSCTX_INPROC_SERVER)?;
        let home: IShellItem = SHGetKnownFolderItem(&FOLDERID_Profile, KF_FLAG_DEFAULT, None)?;
        let scope: IShellItemArray = SHCreateShellItemArrayFromShellItem(&home)?;
        make.SetScope(&scope)?;
        let conditions: IConditionFactory2 = CoCreateInstance(&ConditionFactory, None, CLSCTX_INPROC_SERVER)?;
        let named: ICondition = conditions.CreateStringLeaf(
            &PKEY_ItemNameDisplay, COP_VALUE_CONTAINS, &HSTRING::from(q), None, CONDITION_CREATION_DEFAULT,
        )?;
        make.SetCondition(&named)?;
        make.SetDisplayName(w!("Tunek"))?;
        let folder: IShellItem = make.GetShellItem()?;
        let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = Vec::new();
        for _ in 0..200 {
            let Some(i) = next(&list) else { break };
            let Ok(path) = i.GetDisplayName(SIGDN_FILESYSPATH).map(take) else { continue };
            if noise(&path) {
                continue;
            }
            let p = std::path::Path::new(&path);
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let detail = p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
            out.push(Hit { kind: Kind::File, name, detail, target: path, icon: None, id: Id::default() });
            if out.len() >= 40 {
                break;
            }
        }
        out.sort_by_key(|h| std::cmp::Reverse(score(&h.name, q)));
        out.truncate(FILES);
        Ok(out)
    }
}

/// Programların kendi dosyaları kimsenin aradığı şey değildir.
fn noise(path: &str) -> bool {
    // Noktayla başlayan klasör (.git, .gradle) program içindir.
    let p = path.to_lowercase();
    p.contains("\\.") || ["\\appdata\\", "\\node_modules\\", "\\__pycache__\\"].iter().any(|n| p.contains(n))
}

/// Küçük harf ve aksansız: "İŞ", "is" ve "iş" aynı aranır.
pub fn fold(s: &str) -> String {
    s.chars().flat_map(|c| match c {
        'ı' | 'I' | 'İ' | 'i' | 'î' => 'i'.to_lowercase(),
        'ş' | 'Ş' => 's'.to_lowercase(),
        'ç' | 'Ç' => 'c'.to_lowercase(),
        'ğ' | 'Ğ' => 'g'.to_lowercase(),
        'ö' | 'Ö' => 'o'.to_lowercase(),
        'ü' | 'Ü' | 'û' => 'u'.to_lowercase(),
        'â' => 'a'.to_lowercase(),
        c => c.to_lowercase(),
    }).collect()
}

/// 0: uymuyor. Baştan eşleşme, sözcük başı, baş harfler, içinde geçme sırasıyla.
pub fn score(name: &str, query: &str) -> i32 {
    let (n, q) = (fold(name), fold(query.trim()));
    if q.is_empty() {
        return 0;
    }
    let short = 50 - (n.chars().count() as i32).min(50);
    if n == q {
        return 1000;
    }
    if n.starts_with(&q) {
        return 800 + short;
    }
    let words: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.iter().enumerate().any(|(i, _)| words[i..].join(" ").starts_with(&q)) {
        return 600 + short;
    }
    // "vs code": her sözcük, adın bir sözcüğünü başlatıyor.
    let parts: Vec<&str> = q.split_whitespace().collect();
    if parts.len() > 1 && parts.iter().all(|p| words.iter().any(|w| w.starts_with(p))) {
        return 500 + short;
    }
    let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
    if q.len() > 1 && initials.starts_with(&q) {
        return 400 + short;
    }
    if n.contains(&q) {
        return 200 + short;
    }
    0
}

pub fn rank(all: &[Hit], q: &str, max: usize) -> Vec<Hit> {
    let mut found: Vec<(i32, &Hit)> = all.iter()
        .map(|h| {
            // Ek sözcükler de aranır ama adın gerisinde kalır.
            let extra = score(&h.detail, q) / 2;
            // Eşitlikte uygulama ayardan önce gelir.
            (score(&h.name, q).max(extra) * 2 + i32::from(h.kind == Kind::App), h)
        })
        .filter(|(s, _)| *s > 1)
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    found.into_iter().take(max).map(|(_, h)| h.clone()).collect()
}

/// Bütün uygulamalar, ada göre.
fn browsed(all: &[Hit]) -> Vec<Hit> {
    let mut l: Vec<Hit> = all.iter().filter(|h| h.kind == Kind::App).cloned().collect();
    l.sort_by_cached_key(|h| fold(&h.name));
    l
}

/// Ayar sayfaları: Türkçe ad, İngilizce ad, ek sözcükler, adres.
const SETTINGS: &[(&str, &str, &str, &str)] = &[
    ("Ekran ayarları", "Display settings", "çözünürlük monitör resolution scale", "display"),
    ("Gece ışığı", "Night light", "mavi blue", "nightlight"),
    ("Ses ayarları", "Sound settings", "hoparlör mikrofon speaker", "sound"),
    ("Ses düzeyi karıştırıcısı", "Volume mixer", "uygulama app", "apps-volume"),
    ("Bildirimler", "Notifications", "eylem", "notifications"),
    ("Odaklanma yardımı", "Focus assist", "sessiz rahatsız quiet", "quiethours"),
    ("Güç ve uyku", "Power and sleep", "pil enerji", "powersleep"),
    ("Pil", "Battery", "şarj güç", "batterysaver"),
    ("Depolama", "Storage", "disk alan", "storagesense"),
    ("Çoklu görev", "Multitasking", "snap masaüstü", "multitasking"),
    ("Pano ayarları", "Clipboard settings", "kopyala", "clipboard"),
    ("Uzak Masaüstü", "Remote Desktop", "rdp", "remotedesktop"),
    ("Sistem bilgisi", "About this PC", "hakkında özellik ram işlemci", "about"),
    ("Bluetooth ve cihazlar", "Bluetooth and devices", "kulaklık", "bluetooth"),
    ("Yazıcılar", "Printers", "tarayıcı scanner", "printers"),
    ("Fare", "Mouse", "imleç", "mousetouchpad"),
    ("Dokunmatik yüzey", "Touchpad", "", "devices-touchpad"),
    ("Yazma", "Typing", "klavye keyboard", "typing"),
    ("USB", "USB", "", "usb"),
    ("Ağ durumu", "Network status", "internet", "network-status"),
    ("Wi-Fi", "Wi-Fi", "kablosuz wireless", "network-wifi"),
    ("Ethernet", "Ethernet", "kablo", "network-ethernet"),
    ("VPN", "VPN", "", "network-vpn"),
    ("Uçak modu", "Airplane mode", "", "network-airplanemode"),
    ("Mobil etkin nokta", "Mobile hotspot", "paylaş", "network-mobilehotspot"),
    ("Ara sunucu", "Proxy", "vekil", "network-proxy"),
    ("Arka plan", "Background", "duvar kağıdı wallpaper masaüstü", "personalization-background"),
    ("Renkler", "Colours", "koyu açık tema dark", "colors"),
    ("Kilit ekranı", "Lock screen", "", "lockscreen"),
    ("Temalar", "Themes", "", "themes"),
    ("Yazı tipleri", "Fonts", "font", "fonts"),
    ("Başlat ayarları", "Start settings", "menü", "personalization-start"),
    ("Görev çubuğu", "Taskbar", "", "taskbar"),
    ("Uygulamalar ve özellikler", "Apps and features", "kaldır program uninstall", "appsfeatures"),
    ("Varsayılan uygulamalar", "Default apps", "tarayıcı browser", "defaultapps"),
    ("Başlangıç uygulamaları", "Startup apps", "açılış", "startupapps"),
    ("Hesabım", "Your account", "kullanıcı user", "yourinfo"),
    ("Oturum açma seçenekleri", "Sign-in options", "parola pin password", "signinoptions"),
    ("Tarih ve saat", "Date and time", "saat dilimi timezone", "dateandtime"),
    ("Bölge", "Region", "biçim", "regionformatting"),
    ("Dil", "Language", "klavye", "regionlanguage"),
    ("Oyun modu", "Game mode", "", "gaming-gamemode"),
    ("Erişilebilirlik", "Accessibility", "büyüteç kolay", "easeofaccess-display"),
    ("Gizlilik", "Privacy", "izin", "privacy"),
    ("Mikrofon izni", "Microphone permission", "gizlilik", "privacy-microphone"),
    ("Kamera izni", "Camera permission", "gizlilik webcam", "privacy-webcam"),
    ("Windows Update", "Windows Update", "güncelleştirme güncelleme", "windowsupdate"),
    ("Windows Güvenliği", "Windows Security", "defender virüs", "windowsdefender"),
    ("Kurtarma", "Recovery", "sıfırla reset", "recovery"),
    ("Sorun giderme", "Troubleshoot", "", "troubleshoot"),
    ("Geliştirici ayarları", "Developer settings", "", "developers"),
];

fn settings() -> Vec<Hit> {
    SETTINGS.iter().map(|(tr, en, extra, uri)| Hit {
        kind: Kind::Setting,
        name: t(*tr, *en).into(),
        // İki dilde de bulunur.
        detail: format!("{extra} {}", t(*en, *tr)),
        target: format!("ms-settings:{uri}"),
        icon: None,
        id: Id { aumid: String::new(), exe: "systemsettings.exe".into() },
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> Hit {
        Hit { kind: Kind::App, name: name.into(), detail: String::new(), target: name.into(), icon: None, id: Id::default() }
    }

    fn names(q: &str) -> Vec<String> {
        let all = ["Google Chrome", "Chrome Uzak Masaüstü", "Visual Studio Code", "Hesap Makinesi", "Paint", "Steam", "İş Listesi"];
        let mut all: Vec<Hit> = all.iter().map(|n| app(n)).collect();
        all.extend(settings());
        rank(&all, q, 6).into_iter().map(|h| h.name).collect()
    }

    #[test]
    fn bastan_eslesen_once_gelir() {
        assert_eq!(names("chr")[..2], ["Chrome Uzak Masaüstü", "Google Chrome"]);
        assert_eq!(names("paint")[0], "Paint");
    }

    #[test]
    fn bos_aramada_uygulamalar_ada_gore_dizilir() {
        let mut all = settings();
        all.extend(["Steam", "İş Listesi", "adb", "Şahmat"].map(app));
        assert_eq!(browsed(&all).iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["adb", "İş Listesi", "Şahmat", "Steam"]);
    }

    #[test]
    fn ayni_ailenin_uygulamalari() {
        let all: Vec<Hit> = ["Windows PowerShell", "Windows PowerShell ISE", "Windows PowerShell (x86)", "Windows Powertoys", "Paint"].map(app).to_vec();
        assert_eq!(family(&all, "Windows PowerShell", 4).iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["Windows PowerShell ISE", "Windows PowerShell (x86)"]);
        assert!(family(&all, "Paint", 4).is_empty());
    }

    #[test]
    fn turkce_harf_ve_buyukluk_fark_etmez() {
        assert_eq!(names("IS LIS")[0], "İş Listesi");
        assert!(names("masaustu").contains(&"Chrome Uzak Masaüstü".to_string()));
    }

    #[test]
    fn bas_harf_ve_parcali_sozcuk_bulur() {
        assert_eq!(names("vsc")[0], "Visual Studio Code");
        assert_eq!(names("vis code")[0], "Visual Studio Code");
    }

    #[test]
    fn ayarlar_iki_dilde_ve_ek_sozcukle_bulunur() {
        assert!(names("duvar kagidi").contains(&"Arka plan".to_string()));
        assert!(names("display").contains(&"Ekran ayarları".to_string()));
        assert!(names("zzz").is_empty() && names("  ").is_empty());
    }

    /// Bu bilgisayardaki gerçek listeler: `cargo test gercek_arama -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_arama() {
        let _com = Com::new();
        let at = std::time::Instant::now();
        let a = apps().unwrap();
        let (own, other): (Vec<_>, Vec<_>) = a.iter().partition(|h| crate::dock::art::find(&h.id).is_some());
        println!("liste {:?}; Tünek simgesi {}: {:?}\nkalan: {:?}", at.elapsed(), own.len(), own.iter().filter(|h| ["Skydive", "App Recovery", "Sticky Notes (new)"].contains(&h.name.as_str())).map(|h| (&h.name, &h.id)).collect::<Vec<_>>(), other.iter().map(|h| &h.name).collect::<Vec<_>>());
        println!("{} uygulama, ilk simge: {:?}", a.len(), shell::icon(&a[0].target, 32).map(|i| (i.w, i.h)));
        let at = std::time::Instant::now();
        for h in files("tunek").unwrap() {
            println!("{} | {}", h.name, h.detail);
        }
        println!("{:?}", at.elapsed());
    }
}
