//! Windows bildirimleri. Yalnızca panel açıkken okunur; hiçbir yere yazılmaz.

use super::Bell;
use chrono::{DateTime, Local};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::UI::Notifications::Management::{UserNotificationListener as Listener, UserNotificationListenerAccessStatus as Status};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::core::Result;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alert {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// 1601'den bu yana 100 ns.
    pub at: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Access {
    #[default]
    Reading,
    Denied,
    Ready,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub access: Access,
    /// Uygulamaya göre gruplu; yeni olan önce.
    pub items: Vec<Alert>,
}

pub enum Cmd {
    Remove(Vec<u32>),
    Clear,
}

pub struct Alerts {
    commands: Sender<Cmd>,
    state: Arc<Mutex<State>>,
}

/// Açıkken yeni bildirime bakma aralığı.
const LOOK: Duration = Duration::from_millis(2500);

impl Alerts {
    pub fn start(bell: Bell) -> Self {
        let (commands, inbox) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let out = state.clone();
        let _ = std::thread::Builder::new().name("bildirimler".into()).stack_size(512 * 1024).spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            work(&inbox, &out, bell);
        });
        Self { commands, state }
    }

    /// Satır yanıt beklenmeden gider.
    pub fn send(&self, c: Cmd) {
        if let Ok(mut s) = self.state.lock() {
            match &c {
                Cmd::Remove(ids) => s.items.retain(|a| !ids.contains(&a.id)),
                Cmd::Clear => s.items.clear(),
            }
        }
        let _ = self.commands.send(c);
    }

    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

/// Gönderen bırakılınca biter.
fn work(inbox: &Receiver<Cmd>, out: &Mutex<State>, bell: Bell) {
    let listener = Listener::Current().ok().filter(allowed);
    loop {
        let new = match listener.as_ref().map(read) {
            Some(Ok(items)) => State { access: Access::Ready, items: arrange(items) },
            _ => State { access: Access::Denied, items: Vec::new() },
        };
        if out.lock().is_ok_and(|mut o| std::mem::replace(&mut *o, new.clone()) != new) {
            bell.ring(0);
        }
        let mut cmd = match inbox.recv_timeout(LOOK) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        while let (Some(c), Some(l)) = (cmd, &listener) {
            match c {
                Cmd::Remove(ids) => ids.into_iter().for_each(|i| {
                    let _ = l.RemoveNotification(i);
                }),
                Cmd::Clear => {
                    let _ = l.ClearNotifications();
                }
            }
            cmd = inbox.try_recv().ok();
        }
    }
}

fn allowed(l: &Listener) -> bool {
    match l.GetAccessStatus() {
        Ok(Status::Unspecified) => l.RequestAccessAsync().and_then(|o| o.join()) == Ok(Status::Allowed),
        s => s == Ok(Status::Allowed),
    }
}

fn read(l: &Listener) -> Result<Vec<Alert>> {
    let all = l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?;
    Ok(all.into_iter().filter_map(|n| one(&n).ok()).collect())
}

fn one(n: &UserNotification) -> Result<Alert> {
    let info = n.AppInfo();
    let texts = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?;
    let mut texts = texts.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string_lossy().trim().to_string()).filter(|t| !t.is_empty());
    Ok(Alert {
        id: n.Id()?,
        app: info.as_ref().ok().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string_lossy()).unwrap_or_default(),
        aumid: info.ok().and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string_lossy()).unwrap_or_default(),
        title: texts.next().unwrap_or_default(),
        body: texts.collect::<Vec<_>>().join("\n"),
        at: n.CreationTime()?.universal_time,
    })
}

/// Son bildirimi en yeni olan uygulama üstte; içinde de yeniler önce.
pub fn arrange(mut l: Vec<Alert>) -> Vec<Alert> {
    l.sort_by_key(|a| std::cmp::Reverse(a.at));
    let mut apps: Vec<String> = Vec::new();
    for a in &l {
        if !apps.contains(&a.app) {
            apps.push(a.app.clone());
        }
    }
    l.sort_by_key(|a| apps.iter().position(|x| *x == a.app));
    l
}

/// Bugünse saat, değilse gün.
pub fn when(at: i64, now: DateTime<Local>) -> String {
    let secs = at / 10_000_000 - 11_644_473_600;
    let Some(t) = DateTime::from_timestamp(secs, 0).map(|t| t.with_timezone(&Local)) else { return String::new() };
    if t.date_naive() == now.date_naive() { t.format("%H:%M").to_string() } else { t.format("%d.%m").to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alert(id: u32, app: &str, at: i64) -> Alert {
        Alert { id, app: app.into(), at, ..Alert::default() }
    }

    #[test]
    fn uygulamaya_gore_toplanir_yeni_once() {
        let l = arrange(vec![alert(1, "A", 10), alert(2, "B", 30), alert(3, "A", 20), alert(4, "B", 5)]);
        assert_eq!(l.iter().map(|a| a.id).collect::<Vec<_>>(), [2, 4, 3, 1]);
    }

    #[test]
    fn saat_bugun_gun_dun() {
        let now = Local::now();
        let ticks = |t: DateTime<Local>| (t.timestamp() + 11_644_473_600) * 10_000_000;
        assert_eq!(when(ticks(now), now), now.format("%H:%M").to_string());
        let old = now - chrono::Days::new(2);
        assert_eq!(when(ticks(old), now), old.format("%d.%m").to_string());
    }

    /// Yalnızca sayar, içerik yazmaz: `cargo test gercek_bildirim -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_bildirimler() {
        let l = Listener::Current().unwrap();
        println!("izin {}", allowed(&l));
        let all = arrange(read(&l).unwrap());
        println!("{} bildirim, başlıksız {}, kimliksiz {}", all.len(), all.iter().filter(|a| a.title.is_empty()).count(), all.iter().filter(|a| a.aumid.is_empty()).count());
    }
}
