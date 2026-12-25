//! Dock'taki ağ simgesinin açtığı panel: Wi-Fi ağları, Bluetooth aygıtları
//! ve hızlı düğmeler.

use super::{Act, Ctx, Effect, Panel};
use crate::action::Action;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::services::devices::RadioId;
use crate::services::links::{Cmd, Links, Lock, State, Trouble, Wifi, fits};
use crate::services::{Bell, View};
use crate::ui::field::Key;
use crate::ui::list::Flow;
use crate::ui::painter::{Align, Painter};
use crate::ui::textbox::TextBox;
use crate::ui::widgets;
use windows::core::Result;

pub struct LinkPanel {
    links: Option<Links>,
    state: State,
    flow: Flow,
    bluetooth: bool,
    /// Açılmış satır.
    open: Option<String>,
    /// Parola isteniyor.
    asking: bool,
    password: TextBox,
}

const SETTINGS: Act = Act::Button(1);
const WIFI: Act = Act::Button(2);
const BLUETOOTH: Act = Act::Button(3);
const JOIN: Act = Act::Button(4);
const LEAVE: Act = Act::Button(5);
const TILE_WIFI: Act = Act::Button(6);
const TILE_BLUETOOTH: Act = Act::Button(7);
const TILE_HOTSPOT: Act = Act::Button(8);
const TILE_PLANE: Act = Act::Button(9);
const ROW: f32 = 46.0;
const TILE: f32 = 58.0;

impl LinkPanel {
    pub fn new(bell: Bell) -> Self {
        Self { links: Some(Links::start(bell)), ..Self::blank() }
    }

    fn blank() -> Self {
        let mut password = TextBox::line(14.0);
        password.secret = true;
        Self { links: None, state: State::default(), flow: Flow::default(), bluetooth: false, open: None, asking: false, password }
    }

    #[cfg(test)]
    pub fn sample(state: State, bluetooth: bool, open: Option<&str>, asking: bool) -> Self {
        let mut s = Self { state, bluetooth, open: open.map(String::from), asking, ..Self::blank() };
        s.password.set("parola12");
        s
    }

    fn send(&self, c: Cmd) {
        if let Some(l) = &self.links {
            l.send(c);
        }
    }

    fn chosen(&self) -> Option<&Wifi> {
        self.state.nets.iter().find(|n| Some(&n.name) == self.open.as_ref())
    }

    fn forget(&mut self) {
        self.asking = false;
        self.password.set("");
    }

    /// `true`: bu ağ için Windows'un kendi penceresi gerekir.
    fn join(&mut self) -> bool {
        let Some(n) = self.chosen().cloned().filter(|n| !n.connected) else { return false };
        if n.profile.is_empty() {
            match n.lock {
                Lock::Other => return true,
                Lock::Password(..) if !self.asking => {
                    self.asking = true;
                    return false;
                }
                Lock::Password(..) if !fits(&self.password.field.text()) => return false,
                _ => {}
            }
        }
        // Yanıt gelene kadar düğme yeniden basılmasın.
        self.state.joining = Some(n.name.clone());
        self.send(Cmd::Join(n, self.password.field.text()));
        self.forget();
        false
    }

    fn connect(&mut self, ctx: &mut Ctx) {
        if self.join() {
            ctx.out.extend([Effect::Open("ms-availablenetworks:".into(), String::new()), Effect::Close]);
        }
    }

    fn pick(&mut self, i: usize) {
        let name = self.state.nets.get(i).map(|n| n.name.clone());
        if self.asking && name == self.open {
            return;
        }
        self.open = if self.open == name { None } else { name };
        self.forget();
    }

    fn nets(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        let (c, s) = (p.pal, &self.state);
        let note = match () {
            () if !s.ready => Some(t("Ağlar aranıyor…", "Looking for networks…")),
            () if s.trouble == Some(Trouble::Hidden) => Some(t("Windows ağ listesini vermiyor: konum iznini aç", "Windows hides the list: turn on location access")),
            () if s.wifi.is_none() => Some(t("Bu bilgisayarda Wi-Fi yok", "This PC has no Wi-Fi")),
            () if s.wifi == Some(false) => Some(t("Wi-Fi kapalı", "Wi-Fi is off")),
            () if s.nets.is_empty() => Some(t("Yakında ağ yok", "No networks nearby")),
            () => None,
        };
        let mut area = area;
        if s.wired {
            let r = Rect::new(area.x, area.y, area.w, ROW - 4.0);
            p.icon('\u{E839}', Rect::new(r.x + 10.0, r.y, 24.0, r.h), 16.0, c.accent)?;
            p.text(t("Kablolu ağ", "Wired network"), Rect::new(r.x + 46.0, r.y, 160.0, r.h), 14.0, false, Align::Left, c.text)?;
            p.text(t("Bağlı", "Connected"), Rect::new(r.x + r.w - 112.0, r.y, 100.0, r.h), 12.0, false, Align::Right, c.muted)?;
            p.fill(Rect::new(r.x + 8.0, r.y + r.h + 1.0, r.w - 16.0, 1.0), 0.0, c.faint)?;
            area = Rect::new(area.x, area.y + ROW, area.w, area.h - ROW);
        }
        if let Some(s) = note {
            return p.text(s, Rect::new(area.x, area.y + 40.0, area.w, 24.0), 13.0, false, Align::Center, c.muted);
        }
        let tall: Vec<f32> = s.nets.iter().map(|n| match Some(&n.name) == self.open.as_ref() {
            true if self.asking => ROW + 88.0,
            true => ROW + 42.0,
            false => ROW,
        }).collect();
        for (i, y) in self.flow.shown(&tall, area.h) {
            let n = &s.nets[i];
            let r = Rect::new(area.x, area.y + y, area.w, tall[i] - 4.0);
            let open = Some(&n.name) == self.open.as_ref();
            if open || n.connected {
                p.fill(r, 12.0, c.card)?;
            }
            p.hit(r, Action::Panel(Act::Row(i as u64)));
            let line = Rect::new(r.x, r.y, r.w, ROW - 4.0);
            let bars = match n.signal {
                0..25 => '\u{E872}',
                25..50 => '\u{E873}',
                50..75 => '\u{E874}',
                _ => '\u{E701}',
            };
            p.icon('\u{E701}', Rect::new(line.x + 10.0, line.y, 24.0, line.h), 16.0, c.faint)?;
            p.icon(bars, Rect::new(line.x + 10.0, line.y, 24.0, line.h), 16.0, if n.connected { c.accent } else { c.text })?;
            p.text(&n.name, Rect::new(line.x + 46.0, line.y, line.w - 180.0, line.h), 14.0, n.connected, Align::Left, c.text)?;
            let joining = s.joining.as_ref() == Some(&n.name);
            let state = match () {
                () if joining => t("Bağlanıyor…", "Connecting…"),
                () if n.connected => t("Bağlı", "Connected"),
                () if open && s.trouble == Some(Trouble::Failed) => t("Bağlanılamadı", "Could not connect"),
                () if !n.profile.is_empty() => t("Kayıtlı", "Saved"),
                () => "",
            };
            p.text(state, Rect::new(line.x + line.w - 136.0, line.y, 100.0, line.h), 12.0, false, Align::Right, c.muted)?;
            if n.lock != Lock::Open {
                p.icon('\u{E72E}', Rect::new(line.x + line.w - 30.0, line.y, 20.0, line.h), 11.0, c.muted)?;
            }
            if !open {
                continue;
            }
            let mut at = line.y + line.h + 2.0;
            if self.asking {
                let b = Rect::new(r.x + 12.0, at, r.w - 24.0, 38.0);
                p.fill(b, 10.0, c.card)?;
                p.outline(b, 10.0, 1.5, c.accent)?;
                self.password.draw(p, Rect::new(b.x + 12.0, b.y + 3.0, b.w - 24.0, b.h - 6.0), v.typing, 0, t("Ağ parolası (en az 8 harf)", "Network password (at least 8)"))?;
                at += 46.0;
            }
            let b = Rect::new(r.x + r.w - 142.0, at, 130.0, 30.0);
            if n.connected {
                widgets::button(p, b, t("Bağlantıyı kes", "Disconnect"), Action::Panel(LEAVE))?;
            } else if !joining {
                let ready = !self.asking || fits(&self.password.field.text());
                p.fill(b, 15.0, if ready { c.accent } else { c.card })?;
                p.text(t("Bağlan", "Connect"), b, 13.0, true, Align::Center, if ready { c.on_accent } else { c.muted })?;
                p.hit(b, Action::Panel(JOIN));
            }
        }
        Ok(())
    }

    fn gadgets(&mut self, p: &Painter, area: Rect) -> Result<()> {
        let (c, s) = (p.pal, &self.state);
        let note = match () {
            () if !s.ready => Some(t("Aygıtlar okunuyor…", "Reading devices…")),
            () if s.bluetooth.is_none() => Some(t("Bu bilgisayarda Bluetooth yok", "This PC has no Bluetooth")),
            () if s.bluetooth == Some(false) => Some(t("Bluetooth kapalı", "Bluetooth is off")),
            () if s.gadgets.is_empty() => Some(t("Eşleştirilmiş aygıt yok", "No paired devices")),
            () => None,
        };
        let foot = 40.0;
        if let Some(s) = note {
            p.text(s, Rect::new(area.x, area.y + 40.0, area.w, 24.0), 13.0, false, Align::Center, c.muted)?;
        } else {
            let tall = vec![ROW; s.gadgets.len()];
            for (i, y) in self.flow.shown(&tall, area.h - foot) {
                let g = &s.gadgets[i];
                let r = Rect::new(area.x, area.y + y, area.w, ROW - 4.0);
                if g.connected {
                    p.fill(r, 12.0, c.card)?;
                }
                p.icon('\u{E702}', Rect::new(r.x + 10.0, r.y, 24.0, r.h), 16.0, if g.connected { c.accent } else { c.muted })?;
                p.text(&g.name, Rect::new(r.x + 46.0, r.y, r.w - 150.0, r.h), 14.0, g.connected, Align::Left, c.text)?;
                let state = if g.connected { t("Bağlı", "Connected") } else { t("Eşleşmiş", "Paired") };
                p.text(state, Rect::new(r.x + r.w - 112.0, r.y, 100.0, r.h), 12.0, false, Align::Right, c.muted)?;
                p.hit(r, Action::Panel(SETTINGS));
            }
        }
        if s.bluetooth.is_some() {
            let b = Rect::new(area.x + area.w / 2.0 - 95.0, area.y + area.h - 34.0, 190.0, 30.0);
            widgets::button(p, b, t("Aygıt ekle veya bağla", "Add or connect a device"), Action::Panel(SETTINGS))?;
        }
        Ok(())
    }
}

impl Panel for LinkPanel {
    fn draw(&mut self, p: &Painter, area: Rect, v: &View) -> Result<()> {
        if let Some(l) = &self.links {
            self.state = l.state();
        }
        let c = p.pal;
        super::header(p, area, t("Bağlantılar", "Connections"), SETTINGS)?;
        widgets::segments(p, Rect::new(12.0, 48.0, area.w - 24.0, 34.0), &[
            ("Wi-Fi", !self.bluetooth, Action::Panel(WIFI)), ("Bluetooth", self.bluetooth, Action::Panel(BLUETOOTH)),
        ])?;
        let body = Rect::new(12.0, 92.0, area.w - 24.0, area.h - 92.0 - TILE - 22.0);
        if self.bluetooth { self.gadgets(p, body)? } else { self.nets(p, body, v)? }

        let s = &self.state;
        let tiles = [
            ('\u{E701}', "Wi-Fi", s.wifi, TILE_WIFI),
            ('\u{E702}', "Bluetooth", s.bluetooth, TILE_BLUETOOTH),
            ('\u{E88A}', t("Etkin nokta", "Hotspot"), s.hotspot, TILE_HOTSPOT),
            ('\u{E709}', t("Uçak modu", "Airplane"), Some(false), TILE_PLANE),
        ];
        let w = (area.w - 24.0 - 3.0 * 8.0) / 4.0;
        for (i, (glyph, name, on, act)) in tiles.into_iter().enumerate() {
            let r = Rect::new(12.0 + i as f32 * (w + 8.0), area.h - TILE - 12.0, w, TILE);
            let (back, ink) = match on {
                Some(true) => (c.accent, c.on_accent),
                Some(false) => (c.card, c.text),
                None => (c.card, c.faint),
            };
            p.fill(r, 12.0, back)?;
            p.icon(glyph, Rect::new(r.x, r.y + 8.0, r.w, 24.0), 17.0, ink)?;
            p.text(name, Rect::new(r.x + 2.0, r.y + 34.0, r.w - 4.0, 18.0), 11.5, false, Align::Center, ink)?;
            if on.is_some() {
                p.hit(r, Action::Panel(act));
            }
        }
        Ok(())
    }

    fn act(&mut self, a: Act, ctx: &mut Ctx) {
        let s = &self.state;
        match a {
            SETTINGS => {
                let page = if s.trouble == Some(Trouble::Hidden) { "ms-settings:privacy-location" } else if self.bluetooth { "ms-settings:bluetooth" } else { "ms-settings:network-status" };
                ctx.out.extend([Effect::Open(page.into(), String::new()), Effect::Close]);
            }
            WIFI | BLUETOOTH => {
                self.bluetooth = a == BLUETOOTH;
                self.flow = Flow::default();
                self.open = None;
                self.forget();
            }
            Act::Row(i) => self.pick(i as usize),
            JOIN => self.connect(ctx),
            LEAVE => self.send(Cmd::Leave),
            TILE_WIFI => self.send(Cmd::Radio(RadioId::Wifi, s.wifi == Some(false))),
            TILE_BLUETOOTH => self.send(Cmd::Radio(RadioId::Bluetooth, s.bluetooth == Some(false))),
            TILE_HOTSPOT => self.send(Cmd::Hotspot(s.hotspot == Some(false))),
            // Windows uçak modunu başka programa açtırmaz.
            TILE_PLANE => ctx.out.extend([Effect::Open("ms-settings:network-airplanemode".into(), String::new()), Effect::Close]),
            _ => {}
        }
    }

    fn key(&mut self, key: Key, ctx: &mut Ctx) -> bool {
        match key {
            Key::Enter => self.connect(ctx),
            Key::Escape if self.asking => self.forget(),
            _ => return false,
        }
        true
    }

    fn text(&mut self) -> Option<&mut TextBox> {
        self.asking.then_some(&mut self.password)
    }

    fn wheel(&mut self, steps: f32, _: f32) {
        self.flow.wheel(steps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yeni_ag_parola_sorar_kisa_parola_gitmez() {
        let nets = vec![Wifi::sample("Ev", 80, true, true), Wifi::sample("Yeni", 60, false, false)];
        let mut p = LinkPanel::sample(State { nets, ready: true, wifi: Some(true), ..State::default() }, false, None, false);
        p.pick(1);
        assert!(!p.join() && p.asking && p.state.joining.is_none());
        p.password.set("kisa");
        assert!(!p.join() && p.state.joining.is_none());
        p.password.set("yeterince-uzun");
        p.join();
        assert_eq!(p.state.joining.as_deref(), Some("Yeni"));
        assert!(p.password.field.is_empty() && !p.asking);
        // Bağlı ağa yeniden bağlanılmaz.
        p.state.joining = None;
        p.pick(0);
        assert!(!p.join() && p.state.joining.is_none());
    }
}
