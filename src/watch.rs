//! Ayar klasörünü izler; elle düzenlenen dosya hemen uygulansın diye.

use std::path::Path;
use windows::Win32::Foundation::{HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{INFINITE, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::HSTRING;

/// Değişiklikte pencereye `msg` gönderir. İş parçacığı uyuyarak bekler.
pub fn start(dir: &Path, hwnd: HWND, msg: u32) {
    let dir = HSTRING::from(dir);
    let hwnd = hwnd.0 as isize;
    let _ = std::thread::Builder::new().stack_size(64 * 1024).spawn(move || unsafe {
        let what = FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME;
        let Ok(h) = FindFirstChangeNotificationW(&dir, false, what) else { return };
        while WaitForSingleObject(h, INFINITE) == WAIT_OBJECT_0 {
            let _ = PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(0), LPARAM(0));
            if FindNextChangeNotification(h).is_err() {
                return;
            }
        }
    });
}
