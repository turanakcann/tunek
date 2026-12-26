//! Kurulumdan (veya taşınabilir kopyanın ilk açılışından) önceki seçenekler.
//! Uygulama henüz çalışmazken açılır, bu yüzden kendi mesaj döngüsü vardır.

use crate::action::Action;
use crate::config::*;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::render::core::Core;
use crate::settings::{accent_name, window::SettingsWindow, with};
use crate::ui::painter::{Align, Painter};
use crate::ui::theme::Palette;
use crate::ui::widgets;
use std::cell::RefCell;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

pub const SIZE: (f32, f32) = (480.0, 620.0);
const CLASS: PCWSTR = w!("TunekKurulum");
const LEFT: f32 = 28.0;
const WIDTH: f32 = SIZE.0 - 2.0 * LEFT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Install,
    Update,
    /// Kurulmadan açılan kopya.
    Start,
}

pub fn draw(p: &Painter, c: &Config, kind: Kind) -> Result<()> {
    let ink = p.pal;
    let (title, note, go) = match kind {
        Kind::Install => (t("Tünek'i kur", "Install Tünek"), t("Bu kullanıcı için kurulur, yönetici izni gerekmez.", "Installs for this user. No administrator rights needed."), t("Kur", "Install")),
        Kind::Update => (t("Tünek'i güncelle", "Update Tünek"), t("Notların ve ayarların kalır.", "Your notes and settings are kept."), t("Güncelle", "Update")),
        Kind::Start => (t("Tünek'e hoş geldin", "Welcome to Tünek"), t("Başlamadan önce görünümünü seç.", "Choose how it looks before you start."), t("Başla", "Start")),
    };
    p.text(title, Rect::new(LEFT, 20.0, WIDTH, 32.0), 22.0, true, Align::Left, ink.text)?;
    p.text(note, Rect::new(LEFT, 52.0, WIDTH, 20.0), 13.0, false, Align::Left, ink.muted)?;

    let head = |y: f32, s| p.text(s, Rect::new(LEFT, y, WIDTH, 22.0), 14.0, true, Align::Left, ink.text);
    head(90.0, t("Tema", "Theme"))?;
    let item = |v: Theme, s| (s, c.theme == v, with(c, |c| c.theme = v));
    widgets::segments(p, Rect::new(LEFT, 116.0, WIDTH, 38.0), &[
        item(Theme::Dark, t("Koyu", "Dark")),
        item(Theme::Light, t("Açık", "Light")),
        item(Theme::System, "Windows"),
    ])?;
    let w = WIDTH / Accent::ALL.len() as f32;
    for (i, &a) in Accent::ALL.iter().enumerate() {
        let r = Rect::new(LEFT + i as f32 * w, 166.0, w, 70.0);
        widgets::swatch(p, r, ink.tone(a), accent_name(a), c.accent == a, with(c, |c| c.accent = a))?;
    }

    head(250.0, "Dock")?;
    let row = |i: usize| Rect::new(LEFT, 278.0 + i as f32 * 48.0, WIDTH, 42.0);
    widgets::switch_row(p, row(0), t("Ekranın altında dock göster", "Show a dock at the bottom"), c.dock, with(c, |c| c.dock = !c.dock))?;
    let rest = [
        (t("Windows görev çubuğunu otomatik gizle", "Hide the Windows taskbar"), c.dock_alone, with(c, |c| c.dock_alone = !c.dock_alone)),
        (t("Windows tuşu dock'ta arama açsın", "Windows key opens search on the dock"), c.dock_win, with(c, |c| c.dock_win = !c.dock_win)),
        (t("Uygulamalarda Tünek simgeleri", "Tünek icons for apps"), c.dock_art, with(c, |c| c.dock_art = !c.dock_art)),
    ];
    for (i, (name, on, action)) in rest.into_iter().enumerate() {
        let r = row(i + 1);
        if c.dock {
            widgets::switch_row(p, r, name, on, action)?;
        } else {
            // Bunlar dock'un ayarları; dock kapalıyken bir şey yapmazlar.
            p.text(name, Rect::new(r.x + 14.0, r.y, r.w - 28.0, r.h), 14.0, false, Align::Left, ink.faint)?;
        }
    }
    let hint = if c.dock && c.dock_alone {
        t("Tünek kapanınca görev çubuğu geri gelir. Hepsi Ayarlar'da değişir.", "The taskbar returns when Tünek quits. All of this is in Settings.")
    } else {
        t("Hepsini sonra Ayarlar'dan değiştirebilirsin.", "You can change all of this later in Settings.")
    };
    p.text(hint, Rect::new(LEFT, 472.0, WIDTH, 20.0), 12.0, false, Align::Left, ink.muted)?;

    let on = c.update != Update::Off;
    let name = t("Yeni sürüm çıkınca haber ver", "Tell me when a new version is out");
    widgets::switch_row(p, Rect::new(LEFT, 504.0, WIDTH, 42.0), name, on, with(c, |c| c.update = if on { Update::Off } else { Update::Tell }))?;

    widgets::button(p, Rect::new(SIZE.0 - LEFT - 240.0, 566.0, 112.0, 34.0), t("Vazgeç", "Cancel"), Action::Finish(false))?;
    primary(p, Rect::new(SIZE.0 - LEFT - 120.0, 566.0, 120.0, 34.0), go, Action::Finish(true))
}

/// Vurgu renkli ana düğme.
pub fn primary(p: &Painter, r: Rect, name: &str, action: Action) -> Result<()> {
    p.fill(r, r.h / 2.0, p.pal.accent)?;
    p.text(name, Rect::new(r.x, r.y, r.w, r.h - 1.0), 13.0, true, Align::Center, p.pal.on_accent)?;
    p.hit(r, action);
    Ok(())
}

struct State {
    window: SettingsWindow,
    config: Config,
    kind: Kind,
    done: Option<bool>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}

impl State {
    fn draw(&mut self) {
        let (c, kind) = (&self.config, self.kind);
        let title = if kind == Kind::Start { t("Tünek", "Tünek") } else { t("Tünek Kurulumu", "Tünek Setup") };
        if let Err(e) = self.window.show_page(title, Palette::build(c, false), |p| draw(p, c, kind)) {
            eprintln!("çizim: {e}");
        }
    }
}

/// Kullanıcı bitirene kadar bekler. `None`: vazgeçti.
pub fn choose(config: Config, kind: Kind) -> Result<Option<Config>> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut info);
    }
    let window = SettingsWindow::open(Rc::new(Core::new()?), info.rcWork, Some(proc), CLASS, SIZE)?;
    let hwnd = window.hwnd;
    let mut s = State { window, config, kind, done: None };
    s.draw();
    s.window.show();
    STATE.set(Some(s));
    let mut msg = MSG::default();
    while with_state(|s| s.done.is_none()) == Some(true) && unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let s = STATE.take();
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    Ok(s.filter(|s| s.done == Some(true)).map(|s| s.config))
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONUP => {
            with_state(|s| {
                let k = s.window.scale;
                let (x, y) = (lp.0 as i16 as f32 / k, (lp.0 >> 16) as i16 as f32 / k);
                match s.window.hits.at(x, y) {
                    Some((_, Action::Set(c))) => {
                        s.config = c;
                        s.draw();
                    }
                    Some((_, Action::Finish(ok))) => s.done = Some(ok),
                    _ => {}
                }
            });
        }
        WM_KEYDOWN if wp.0 == VK_RETURN.0 as usize => {
            with_state(|s| s.done = Some(true));
        }
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => {
            with_state(|s| s.done = Some(false));
        }
        WM_CLOSE => {
            with_state(|s| s.done = Some(false));
        }
        WM_DPICHANGED => {
            let r = unsafe { *(lp.0 as *const RECT) };
            with_state(|s| {
                let _ = s.window.rescale(wp.0 as u32 & 0xffff, r);
                s.draw();
            });
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}
