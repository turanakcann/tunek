//! Pano geçmişi. Yalnızca bu bilgisayarda, bu kullanıcının anahtarıyla
//! şifreli durur. Parola yöneticilerinin "kaydetme" dediği kopyalar alınmaz.

use super::Bell;
use super::media::{Cover, decode};
use crate::store;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{HBITMAP, HPALETTE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, GetHGlobalFromStream};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IStream, STREAM_SEEK_SET};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Shell::{DROPFILES, DragQueryFileW, HDROP};
use windows::core::{PCWSTR, Result, w};

pub const LIMIT: usize = 100;
const PICTURES: usize = 30;
/// Tek kayıt ve hepsi için metin sınırı (harf).
const LONGEST: usize = 100_000;
const TOTAL: usize = 2_000_000;

const TEXT: u32 = 13;
const BITMAP: u32 = 2;
const DIB: u32 = 8;
const FILES: u32 = 15;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Body {
    Text(String),
    Files(Vec<String>),
    /// Resmin kendisi ayrı ve şifreli dosyadadır; `hash` aynı resmi tanır.
    Image { w: u32, h: u32, hash: u64 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub id: u64,
    pub pinned: bool,
    pub body: Body,
    /// Yalnızca pano sekmesi açıkken dolu.
    #[serde(skip)]
    pub thumb: Option<Arc<Cover>>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct History {
    pub items: Vec<Clip>,
    next: u64,
}

impl Clip {
    fn weight(&self) -> usize {
        match &self.body {
            Body::Text(s) => s.len(),
            Body::Files(f) => f.iter().map(String::len).sum(),
            Body::Image { .. } => 64,
        }
    }

    pub fn is_image(&self) -> bool {
        matches!(self.body, Body::Image { .. })
    }

    /// Listede görünen tek satır.
    pub fn line(&self) -> String {
        match &self.body {
            Body::Text(s) => {
                let mut out = String::new();
                for w in s.split_whitespace() {
                    if out.len() > 160 {
                        break;
                    }
                    if !out.is_empty() {
                        out.push(' ');
                    }
                    out.extend(w.chars().take(160));
                }
                out
            }
            Body::Files(f) => f.iter().take(4)
                .map(|p| Path::new(p).file_name().map_or(p.clone(), |n| n.to_string_lossy().into_owned()))
                .collect::<Vec<_>>().join(", "),
            Body::Image { w, h, .. } => format!("{w} × {h}"),
        }
    }
}

impl History {
    /// Aynı içerik yeniden kopyalanırsa eskisi başa taşınır. Yeni kimliği döner.
    fn add(&mut self, body: Body) -> u64 {
        if let Some(i) = self.items.iter().position(|c| c.body == body) {
            let c = self.items.remove(i);
            let id = c.id;
            self.items.insert(0, c);
            return id;
        }
        self.next += 1;
        self.items.insert(0, Clip { id: self.next, pinned: false, body, thumb: None });
        self.trim();
        self.next
    }

    /// Sınırı aşan en eskiler gider; sabitlenenler kalır.
    fn trim(&mut self) {
        let (mut n, mut pictures, mut weight) = (0, 0, 0);
        self.items.retain(|c| {
            n += 1;
            pictures += usize::from(c.is_image());
            weight += c.weight();
            c.pinned || (n <= LIMIT && weight <= TOTAL && !(c.is_image() && pictures > PICTURES))
        });
    }

    /// Sabitlenenler önce, sonra yeniden eskiye.
    pub fn search(&self, q: &str) -> Vec<&Clip> {
        let q = super::find::fold(q.trim());
        let fits = |c: &&Clip| q.is_empty() || match &c.body {
            Body::Text(s) => super::find::fold(s).contains(&q),
            Body::Files(f) => f.iter().any(|p| super::find::fold(p).contains(&q)),
            Body::Image { .. } => false,
        };
        let mut out: Vec<&Clip> = self.items.iter().filter(fits).collect();
        out.sort_by_key(|c| !c.pinned);
        out
    }
}

enum Cmd {
    Changed,
    Copy(u64),
    Pin(u64),
    Remove(u64),
    Clear,
    Thumbs(bool),
    Record(bool),
}

pub struct Clips {
    commands: Sender<Cmd>,
    history: Arc<Mutex<History>>,
    done: Option<std::thread::JoinHandle<()>>,
}

impl Clips {
    pub fn start(dir: &Path, owner: HWND, bell: Bell) -> Self {
        let (commands, inbox) = channel();
        let history = Arc::new(Mutex::new(History::default()));
        let (dir, shared, owner) = (dir.to_path_buf(), history.clone(), owner.0 as isize);
        let done = std::thread::Builder::new().name("pano".into()).stack_size(512 * 1024).spawn(move || {
            let _com = crate::shell::Com::new();
            Worker { dir, shared, owner, bell, record: false, thumbs: false }.run(&inbox);
        }).ok();
        Self { commands, history, done }
    }

    fn send(&self, c: Cmd) {
        let _ = self.commands.send(c);
    }
    pub fn changed(&self) {
        self.send(Cmd::Changed);
    }
    pub fn copy(&self, id: u64) {
        self.send(Cmd::Copy(id));
    }
    pub fn pin(&self, id: u64) {
        self.send(Cmd::Pin(id));
    }
    pub fn remove(&self, id: u64) {
        self.send(Cmd::Remove(id));
    }
    pub fn clear(&self) {
        self.send(Cmd::Clear);
    }
    pub fn thumbs(&self, on: bool) {
        self.send(Cmd::Thumbs(on));
    }
    pub fn record(&self, on: bool) {
        self.send(Cmd::Record(on));
    }
    pub fn history(&self) -> MutexGuard<'_, History> {
        self.history.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for Clips {
    /// Çıkarken son kayıt diske insin.
    fn drop(&mut self) {
        self.commands = channel().0;
        if let Some(t) = self.done.take() {
            let _ = t.join();
        }
    }
}

struct Worker {
    dir: PathBuf,
    shared: Arc<Mutex<History>>,
    owner: isize,
    bell: Bell,
    record: bool,
    thumbs: bool,
}

/// Ziller.
pub const RING_CHANGED: usize = 0;
pub const RING_COPIED: usize = 1;

impl Worker {
    fn file(&self) -> PathBuf {
        self.dir.join("pano.bin")
    }

    fn picture(&self, id: u64) -> PathBuf {
        self.dir.join("pano").join(format!("{id}.bin"))
    }

    fn lock(&self) -> MutexGuard<'_, History> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn run(mut self, inbox: &Receiver<Cmd>) {
        if let Ok(bytes) = std::fs::read(self.file()) {
            match store::unseal(&bytes).and_then(|b| serde_json::from_slice(&b).ok()) {
                Some(h) => *self.lock() = h,
                None => store::set_aside(&self.file()),
            }
        }
        self.sweep();
        while let Ok(c) = inbox.recv() {
            let mut save = true;
            match c {
                Cmd::Changed => {
                    // Kopyalayan program panoyu bırakana kadar kısa bekleme.
                    std::thread::sleep(Duration::from_millis(40));
                    save = self.record && self.take().is_some();
                }
                Cmd::Copy(id) => {
                    if self.give(id).is_some() {
                        self.bell.ring(RING_COPIED);
                    }
                }
                Cmd::Pin(id) => {
                    if let Some(c) = self.lock().items.iter_mut().find(|c| c.id == id) {
                        c.pinned = !c.pinned;
                    }
                }
                Cmd::Remove(id) => self.lock().items.retain(|c| c.id != id),
                Cmd::Clear => self.lock().items.retain(|c| c.pinned),
                Cmd::Record(on) => {
                    self.record = on;
                    save = false;
                }
                Cmd::Thumbs(on) => {
                    self.thumbs = on;
                    save = false;
                    if !on {
                        self.lock().items.iter_mut().for_each(|c| c.thumb = None);
                    }
                }
            }
            if save {
                self.save();
            }
            if self.thumbs {
                self.load_thumbs();
            }
            self.bell.ring(RING_CHANGED);
        }
    }

    fn save(&self) {
        let bytes = serde_json::to_vec(&*self.lock()).ok().and_then(|b| store::seal(&b));
        if let Some(Err(e)) = bytes.map(|b| store::write(&self.file(), &b)) {
            eprintln!("pano yazılamadı: {e}");
        }
        self.sweep();
    }

    /// Kaydı kalmamış resim dosyalarını siler.
    fn sweep(&self) {
        let keep: Vec<u64> = self.lock().items.iter().filter(|c| c.is_image()).map(|c| c.id).collect();
        for f in std::fs::read_dir(self.dir.join("pano")).into_iter().flatten().flatten() {
            let id = f.path().file_stem().and_then(|s| s.to_str()?.parse::<u64>().ok());
            if id.is_some_and(|i| !keep.contains(&i)) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }

    fn load_thumbs(&self) {
        let missing: Vec<u64> = self.lock().items.iter().filter(|c| c.is_image() && c.thumb.is_none()).map(|c| c.id).collect();
        for id in missing {
            let cover = std::fs::read(self.picture(id)).ok()
                .and_then(|b| store::unseal(&b))
                .and_then(|b| stream(&b).ok())
                .and_then(|s| decode(&s, 72).ok())
                .map(Arc::new);
            if let Some(c) = self.lock().items.iter_mut().find(|c| c.id == id) {
                c.thumb = cover;
            }
        }
    }

    /// Panodakini geçmişe alır.
    fn take(&self) -> Option<()> {
        let open = Board::open(None)?;
        if secret() || has(own()) {
            return None;
        }
        let body = if let Some(f) = read_files().filter(|f| !f.is_empty()) {
            Body::Files(f)
        } else if let Some(s) = read_text() {
            if s.trim().is_empty() || s.chars().count() > LONGEST {
                return None;
            }
            Body::Text(s)
        } else if has(BITMAP) || has(DIB) {
            let (w, h, png) = unsafe { encode(HBITMAP(GetClipboardData(BITMAP).ok()?.0)).ok()? };
            drop(open);
            let body = Body::Image { w, h, hash: hash(&png) };
            let mut l = self.lock();
            let known = l.items.iter().any(|c| c.body == body);
            let id = l.add(body);
            drop(l);
            if !known {
                store::write(&self.picture(id), &store::seal(&png)?).ok()?;
            }
            return Some(());
        } else {
            return None;
        };
        self.lock().add(body);
        Some(())
    }

    /// Kaydı panoya geri koyar ve başa alır.
    fn give(&self, id: u64) -> Option<()> {
        let body = self.lock().items.iter().find(|c| c.id == id)?.body.clone();
        let mut parts: Vec<(u32, Vec<u8>)> = Vec::new();
        match &body {
            Body::Text(s) => parts.push((TEXT, wide(s))),
            Body::Files(f) => parts.push((FILES, drop_files(f))),
            Body::Image { .. } => {
                let png = store::unseal(&std::fs::read(self.picture(id)).ok()?)?;
                parts.push((DIB, dib(&png).ok()?));
                parts.push((unsafe { RegisterClipboardFormatW(w!("PNG")) }, png));
            }
        }
        parts.push((own(), vec![1]));
        put(HWND(self.owner as _), &parts)?;
        self.lock().add(body);
        Some(())
    }
}

/// Bizim koyduğumuz içeriğin işareti; geçmişe ikinci kez girmez.
fn own() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("Tunek.Kendi")) }
}

fn has(format: u32) -> bool {
    unsafe { IsClipboardFormatAvailable(format).is_ok() }
}

/// Parola yöneticilerinin ve Windows'un "geçmişe alma" işaretleri.
fn secret() -> bool {
    let id = |n: PCWSTR| unsafe { RegisterClipboardFormatW(n) };
    if has(id(w!("ExcludeClipboardContentFromMonitorProcessing"))) || has(id(w!("Clipboard Viewer Ignore"))) {
        return true;
    }
    let allowed = id(w!("CanIncludeInClipboardHistory"));
    has(allowed) && bytes(allowed).is_some_and(|b| b.iter().take(4).all(|b| *b == 0))
}

/// Açık pano; bırakılınca kapanır.
struct Board;

impl Board {
    /// Başka bir program panoyu tutuyor olabilir; kısa süre yeniden dener.
    fn open(owner: Option<HWND>) -> Option<Self> {
        for _ in 0..12 {
            if unsafe { OpenClipboard(owner) }.is_ok() {
                return Some(Self);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        None
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

fn bytes(format: u32) -> Option<Vec<u8>> {
    unsafe {
        let h = HGLOBAL(GetClipboardData(format).ok()?.0);
        let p = GlobalLock(h);
        if p.is_null() {
            return None;
        }
        let out = std::slice::from_raw_parts(p.cast::<u8>(), GlobalSize(h)).to_vec();
        let _ = GlobalUnlock(h);
        Some(out)
    }
}

fn read_text() -> Option<String> {
    let b = bytes(TEXT).filter(|_| has(TEXT))?;
    let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&units))
}

fn read_files() -> Option<Vec<String>> {
    if !has(FILES) {
        return None;
    }
    unsafe { Some(dropped(HDROP(GetClipboardData(FILES).ok()?.0))) }
}

pub fn dropped(h: HDROP) -> Vec<String> {
    unsafe {
        let n = DragQueryFileW(h, u32::MAX, None);
        (0..n).map(|i| {
            let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
            let len = DragQueryFileW(h, i, Some(&mut b)) as usize;
            String::from_utf16_lossy(&b[..len])
        }).collect()
    }
}

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn drop_files(files: &[String]) -> Vec<u8> {
    let head = DROPFILES { pFiles: size_of::<DROPFILES>() as u32, fWide: true.into(), ..Default::default() };
    let mut out = unsafe { std::slice::from_raw_parts((&raw const head).cast::<u8>(), size_of::<DROPFILES>()) }.to_vec();
    files.iter().for_each(|f| out.extend(wide(f)));
    out.extend([0, 0]);
    out
}

fn put(owner: HWND, parts: &[(u32, Vec<u8>)]) -> Option<()> {
    let _open = Board::open(Some(owner))?;
    unsafe {
        EmptyClipboard().ok()?;
        for (format, data) in parts {
            let h = GlobalAlloc(GMEM_MOVEABLE, data.len()).ok()?;
            let p = GlobalLock(h);
            std::ptr::copy_nonoverlapping(data.as_ptr(), p.cast(), data.len());
            let _ = GlobalUnlock(h);
            // Başarılıysa belleğin sahibi artık panodur.
            SetClipboardData(*format, Some(HANDLE(h.0))).ok()?;
        }
    }
    Some(())
}

/// Metin kutularının kopyalaması ve yapıştırması; sıradan kopya gibi geçmişe girer.
pub fn set_text(owner: HWND, s: &str) {
    let _ = put(owner, &[(TEXT, wide(s))]);
}

pub fn get_text() -> Option<String> {
    let _open = Board::open(None)?;
    read_text()
}

fn hash(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

fn wic() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn stream(b: &[u8]) -> Result<IStream> {
    unsafe {
        let s = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
        s.Write(b.as_ptr().cast(), b.len() as u32, None).ok()?;
        s.Seek(0, STREAM_SEEK_SET, None)?;
        Ok(s)
    }
}

fn encode(b: HBITMAP) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let wic = wic()?;
        let source = wic.CreateBitmapFromHBITMAP(b, HPALETTE::default(), WICBitmapIgnoreAlpha)?;
        let (mut w, mut h) = (0, 0);
        source.GetSize(&mut w, &mut h)?;
        let out = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
        let png = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        png.Initialize(&out, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        png.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.unwrap();
        frame.Initialize(None)?;
        frame.SetSize(w, h)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut format)?;
        frame.WriteSource(&source, std::ptr::null())?;
        frame.Commit()?;
        png.Commit()?;
        let mut len = 0;
        out.Seek(0, windows::Win32::System::Com::STREAM_SEEK_CUR, Some(&mut len))?;
        let g = GetHGlobalFromStream(&out)?;
        let p = GlobalLock(g);
        let bytes = std::slice::from_raw_parts(p.cast::<u8>(), GlobalSize(g).min(len as usize)).to_vec();
        let _ = GlobalUnlock(g);
        Ok((w, h, bytes))
    }
}

/// PNG'yi her programın anladığı 24 bit DIB'e çevirir.
fn dib(png: &[u8]) -> Result<Vec<u8>> {
    use windows::Win32::Graphics::Gdi::BITMAPINFOHEADER;
    unsafe {
        let wic = wic()?;
        let frame = wic.CreateDecoderFromStream(&stream(png)?, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let source = wic.CreateFormatConverter()?;
        source.Initialize(&frame, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        source.GetSize(&mut w, &mut h)?;
        let row = (w * 3).next_multiple_of(4);
        let mut pixels = vec![0u8; (row * h) as usize];
        source.CopyPixels(std::ptr::null(), row, &mut pixels)?;
        let head = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: h as i32,
            biPlanes: 1, biBitCount: 24, biSizeImage: row * h, ..Default::default()
        };
        let mut out = std::slice::from_raw_parts((&raw const head).cast::<u8>(), size_of::<BITMAPINFOHEADER>()).to_vec();
        // DIB alttan üste yazılır.
        pixels.chunks(row as usize).rev().for_each(|r| out.extend_from_slice(r));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Body {
        Body::Text(s.into())
    }

    #[test]
    fn ayni_kopya_basa_tasinir() {
        let mut h = History::default();
        let a = h.add(text("a"));
        h.add(text("b"));
        assert_eq!(h.add(text("a")), a);
        assert_eq!(h.items.iter().map(Clip::line).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn sinir_asilinca_sabitlenen_kalir() {
        let mut h = History::default();
        h.add(text("önemli"));
        h.items[0].pinned = true;
        (0..150).for_each(|i| { h.add(text(&format!("kopya {i}"))); });
        assert_eq!(h.items.len(), LIMIT + 1);
        assert_eq!(h.search("")[0].line(), "önemli");
        assert_eq!(h.search("KOPYA 149").len(), 1);
        assert!(h.search("kopya 3").iter().all(|c| c.line() != "kopya 3"));
    }

    #[test]
    fn uzun_metinler_bellegi_doldurmaz() {
        let mut h = History::default();
        (0..60).for_each(|i| { h.add(text(&format!("{i}{}", "x".repeat(90_000)))); });
        assert!(h.items.iter().map(Clip::weight).sum::<usize>() <= TOTAL);
        assert!(h.items.len() > 10);
    }

    #[test]
    fn satir_ozeti() {
        let c = |body| Clip { id: 1, pinned: false, body, thumb: None };
        assert_eq!(c(text("  bir\n\n iki\t üç ")).line(), "bir iki üç");
        assert_eq!(c(Body::Files(vec![r"C:\a\rapor.pdf".into(), r"D:\b".into()])).line(), "rapor.pdf, b");
    }

    #[test]
    fn resim_png_olup_geri_doner() {
        let _com = crate::shell::Com::new();
        use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
        let px: Vec<u8> = (0..5 * 4).flat_map(|i| [i as u8 * 9, 40, 200, 255]).collect();
        unsafe {
            let b = CreateBitmap(5, 4, 1, 32, Some(px.as_ptr().cast()));
            let (w, h, png) = encode(b).unwrap();
            let _ = DeleteObject(b.into());
            assert_eq!((w, h), (5, 4));
            let d = dib(&png).unwrap();
            assert_eq!(d.len(), 40 + 16 * 4);
            // Son satırın ilk noktası, resmin üst satırıdır.
            assert_eq!(d[40 + 16 * 3..40 + 16 * 3 + 6], [0, 40, 200, 9, 40, 200]);
        }
    }
}
