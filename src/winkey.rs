//! Windows tuşu tek başına basılınca Başlat yerine dock araması açılsın.
//!
//! Tuşu yalnızca klavye kancası ayırt edebilir. Kanca kendi iş parçacığındadır:
//! arayüz çizerken klavye gecikmez. Hiçbir tuş saklanmaz veya iletilmez;
//! yalnızca "Windows tuşuna basılıyken başka tuşa basıldı mı" bilgisi tutulur
//! ve Caps Lock'un bırakıldığı haber verilir.
//!
//! Tuş bırakılınca yerine "Win + boş bir tuş" gönderilir. Bu, Windows'a kayıtlı
//! bir kısayoldur: Başlat açılmaz ve kısayolu alan pencere öne geçebilir.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Hiçbir klavyede olmayan tuş. 0xE8 değil: onu AutoHotkey kullanıyor.
const BLANK: VIRTUAL_KEY = VIRTUAL_KEY(0x97);
/// Kısayol olarak kayıtlı olmayan ikinci boş tuş. Kısayol tuşu Windows'ta
/// "başka tuşa basıldı" sayılmaz; Başlat'ı ancak bu engeller.
const MASK: VIRTUAL_KEY = VIRTUAL_KEY(0x98);
/// Kendi gönderdiğimiz tuşların işareti.
const OURS: usize = 0x5475_6E65;

/// Dock şu an aramayı açabilir mi? Değilse (oyun, tam ekran) Başlat açılır.
static READY: AtomicBool = AtomicBool::new(false);

thread_local! {
    static TAP: Cell<Tap> = const { Cell::new(Tap { down: None, alone: false }) };
    /// Caps Lock haberinin gideceği pencere ve mesaj.
    static CAPS: Cell<(isize, u32)> = const { Cell::new((0, 0)) };
}

pub fn set_ready(on: bool) {
    READY.store(on, Ordering::Relaxed);
}

/// Windows tuşunun basılıp bırakılması.
#[derive(Clone, Copy, Debug, Default)]
struct Tap {
    down: Option<u16>,
    alone: bool,
}

impl Tap {
    /// `held`: tuş bu olaydan önce de basılıydı. `mods`: Ctrl, Alt veya Shift
    /// basılı. `true`: Windows tuşu tek başına basılıp bırakıldı.
    fn key(&mut self, vk: u16, up: bool, held: bool, mods: bool) -> bool {
        let win = vk == VK_LWIN.0 || vk == VK_RWIN.0;
        match (win, up) {
            (true, false) => {
                // Win+L'den sonra bırakma hiç gelmez; `held` eskisini yenisinden ayırır.
                if self.down.is_none() || !held {
                    let other = self.down.is_some_and(|d| d != vk);
                    *self = Self { down: Some(vk), alone: !mods && !other };
                }
                false
            }
            (true, true) => {
                let mine = self.down == Some(vk);
                if mine {
                    self.down = None;
                }
                mine && self.alone
            }
            // Takılı kalmış bir tuşun yinelenmesi kısayol değildir.
            (false, false) if !held => {
                self.alone = false;
                false
            }
            _ => false,
        }
    }
}

pub struct WinKey {
    thread: u32,
    hwnd: HWND,
    id: i32,
}

impl WinKey {
    /// Tek başına basılınca `hwnd`'ye bu kimlikle `WM_HOTKEY`, Caps Lock
    /// bırakılınca `caps_msg` gelir.
    pub fn start(hwnd: HWND, id: i32, caps_msg: u32) -> Option<Self> {
        unsafe { RegisterHotKey(Some(hwnd), id, MOD_WIN | MOD_NOREPEAT, BLANK.0.into()).ok()? };
        let (tx, rx) = channel();
        let bell = hwnd.0 as isize;
        let _ = std::thread::Builder::new().name("windows-tusu".into()).stack_size(128 * 1024).spawn(move || unsafe {
            CAPS.set((bell, caps_msg));
            let me = GetModuleHandleW(None).ok().map(Into::into);
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), me, 0);
            let _ = tx.send(hook.is_ok().then(|| GetCurrentThreadId()));
            let Ok(hook) = hook else { return };
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {}
            let _ = UnhookWindowsHookEx(hook);
        });
        match rx.recv().ok().flatten() {
            Some(thread) => Some(Self { thread, hwnd, id }),
            None => {
                crate::hotkey::unregister(hwnd, id);
                None
            }
        }
    }
}

impl Drop for WinKey {
    fn drop(&mut self) {
        set_ready(false);
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        crate::hotkey::unregister(self.hwnd, self.id);
    }
}

fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0.into()) < 0 }
}

fn stroke(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: OURS } },
    }
}

/// Win+Tab: görev görünümünü açmanın çalışan tek genel yolu.
pub fn task_view() {
    let keys = [
        stroke(VK_LWIN, KEYEVENTF_EXTENDEDKEY),
        stroke(VK_TAB, KEYBD_EVENT_FLAGS(0)),
        stroke(VK_TAB, KEYEVENTF_KEYUP),
        stroke(VK_LWIN, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY),
    ];
    unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
}

unsafe extern "system" fn on_key(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        if k.dwExtraInfo != OURS {
            let vk = VIRTUAL_KEY(k.vkCode as u16);
            let up = matches!(wp.0 as u32, WM_KEYUP | WM_SYSKEYUP);
            if vk == VK_CAPITAL && up {
                let (hwnd, msg) = CAPS.get();
                unsafe {
                    let _ = PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(0), LPARAM(0));
                }
            }
            let mut tap = TAP.get();
            let alone = tap.key(vk.0, up, held(vk), held(VK_CONTROL) || held(VK_MENU) || held(VK_SHIFT));
            TAP.set(tap);
            if alone && READY.load(Ordering::Relaxed) {
                // Sıra önemli: boş tuşlar, Windows tuşu daha basılıyken gelmeli.
                let keys = [
                    stroke(MASK, KEYBD_EVENT_FLAGS(0)),
                    stroke(MASK, KEYEVENTF_KEYUP),
                    stroke(BLANK, KEYBD_EVENT_FLAGS(0)),
                    stroke(BLANK, KEYEVENTF_KEYUP),
                    stroke(vk, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY),
                ];
                // Hepsi gitmediyse asıl bırakma geçsin; tuş takılı kalmasın.
                if unsafe { SendInput(&keys, size_of::<INPUT>() as i32) } == keys.len() as u32 {
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: u16 = VK_LWIN.0;
    const E: u16 = VK_E.0;

    #[test]
    fn tek_basina_basilinca_acar() {
        let mut t = Tap::default();
        assert!(!t.key(WIN, false, false, false));
        // Basılı tutunca Windows aynı tuşu yineler.
        assert!(!t.key(WIN, false, true, false));
        assert!(t.key(WIN, true, true, false));
        assert!(!t.key(WIN, true, false, false));
    }

    #[test]
    fn kisayollar_bozulmaz() {
        let mut t = Tap::default();
        t.key(WIN, false, false, false);
        t.key(E, false, false, false);
        t.key(E, true, true, false);
        assert!(!t.key(WIN, true, true, false));
        // Ctrl+Win veya Shift+Win de tek başına değildir.
        t.key(WIN, false, false, true);
        assert!(!t.key(WIN, true, true, true));
    }

    #[test]
    fn takili_tus_engellemez() {
        let mut t = Tap::default();
        t.key(WIN, false, false, false);
        t.key(VK_SPACE.0, false, true, false);
        assert!(t.key(WIN, true, true, false));
    }

    #[test]
    fn kilit_ekranindan_sonra_ilk_basis_calisir() {
        let mut t = Tap::default();
        t.key(WIN, false, false, false);
        t.key(VK_L.0, false, false, false);
        // Bırakma kilit ekranında kaldı.
        t.key(WIN, false, false, false);
        assert!(t.key(WIN, true, true, false));
    }
}
