//! Windows kabuğuna ait küçük işler: simge alma, açma, klasörde gösterme.

use crate::services::Bell;
use crate::services::media::Cover;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_CANCELLED, GetLastError, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::Storage::EnhancedStorage::PKEY_FileDescription;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PWSTR, w};

/// Kabuğun ayırdığı metni alıp bırakır.
pub fn take(s: PWSTR) -> String {
    unsafe {
        let out = s.to_string().unwrap_or_default();
        CoTaskMemFree(Some(s.0.cast()));
        out
    }
}

/// Dosyanın, kısayolun veya uygulamanın kullanıcıya görünen adı.
pub fn describe(name: &str) -> String {
    let found = unsafe {
        SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(name), None)
            .and_then(|i| i.GetDisplayName(SIGDN_NORMALDISPLAY)).map(take).unwrap_or_default()
    };
    let program = found.to_lowercase().ends_with(".exe");
    if program && let Some(s) = file_title(name) {
        return s;
    }
    let plain = [".exe", ".lnk"].iter().find_map(|e| found.len().checked_sub(4).filter(|_| found.to_lowercase().ends_with(e)).map(|n| found[..n].to_string()));
    plain.unwrap_or(found)
}

/// Programın kendi içinde yazan adı ("Not Defteri", "Firefox").
fn file_title(path: &str) -> Option<String> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreFromParsingName(&HSTRING::from(path), None, GPS_DEFAULT).ok()?;
        let v = s.GetValue(&PKEY_FileDescription).ok()?;
        Some(take(PropVariantToStringAlloc(&v).ok()?)).filter(|s| !s.trim().is_empty())
    }
}

/// Dosyanın veya `shell:AppsFolder\...` uygulamasının simgesi.
pub fn icon(name: &str, side: i32) -> Option<Cover> {
    unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(name), None).ok()?;
        let bitmap = item.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let out = pixels(bitmap);
        let _ = DeleteObject(bitmap.into());
        out
    }
}

pub fn pixels(b: HBITMAP) -> Option<Cover> {
    unsafe {
        let mut info = BITMAP::default();
        if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some((&raw mut info).cast())) == 0 {
            return None;
        }
        let (w, h) = (info.bmWidth, info.bmHeight.abs());
        if w <= 0 || h <= 0 || w > 1024 || h > 1024 {
            return None;
        }
        let mut head = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // Eksi: üstten alta.
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut out = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(dc, b, 0, h as u32, Some(out.as_mut_ptr().cast()), &mut head, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 {
            return None;
        }
        // Eski simgelerde saydamlık bilgisi yoktur; öyle bırakılırsa görünmez olur.
        if out.chunks(4).all(|p| p[3] == 0) {
            out.chunks_mut(4).for_each(|p| p[3] = 255);
        }
        Some(Cover { w: w as u32, h: h as u32, pixels: out })
    }
}

/// Bu iş parçacığını kabuk çağrılarına hazırlar.
pub struct Com;

impl Com {
    pub fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        Self
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

/// Dosya, klasör, adres veya uygulama açar. Ayrı iş parçacığında: bazı
/// programlar saniyelerce yanıt vermez. Açılamazsa zil çalar.
pub fn open(target: &str, args: &str, failed: Bell) {
    run(target, args, false, failed);
}

/// Yönetici olarak açar; onayı Windows sorar.
pub fn admin(target: &str, args: &str, failed: Bell) {
    run(target, args, true, failed);
}

fn run(target: &str, args: &str, admin: bool, failed: Bell) {
    let (target, args) = (target.to_string(), args.to_string());
    let _ = std::thread::Builder::new().name("ac".into()).stack_size(512 * 1024).spawn(move || unsafe {
        let _com = Com::new();
        // Açılan pencere arkada kalmasın.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        // Kabuk, mağaza uygulamasına parametre iletmez.
        if let Some(id) = target.strip_prefix(crate::services::details::APPS).filter(|_| !args.is_empty() && !admin) {
            let ok = CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)
                .and_then(|m| m.ActivateApplication(&HSTRING::from(id), &HSTRING::from(&args), AO_NONE));
            if ok.is_err() {
                failed.ring(0);
            }
            return;
        }
        let dir = Path::new(&target).parent().filter(|d| d.is_dir()).map(HSTRING::from).unwrap_or_default();
        let r = ShellExecuteW(None, if admin { w!("runas") } else { w!("open") }, &HSTRING::from(target), &HSTRING::from(args), &dir, SW_SHOWNORMAL);
        if r.0 as usize <= 32 {
            // Yönetici onayından vazgeçmek hata değildir.
            if GetLastError() != ERROR_CANCELLED {
                failed.ring(0);
            }
        } else {
            // DDE veya COM ile açılanların mesajları işlensin.
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

/// Dosyayı klasöründe seçili gösterir.
pub fn reveal(path: &str, failed: Bell) {
    open("explorer.exe", &format!("/select,\"{path}\""), failed);
}

/// Geri Dönüşüm Kutusu'na atar; kalıcı silmez.
pub fn recycle(path: &Path) {
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        ..Default::default()
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 {
        eprintln!("geri dönüşüme atılamadı: {r}");
    }
}

/// `%USERPROFILE%` gibi adları açar.
pub fn expand(s: &str) -> String {
    let from = HSTRING::from(s);
    unsafe {
        let mut out = vec![0u16; ExpandEnvironmentStringsW(&from, None) as usize + 1];
        let n = ExpandEnvironmentStringsW(&from, Some(&mut out)) as usize;
        if n == 0 { s.into() } else { String::from_utf16_lossy(&out[..n - 1]) }
    }
}
