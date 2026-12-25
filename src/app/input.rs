//! Klavye, kısayollar ve sürükleme: `App`'in girdiyle ilgili yarısı.

use super::*;
use crate::hotkey::{self, Hotkey};
use crate::panels::{Act, Ctx, Effect};
use crate::services::clips;
use crate::drag::{self, Over};
use crate::ui::textbox::TextBox;

pub(super) const HOTKEY_SEARCH: i32 = 1;
pub(super) const HOTKEY_CLIPS: i32 = 2;
/// Windows tuşu tek başına basıldı.
pub(super) const HOTKEY_WIN: i32 = 3;

/// Basılı tutulup sürüklenebilecek bir şey.
#[derive(Clone, Copy)]
pub(super) struct Pull {
    from: (f32, f32),
    what: Act,
}

pub(super) fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0.into()) < 0 }
}

/// AltGr, Ctrl+Alt demektir; o bir harf yazar, kısayol değildir.
pub(super) fn ctrl() -> bool {
    held(VK_CONTROL) && !held(VK_MENU)
}

pub(super) fn translate(vk: u16) -> Option<Key> {
    let c = ctrl();
    Some(match VIRTUAL_KEY(vk) {
        VK_LEFT if c => Key::WordLeft,
        VK_RIGHT if c => Key::WordRight,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_BACK if c => Key::BackWord,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        VK_RETURN => Key::Enter,
        VK_ESCAPE => Key::Escape,
        VK_TAB => Key::Tab,
        VK_A if c => Key::All,
        VK_Z if c => Key::Undo,
        VK_Y if c => Key::Redo,
        _ => return None,
    })
}

/// Kes, kopyala, yapıştır. `None`: başka bir tuş; `true`: yazı değişti.
pub(super) fn clip_key(hwnd: HWND, text: Option<&mut TextBox>, vk: u16) -> Option<bool> {
    let k = VIRTUAL_KEY(vk);
    if !ctrl() || !matches!(k, VK_C | VK_X | VK_V) {
        return None;
    }
    Some(text.is_some_and(|b| {
        if k == VK_V {
            return clips::get_text().is_some_and(|s| b.paste(&s));
        }
        let s = b.field.selected();
        // Parola panoya, oradan da pano geçmişine düşmesin.
        if s.is_empty() || b.secret {
            return false;
        }
        clips::set_text(hwnd, &s);
        k == VK_X && b.key(Key::Delete, false)
    }))
}

/// Emojinin iki yarısını birleştirir; ilk yarıda `None`.
pub(super) fn join(half: &mut u16, unit: u16) -> Option<char> {
    if (0xD800..0xDC00).contains(&unit) {
        *half = unit;
        return None;
    }
    let first = std::mem::take(half);
    let units = if first != 0 { vec![first, unit] } else { vec![unit] };
    char::decode_utf16(units).next()?.ok()
}

impl App {
    /// Sekmeye bir iş yaptırır, sonra istediği etkileri uygular.
    pub(super) fn ask<R>(&mut self, f: impl FnOnce(&mut dyn Panel, &mut Ctx) -> R) -> R {
        let mut ctx = Ctx { clips: &self.clips, shelf: &mut self.shelf, reminders: &mut self.reminders, out: Vec::new() };
        let r = f(self.panel.as_mut(), &mut ctx);
        let out = ctx.out;
        for e in out {
            match e {
                Effect::Close => self.shut(false),
                e => self.carry(e),
            }
        }
        r
    }

    /// Pencereye bağlı olmayan etkiler.
    pub(super) fn carry(&mut self, e: Effect) {
        let failed = Bell::new(self.hwnd, WM_FAILED);
        match e {
            Effect::Open(target, args) => shell::open(&target, &args, failed),
            Effect::Admin(target, args) => shell::admin(&target, &args, failed),
            Effect::Show(path) => shell::reveal(&path, failed),
            Effect::Copy(s) => {
                clips::set_text(self.hwnd, &s);
            }
            Effect::Pin(p) => {
                if let Some(d) = &mut self.dock {
                    d.apps.toggle(p);
                }
                self.refresh_dock();
            }
            Effect::Close | Effect::Menu(_) => {}
        }
    }

    /// Adayı hemen kapatır. `back`: klavye önceki pencereye dönsün.
    pub(super) fn shut(&mut self, back: bool) {
        self.release(back);
        self.island.close();
        self.apply();
    }

    /// Klavyeyi adaya alır; yazarken imleç uzaklaşsa da ada açık kalır.
    pub(super) fn grab(&mut self) {
        if self.typing {
            return;
        }
        unsafe {
            let now = GetForegroundWindow();
            if now != self.hwnd {
                self.before = now;
            }
            let _ = SetForegroundWindow(self.hwnd);
            let _ = SetFocus(Some(self.hwnd));
        }
        self.typing = true;
        self.island.hold(true, unsafe { GetTickCount64() });
    }

    pub(super) fn release(&mut self, back: bool) {
        if !self.typing {
            return;
        }
        self.typing = false;
        self.island.hold(false, unsafe { GetTickCount64() });
        unsafe {
            if back && GetForegroundWindow() == self.hwnd && IsWindow(Some(self.before)).as_bool() {
                let _ = SetForegroundWindow(self.before);
            }
        }
    }

    /// Başka bir pencereye geçildi.
    pub(super) fn unfocused(&mut self) {
        if self.typing {
            self.release(false);
            if self.island.mode() == Mode::Open {
                self.draw_open();
            }
            self.apply();
        }
    }

    /// Kısayolla açma; aynı kısayol ikinci kez basılınca kapatır.
    pub(super) fn summon(&mut self, tab: PanelId) {
        if self.island.mode() == Mode::Open && self.tab == tab && self.typing {
            return self.shut(true);
        }
        if self.island.mode() == Mode::Hidden || !self.config.tabs.contains(&tab) {
            return;
        }
        if self.tab != tab {
            self.pick(tab);
        }
        self.island.summon();
        self.grab();
        self.apply();
        self.draw_open();
    }

    pub(super) fn hotkeys(&mut self, on: bool) {
        let c = &self.config;
        for (i, (id, key, tab)) in [
            (HOTKEY_SEARCH, c.search_key, PanelId::Search),
            (HOTKEY_CLIPS, c.clip_key, PanelId::Clipboard),
        ].into_iter().enumerate() {
            hotkey::unregister(self.hwnd, id);
            self.taken[i] = match key.filter(|_| on && c.tabs.contains(&tab)) {
                Some(k) => !k.register(self.hwnd, id),
                None => false,
            };
        }
    }

    pub(super) fn key(&mut self, vk: u16) {
        if self.island.mode() != Mode::Open {
            return;
        }
        if let Some(changed) = clip_key(self.hwnd, self.panel.text(), vk) {
            return self.typed(changed);
        }
        let Some(key) = translate(vk) else { return };
        if !self.ask(|p, c| p.key(key, c)) {
            if key == Key::Escape {
                return self.shut(true);
            }
            let changed = self.panel.text().is_some_and(|b| b.key(key, held(VK_SHIFT)));
            return self.typed(changed);
        }
        if self.island.mode() == Mode::Open {
            self.draw_open();
        }
    }

    fn typed(&mut self, changed: bool) {
        if changed {
            self.ask(|p, c| p.edited(c));
        }
        if self.island.mode() == Mode::Open {
            self.draw_open();
        }
    }

    /// Emoji iki parça gelir; ikincisi gelince birleşir.
    pub(super) fn char(&mut self, unit: u16) {
        if self.island.mode() != Mode::Open {
            return;
        }
        let Some(c) = join(&mut self.half, unit) else { return };
        let changed = self.panel.text().is_some_and(|b| b.insert(c));
        if changed {
            self.typed(true);
        }
    }

    pub(super) fn wheel(&mut self, steps: f32, x: f32) {
        if self.island.mode() == Mode::Open {
            self.panel.wheel(steps, x);
            self.draw_open();
        }
    }

    /// Fare düğmesi basıldı: çubuk, metin veya sürüklenebilir bir satır.
    pub(super) fn press_open(&mut self, x: f32, y: f32) {
        let hit = self.hits.at(x, y);
        match hit {
            Some((_, Action::Text(id))) => {
                self.panel.focus(id);
                self.grab();
                if let Some(b) = self.panel.text() {
                    b.point(x, y, held(VK_SHIFT));
                }
                self.selecting = true;
                unsafe { SetCapture(self.hwnd) };
                self.draw_open();
            }
            Some((_, Action::Panel(what))) => self.pull = Some(Pull { from: (x, y), what }),
            hit => self.press(self.hwnd, hit, x),
        }
    }

    /// Fare oynadı. Dışarı sürüklenecek dosyalar varsa onları döner: sürükleme
    /// kendi mesaj döngüsünü çalıştırır, `App` ödünçteyken başlatılamaz.
    pub(super) fn moved(&mut self, x: f32, y: f32) -> Vec<String> {
        if self.selecting {
            if let Some(b) = self.panel.text() {
                b.point(x, y, true);
            }
            self.draw_open();
        }
        let Some(p) = self.pull.filter(|p| (p.from.0 - x).hypot(p.from.1 - y) > 6.0) else { return Vec::new() };
        self.pull = None;
        self.panel.drag(p.what, &self.shelf.items)
    }

    pub(super) fn over(&mut self, o: Over) {
        let now = unsafe { GetTickCount64() };
        match o {
            Over::Enter if self.config.tabs.contains(&PanelId::Shelf) => {
                self.dropping = true;
                if self.tab != PanelId::Shelf {
                    self.pick(PanelId::Shelf);
                }
                self.island.summon();
                self.island.hold(true, now);
                self.apply();
                self.draw_open();
            }
            Over::Enter => {}
            Over::Leave => {
                self.dropping = false;
                self.island.hold(false, now);
                self.apply();
            }
            Over::Drop(files) => {
                self.dropping = false;
                self.shelf.add(files);
                self.island.hold(false, now);
                self.draw_open();
                self.apply();
            }
        }
    }

    /// Ayarlarda kısayol bekleniyorsa basılan tuşu alır.
    pub(super) fn capture(&mut self, vk: u16) -> bool {
        let Some(which) = self.settings.as_ref().and_then(|w| w.capture) else { return false };
        let new = match VIRTUAL_KEY(vk) {
            VK_CONTROL | VK_MENU | VK_SHIFT | VK_LWIN | VK_RWIN | VK_LCONTROL | VK_RCONTROL | VK_LMENU | VK_RMENU | VK_LSHIFT | VK_RSHIFT => return true,
            VK_ESCAPE => {
                self.end_capture();
                return true;
            }
            VK_BACK | VK_DELETE => None,
            _ => match Hotkey::pressed(vk) {
                Some(h) => Some(h),
                None => return true,
            },
        };
        let mut c = self.config.clone();
        *(if which == 0 { &mut c.search_key } else { &mut c.clip_key }) = new;
        self.save(&c);
        self.configure(c);
        self.end_capture();
        true
    }

    pub(super) fn end_capture(&mut self) {
        if let Some(w) = self.settings.as_mut().filter(|w| w.capture.is_some()) {
            w.capture = None;
            self.hotkeys(true);
            self.draw_settings();
        }
    }
}

/// OLE sürüklerken çağırır; o an `App` boştadır.
pub(super) fn on_drag(o: Over) {
    with(|a| a.over(o));
}

pub(super) fn drag_out(hwnd: HWND, files: Vec<String>) {
    unsafe {
        let _ = ReleaseCapture();
    }
    if let Err(e) = drag::out(hwnd, &files) {
        eprintln!("sürükleme: {e}");
    }
    with(|a| {
        a.island.pointer(false, unsafe { GetTickCount64() });
        a.apply();
    });
}
