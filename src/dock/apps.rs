//! Dock'taki uygulamalar: sabitlenenler ve açık pencereler, gruplanmış.

use crate::shell::{self, take};
use crate::store;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Interface, PWSTR};

/// Uygulamanın kimliği: Windows'un verdiği ad ve/veya program dosyası.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Id {
    #[serde(default)]
    pub aumid: String,
    #[serde(default)]
    pub exe: String,
}

impl Id {
    pub fn same(&self, o: &Self) -> bool {
        let eq = |a: &str, b: &str| !a.is_empty() && a.eq_ignore_ascii_case(b);
        eq(&self.aumid, &o.aumid) || (eq(&self.exe, &o.exe) && (self.aumid.is_empty() || o.aumid.is_empty()))
    }

    /// Mağaza uygulaması mı? Dosyası ya hepsinde aynı çerçevedir ya da yolunda
    /// sürüm numarası vardır; güncellenince değişir. Kalıcı olan kimliğidir.
    pub fn packaged(&self) -> bool {
        let exe = self.exe.to_lowercase();
        exe.ends_with("\\applicationframehost.exe") || exe.contains("\\windowsapps\\")
    }

    /// Simgenin ve açmanın adresi.
    pub fn target(&self) -> String {
        if (self.exe.is_empty() || self.packaged()) && !self.aumid.is_empty() {
            format!("shell:AppsFolder\\{}", self.aumid)
        } else {
            self.exe.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    pub name: String,
    pub target: String,
    #[serde(default)]
    pub args: String,
    #[serde(flatten)]
    pub id: Id,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Win(pub isize);

impl Win {
    pub fn hwnd(self) -> HWND {
        HWND(self.0 as _)
    }
    pub fn title(self) -> String {
        let mut b = [0u16; 256];
        let n = unsafe { GetWindowTextW(self.hwnd(), &mut b) } as usize;
        String::from_utf16_lossy(&b[..n])
    }
}

/// Dock'ta bir simge.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: Id,
    pub pin: Option<usize>,
    /// Üstteki önce.
    pub wins: Vec<Win>,
}

/// Sabitlenenler kendi sırasıyla, sonra açık olanlar ilk görülme sırasıyla.
pub fn group(pins: &[Pin], open: &[(Win, Id)], before: &[Entry]) -> Vec<Entry> {
    let mut out: Vec<Entry> = pins.iter().enumerate().map(|(i, p)| Entry { id: p.id.clone(), pin: Some(i), wins: Vec::new() }).collect();
    // Eski sıra korunur ki simgeler pencere değiştikçe yer değiştirmesin.
    for e in before.iter().filter(|e| e.pin.is_none()) {
        if !out.iter().any(|o| o.id.same(&e.id)) {
            out.push(Entry { id: e.id.clone(), pin: None, wins: Vec::new() });
        }
    }
    for (w, id) in open {
        match out.iter_mut().find(|e| e.id.same(id)) {
            Some(e) => e.wins.push(*w),
            None => out.push(Entry { id: id.clone(), pin: None, wins: vec![*w] }),
        }
    }
    out.retain(|e| e.pin.is_some() || !e.wins.is_empty());
    out
}

#[derive(Default)]
pub struct Apps {
    pub pins: Vec<Pin>,
    pub entries: Vec<Entry>,
    known: HashMap<Win, Id>,
    names: HashMap<String, String>,
    file: PathBuf,
}

impl Apps {
    pub fn load(dir: &Path) -> Self {
        let file = dir.join("dock.json");
        let first = !file.exists();
        let mut s = Self { pins: if first { taskbar_pins() } else { store::load(&file) }, file, ..Self::default() };
        if first {
            s.save();
        }
        s.scan();
        s
    }

    fn save(&self) {
        store::save(&self.file, &self.pins);
    }

    /// Açık pencereleri yeniden okur; değişiklik varsa `true`.
    pub fn scan(&mut self) -> bool {
        let wins = windows();
        self.known.retain(|w, _| wins.contains(w));
        let open: Vec<(Win, Id)> = wins.into_iter()
            .map(|w| (w, self.known.entry(w).or_insert_with(|| identify(w)).clone()))
            .filter(|(_, id)| !id.exe.is_empty() || !id.aumid.is_empty())
            .collect();
        let new = group(&self.pins, &open, &self.entries);
        let changed = new != self.entries;
        self.entries = new;
        changed
    }

    pub fn name(&mut self, i: usize) -> String {
        let Some(e) = self.entries.get(i) else { return String::new() };
        if let Some(p) = e.pin.and_then(|p| self.pins.get(p)) {
            return p.name.clone();
        }
        let target = e.id.target();
        self.names.entry(target.clone()).or_insert_with(|| shell::describe(&target)).clone()
    }

    /// Açma adresi ve parametreleri.
    pub fn launch(&self, i: usize) -> Option<(String, String)> {
        let e = self.entries.get(i)?;
        Some(match e.pin.and_then(|p| self.pins.get(p)) {
            Some(p) => (p.target.clone(), p.args.clone()),
            None => (e.id.target(), String::new()),
        })
    }

    pub fn toggle_pin(&mut self, i: usize) {
        let name = self.name(i);
        let Some(e) = self.entries.get(i) else { return };
        match e.pin {
            Some(p) => {
                self.pins.remove(p);
            }
            None => self.pins.push(Pin { name, target: e.id.target(), args: String::new(), id: e.id.clone() }),
        }
        self.save();
        self.scan();
    }

    /// Aramadan sabitler; zaten sabitse çıkarır.
    pub fn toggle(&mut self, p: Pin) {
        match self.pins.iter().position(|o| o.id.same(&p.id)) {
            Some(i) => {
                self.pins.remove(i);
            }
            None => self.pins.push(p),
        }
        self.save();
        self.scan();
    }

    /// Sabitleneni bir yer sola (-1) veya sağa (1) taşır.
    pub fn shift(&mut self, i: usize, by: isize) {
        let Some(p) = self.entries.get(i).and_then(|e| e.pin) else { return };
        if let Some(to) = p.checked_add_signed(by).filter(|t| *t < self.pins.len()) {
            self.pins.swap(p, to);
            self.save();
            self.scan();
        }
    }
}

struct Gather(Vec<Win>);

fn windows() -> Vec<Win> {
    let mut g = Gather(Vec::new());
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut g as isize));
    }
    g.0
}

/// Görev çubuğunun göstereceği pencereler.
unsafe extern "system" fn each(h: HWND, p: LPARAM) -> BOOL {
    unsafe {
        let g = &mut *(p.0 as *mut Gather);
        if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 {
            return true.into();
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let app = ex & WS_EX_APPWINDOW.0 != 0;
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        if !app && (owned || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0) {
            return true.into();
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        let mut name = [0u16; 32];
        let n = GetClassNameW(h, &mut name) as usize;
        if cloaked == 0 && !matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Progman" | "WorkerW") {
            g.0.push(Win(h.0 as isize));
        }
        true.into()
    }
}

const EXPLORER: &str = "Microsoft.Windows.Explorer";

fn owner(w: Win) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(w.hwnd(), Some(&mut pid)) };
    pid
}

/// Pencerenin program dosyası; okunamıyorsa boş.
pub fn program(w: Win) -> String {
    file(owner(w))
}

fn file(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        if r.is_ok() { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}

/// Mağaza uygulamasının süreçten okunan kimliği.
fn package(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut b, mut n) = ([0u16; 256], 256);
        let r = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr())));
        let _ = CloseHandle(p);
        if r.is_ok() { String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]) } else { String::new() }
    }
}

/// Penceresi olmasa da çalışan bir programın kimliği.
pub fn process(pid: u32) -> Id {
    Id { aumid: package(pid), exe: file(pid) }
}

fn identify(w: Win) -> Id {
    unsafe {
        let exe = program(w);
        let store: windows::core::Result<IPropertyStore> = SHGetPropertyStoreForWindow(w.hwnd());
        let mut id = Id { aumid: store.ok().map(|s| aumid(&s)).unwrap_or_default(), exe };
        if id.aumid.is_empty() && id.packaged() {
            id.aumid = package(owner(w));
        }
        fix(id)
    }
}

/// Dosya Gezgini'nin pencereleri ve kısayolu ayrı kimlik verir.
fn fix(mut id: Id) -> Id {
    if id.exe.to_lowercase().ends_with("\\windows\\explorer.exe") {
        id.aumid = EXPLORER.into();
    }
    id
}

fn aumid(s: &IPropertyStore) -> String {
    unsafe { s.GetValue(&PKEY_AppUserModel_ID).ok().and_then(|v| PropVariantToStringAlloc(&v).ok()).map(take).unwrap_or_default() }
}

/// İlk açılışta kullanıcının görev çubuğuna sabitledikleri; yalnızca okunur.
fn taskbar_pins() -> Vec<Pin> {
    let Ok(roaming) = std::env::var("APPDATA") else { return Vec::new() };
    let dir = Path::new(&roaming).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
    let mut links: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).collect();
    links.sort();
    links.iter().filter_map(|l| unsafe { link(l) }).collect()
}

unsafe fn link(file: &Path) -> Option<Pin> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(file), STGM_READ).ok()?;
        let read = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
        let (mut path, mut args) = ([0u16; 1024], [0u16; 1024]);
        let _ = l.GetPath(&mut path, std::ptr::null_mut(), 0);
        let _ = l.GetArguments(&mut args);
        let id = fix(Id { aumid: l.cast::<IPropertyStore>().ok().map(|s| aumid(&s)).unwrap_or_default(), exe: read(&path) });
        let target = match id.target() {
            t if t.is_empty() => file.to_string_lossy().into_owned(),
            t => t,
        };
        let name = shell::describe(&file.to_string_lossy());
        Some(Pin { name, target, args: read(&args), id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(aumid: &str, exe: &str) -> Id {
        Id { aumid: aumid.into(), exe: exe.into() }
    }
    fn pin(name: &str, i: Id) -> Pin {
        Pin { name: name.into(), target: i.target(), args: String::new(), id: i }
    }

    #[test]
    fn sabitlenen_ve_acik_pencere_birlesir() {
        let pins = [pin("Gezgin", id("Microsoft.Windows.Explorer", "")), pin("Firefox", id("", r"C:\F\firefox.exe"))];
        let open = [(Win(1), id("308046", r"c:\f\Firefox.exe")), (Win(2), id("", r"C:\N\notepad.exe")), (Win(3), id("308046", r"C:\F\firefox.exe"))];
        let e = group(&pins, &open, &[]);
        assert_eq!(e.len(), 3);
        assert_eq!(e[1].wins, [Win(1), Win(3)]);
        assert_eq!((e[2].pin, e[2].wins.len()), (None, 1));
    }

    #[test]
    fn magaza_uygulamasi_guncellenince_de_taninir() {
        let old = id("Claude_x!Claude", r"C:\Program Files\WindowsApps\Claude_1.0_x64__x\claude.exe");
        let new = id("Claude_x!Claude", r"C:\Program Files\WindowsApps\Claude_2.0_x64__x\claude.exe");
        assert!(old.same(&new));
        assert_eq!(old.target(), r"shell:AppsFolder\Claude_x!Claude");
    }

    #[test]
    fn ayni_programin_ayri_uygulamalari_ayri_durur() {
        // Chrome ve Chrome ile kurulmuş bir site aynı dosyadan çalışır.
        let open = [(Win(1), id("Chrome", r"C:\c.exe")), (Win(2), id("Chrome.App1", r"C:\c.exe"))];
        assert_eq!(group(&[], &open, &[]).len(), 2);
    }

    #[test]
    fn acik_olanlarin_sirasi_degismez() {
        let (a, b) = ((Win(1), id("", "a")), (Win(2), id("", "b")));
        let first = group(&[], &[a.clone(), b.clone()], &[]);
        let then = group(&[], &[b, a], &first);
        assert_eq!(then[0].id.exe, "a");
    }

    /// `cargo test gercek_dock -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_dock() {
        let _com = crate::shell::Com::new();
        for p in taskbar_pins() {
            println!("sabit: {p:?}");
        }
        for w in windows() {
            println!("{:?} | {}", identify(w), w.title());
        }
    }
}
