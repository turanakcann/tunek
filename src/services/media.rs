//! Windows'un ortam denetimlerinden çalan parça. Kendi iş parçacığında durur
//! ve olay gelene kadar uyur.

use super::Bell;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IStream};
use windows::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GetTickCount64};
use windows::Win32::System::WinRT::{CreateStreamOverRandomAccessStream, RO_INIT_MULTITHREADED, RoInitialize};
use windows::core::Result;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// Çalan programların listesi değişti.
    Sessions,
    /// Parça veya kapak değişti.
    Song,
    /// Yalnızca durum veya zaman değişti.
    Time,
    Toggle,
    Next,
    Previous,
    /// Yeni yer, milisaniye.
    Seek(i64),
    /// Sıradaki programa geç.
    Cycle,
}

/// Çözülmüş kapak: önceden çarpılmış BGRA.
#[derive(Debug)]
pub struct Cover {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Cover>>,
    pub playing: bool,
    pub length_ms: i64,
    pub can_seek: bool,
    pub can_next: bool,
    pub can_previous: bool,
    /// Bu programla birlikte kaç program var.
    pub players: usize,
    position_ms: i64,
    /// `position_ms`'in doğru olduğu an (GetTickCount64).
    since: i64,
    /// Programın son bildirdiği zaman ve anı; aynısı gelirse kendi saatimiz sürer.
    told: (i64, i64),
}

impl Track {
    pub fn position_ms(&self, now: u64) -> i64 {
        let gone = if self.playing { (now as i64 - self.since).max(0) } else { 0 };
        let p = (self.position_ms + gone).max(0);
        if self.length_ms > 0 { p.min(self.length_ms) } else { p }
    }

    pub fn jump(&mut self, ms: i64, now: u64) {
        (self.position_ms, self.since) = (ms, now as i64);
    }

    /// Yeni okunan durumu işler. Program ileri sardıktan veya durduktan sonra bir
    /// süre eski zamanı bildirebilir; o zaman çubuk geri sıçramaz.
    fn hear(&mut self, playing: bool, told: (i64, i64), age: i64, now: u64) {
        if told == self.told {
            self.jump(self.position_ms(now), now);
        } else {
            (self.position_ms, self.since) = (told.0, now as i64 - age);
            self.told = told;
        }
        self.playing = playing;
    }

    /// Kapalı adada görünenler aynı mı?
    pub fn same_face(&self, o: &Self) -> bool {
        let covers = match (&self.cover, &o.cover) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        covers && self.title == o.title && self.playing == o.playing
    }

    #[cfg(test)]
    pub fn sample(cover: Option<Arc<Cover>>) -> Self {
        Self {
            app: "Spotify".into(), title: "Uzun ince bir yoldayım, gidiyorum gündüz gece".into(),
            artist: "Örnek Sanatçı".into(), cover, playing: false, length_ms: 214_000, can_seek: true,
            can_next: true, can_previous: true, players: 2, position_ms: 83_000, since: 0, told: (0, 0),
        }
    }
}

pub struct Media {
    commands: Sender<Cmd>,
    track: Arc<Mutex<Option<Track>>>,
}

impl Media {
    pub fn start(bell: Bell) -> Self {
        let (commands, inbox) = channel();
        let track = Arc::new(Mutex::new(None));
        let (tx, shared) = (commands.clone(), track.clone());
        let _ = std::thread::Builder::new().name("ortam".into()).stack_size(256 * 1024).spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            if let Err(e) = work(&tx, &inbox, &shared, bell) {
                eprintln!("ortam denetimi: {e}");
            }
        });
        Self { commands, track }
    }

    pub fn send(&self, c: Cmd) {
        let _ = self.commands.send(c);
    }

    pub fn track(&self) -> Option<Track> {
        self.track.lock().ok()?.clone()
    }
}

/// Programın kimliği ve aynı kimliklilerin kaçıncısı; bir program iki kopya açık olabilir.
type Key = (String, usize);

/// Kullanıcının dokunduğu program. Onu duraklatınca Windows zaten çalan bir
/// başkasını öne alır; ada yine de dokunulanda kalır. Yeni bir şey başlarsa bırakılır.
#[derive(Clone, Debug)]
struct Pin {
    key: Key,
    /// Dokunulduğunda çalmakta olan ötekiler.
    others: Vec<Key>,
}

impl Pin {
    /// Şimdi çalanlara ve Windows'un seçtiğine bakınca bu programda kalınmalı mı?
    fn holds(&self, all: &[Key], playing: &[Key], current: Option<&Key>) -> bool {
        all.contains(&self.key)
            && (playing.contains(&self.key)
                || current.is_none_or(|c| *c == self.key || self.others.contains(c) || !playing.contains(c)))
    }
}

/// Dinlenen program ve olay kayıtları.
struct Heard {
    key: Key,
    session: Session,
    tokens: (i64, i64, i64),
}

impl Drop for Heard {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens.0);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens.1);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens.2);
    }
}

fn hear(key: Key, session: Session, tx: &Sender<Cmd>) -> Result<Heard> {
    let (a, b, c) = (tx.clone(), tx.clone(), tx.clone());
    let tokens = (
        session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = a.send(Cmd::Song);
            Ok(())
        }))?,
        session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            let _ = b.send(Cmd::Time);
            Ok(())
        }))?,
        session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = c.send(Cmd::Time);
            Ok(())
        }))?,
    );
    Ok(Heard { key, session, tokens })
}

fn work(tx: &Sender<Cmd>, inbox: &Receiver<Cmd>, out: &Mutex<Option<Track>>, bell: Bell) -> Result<()> {
    let manager = Manager::RequestAsync()?.join()?;
    let (a, b) = (tx.clone(), tx.clone());
    manager.SessionsChanged(&TypedEventHandler::new(move |_, _| {
        let _ = a.send(Cmd::Sessions);
        Ok(())
    }))?;
    manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        let _ = b.send(Cmd::Sessions);
        Ok(())
    }))?;
    let mut heard: Option<Heard> = None;
    // Yoksa Windows'un seçtiği program izlenir.
    let mut pin: Option<Pin> = None;
    let mut track = Track::default();
    let mut next = Cmd::Sessions;
    loop {
        // Arka arkaya gelen bildirimler tek okumada birleşir.
        let (mut sessions, mut song) = (false, false);
        let mut cmd = Some(next);
        while let Some(c) = cmd {
            match c {
                Cmd::Sessions => sessions = true,
                Cmd::Song => song = true,
                Cmd::Time => {}
                Cmd::Cycle => {
                    let (all, playing) = census(&manager);
                    pin = after(&all, heard.as_ref().map(|h| &h.key)).map(|key| Pin { key, others: playing });
                    sessions = true;
                }
                _ => {
                    if let Some(h) = &heard {
                        pin = Some(Pin { key: h.key.clone(), others: census(&manager).1 });
                    }
                    if let Some(h) = &heard
                        && order(&h.session, c) == Ok(true)
                        && let Cmd::Seek(ms) = c
                    {
                        track.jump(ms, unsafe { GetTickCount64() });
                    }
                }
            }
            cmd = inbox.try_recv().ok();
        }
        if sessions {
            let list = manager.GetSessions()?;
            let (all, playing) = census(&manager);
            let current = manager.GetCurrentSession().ok().and_then(|s| {
                // Aynı programın kopyaları arasında çalan öndedir.
                let name = id(&s);
                let same = |k: &&Key| k.0 == name;
                playing.iter().find(same).or_else(|| all.iter().find(same)).cloned()
            });
            pin = pin.filter(|p| p.holds(&all, &playing, current.as_ref()));
            let key = pin.as_ref().map(|p| p.key.clone()).or(current);
            heard = key.and_then(|k| {
                let i = all.iter().position(|a| *a == k)?;
                hear(k, list.GetAt(i as u32).ok()?, tx).ok()
            });
            song = true;
        }
        let new = heard.as_ref().and_then(|h| {
            if song {
                read_song(&h.session, &mut track).ok()?;
                track.players = census(&manager).0.len();
            }
            read_time(&h.session, &mut track).ok()?;
            Some(track.clone())
        });
        if let Ok(mut o) = out.lock() {
            *o = new;
        }
        bell.ring(0);
        match inbox.recv() {
            Ok(c) => next = c,
            Err(_) => return Ok(()),
        }
    }
}

fn id(s: &Session) -> String {
    s.SourceAppUserModelId().map(|h| h.to_string_lossy()).unwrap_or_default()
}

/// Bütün programlar ve içlerinden çalanlar.
fn census(m: &Manager) -> (Vec<Key>, Vec<Key>) {
    let list: Vec<Session> = m.GetSessions().map(|l| l.into_iter().collect()).unwrap_or_default();
    let all = keys(&list.iter().map(id).collect::<Vec<_>>());
    let on = |s: &Session| s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()) == Ok(Status::Playing);
    let playing = all.iter().zip(&list).filter(|(_, s)| on(s)).map(|(k, _)| k.clone()).collect();
    (all, playing)
}

fn keys(ids: &[String]) -> Vec<Key> {
    ids.iter().enumerate().map(|(i, id)| (id.clone(), ids[..i].iter().filter(|o| *o == id).count())).collect()
}

/// Listede bundan sonra gelen; sondan başa döner.
fn after(all: &[Key], now: Option<&Key>) -> Option<Key> {
    let at = now.and_then(|n| all.iter().position(|a| a == n)).map_or(0, |i| i + 1);
    all.get(at % all.len().max(1)).cloned()
}

fn order(s: &Session, c: Cmd) -> Result<bool> {
    Ok(match c {
        Cmd::Toggle => s.TryTogglePlayPauseAsync()?.join()?,
        Cmd::Next => s.TrySkipNextAsync()?.join()?,
        Cmd::Previous => s.TrySkipPreviousAsync()?.join()?,
        Cmd::Seek(ms) => s.TryChangePlaybackPositionAsync(ms * 10_000)?.join()?,
        _ => false,
    })
}

fn read_song(s: &Session, t: &mut Track) -> Result<()> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    t.app = app_name(&id(s));
    // Yeni parçada eski saat sürmez.
    t.told = (-1, -1);
    t.title = p.Title()?.to_string_lossy();
    t.artist = p.Artist()?.to_string_lossy();
    t.cover = p.Thumbnail().and_then(|r| {
        let stream: IStream = unsafe { CreateStreamOverRandomAccessStream(&r.OpenReadAsync()?.join()?)? };
        decode(&stream, COVER)
    }).ok().map(Arc::new);
    Ok(())
}

fn read_time(s: &Session, t: &mut Track) -> Result<()> {
    let info = s.GetPlaybackInfo()?;
    let playing = info.PlaybackStatus()? == Status::Playing;
    let c = info.Controls()?;
    t.can_seek = c.IsPlaybackPositionEnabled()?;
    t.can_next = c.IsNextEnabled()?;
    t.can_previous = c.IsPreviousEnabled()?;
    let line = s.GetTimelineProperties()?;
    let start = line.StartTime()?.duration;
    t.length_ms = (line.EndTime()?.duration - start) / 10_000;
    let position = (line.Position()?.duration - start) / 10_000;
    let updated = line.LastUpdatedTime()?.universal_time;
    let (now, tick) = unsafe {
        let f = GetSystemTimeAsFileTime();
        ((i64::from(f.dwHighDateTime) << 32) | i64::from(f.dwLowDateTime), GetTickCount64())
    };
    t.hear(playing, (position, updated), age_ms(now, updated), tick);
    Ok(())
}

/// Bazı programlar zamanı hiç bildirmez (0) veya ileri bir an yazar.
fn age_ms(now: i64, updated: i64) -> i64 {
    const DAY: i64 = 86_400_000;
    let age = (now - updated) / 10_000;
    if (0..DAY).contains(&age) { age } else { 0 }
}

const COVER: u32 = 240;

/// Resmi kısa kenarı `side` olacak kadar küçülterek çözer.
pub fn decode(stream: &IStream, side: u32) -> Result<Cover> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let frame = wic.CreateDecoderFromStream(stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        let (w, h) = fit(w, h, side);
        let small = wic.CreateBitmapScaler()?;
        small.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
        let out = wic.CreateFormatConverter()?;
        out.Initialize(&small, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut pixels = vec![0; (w * h * 4) as usize];
        out.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
        Ok(Cover { w, h, pixels })
    }
}

/// Kısa kenarı `side` olacak kadar küçültür; büyütmez.
fn fit(w: u32, h: u32, side: u32) -> (u32, u32) {
    let short = w.min(h).max(1);
    if short <= side {
        return (w.max(1), h.max(1));
    }
    let f = |v: u32| (u64::from(v) * u64::from(side) / u64::from(short)) as u32;
    (f(w), f(h))
}

/// "Spotify.exe", "chrome" veya paket adından okunur bir ad.
pub fn app_name(id: &str) -> String {
    if id.is_empty() || id == "308046B0AF4A39CB" {
        return if id.is_empty() { String::new() } else { "Firefox".into() };
    }
    let base = id.split('!').next().unwrap_or(id);
    let base = base.rsplit(['\\', '/']).next().unwrap_or(base);
    let base = base.split('_').next().unwrap_or(base);
    let lower = base.to_lowercase();
    for (part, name) in [
        ("spotify", "Spotify"), ("msedge", "Edge"), ("chrome", "Chrome"), ("firefox", "Firefox"),
        ("opera", "Opera"), ("brave", "Brave"), ("vlc", "VLC"), ("zunemusic", "Medya Oynatıcı"),
        ("zunevideo", "Filmler ve TV"),
    ] {
        if lower.contains(part) {
            return name.into();
        }
    }
    let base = if lower.ends_with(".exe") { &base[..base.len() - 4] } else { base };
    let base = base.rsplit('.').next().unwrap_or(base);
    let mut c = base.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calarken_zaman_ilerler_ve_sonda_durur() {
        let mut t = Track { playing: true, length_ms: 10_000, position_ms: 4_000, since: 1_000, ..Track::default() };
        assert_eq!(t.position_ms(3_500), 6_500);
        assert_eq!(t.position_ms(99_000), 10_000);
        t.playing = false;
        assert_eq!(t.position_ms(99_000), 4_000);
    }

    #[test]
    fn eski_zaman_bildirimi_cubugu_geri_almaz() {
        let mut t = Track { length_ms: 100_000, ..Track::default() };
        t.hear(true, (6_000, 7), 0, 1_000);
        t.jump(60_000, 2_000);
        t.hear(true, (6_000, 7), 1_500, 2_500);
        assert_eq!(t.position_ms(3_000), 61_000);
        t.hear(false, (6_000, 7), 2_000, 3_000);
        assert_eq!(t.position_ms(9_000), 61_000);
        t.hear(true, (70_000, 8), 500, 10_000);
        assert_eq!(t.position_ms(10_000), 70_500);
    }

    #[test]
    fn bildirilmeyen_zaman_yasi_sifirdir() {
        assert_eq!(age_ms(50_000_000, 30_000_000), 2_000);
        assert_eq!(age_ms(134_000_000_000_000_000, 0), 0);
        assert_eq!(age_ms(10, 50_000_000), 0);
    }

    #[test]
    fn programlar_sirayla_doner() {
        let all = keys(&["a".into(), "b".into(), "a".into()]);
        assert_eq!(all[2], ("a".into(), 1));
        assert_eq!(after(&all, Some(&all[0])).as_ref(), Some(&all[1]));
        assert_eq!(after(&all, Some(&all[1])).as_ref(), Some(&all[2]));
        assert_eq!(after(&all, Some(&all[2])).as_ref(), Some(&all[0]));
        assert_eq!(after(&all, None).as_ref(), Some(&all[0]));
        assert_eq!(after(&[], None), None);
    }

    #[test]
    fn duraklatilan_program_ekranda_kalir_yenisi_gelince_birakilir() {
        let k = keys(&["a".into(), "b".into(), "c".into()]);
        let pin = Pin { key: k[0].clone(), others: vec![k[0].clone(), k[1].clone()] };
        assert!(pin.holds(&k, &k[1..2], Some(&k[1])), "zaten çalan öteki öne geçmesin");
        assert!(!pin.holds(&k, &k[2..], Some(&k[2])), "yeni başlayan öne geçsin");
        assert!(pin.holds(&k, &k[..1], Some(&k[2])));
        assert!(pin.holds(&k, &[], None));
        assert!(!pin.holds(&k[1..], &k[1..2], Some(&k[1])), "kapanan bırakılsın");
    }

    #[test]
    fn program_adlari_okunur() {
        assert_eq!(app_name("Spotify.exe"), "Spotify");
        assert_eq!(app_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "Spotify");
        assert_eq!(app_name("308046B0AF4A39CB"), "Firefox");
        assert_eq!(app_name(r"C:\Program Files\foobar2000\foobar2000.exe"), "Foobar2000");
        assert_eq!(app_name(""), "");
    }

    #[test]
    fn kapak_kisa_kenara_gore_kuculur() {
        assert_eq!(fit(1280, 720, 240), (426, 240));
        assert_eq!(fit(100, 100, 240), (100, 100));
    }
}
