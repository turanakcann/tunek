//! Ses panelinin arkası: çıkış ve giriş aygıtları, uygulamaların ses düzeyi.
//! Yalnızca panel açıkken yaşar; o sırada saniyede bir yeniden okur.

use super::Bell;
use crate::dock::apps::{self, Id};
use crate::i18n::t;
use crate::shell::{self, Com, take};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Foundation::{PROPERTYKEY, S_OK};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::{PropVariantToStringAlloc, PropVariantToUInt32};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, Result, interface};

const EVERY: Duration = Duration::from_millis(1000);
/// Windows sistem seslerinin oturumu.
const SYSTEM: &str = "sistem";
const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
const FORM: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), pid: 0 };

/// Hoparlör, kulaklık veya mikrofon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Port {
    pub id: String,
    pub name: String,
    pub form: u32,
    pub on: bool,
}

/// Ses çıkaran bir uygulama.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voice {
    pub key: u64,
    pub name: String,
    pub id: Id,
    pub system: bool,
    pub value: f32,
    pub muted: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub ready: bool,
    pub outs: Vec<Port>,
    pub ins: Vec<Port>,
    pub apps: Vec<Voice>,
    /// Aygıt değiştirilemedi.
    pub refused: bool,
}

pub enum Cmd {
    /// Varsayılan aygıt yap.
    Use(String),
    Level(u64, f32),
    Mute(u64, bool),
}

pub struct Mixer {
    commands: Sender<Cmd>,
    state: Arc<Mutex<State>>,
}

impl Mixer {
    pub fn start(bell: Bell) -> Self {
        let (commands, inbox) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        let _ = std::thread::Builder::new().name("karistirici".into()).stack_size(512 * 1024).spawn(move || {
            let _com = Com::new();
            let _ = work(&inbox, &shared, bell);
        });
        Self { commands, state }
    }

    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Çubuk hemen yerine otursun diye değer yanıt beklemeden yazılır.
    pub fn send(&self, c: Cmd) {
        if let Ok(mut s) = self.state.lock() {
            foresee(&mut s, &c);
        }
        let _ = self.commands.send(c);
    }
}

fn foresee(s: &mut State, c: &Cmd) {
    match c {
        Cmd::Level(k, v) => s.apps.iter_mut().filter(|a| a.key == *k).for_each(|a| (a.value, a.muted) = (*v, a.muted && *v <= 0.0)),
        Cmd::Mute(k, m) => s.apps.iter_mut().filter(|a| a.key == *k).for_each(|a| a.muted = *m),
        Cmd::Use(_) => {}
    }
}

fn key(name: &str) -> u64 {
    let mut h = DefaultHasher::new();
    name.to_lowercase().hash(&mut h);
    h.finish()
}

/// Aynı programın birden çok oturumu tek satırdır (tarayıcı sekmeleri).
/// Ada göre sıralı: çalmaya başlayan satırlar imlecin altında yer değiştirmez.
fn merge(all: Vec<Voice>) -> Vec<Voice> {
    let mut out: Vec<Voice> = Vec::new();
    for v in all {
        match out.iter_mut().find(|o| o.key == v.key) {
            Some(o) => (o.value, o.muted) = (o.value.max(v.value), o.muted && v.muted),
            None => out.push(v),
        }
    }
    out.sort_by_key(|v| (v.system, v.name.to_lowercase()));
    out
}

struct Desk {
    devices: IMMDeviceEnumerator,
    /// Adları bir kez okunur.
    ports: HashMap<String, (String, u32)>,
    names: HashMap<u32, (Id, String)>,
    refused: bool,
}

/// Gönderen bırakılınca biter.
fn work(inbox: &Receiver<Cmd>, out: &Mutex<State>, bell: Bell) -> Result<()> {
    let devices = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
    let mut d = Desk { devices, ports: HashMap::new(), names: HashMap::new(), refused: false };
    loop {
        let s = d.read();
        match inbox.try_recv() {
            // Okurken komut geldi: bu okuma bayat, çubuğu geri sıçratmasın.
            Ok(c) => {
                d.apply(c, inbox);
                continue;
            }
            Err(TryRecvError::Disconnected) => return Ok(()),
            Err(TryRecvError::Empty) => {}
        }
        if out.lock().is_ok_and(|mut o| std::mem::replace(&mut *o, s.clone()) != s) {
            bell.ring(0);
        }
        match inbox.recv_timeout(EVERY) {
            Ok(c) => d.apply(c, inbox),
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

impl Desk {
    /// Komutu ve arkasında biriken komutları uygular.
    fn apply(&mut self, first: Cmd, rest: &Receiver<Cmd>) {
        for c in std::iter::once(first).chain(rest.try_iter()) {
            match c {
                Cmd::Use(id) => self.refused = choose(&id).is_err(),
                Cmd::Level(key, v) => self.each(key, |s| unsafe {
                    s.SetMasterVolume(v.clamp(0.0, 1.0), std::ptr::null())?;
                    // Sesi açmak isteyen, sessizde kalmak istemez.
                    if v > 0.0 { s.SetMute(false, std::ptr::null()) } else { Ok(()) }
                }),
                Cmd::Mute(key, m) => self.each(key, |s| unsafe { s.SetMute(m, std::ptr::null()) }),
            }
        }
    }

    fn each(&mut self, key: u64, f: impl Fn(&ISimpleAudioVolume) -> Result<()>) {
        for (v, s) in self.sessions().unwrap_or_default() {
            if v.key == key {
                let _ = f(&s);
            }
        }
    }

    fn read(&mut self) -> State {
        State {
            ready: true,
            outs: self.list(eRender).unwrap_or_default(),
            ins: self.list(eCapture).unwrap_or_default(),
            apps: merge(self.sessions().unwrap_or_default().into_iter().map(|s| s.0).collect()),
            refused: self.refused,
        }
    }

    fn list(&mut self, flow: EDataFlow) -> Result<Vec<Port>> {
        unsafe {
            let now = self.devices.GetDefaultAudioEndpoint(flow, eConsole).and_then(|d| d.GetId()).map(take).unwrap_or_default();
            let all = self.devices.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
            let mut out = Vec::new();
            for i in 0..all.GetCount()? {
                let d = all.Item(i)?;
                let id = take(d.GetId()?);
                let (name, form) = self.ports.entry(id.clone()).or_insert_with(|| label(&d).unwrap_or_default()).clone();
                out.push(Port { on: id == now, id, name, form });
            }
            Ok(out)
        }
    }

    fn sessions(&mut self) -> Result<Vec<(Voice, ISimpleAudioVolume)>> {
        unsafe {
            let m: IAudioSessionManager2 = self.devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let all = m.GetSessionEnumerator()?;
            let mut out = Vec::new();
            for i in 0..all.GetCount()? {
                let Ok(c) = all.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
                if c.GetState().is_ok_and(|s| s == AudioSessionStateExpired) {
                    continue;
                }
                let system = c.IsSystemSoundsSession() == S_OK;
                let (id, name) = if system {
                    (Id::default(), t("Sistem sesleri", "System sounds").to_string())
                } else {
                    let pid = c.GetProcessId().unwrap_or(0);
                    self.names.entry(pid).or_insert_with(|| {
                        let id = apps::process(pid);
                        let name = shell::describe(&id.target());
                        (id, name)
                    }).clone()
                };
                if !system && name.is_empty() {
                    continue;
                }
                let v: ISimpleAudioVolume = c.cast()?;
                let key = key(if system { SYSTEM } else if id.aumid.is_empty() { &id.exe } else { &id.aumid });
                out.push((Voice { key, name, id, system, value: v.GetMasterVolume()?, muted: v.GetMute()?.as_bool() }, v));
            }
            Ok(out)
        }
    }
}

fn label(d: &IMMDevice) -> Result<(String, u32)> {
    unsafe {
        let s = d.OpenPropertyStore(STGM_READ)?;
        let form = s.GetValue(&FORM).and_then(|v| PropVariantToUInt32(&v)).unwrap_or(0);
        Ok((take(PropVariantToStringAlloc(&s.GetValue(&FRIENDLY_NAME)?)?), form))
    }
}

/// Varsayılan aygıtı değiştirmenin belgeli yolu yok; Windows'un kendi ses
/// penceresi de bunu kullanır. Windows 7'den beri aynı.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn a0(&self) -> HRESULT;
    fn a1(&self) -> HRESULT;
    fn a2(&self) -> HRESULT;
    fn a3(&self) -> HRESULT;
    fn a4(&self) -> HRESULT;
    fn a5(&self) -> HRESULT;
    fn a6(&self) -> HRESULT;
    fn a7(&self) -> HRESULT;
    fn a8(&self) -> HRESULT;
    fn a9(&self) -> HRESULT;
    fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

fn choose(id: &str) -> Result<()> {
    unsafe {
        let p: IPolicyConfig = CoCreateInstance(&POLICY, None, CLSCTX_ALL)?;
        let id = HSTRING::from(id);
        for role in [eConsole, eMultimedia, eCommunications] {
            p.set_default_endpoint(PCWSTR(id.as_ptr()), role).ok()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(name: &str, value: f32, muted: bool) -> Voice {
        Voice { key: key(name), name: name.into(), value, muted, ..Voice::default() }
    }

    #[test]
    fn ayni_programin_oturumlari_tek_satir() {
        let system = Voice { system: true, ..voice("Aaa", 1.0, false) };
        let m = merge(vec![system, voice("Zil", 0.5, false), voice("firefox", 0.2, true), voice("Firefox", 0.6, false)]);
        assert_eq!(m.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["firefox", "Zil", "Aaa"]);
        assert_eq!((m[0].value, m[0].muted), (0.6, false));
    }

    #[test]
    fn cubuk_yanit_beklemeden_oturur() {
        let mut s = State { apps: vec![voice("a", 0.5, true)], ..State::default() };
        foresee(&mut s, &Cmd::Level(key("A"), 0.8));
        assert_eq!((s.apps[0].value, s.apps[0].muted), (0.8, false));
        foresee(&mut s, &Cmd::Mute(key("a"), true));
        assert!(s.apps[0].muted);
    }

    /// Var olan ayarlar yeniden yazılır; bilgisayarda bir şey değişmez.
    #[test]
    #[ignore = "gerçek ses aygıtlarını okur"]
    fn gercek_karistirici() {
        let _com = Com::new();
        let at = std::time::Instant::now();
        let devices = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap() };
        let mut d = Desk { devices, ports: HashMap::new(), names: HashMap::new(), refused: false };
        let s = d.read();
        println!("ilk {:?}\nçıkış {:?}\ngiriş {:?}\nuygulama {:?}", at.elapsed(), s.outs, s.ins, s.apps);
        let at = std::time::Instant::now();
        assert_eq!(d.read(), s);
        println!("ikinci {:?}", at.elapsed());
        let now = s.outs.iter().find(|p| p.on).unwrap();
        choose(&now.id).unwrap();
        assert!(choose("olmayan").is_err());
        assert_eq!(d.read().outs, s.outs);
    }
}
