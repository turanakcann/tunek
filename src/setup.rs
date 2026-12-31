//! Kurulum ve kaldırma. Ayrı bir kurucu yoktur: adı `TunekKurulum` ile
//! başlayan exe kendini kullanıcının program klasörüne kopyalar. Yönetici izni
//! istemez, masaüstüne simge koymaz.
//!
//! - `--kur`: sormadan kurar. - `--kaldir`: kaldırır; `--sessiz` ile sormaz,
//!   verileri bırakır.

use crate::APP_NAME;
use crate::config::Config;
use crate::i18n::t;
use crate::licenses;
use crate::welcome::{self, Kind};
use std::ffi::OsStr;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, fs, io};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, LPARAM, WPARAM};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCWSTR, w};

/// Windows'un pencereleri, kısayolu ve bildirimleri eşlediği ad.
pub const APP_ID: PCWSTR = w!("Tunek.Ada");
const EXE: &str = "tunek.exe";
const UNINSTALL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Tunek";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Yeni kurulan kopya tanıtım turuyla açılır.
pub const TOUR: &str = "--tur";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Install { ask: bool },
    Remove { ask: bool },
}

/// Bu açılış bir kurulum mu? Dosya adı veya parametre söyler.
pub fn task(exe: &Path, args: &[String]) -> Option<Task> {
    let has = |a: &str| args.iter().any(|x| x == a);
    let name = exe.file_stem().and_then(OsStr::to_str).unwrap_or_default().to_lowercase();
    if has("--kaldir") {
        Some(Task::Remove { ask: !has("--sessiz") })
    } else if has("--kur") {
        Some(Task::Install { ask: false })
    } else {
        // Tarayıcı ikinci indirmeye "(1)" ekler.
        name.starts_with("tunekkurulum").then_some(Task::Install { ask: true })
    }
}

fn folder(var: &str) -> io::Result<PathBuf> {
    env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).ok_or_else(|| io::Error::other(format!("{var} yok")))
}

fn home() -> io::Result<PathBuf> {
    Ok(folder("LOCALAPPDATA")?.join("Programs").join("Tunek"))
}

/// Çalışan kopya kurulu olan mı? Taşınabilir kopya kendini güncellemez.
pub fn installed() -> bool {
    let same = || Some(fs::canonicalize(env::current_exe().ok()?).ok()? == fs::canonicalize(home().ok()?.join(EXE)).ok()?);
    same().unwrap_or(false)
}

/// Yarıda kalan güncelleme kullanıcıyı Tünek'siz bırakmasın.
fn revive() {
    if let Ok(dir) = home()
        && Config::load(&dir.join("data")).is_some()
        && unsafe { FindWindowW(w!("TunekAda"), None) }.is_err()
    {
        let _ = Command::new(dir.join(EXE)).current_dir(&dir).spawn();
    }
}

fn shortcut() -> io::Result<PathBuf> {
    Ok(folder("APPDATA")?.join("Microsoft\\Windows\\Start Menu\\Programs").join(format!("{APP_NAME}.lnk")))
}

fn ask(text: &str, buttons: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP_NAME), buttons | MB_SETFOREGROUND) }
}

pub fn run(task: Task) {
    let done = match task {
        Task::Install { ask } => install(ask),
        Task::Remove { ask } => remove(ask),
    };
    if let Err(e) = done {
        let quiet = matches!(task, Task::Install { ask: false } | Task::Remove { ask: false });
        if quiet {
            if matches!(task, Task::Install { .. }) {
                revive();
            }
            eprintln!("{e}");
            std::process::exit(1);
        }
        ask(&format!("{}\n{e}", t("İşlem tamamlanamadı.", "That did not finish.")), MB_ICONERROR);
    }
}

fn install(confirm: bool) -> io::Result<()> {
    let (dir, me) = (home()?, env::current_exe()?);
    let to = dir.join(EXE);
    let data = dir.join("data");
    // Güncellemede seçenekler şimdiki ayarlarla gelir.
    let old = Config::load(&data);
    let fresh = old.is_none();
    let mut config = old.clone().unwrap_or_else(Config::fresh);
    if confirm {
        let _queue = crate::app::prepare().map_err(io::Error::other)?;
        let kind = if fresh { Kind::Install } else { Kind::Update };
        match welcome::choose(config, kind).map_err(io::Error::other)? {
            Some(c) => config = c,
            None => return Ok(()),
        }
    }
    stop_running()?;
    fs::create_dir_all(&dir)?;
    // Kurulu kopya kendini yeniden kaydedebilir.
    if fs::canonicalize(&me).ok() != fs::canonicalize(&to).ok() {
        copy(&me, &to)?;
    }
    // Metin eksik kaldı diye kurulum yarıda kesilmesin.
    if let Err(e) = licenses::write(&dir) {
        eprintln!("lisans metinleri yazılamadı: {e}");
    }
    link(&to, &shortcut()?).map_err(io::Error::other)?;
    register(&to)?;
    if old.as_ref() != Some(&config) {
        config.save(&data)?;
    }
    // Açılışta taşınabilir bir kopya başlıyorsa artık bu başlasın.
    if starts_other(startup_line().as_deref(), &to) {
        write_startup(&to);
    }
    Command::new(&to).args(fresh.then_some(TOUR)).current_dir(&dir).spawn()?;
    Ok(())
}

/// Kapanan kopya ve gözcüsü dosyayı bir an daha tutabilir.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let part = to.with_extension("part");
    fs::copy(from, &part)?;
    let mut last = Ok(());
    for _ in 0..30 {
        last = fs::rename(&part, to);
        if last.is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = fs::remove_file(part);
    last
}

/// Çalışan Tünek'i düzgün kapatır: notlar yazılır, görev çubuğu geri gelir.
fn stop_running() -> io::Result<()> {
    unsafe {
        let Ok(h) = FindWindowW(w!("TunekAda"), None) else { return Ok(()) };
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let process = OpenProcess(PROCESS_SYNCHRONIZE, false, pid);
        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        let Ok(p) = process else { return Ok(()) };
        let left = WaitForSingleObject(p, 10_000);
        let _ = CloseHandle(p);
        if left.0 == 0 { Ok(()) } else { Err(io::Error::other(t("Çalışan Tünek kapanmadı.", "The running Tünek did not close."))) }
    }
}

fn link(exe: &Path, at: &Path) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file = HSTRING::from(exe);
        l.SetPath(&file)?;
        l.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe)))?;
        l.SetIconLocation(&file, 0)?;
        l.SetDescription(&HSTRING::from(t("Ekranın üstünde duran ada ve dock", "An island at the top of the screen, and a dock")))?;
        let props: IPropertyStore = l.cast()?;
        props.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(APP_ID.to_string().unwrap_or_default().as_str()))?;
        props.Commit()?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)
    }
}

fn set(key: &str, name: &str, value: &str) -> io::Result<()> {
    let mut v: Vec<u16> = value.encode_utf16().collect();
    v.push(0);
    let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr().cast()), (v.len() * 2) as u32) };
    if r == ERROR_SUCCESS { Ok(()) } else { Err(io::Error::from_raw_os_error(r.0 as i32)) }
}

/// "Uygulamalar ve özellikler" listesi.
fn register(exe: &Path) -> io::Result<()> {
    let file = exe.to_string_lossy();
    set(UNINSTALL, "DisplayName", APP_NAME)?;
    set(UNINSTALL, "DisplayVersion", env!("CARGO_PKG_VERSION"))?;
    set(UNINSTALL, "Publisher", APP_NAME)?;
    set(UNINSTALL, "DisplayIcon", &file)?;
    set(UNINSTALL, "InstallLocation", &exe.parent().unwrap_or(exe).to_string_lossy())?;
    set(UNINSTALL, "UninstallString", &format!("\"{file}\" --kaldir"))?;
    set(UNINSTALL, "QuietUninstallString", &format!("\"{file}\" --kaldir --sessiz"))?;
    let size = fs::metadata(exe).map(|m| (m.len() / 1024) as u32).unwrap_or(0);
    for (name, v) in [("NoModify", 1u32), ("NoRepair", 1), ("EstimatedSize", size)] {
        unsafe {
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(UNINSTALL), &HSTRING::from(name), REG_DWORD.0, Some((&raw const v).cast()), 4);
        }
    }
    Ok(())
}

fn remove(confirm: bool) -> io::Result<()> {
    let (dir, me) = (home()?, env::current_exe()?);
    // Yalnızca kurulu kopya kendini siler; taşınabilir klasöre dokunulmaz.
    if fs::canonicalize(&me)? != fs::canonicalize(dir.join(EXE))? {
        return Err(io::Error::other(t("Bu kopya kurulu değil; klasörünü silmen yeterli.", "This copy is not installed; just delete its folder.")));
    }
    let mut data = false;
    if confirm {
        let q = t(
            "Tünek kaldırılıyor.\n\nNotların, hatırlatıcıların, pano geçmişin ve ayarların da silinsin mi?\n\nEvet: hepsi kalıcı olarak silinir.\nHayır: yeniden kurarsan geri gelirler.",
            "Removing Tünek.\n\nDelete your notes, reminders, clipboard history and settings too?\n\nYes: they are deleted for good.\nNo: they come back if you reinstall.",
        );
        match ask(q, MB_YESNOCANCEL | MB_ICONQUESTION | MB_DEFBUTTON2) {
            IDYES => data = true,
            IDNO => {}
            _ => return Ok(()),
        }
    }
    stop_running()?;
    // Çökmüş bir kopyadan kalan gizli görev çubuğu.
    crate::dock::taskbar::restore(&dir.join("data"));
    set_startup(false);
    if let Err(e) = fs::remove_file(shortcut()?) && e.kind() != io::ErrorKind::NotFound {
        return Err(e);
    }
    if data {
        fs::remove_dir_all(dir.join("data"))?;
    }
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(UNINSTALL));
    }
    // Kalırsa klasör boşalmaz, sondaki rmdir onu silemez.
    if let Err(e) = licenses::erase(&dir) {
        eprintln!("lisans metinleri silinemedi: {e}");
    }
    // Çalışan exe kendini silemez; bir komut birkaç saniye dener. Klasör boş
    // değilse (veriler kaldıysa) rmdir onu bırakır.
    let script = format!("for /l %i in (1,1,10) do (if exist {EXE} (ping -n 2 127.0.0.1 >nul & del /f /q {EXE})) & cd .. & rmdir Tunek");
    Command::new("cmd").raw_arg(format!("/d /c {script}")).current_dir(&dir).creation_flags(CREATE_NO_WINDOW).spawn()?;
    Ok(())
}

fn run_line(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// "Windows açılınca başlat" kaydında yazan komut.
fn startup_line() -> Option<String> {
    let (mut b, mut n) = ([0u16; 1024], 2048u32);
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), w!("Tunek"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n))
    };
    (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}

fn starts_other(line: Option<&str>, exe: &Path) -> bool {
    line.is_some_and(|l| !l.eq_ignore_ascii_case(&run_line(exe)))
}

/// Windows açılınca başlıyor mu? Kayıt bu exe'yi göstermeli.
pub fn startup() -> bool {
    let (Some(l), Ok(me)) = (startup_line(), env::current_exe()) else { return false };
    !starts_other(Some(&l), &me)
}

fn write_startup(exe: &Path) {
    if let Err(e) = set(RUN, "Tunek", &run_line(exe)) {
        eprintln!("başlangıç ayarı yazılamadı: {e}");
    }
}

pub fn set_startup(on: bool) {
    if !on {
        unsafe {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), w!("Tunek"));
        }
    } else if let Ok(me) = env::current_exe() {
        write_startup(&me);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ne_yapilacagini_ad_ve_parametre_soyler() {
        let t = |exe: &str, args: &[&str]| task(Path::new(exe), &args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(t(r"C:\İndirilenler\TunekKurulum (1).exe", &[]), Some(Task::Install { ask: true }));
        assert_eq!(t(r"C:\x\tunek.exe", &[]), None);
        assert_eq!(t(r"C:\x\tunek.exe", &["--kur"]), Some(Task::Install { ask: false }));
        assert_eq!(t(r"C:\x\tunek.exe", &["--kaldir"]), Some(Task::Remove { ask: true }));
        assert_eq!(t(r"C:\x\tunek.exe", &["--kaldir", "--sessiz"]), Some(Task::Remove { ask: false }));
    }
    #[test]
    fn acilis_kaydi_baska_kopyayi_gosteriyorsa_duzeltilir() {
        let me = Path::new(r"C:\P\Tunek\tunek.exe");
        assert!(starts_other(Some(r#""C:\zip\tunek.exe""#), me));
        assert!(!starts_other(Some(r#""c:\p\tunek\TUNEK.exe""#), me));
        // Kapalıysa kapalı kalır.
        assert!(!starts_other(None, me));
    }
    #[test]
    fn exe_bilgisindeki_surum_paketinkiyle_ayni() {
        let (rc, v) = (include_str!("../res/app.rc"), env!("CARGO_PKG_VERSION"));
        let comma = v.replace('.', ",");
        for line in [format!("FILEVERSION {comma},0"), format!("PRODUCTVERSION {comma},0"), format!("\"FileVersion\", \"{v}\""), format!("\"ProductVersion\", \"{v}\"")] {
            assert!(rc.contains(&line), "app.rc: {line}");
        }
    }
}
