//! Wi-Fi ağları, Bluetooth aygıtları ve etkin nokta. Yalnızca panel açıkken
//! yaşar. Wi-Fi parolası Windows'a verilir; Tünek saklamaz.

use super::Bell;
use super::devices::{self, RadioId};
use crate::dock::status::{self, Net};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Networking::Connectivity::NetworkInformation;
use windows::Networking::NetworkOperators::{NetworkOperatorTetheringManager as Tethering, TetheringCapability, TetheringOperationalState as Sharing};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::core::{GUID, HSTRING, PCWSTR, Result};

/// Ağın istediği güvenlik.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lock {
    #[default]
    Open,
    /// Windows'un profil dilindeki adları.
    Password(&'static str, &'static str),
    /// Kurumsal veya eski: Windows'un kendi penceresi gerekir.
    Other,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wifi {
    pub name: String,
    ssid: Vec<u8>,
    /// Kayıtlı profil; boşsa ağ ilk kez görülüyor.
    pub profile: String,
    /// 0-100.
    pub signal: u32,
    pub lock: Lock,
    pub connected: bool,
}

impl Wifi {
    #[cfg(test)]
    pub fn sample(name: &str, signal: u32, connected: bool, known: bool) -> Self {
        let profile = if known { name.into() } else { String::new() };
        Self { name: name.into(), ssid: name.into(), profile, signal, lock: Lock::Password("WPA2PSK", "AES"), connected }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gadget {
    pub name: String,
    pub connected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Ağ listesi verilmedi (Windows 11'de konum izni ister).
    Hidden,
    /// Bağlanılamadı; parola yanlış veya ağ uzak.
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// İlk okuma bitti mi?
    pub ready: bool,
    pub wired: bool,
    /// `None`: bu bilgisayarda yok.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub hotspot: Option<bool>,
    pub nets: Vec<Wifi>,
    pub gadgets: Vec<Gadget>,
    /// Bağlanılmakta olan ağ.
    pub joining: Option<String>,
    pub trouble: Option<Trouble>,
}

pub enum Cmd {
    Radio(RadioId, bool),
    Hotspot(bool),
    /// Parola yalnızca ilk bağlanışta gerekir.
    Join(Wifi, String),
    Leave,
}

pub struct Links {
    commands: Sender<Cmd>,
    state: Arc<Mutex<State>>,
}

impl Links {
    pub fn start(bell: Bell) -> Self {
        let (commands, inbox) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let out = state.clone();
        let _ = std::thread::Builder::new().name("baglantilar".into()).stack_size(512 * 1024).spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            work(&inbox, &out, bell);
        });
        Self { commands, state }
    }

    pub fn send(&self, c: Cmd) {
        let _ = self.commands.send(c);
    }

    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

const LOOK: Duration = Duration::from_millis(1500);
/// Yeni ağ taraması ve Bluetooth listesi daha seyrek: pil ve bağlantı yorulmasın.
const SCAN: Duration = Duration::from_secs(12);
const JOIN: Duration = Duration::from_secs(14);

struct Try {
    name: String,
    since: Instant,
    /// Bu denemede yazılan profil; olmazsa silinir ki yanlış parola kalmasın.
    made: bool,
}

/// Gönderen bırakılınca biter.
fn work(inbox: &Receiver<Cmd>, out: &Mutex<State>, bell: Bell) {
    let radios = devices::radios().unwrap_or_default();
    let wlan = Wlan::open();
    let mut s = State::default();
    let mut scanned: Option<Instant> = None;
    let mut attempt: Option<Try> = None;
    loop {
        (s.wifi, s.bluetooth) = (devices::is_on(&radios, RadioId::Wifi), devices::is_on(&radios, RadioId::Bluetooth));
        s.wired = status::read() == Net::Wired;
        s.hotspot = hotspot();
        let due = scanned.is_none_or(|t| t.elapsed() > SCAN);
        match wlan.as_ref().filter(|_| s.wifi != Some(false)) {
            Some(w) => {
                // Uçak kipinde veya bozuk sürücüde radyo görünmeyebilir ama ağ kartı vardır.
                s.wifi = s.wifi.or(Some(true));
                if due {
                    w.scan();
                }
                let l = w.list();
                if l.as_ref().is_err_and(|e| *e == ERROR_ACCESS_DENIED.0) {
                    s.trouble = Some(Trouble::Hidden);
                } else if s.trouble == Some(Trouble::Hidden) {
                    s.trouble = None;
                }
                s.nets = l.unwrap_or_default();
            }
            None => s.nets.clear(),
        }
        if due && s.bluetooth == Some(true) {
            s.gadgets = gadgets();
        } else if s.bluetooth != Some(true) {
            s.gadgets.clear();
        }
        if due {
            scanned = Some(Instant::now());
        }
        if let Some(a) = &attempt {
            if s.nets.iter().any(|n| n.connected && n.name == a.name) {
                attempt = None;
            } else if a.since.elapsed() > JOIN {
                s.trouble = Some(Trouble::Failed);
                if let Some(w) = wlan.as_ref().filter(|_| a.made) {
                    w.forget(&a.name);
                }
                attempt = None;
            }
        }
        s.joining = attempt.as_ref().map(|a| a.name.clone());
        s.ready = true;
        if out.lock().is_ok_and(|mut o| std::mem::replace(&mut *o, s.clone()) != s) {
            bell.ring(0);
        }
        match inbox.recv_timeout(LOOK) {
            Ok(Cmd::Radio(id, on)) => {
                devices::switch(&radios, id, on);
                scanned = None;
            }
            Ok(Cmd::Hotspot(on)) => share(on),
            Ok(Cmd::Leave) => {
                if let Some(w) = &wlan {
                    w.leave();
                }
            }
            Ok(Cmd::Join(n, password)) => {
                s.trouble = None;
                match wlan.as_ref().map(|w| w.join(&n, &password)) {
                    Some(Ok(made)) => attempt = Some(Try { name: n.name, since: Instant::now(), made }),
                    _ => s.trouble = Some(Trouble::Failed),
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn tethering() -> Result<Tethering> {
    Tethering::CreateFromConnectionProfile(&NetworkInformation::GetInternetConnectionProfile()?)
}

fn hotspot() -> Option<bool> {
    let p = NetworkInformation::GetInternetConnectionProfile().ok()?;
    if Tethering::GetTetheringCapabilityFromConnectionProfile(&p).ok()? != TetheringCapability::Enabled {
        return None;
    }
    Some(matches!(tethering().ok()?.TetheringOperationalState().ok()?, Sharing::On | Sharing::InTransition))
}

fn share(on: bool) {
    let _ = tethering().and_then(|t| if on { t.StartTetheringAsync() } else { t.StopTetheringAsync() }).and_then(|o| o.join());
}

/// Eşleştirilmiş aygıtlar; bağlı olanlar önce.
fn gadgets() -> Vec<Gadget> {
    let list = |q: Result<HSTRING>| -> Vec<(String, String)> {
        let all = q.and_then(|q| DeviceInformation::FindAllAsyncAqsFilter(&q)).and_then(|o| o.join());
        all.into_iter().flatten().filter_map(|d| Some((d.Id().ok()?.to_string_lossy(), d.Name().ok()?.to_string_lossy()))).collect()
    };
    let on = BluetoothConnectionStatus::Connected;
    let mut connected = list(BluetoothDevice::GetDeviceSelectorFromConnectionStatus(on));
    connected.extend(list(BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(on)));
    let mut all = list(BluetoothDevice::GetDeviceSelectorFromPairingState(true));
    all.extend(list(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)));
    tidy(all.into_iter().map(|(id, name)| Gadget { connected: connected.iter().any(|c| c.0 == id), name }).collect())
}

/// Aynı aygıt hem klasik hem düşük enerjili listede olabilir.
fn tidy(mut l: Vec<Gadget>) -> Vec<Gadget> {
    l.retain(|g| !g.name.is_empty());
    l.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| a.name.cmp(&b.name)));
    let mut seen = Vec::new();
    l.retain(|g| !seen.contains(&g.name) && { seen.push(g.name.clone()); true });
    l
}

/// Bir ağ her erişim noktası ve profil için ayrı gelir; tek satır olur.
fn merge(l: Vec<Wifi>) -> Vec<Wifi> {
    let mut out: Vec<Wifi> = Vec::new();
    for n in l.into_iter().filter(|n| !n.name.trim_matches(['\0', ' ']).is_empty()) {
        match out.iter_mut().find(|o| o.ssid == n.ssid) {
            Some(o) => {
                o.signal = o.signal.max(n.signal);
                o.connected |= n.connected;
                if o.profile.is_empty() {
                    o.profile = n.profile;
                }
            }
            None => out.push(n),
        }
    }
    let rank = |n: &Wifi| (n.connected, !n.profile.is_empty(), n.signal);
    out.sort_by(|a, b| rank(b).cmp(&rank(a)).then_with(|| a.name.cmp(&b.name)));
    out
}

struct Wlan(HANDLE, GUID);

impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe { WlanCloseHandle(self.0, None) };
    }
}

fn check(code: u32) -> std::result::Result<(), u32> {
    if code == 0 { Ok(()) } else { Err(code) }
}

impl Wlan {
    fn open() -> Option<Self> {
        unsafe {
            let (mut version, mut h) = (0, HANDLE::default());
            check(WlanOpenHandle(2, None, &mut version, &mut h)).ok()?;
            let mut me = Self(h, GUID::zeroed());
            let mut l = std::ptr::null_mut();
            check(WlanEnumInterfaces(h, None, &mut l)).ok()?;
            let first = ((*l).dwNumberOfItems > 0).then(|| (*l).InterfaceInfo[0].InterfaceGuid);
            WlanFreeMemory(l.cast());
            me.1 = first?;
            Some(me)
        }
    }

    fn scan(&self) {
        unsafe { WlanScan(self.0, &self.1, None, None, None) };
    }

    fn list(&self) -> std::result::Result<Vec<Wifi>, u32> {
        unsafe {
            let mut l = std::ptr::null_mut();
            check(WlanGetAvailableNetworkList(self.0, &self.1, 0, None, &mut l))?;
            let all = std::slice::from_raw_parts((&raw const (*l).Network).cast::<WLAN_AVAILABLE_NETWORK>(), (*l).dwNumberOfItems as usize);
            let out = all.iter().map(|n| {
                let ssid = n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)].to_vec();
                let end = n.strProfileName.iter().position(|c| *c == 0).unwrap_or(0);
                Wifi {
                    name: String::from_utf8_lossy(&ssid).into_owned(),
                    ssid,
                    profile: String::from_utf16_lossy(&n.strProfileName[..end]),
                    signal: n.wlanSignalQuality,
                    lock: lock(n.bSecurityEnabled.as_bool(), n.dot11DefaultAuthAlgorithm, n.dot11DefaultCipherAlgorithm),
                    connected: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                }
            }).collect();
            WlanFreeMemory(l.cast());
            Ok(merge(out))
        }
    }

    /// Bağlanmayı başlatır; `true`: bunun için profil yazıldı.
    fn join(&self, n: &Wifi, password: &str) -> std::result::Result<bool, u32> {
        let fresh = n.profile.is_empty();
        unsafe {
            if fresh {
                let xml = HSTRING::from(profile(n, password).ok_or(u32::MAX)?);
                let write = |flags| {
                    let mut why = 0;
                    check(WlanSetProfile(self.0, &self.1, flags, &xml, PCWSTR::null(), true, None, &mut why))
                };
                // Ortak profile izin yoksa yalnızca bu kullanıcı için.
                write(0).or_else(|e| if e == ERROR_ACCESS_DENIED.0 { write(WLAN_PROFILE_USER) } else { Err(e) })?;
            }
            let name = HSTRING::from(if fresh { &n.name } else { &n.profile });
            let p = WLAN_CONNECTION_PARAMETERS {
                wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()),
                dot11BssType: dot11_BSS_type_infrastructure, ..Default::default()
            };
            check(WlanConnect(self.0, &self.1, &p, None)).inspect_err(|_| if fresh { self.forget(&n.name) })?;
        }
        Ok(fresh)
    }

    fn leave(&self) {
        unsafe { WlanDisconnect(self.0, &self.1, None) };
    }

    fn forget(&self, name: &str) {
        unsafe { WlanDeleteProfile(self.0, &self.1, &HSTRING::from(name), None) };
    }
}

fn lock(secure: bool, auth: DOT11_AUTH_ALGORITHM, cipher: DOT11_CIPHER_ALGORITHM) -> Lock {
    let c = if cipher == DOT11_CIPHER_ALGO_TKIP { "TKIP" } else { "AES" };
    match auth {
        DOT11_AUTH_ALGO_80211_OPEN if !secure => Lock::Open,
        DOT11_AUTH_ALGO_WPA_PSK => Lock::Password("WPAPSK", c),
        DOT11_AUTH_ALGO_RSNA_PSK => Lock::Password("WPA2PSK", c),
        DOT11_AUTH_ALGO_WPA3_SAE => Lock::Password("WPA3SAE", "AES"),
        _ => Lock::Other,
    }
}

/// Windows'un ağ profili. Parola kurala uymuyorsa `None`.
fn profile(n: &Wifi, password: &str) -> Option<String> {
    let (auth, cipher, key) = match n.lock {
        Lock::Open => ("open", "none", String::new()),
        Lock::Password(a, c) if fits(password) => {
            (a, c, format!("<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", escape(password)))
        }
        _ => return None,
    };
    let hex: String = n.ssid.iter().map(|b| format!("{b:02X}")).collect();
    Some(format!(
        "<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{0}</name>\
         <SSIDConfig><SSID><hex>{hex}</hex><name>{0}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode>\
         <MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{cipher}</encryption><useOneX>false</useOneX></authEncryption>{key}</security></MSM></WLANProfile>",
        escape(&n.name),
    ))
}

/// Wi-Fi parolası 8-63 harftir.
pub fn fits(password: &str) -> bool {
    (8..=63).contains(&password.len()) && password.is_ascii()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ayni_ag_tek_satir_bagli_olan_ustte() {
        let l = merge(vec![
            Wifi::sample("Uzak", 90, false, false), Wifi::sample("Ev", 40, false, false), Wifi::sample("Ev", 70, true, true),
            Wifi::sample("İş", 20, false, true), Wifi::sample("", 99, false, false),
        ]);
        assert_eq!(l.iter().map(|n| (n.name.as_str(), n.signal, n.connected)).collect::<Vec<_>>(), [("Ev", 70, true), ("İş", 20, false), ("Uzak", 90, false)]);
        assert_eq!(l[0].profile, "Ev");
    }

    #[test]
    fn profil_ozel_karakterleri_korur() {
        let n = Wifi::sample("A&B <ev>", 50, false, false);
        let x = profile(&n, "p<w>&\"12345").unwrap();
        assert!(x.contains("<name>A&amp;B &lt;ev&gt;</name>") && x.contains("<keyMaterial>p&lt;w&gt;&amp;&quot;12345</keyMaterial>"));
        assert!(x.contains("<hex>412642203C65763E</hex>") && x.contains("WPA2PSK"));
        assert_eq!(profile(&n, "kısa"), None);
        let open = profile(&Wifi { lock: Lock::Open, ..n.clone() }, "").unwrap();
        assert!(open.contains("<encryption>none</encryption>") && !open.contains("sharedKey"));
        assert_eq!(profile(&Wifi { lock: Lock::Other, ..n }, "12345678"), None);
    }

    #[test]
    fn guvenlik_turu() {
        let l = |s, a| lock(s, a, DOT11_CIPHER_ALGO_CCMP);
        assert_eq!(l(false, DOT11_AUTH_ALGO_80211_OPEN), Lock::Open);
        assert_eq!(l(true, DOT11_AUTH_ALGO_80211_OPEN), Lock::Other);
        assert_eq!(l(true, DOT11_AUTH_ALGO_WPA3_SAE), Lock::Password("WPA3SAE", "AES"));
        assert_eq!(l(true, DOT11_AUTH_ALGO_RSNA), Lock::Other);
    }

    #[test]
    fn iki_listedeki_aygit_bir_kez_gorunur() {
        let g = |n: &str, connected| Gadget { name: n.into(), connected };
        assert_eq!(tidy(vec![g("Fare", false), g("Kulaklık", true), g("Kulaklık", false), g("", true)]), [g("Kulaklık", true), g("Fare", false)]);
    }

    /// Yalnızca okur, bağlantıya dokunmaz: `cargo test gercek_baglanti -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_baglantilar() {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let w = Wlan::open();
        println!("kart {}", w.is_some());
        if let Some(w) = w {
            let l = w.list();
            println!("ağ {:?}, bağlı {:?}, türler {:?}", l.as_ref().map(Vec::len), l.as_ref().map(|l| l.iter().filter(|n| n.connected).count()), l.as_ref().map(|l| l.iter().map(|n| n.lock).collect::<Vec<_>>()));
        }
        let at = Instant::now();
        println!("etkin nokta {:?}, kablolu {}, bluetooth aygıtı {} ({:?})", hotspot(), status::read() == Net::Wired, gadgets().len(), at.elapsed());
    }
}
