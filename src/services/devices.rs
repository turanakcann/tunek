//! Parlaklık, Wi-Fi ve Bluetooth. Monitörler onlarca milisaniyede yanıt verir,
//! bu yüzden hepsi ayrı iş parçacığında; o da yalnızca sekme açıkken yaşar.

use super::Bell;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::core::{BOOL, Result, w};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioId {
    Wifi,
    Bluetooth,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// `None`: bu bilgisayarda yok.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    /// Parlaklığı değiştirilebilen ekranlar, 0-1.
    pub screens: Vec<f32>,
    /// Komutu kabul edip uygulamayan monitörler (çoğu zaman kendi menüsündeki kip yüzünden).
    pub locked: Vec<bool>,
    /// İlk okuma bitti mi?
    pub ready: bool,
}

pub enum Cmd {
    Brightness(usize, f32),
    Radio(RadioId, bool),
}

pub struct Devices {
    commands: Sender<Cmd>,
    state: Arc<Mutex<State>>,
}

impl Devices {
    pub fn start(bell: Bell) -> Self {
        let (commands, inbox) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        let _ = std::thread::Builder::new().name("aygitlar".into()).stack_size(256 * 1024).spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            work(&inbox, &shared, bell);
        });
        Self { commands, state }
    }

    pub fn send(&self, c: Cmd) {
        let _ = self.commands.send(c);
    }

    /// Çubuk hemen yerine otursun diye değer yanıt beklemeden yazılır.
    pub fn set_brightness(&self, i: usize, v: f32) {
        if let Ok(mut s) = self.state.lock()
            && let Some(old) = s.screens.get_mut(i)
        {
            *old = v;
        }
        self.send(Cmd::Brightness(i, v));
    }

    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

/// Çubuk bu kadar durunca monitörün gerçek değeri okunur.
const SETTLE: Duration = Duration::from_millis(500);

fn refused(want: f32, now: f32) -> bool {
    (want - now).abs() > 0.03
}

/// Gönderen bırakılınca biter.
fn work(inbox: &Receiver<Cmd>, out: &Mutex<State>, bell: Bell) {
    let publish = |s: &State| {
        if let Ok(mut o) = out.lock() {
            *o = s.clone();
        }
        bell.ring(0);
    };
    let mut s = State::default();
    let radios = radios().unwrap_or_default();
    read_radios(&radios, &mut s);
    let screens = screens();
    s.screens = screens.iter().filter_map(Screen::get).collect();
    s.locked = vec![false; s.screens.len()];
    s.ready = true;
    publish(&s);
    // Son istenen değerler; çubuk durulunca gerçekten uygulandı mı diye bakılır.
    let mut asked: Vec<Option<f32>> = vec![None; screens.len()];
    loop {
        let first = if asked.iter().any(Option::is_some) {
            match inbox.recv_timeout(SETTLE) {
                Err(RecvTimeoutError::Timeout) => {
                    for (i, want) in asked.iter_mut().enumerate() {
                        if let (Some(want), Some(now)) = (want.take(), screens[i].get()) {
                            s.locked[i] = refused(want, now);
                            s.screens[i] = now;
                        }
                    }
                    publish(&s);
                    continue;
                }
                other => other.ok(),
            }
        } else {
            inbox.recv().ok()
        };
        let Some(first) = first else { return };
        // Sürüklerken yalnızca son istenen değer monitöre gider.
        let mut wanted: Vec<Option<f32>> = vec![None; screens.len()];
        let mut cmd = Some(first);
        while let Some(c) = cmd {
            match c {
                Cmd::Brightness(i, v) => {
                    if let Some(w) = wanted.get_mut(i) {
                        *w = Some(v);
                    }
                }
                Cmd::Radio(id, on) => {
                    switch(&radios, id, on);
                    read_radios(&radios, &mut s);
                    publish(&s);
                }
            }
            cmd = inbox.try_recv().ok();
        }
        for (i, v) in wanted.into_iter().enumerate() {
            if let Some(v) = v {
                screens[i].set(v);
                s.screens[i] = v;
                asked[i] = Some(v);
            }
        }
    }
}

pub fn radios() -> Result<Vec<Radio>> {
    let _ = Radio::RequestAccessAsync()?.join();
    Ok(Radio::GetRadiosAsync()?.join()?.into_iter().collect())
}

fn kind(id: RadioId) -> RadioKind {
    match id {
        RadioId::Wifi => RadioKind::WiFi,
        RadioId::Bluetooth => RadioKind::Bluetooth,
    }
}

fn read_radios(all: &[Radio], s: &mut State) {
    s.wifi = is_on(all, RadioId::Wifi);
    s.bluetooth = is_on(all, RadioId::Bluetooth);
}

/// `None`: bu bilgisayarda yok.
pub fn is_on(all: &[Radio], id: RadioId) -> Option<bool> {
    let mut mine = all.iter().filter(|r| r.Kind() == Ok(kind(id))).peekable();
    mine.peek()?;
    Some(mine.any(|r| r.State() == Ok(RadioState::On)))
}

pub fn switch(all: &[Radio], id: RadioId, on: bool) {
    let to = if on { RadioState::On } else { RadioState::Off };
    for r in all.iter().filter(|r| r.Kind() == Ok(kind(id))) {
        if let Ok(op) = r.SetStateAsync(to) {
            let _ = op.join();
        }
    }
}

/// Parlaklığı değiştirilebilen bir ekran.
enum Screen {
    /// Kablodan (DDC/CI) konuşan monitör ve parlaklık sınırları.
    Monitor(HANDLE, u32, u32),
    /// Dizüstünün kendi ekranı.
    Panel(HANDLE),
}

impl Screen {
    fn get(&self) -> Option<f32> {
        match self {
            Self::Monitor(m, min, max) => {
                let (mut a, mut now, mut b) = (0, 0, 0);
                let ok = unsafe { GetMonitorBrightness(*m, &mut a, &mut now, &mut b) };
                // Bazen ilk soru yanıtsız kalır; satır kaybolmasın diye orta değer gösterilir.
                Some(if ok != 0 { share(now, *min, *max) } else { 0.5 })
            }
            Self::Panel(h) => panel_level(*h),
        }
    }

    fn set(&self, v: f32) {
        unsafe {
            match self {
                Self::Monitor(m, min, max) => {
                    SetMonitorBrightness(*m, min + ((max - min) as f32 * v).round() as u32);
                }
                Self::Panel(h) => {
                    let level = (v * 100.0).round() as u8;
                    // 3: hem prizde hem pilde.
                    let b = [3u8, level, level];
                    let _ = DeviceIoControl(*h, IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS, Some(b.as_ptr().cast()), 3, None, 0, None, None);
                }
            }
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        unsafe {
            let _ = match self {
                Self::Monitor(m, ..) => DestroyPhysicalMonitor(*m),
                Self::Panel(h) => CloseHandle(*h),
            };
        }
    }
}

fn share(now: u32, min: u32, max: u32) -> f32 {
    if max <= min { 0.0 } else { (now.clamp(min, max) - min) as f32 / (max - min) as f32 }
}

fn screens() -> Vec<Screen> {
    let mut out: Vec<Screen> = Vec::new();
    unsafe {
        let mut all: Vec<HMONITOR> = Vec::new();
        let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&raw mut all as isize));
        for m in all {
            let mut n = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n).is_err() {
                continue;
            }
            let mut physical = vec![PHYSICAL_MONITOR::default(); n as usize];
            if GetPhysicalMonitorsFromHMONITOR(m, &mut physical).is_err() {
                continue;
            }
            for p in physical {
                let (mut min, mut now, mut max) = (0, 0, 0);
                let h = p.hPhysicalMonitor;
                if GetMonitorBrightness(h, &mut min, &mut now, &mut max) != 0 && max > min {
                    out.push(Screen::Monitor(h, min, max));
                } else {
                    let _ = DestroyPhysicalMonitor(h);
                }
            }
        }
    }
    if let Some(h) = open_panel() {
        out.insert(0, Screen::Panel(h));
    }
    out
}

unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, p: LPARAM) -> BOOL {
    unsafe { (*(p.0 as *mut Vec<HMONITOR>)).push(m) };
    true.into()
}

/// Dizüstü ekranı; masaüstü bilgisayarda yoktur.
fn open_panel() -> Option<HANDLE> {
    unsafe {
        let access = (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0;
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let h = CreateFileW(w!(r"\\.\LCD"), access, share, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
        if panel_level(h).is_none() {
            let _ = CloseHandle(h);
            return None;
        }
        Some(h)
    }
}

fn panel_level(h: HANDLE) -> Option<f32> {
    let mut b = [0u8; 3];
    let mut n = 0;
    unsafe {
        DeviceIoControl(h, IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS, None, 0, Some(b.as_mut_ptr().cast()), 3, Some(&mut n), None).ok()?;
    }
    // 2: pil değeri geçerli, 1: priz değeri geçerli.
    (n == 3).then(|| f32::from(if b[0] == 2 { b[2] } else { b[1] }.min(100)) / 100.0)
}

/// Dizüstü ekranı var mı? Parlaklık tuşlarının bildirimi buna bağlı.
pub fn has_panel() -> bool {
    open_panel().map(|h| unsafe { CloseHandle(h) }).is_some()
}

#[cfg(test)]
mod tests {
    use super::{refused, screens, share};

    #[test]
    fn parlaklik_monitorun_sinirlarina_oranlanir() {
        assert_eq!(share(50, 0, 100), 0.5);
        assert_eq!(share(30, 20, 40), 0.5);
        assert_eq!(share(5, 20, 40), 0.0);
        assert_eq!(share(5, 7, 7), 0.0);
    }

    #[test]
    fn uygulanmayan_parlaklik_anlasilir() {
        assert!(refused(0.43, 0.48));
        assert!(!refused(0.434, 0.43));
    }

    /// Gerçek ekranı kısaca değiştirip geri alır: `cargo test ekranlar -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_ekranlar_yanit_verir() {
        for s in screens() {
            let old = s.get().unwrap();
            let new = if old > 0.5 { old - 0.05 } else { old + 0.05 };
            s.set(new);
            std::thread::sleep(super::SETTLE);
            let read = s.get().unwrap();
            s.set(old);
            std::thread::sleep(super::SETTLE);
            println!("ekran {old:.2} -> istenen {new:.2}, okunan {read:.2}, geri {:.2}, kilitli: {}", s.get().unwrap(), refused(new, read));
        }
    }
}
