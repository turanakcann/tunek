//! Başka programların saatin yanındaki simgeleri. Explorer'ın çubuğundan
//! yalnızca okunur; çubuk gizliyken de çalışır. Tıklamalar doğrudan simgenin
//! sahibine, Explorer'ın gönderdiği biçimde gider.
//!
//! Windows 11'in yeni çubuğunda bu liste yoktur: `read` o zaman `None` döner.

use super::Bell;
use super::media::Cover;
use crate::dock::apps::{Win, program};
use crate::shell::{self, Com};
use crate::{APP_NAME, tray};
use std::ffi::c_void;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::{TB_BUTTONCOUNT, TB_GETBUTTON};
use windows::Win32::UI::Shell::NIN_SELECT;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

#[derive(Clone, Debug)]
pub struct TrayIcon {
    owner: isize,
    id: u32,
    msg: u32,
    version: u32,
    icon: isize,
    pub name: String,
    pub image: Option<Arc<Cover>>,
}

impl PartialEq for TrayIcon {
    fn eq(&self, o: &Self) -> bool {
        (self.owner, self.id, self.icon, &self.name) == (o.owner, o.id, o.icon, &o.name)
    }
}

/// `TBBUTTON`'ın 64 bit düzeni.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Button {
    image: i32,
    command: i32,
    state: u8,
    style: u8,
    pad: [u8; 6],
    data: usize,
    text: usize,
}

/// Düğmenin gösterdiği, Explorer'a ait kayıt.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Record {
    owner: usize,
    id: u32,
    msg: u32,
    state: u32,
    version: u32,
    icon: usize,
}

const HIDDEN: u8 = 8;

/// Explorer'ın belleğinde küçük bir çalışma alanı.
struct Remote {
    process: HANDLE,
    room: *mut c_void,
}

impl Remote {
    fn open(bar: HWND) -> Option<Self> {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(bar, Some(&mut pid));
            let process = OpenProcess(PROCESS_VM_OPERATION | PROCESS_VM_READ, false, pid).ok()?;
            let room = VirtualAllocEx(process, None, size_of::<Button>(), MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
            if room.is_null() {
                let _ = CloseHandle(process);
                return None;
            }
            Some(Self { process, room })
        }
    }

    /// Yalnızca düz sayılardan oluşan yapılar için.
    fn read<T: Copy + Default>(&self, at: usize) -> Option<T> {
        let mut out = T::default();
        unsafe { ReadProcessMemory(self.process, at as _, (&raw mut out).cast(), size_of::<T>(), None).ok()? };
        Some(out)
    }

    fn text(&self, at: usize) -> String {
        let mut out = String::new();
        // Parça parça: yazı bir bellek sayfasının sonunda bitiyor olabilir.
        for i in 0..8 {
            let Some(part) = self.read::<[u16; 16]>(at + i * 32) else { break };
            let end = part.iter().position(|c| *c == 0);
            out += &String::from_utf16_lossy(&part[..end.unwrap_or(16)]);
            if end.is_some() {
                break;
            }
        }
        out
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        unsafe {
            let _ = VirtualFreeEx(self.process, self.room, 0, MEM_RELEASE);
            let _ = CloseHandle(self.process);
        }
    }
}

/// Explorer takılmışsa beklenmez.
fn send(bar: HWND, msg: u32, wp: usize, lp: isize) -> Option<usize> {
    let mut out = 0;
    let r = unsafe { SendMessageTimeoutW(bar, msg, WPARAM(wp), LPARAM(lp), SMTO_ABORTIFHUNG, 300, Some(&mut out)) };
    (r.0 != 0).then_some(out)
}

fn child(parent: HWND, class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(Some(parent), None, class, None).ok() }
}

/// Önce taşan simgeler, sonra çubukta görünenler. Windows yeni gelen simgeyi
/// bir süre ikisinde de değil, `TrayNotifyWnd`'nin kendi çubuğunda tutar.
fn bars() -> Vec<HWND> {
    let toolbar = w!("ToolbarWindow32");
    let hidden = unsafe { FindWindowW(w!("NotifyIconOverflowWindow"), None).ok() }.and_then(|o| child(o, toolbar));
    let area = crate::dock::taskbar::bar().and_then(|b| child(b, w!("TrayNotifyWnd")));
    let new = area.and_then(|a| child(a, toolbar));
    let shown = area.and_then(|a| child(a, w!("SysPager"))).and_then(|p| child(p, toolbar));
    hidden.into_iter().chain(new).chain(shown).collect()
}

/// Programların satır sonlu açıklaması tek satıra iner.
fn one_line(s: &str) -> String {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" · ")
}

struct Entry {
    record: Record,
    hidden: bool,
    name: String,
}

impl Entry {
    /// Zorla kapatılan programın simgesi, üstüne gelinene kadar listede kalır.
    fn dead(&self) -> bool {
        !unsafe { IsWindow(Some(HWND(self.record.owner as _))) }.as_bool()
    }
}

fn entries() -> Option<Vec<Entry>> {
    let bars = bars();
    if bars.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for bar in bars {
        let Some(there) = Remote::open(bar) else { continue };
        for i in 0..send(bar, TB_BUTTONCOUNT, 0, 0)?.min(200) {
            if send(bar, TB_GETBUTTON, i, there.room as isize)? == 0 {
                continue;
            }
            let Some(b) = there.read::<Button>(there.room as usize) else { continue };
            let Some(record) = there.read::<Record>(b.data) else { continue };
            let name = if b.text > 0xFFFF { there.text(b.text) } else { String::new() };
            out.push(Entry { record, hidden: b.state & HIDDEN != 0, name: one_line(&name) });
        }
    }
    Some(out)
}

pub fn read(before: &[TrayIcon]) -> Option<Vec<TrayIcon>> {
    let shown = entries()?.into_iter().filter(|e| !e.hidden && !e.dead());
    Some(shown.map(|e| {
        let r = e.record;
        let mut icon = TrayIcon {
            owner: r.owner as isize, id: r.id, msg: r.msg, version: r.version, icon: r.icon as isize, name: e.name, image: None,
        };
        icon.image = match before.iter().find(|o| **o == icon) {
            Some(o) => o.image.clone(),
            None => picture(HICON(r.icon as _)).or_else(|| own_picture(r.owner as isize)).map(Arc::new),
        };
        icon
    }).collect())
}

fn ours(r: &Record, name: &str) -> bool {
    name == APP_NAME && r.msg == tray::WM_TRAY && r.id == tray::ID
}

/// Zorla kapatılmış Tünek'lerden kalan simgeleri siler; yoksa Windows'un
/// listesinde her seferinde bir tane daha birikir.
pub fn sweep() {
    for e in entries().unwrap_or_default().iter().filter(|e| ours(&e.record, &e.name) && e.dead()) {
        tray::remove(HWND(e.record.owner as _));
    }
}

/// Bazı programlar simgesini verdikten sonra siler; o zaman kendi simgesi.
fn own_picture(owner: isize) -> Option<Cover> {
    let exe = program(Win(owner));
    (!exe.is_empty()).then(|| shell::icon(&exe, 32)).flatten()
}

/// Simgeyi siyah ve beyaz zemine çizer; aradaki fark saydamlıktır. Eski,
/// maskeli simgeler de böylece doğru çıkar.
fn picture(icon: HICON) -> Option<Cover> {
    unsafe {
        let mut info = ICONINFO::default();
        GetIconInfo(icon, &mut info).ok()?;
        let mut b = BITMAP::default();
        GetObjectW(info.hbmMask.into(), size_of::<BITMAP>() as i32, Some((&raw mut b).cast()));
        let _ = DeleteObject(info.hbmMask.into());
        let _ = DeleteObject(info.hbmColor.into());
        let side = b.bmWidth.clamp(16, 64);
        let on = |color| {
            let head = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: side, biHeight: -side, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let made = CreateDIBSection(Some(dc), &head, DIB_RGB_COLORS, &mut bits, None, 0).ok();
            let out = made.map(|bitmap| {
                let n = (side * side * 4) as usize;
                let old = SelectObject(dc, bitmap.into());
                std::ptr::write_bytes(bits.cast::<u8>(), color, n);
                let _ = DrawIconEx(dc, 0, 0, icon, side, side, 0, None, DI_NORMAL);
                let _ = GdiFlush();
                let v = std::slice::from_raw_parts(bits.cast::<u8>(), n).to_vec();
                SelectObject(dc, old);
                let _ = DeleteObject(bitmap.into());
                v
            });
            let _ = DeleteDC(dc);
            out
        };
        let pixels = blend(on(0)?, &on(255)?);
        // Tamamen boş simge gösterilmez, yerine genel bir işaret çizilir.
        pixels.chunks(4).any(|p| p[3] > 0).then_some(Cover { w: side as u32, h: side as u32, pixels })
    }
}

/// Siyah zemindeki çizim zaten saydamlıkla çarpılmış renktir.
fn blend(mut black: Vec<u8>, white: &[u8]) -> Vec<u8> {
    for (b, w) in black.chunks_mut(4).zip(white.chunks(4)) {
        let gap = (0..3).map(|i| w[i].saturating_sub(b[i])).min().unwrap_or(0);
        b[3] = 255 - gap;
    }
    black
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Left,
    Double,
    Right,
}

/// Explorer'ın bir tıklamada gönderdikleri.
fn events(c: Click, version: u32) -> Vec<u32> {
    let new = version >= 3;
    match c {
        Click::Left if new => vec![WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT],
        Click::Left => vec![WM_LBUTTONDOWN, WM_LBUTTONUP],
        Click::Double => vec![WM_LBUTTONDBLCLK, WM_LBUTTONUP],
        Click::Right if new => vec![WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU],
        Click::Right => vec![WM_RBUTTONDOWN, WM_RBUTTONUP],
    }
}

/// Dördüncü sürüm yeri ve kimliği başka sırayla ister.
fn pack(event: u32, id: u32, version: u32, at: POINT) -> (usize, isize) {
    if version >= 4 {
        let place = (at.x as u16 as u32) | (at.y as u16 as u32) << 16;
        (place as usize, ((event & 0xFFFF) | (id & 0xFFFF) << 16) as isize)
    } else {
        (id as usize, event as isize)
    }
}

impl TrayIcon {
    #[cfg(test)]
    pub fn samples(image: Arc<Cover>) -> Vec<Self> {
        ["Bulut eşitleme", "Hoparlör: %50", ""].iter().enumerate().map(|(i, n)| Self {
            owner: 0, id: i as u32, msg: 0, version: 4, icon: 0, name: n.to_string(), image: (i < 2).then(|| image.clone()),
        }).collect()
    }

    pub fn click(&self, c: Click, at: POINT) {
        let owner = HWND(self.owner as _);
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(owner, Some(&mut pid));
            // Açacağı pencere veya menü öne gelebilsin.
            let _ = AllowSetForegroundWindow(pid);
            for e in events(c, self.version) {
                let (wp, lp) = pack(e, self.id, self.version, at);
                let _ = PostMessageW(Some(owner), self.msg, WPARAM(wp), LPARAM(lp));
            }
        }
    }
}

/// `None`: bu Windows'ta liste okunamıyor.
pub type Answer = Option<Vec<TrayIcon>>;

/// Pencere açıkken yaşayan okuyucu.
pub struct Reader {
    ask: Sender<()>,
    pub answers: Receiver<Answer>,
}

impl Reader {
    pub fn start(bell: Bell) -> Self {
        let (ask, inbox) = channel();
        let (tx, answers) = channel();
        let _ = std::thread::Builder::new().name("tepsi".into()).stack_size(256 * 1024).spawn(move || {
            let _com = Com::new();
            let mut last: Option<Vec<TrayIcon>> = None;
            while inbox.recv().is_ok() {
                let new = read(last.as_deref().unwrap_or_default());
                if new.is_some() && new == last {
                    continue;
                }
                last.clone_from(&new);
                if tx.send(new).is_err() {
                    return;
                }
                bell.ring(0);
            }
        });
        let _ = ask.send(());
        Self { ask, answers }
    }

    pub fn again(&self) {
        let _ = self.ask.send(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saydamlik_iki_zeminden_bulunur() {
        // Boş, dolu kırmızı ve yarı saydam beyaz.
        let black = vec![0, 0, 0, 0, 0, 0, 255, 0, 128, 128, 128, 0];
        let white = [255, 255, 255, 0, 0, 0, 255, 0, 255, 255, 255, 0];
        assert_eq!(blend(black, &white), [0, 0, 0, 0, 0, 0, 255, 255, 128, 128, 128, 128]);
    }

    #[test]
    fn her_surum_kendi_bicimini_alir() {
        let at = POINT { x: 100, y: 50 };
        assert_eq!(pack(WM_LBUTTONUP, 7, 0, at), (7, WM_LBUTTONUP as isize));
        assert_eq!(pack(WM_CONTEXTMENU, 7, 4, at), (100 | 50 << 16, (0x7B | 7 << 16) as isize));
        assert!(!events(Click::Right, 0).contains(&WM_CONTEXTMENU));
        assert!(events(Click::Left, 4).contains(&NIN_SELECT));
    }

    #[test]
    fn yalniz_kendi_kalintimiz_silinir() {
        let r = Record { id: tray::ID, msg: tray::WM_TRAY, ..Default::default() };
        assert!(ours(&r, APP_NAME));
        assert!(!ours(&r, "Claude"));
        assert!(!ours(&Record { id: 9, ..r }, APP_NAME));
        assert!(!ours(&Record { msg: 0x800, ..r }, APP_NAME));
    }

    #[test]
    fn aciklama_tek_satira_iner() {
        assert_eq!(one_line("Ağ\r\nİnternet erişimi\n"), "Ağ · İnternet erişimi");
    }

    /// `cargo test gercek_tepsi -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_tepsi() {
        let _com = Com::new();
        let at = std::time::Instant::now();
        let l = read(&[]).expect("liste yok");
        println!("{:?}", at.elapsed());
        l.iter().for_each(|i| println!("{} v{} {:?}", i.name, i.version, i.image.as_ref().map(|c| c.w)));
        assert!(!l.is_empty());
    }
}
