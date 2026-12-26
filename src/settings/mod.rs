//! Ayarlar penceresinin içeriği. Pencerenin kendisi `window.rs` içinde.

pub mod window;

use crate::action::{Action, Slider};
use crate::config::*;
use crate::i18n::t;
use crate::island::layout::Rect;
use crate::panels::PanelId;
use crate::services::update::{self, State, Why};
use crate::ui::field::Field;
use crate::ui::painter::{Align, Painter};
use crate::ui::widgets;
use windows::core::Result;

/// Dock sayfasının sırası.
pub const DOCK: usize = 4;
const BUTTONS: usize = 5;
pub const UPDATE: usize = 6;
pub const SIZE: (f32, f32) = (680.0, 470.0);
const NAV_W: f32 = 176.0;
const LEFT: f32 = NAV_W + 28.0;
const WIDTH: f32 = SIZE.0 - LEFT - 28.0;

pub fn accent_name(a: Accent) -> &'static str {
    match a {
        Accent::Amber => t("Kehribar", "Amber"),
        Accent::Blue => t("Mavi", "Blue"),
        Accent::Green => t("Yeşil", "Green"),
        Accent::Purple => t("Mor", "Purple"),
        Accent::Orange => t("Turuncu", "Orange"),
    }
}

/// `c`'nin bir alanı değişmiş kopyasını taşıyan eylem.
pub fn with(c: &Config, f: impl FnOnce(&mut Config)) -> Action {
    let mut c = c.clone();
    f(&mut c);
    Action::Set(c)
}

/// Ayar dosyasında olmayan, yalnızca pencereye ait durum.
#[derive(Default)]
pub struct Look<'a> {
    pub page: usize,
    pub edit: Option<&'a Field>,
    pub capture: Option<u8>,
    /// Kısayolu başka bir program almış.
    pub taken: [bool; 2],
    /// Windows açılınca başlıyor.
    pub startup: bool,
    pub update: Option<&'a State>,
    /// Kurulu değil; kendini güncelleyemez.
    pub portable: bool,
}

pub fn draw(p: &Painter, c: &Config, look: &Look) -> Result<()> {
    let page = look.page;
    let pages = [
        ('\u{E790}', t("Görünüm", "Appearance")),
        ('\u{E713}', t("Genel", "General")),
        ('\u{E8FD}', t("Sekmeler", "Tabs")),
        ('\u{E765}', t("Arama ve pano", "Search, clipboard")),
        ('\u{E90E}', "Dock"),
        ('\u{E9E9}', t("Dock düğmeleri", "Dock buttons")),
        ('\u{E895}', t("Güncelleme", "Updates")),
    ];
    for (i, (glyph, name)) in pages.into_iter().enumerate() {
        let r = Rect::new(14.0, 20.0 + i as f32 * 44.0, NAV_W - 14.0, 38.0);
        let on = i == page;
        if on {
            p.fill(r, 10.0, p.pal.card)?;
            p.fill(Rect::new(r.x, r.y + 11.0, 3.0, 16.0), 1.5, p.pal.accent)?;
        }
        let ink = if on { p.pal.text } else { p.pal.muted };
        p.icon(glyph, Rect::new(r.x + 12.0, r.y, 22.0, r.h), 15.0, ink)?;
        p.text(name, Rect::new(r.x + 44.0, r.y, r.w - 48.0, r.h - 1.0), 14.0, on, Align::Left, ink)?;
        // Bekleyen sürüm öteki sayfalardan da görünsün.
        if i == UPDATE && !on && look.update.is_some_and(|u| u.offer().is_some()) {
            p.fill(Rect::new(r.x + r.w - 16.0, r.y + 16.0, 6.0, 6.0), 3.0, p.pal.accent)?;
        }
        p.hit(r, Action::Page(i));
    }
    match page {
        0 => appearance(p, c, look.edit),
        1 => general(p, c, look.startup),
        2 => tabs(p, c),
        DOCK => dock(p, c),
        BUTTONS => buttons(p, c),
        UPDATE => updates(p, c, look),
        _ => keys(p, c, look),
    }
}

fn title(p: &Painter, y: f32, s: &str) -> Result<()> {
    p.text(s, Rect::new(LEFT, y, WIDTH, 22.0), 14.0, true, Align::Left, p.pal.text)
}

fn appearance(p: &Painter, c: &Config, edit: Option<&Field>) -> Result<()> {
    title(p, 22.0, t("Tema", "Theme"))?;
    let item = |v: Theme, s| (s, c.theme == v, with(c, |c| c.theme = v));
    widgets::segments(p, Rect::new(LEFT, 50.0, WIDTH, 38.0), &[
        item(Theme::Dark, t("Koyu", "Dark")),
        item(Theme::Light, t("Açık", "Light")),
        item(Theme::System, "Windows"),
    ])?;

    title(p, 116.0, t("Vurgu rengi", "Accent colour"))?;
    let w = WIDTH / Accent::ALL.len() as f32;
    for (i, &a) in Accent::ALL.iter().enumerate() {
        let r = Rect::new(LEFT + i as f32 * w, 146.0, w, 70.0);
        widgets::swatch(p, r, p.pal.tone(a), accent_name(a), c.accent == a, with(c, |c| c.accent = a))?;
    }

    title(p, 244.0, t("Zemin", "Surface"))?;
    let item = |v: Glass, s| (s, c.glass == v, with(c, |c| c.glass = v));
    widgets::segments(p, Rect::new(LEFT, 272.0, WIDTH, 38.0), &[item(Glass::Liquid, "Liquid Glass"), item(Glass::Plain, t("Düz", "Plain"))])?;

    title(p, 334.0, t("Saydamlık", "Transparency"))?;
    let bar = Rect::new(LEFT + 4.0, 360.0, WIDTH - 98.0, 38.0);
    widgets::slider(p, bar, f32::from(c.clear()) / f32::from(CLEAREST), Some(Slider::Clear))?;
    let unit = Rect::new(LEFT + WIDTH - 74.0, 360.0, 74.0, 38.0);
    widgets::number_box(p, unit, c.clear().into(), "%", edit, Action::Edit)?;
    let hint = match c.glass {
        Glass::Liquid if !p.pal.liquid => t("Windows'ta saydamlık efektleri kapalı; düz zemin gösteriliyor.", "Transparency effects are off in Windows, so the surface is plain."),
        Glass::Liquid => t("Arkadaki pencere bulanık görünür. En saydam halde de yazı okunur.", "Blurs what is behind. Text stays readable even at the clearest."),
        Glass::Plain => t("0 tam dolu, 70 en saydam. Adaya ve dock'a uygulanır.", "0 is solid, 70 the clearest. Applies to the island and dock."),
    };
    p.text(hint, Rect::new(LEFT, 404.0, WIDTH, 20.0), 12.0, false, Align::Left, p.pal.muted)
}

fn general(p: &Painter, c: &Config, startup: bool) -> Result<()> {
    title(p, 22.0, t("Dil", "Language"))?;
    widgets::button(p, Rect::new(LEFT + WIDTH - 178.0, 16.0, 178.0, 30.0), t("Tanıtım turunu başlat", "Start the guided tour"), Action::Tour(0))?;
    let item = |v: Lang, s| (s, c.lang == v, with(c, |c| c.lang = v));
    widgets::segments(p, Rect::new(LEFT, 50.0, WIDTH, 38.0), &[
        item(Lang::System, "Windows"),
        item(Lang::Turkish, "Türkçe"),
        item(Lang::English, "English"),
    ])?;

    title(p, 116.0, t("Ada nasıl açılsın?", "How the island opens"))?;
    let item = |v: OpenOn, s| (s, c.open_on == v, with(c, |c| c.open_on = v));
    widgets::segments(p, Rect::new(LEFT, 144.0, WIDTH, 38.0), &[
        item(OpenOn::Hover, t("Üzerine gelince", "On hover")),
        item(OpenOn::Click, t("Tıklayınca", "On click")),
    ])?;

    title(p, 210.0, t("Hangi ekranda?", "Which screen"))?;
    let item = |v: Screen, s| (s, c.screen == v, with(c, |c| c.screen = v));
    widgets::segments(p, Rect::new(LEFT, 238.0, WIDTH, 38.0), &[
        item(Screen::Main, t("Ana ekran", "Main screen")),
        item(Screen::Pointer, t("Farenin olduğu ekran", "Where the pointer is")),
    ])?;

    let r = Rect::new(LEFT, 296.0, WIDTH, 44.0);
    let name = t("Çalan parça kapalı adada görünsün", "Show the song on the closed island");
    widgets::switch_row(p, r, name, c.closed_music, with(c, |c| c.closed_music = !c.closed_music))?;
    let r = Rect::new(LEFT, 346.0, WIDTH, 44.0);
    let name = t("Ses, parlaklık ve Caps Lock bildirimi", "Volume, brightness and Caps Lock popups");
    widgets::switch_row(p, r, name, c.popups, with(c, |c| c.popups = !c.popups))?;
    let r = Rect::new(LEFT, 396.0, WIDTH, 44.0);
    let name = t("Windows açılınca başlat", "Start with Windows");
    widgets::switch_row(p, r, name, startup, Action::Startup(!startup))
}

fn keys(p: &Painter, c: &Config, look: &Look) -> Result<()> {
    title(p, 22.0, t("Kısayollar", "Shortcuts"))?;
    let rows = [
        (t("Aramayı aç", "Open search"), c.search_key, PanelId::Search),
        (t("Panoyu aç", "Open clipboard"), c.clip_key, PanelId::Clipboard),
    ];
    for (i, (name, key, tab)) in rows.into_iter().enumerate() {
        let r = Rect::new(LEFT, 50.0 + i as f32 * 50.0, WIDTH, 44.0);
        let wait = look.capture == Some(i as u8);
        p.fill(r, 10.0, p.pal.card)?;
        p.text(name, Rect::new(r.x + 14.0, r.y, 150.0, r.h - 1.0), 14.0, false, Align::Left, p.pal.text)?;
        let b = Rect::new(r.x + r.w - 250.0, r.y + 6.0, 240.0, r.h - 12.0);
        p.outline(b, 8.0, if wait { 2.0 } else { 1.0 }, if wait { p.pal.accent } else { p.pal.faint })?;
        let s = match key {
            _ if wait => t("Tuşlara bas (Sil: kaldır)", "Press keys (Del: none)").to_string(),
            Some(k) if look.taken[i] => format!("{} {}", k.name(), t("(başka program almış)", "(in use elsewhere)")),
            Some(_) if !c.tabs.contains(&tab) => t("Sekmesi kapalı", "Its tab is off").to_string(),
            Some(k) => k.name(),
            None => t("Yok", "None").to_string(),
        };
        p.text(&s, Rect::new(b.x + 8.0, b.y, b.w - 16.0, b.h - 1.0), 13.0, false, Align::Center, if wait { p.pal.muted } else { p.pal.text })?;
        p.hit(b, Action::Capture(i as u8));
    }
    title(p, 170.0, t("Pano geçmişi", "Clipboard history"))?;
    let r = Rect::new(LEFT, 198.0, WIDTH, 44.0);
    let name = t("Kopyaladıklarımı hatırla", "Remember what I copy");
    widgets::switch_row(p, r, name, c.clip_history, with(c, |c| c.clip_history = !c.clip_history))?;
    let lines = [
        t("Son 100 kopya yalnızca bu bilgisayarda, şifreli durur.", "The last 100 copies stay on this PC, encrypted."),
        t("Parola yöneticilerinden kopyalananlar kaydedilmez.", "Copies from password managers are never kept."),
    ];
    for (i, s) in lines.into_iter().enumerate() {
        p.text(s, Rect::new(LEFT, 250.0 + i as f32 * 20.0, WIDTH, 20.0), 12.0, false, Align::Left, p.pal.muted)?;
    }
    let b = Rect::new(LEFT, 304.0, 220.0, 36.0);
    widgets::button(p, b, t("Sabitlenmeyenleri sil", "Delete unpinned copies"), Action::ClearClips)
}

fn dock(p: &Painter, c: &Config) -> Result<()> {
    title(p, 22.0, "Dock")?;
    let row = |y: f32, name, on, action| widgets::switch_row(p, Rect::new(LEFT, y, WIDTH, 44.0), name, on, action);
    let hint = |y: f32, s| p.text(s, Rect::new(LEFT, y, WIDTH, 20.0), 12.0, false, Align::Left, p.pal.muted);
    row(50.0, t("Ekranın altında dock göster", "Show a dock at the bottom"), c.dock, with(c, |c| c.dock = !c.dock))?;
    hint(98.0, t("Sabitlediğin ve açık olan uygulamalar. Sabitlemek için simgeye sağ tıkla.", "Your pinned and open apps. Right-click an icon to pin it."))?;
    if !c.dock {
        return Ok(());
    }
    row(134.0, t("Kullanmayınca gizle", "Hide when not in use"), c.dock_auto, with(c, |c| c.dock_auto = !c.dock_auto))?;
    hint(182.0, t("İmleç ekranın alt ortasına gelince açılır.", "Move the pointer to the bottom centre to show it."))?;
    row(218.0, t("Windows görev çubuğunu gizle", "Hide the Windows taskbar"), c.dock_alone, with(c, |c| c.dock_alone = !c.dock_alone))?;
    hint(266.0, t("Geçici olarak getirmek için dock'a sağ tıkla.", "Right-click the dock to bring it back for a moment."))?;
    hint(286.0, t("Tünek kapanınca veya çökünce görev çubuğu kendiliğinden geri gelir.", "The taskbar returns by itself when Tünek quits or crashes."))?;
    row(322.0, t("Windows tuşu dock'ta arama açsın", "Windows key opens search on the dock"), c.dock_win, with(c, |c| c.dock_win = !c.dock_win))?;
    hint(370.0, t("Başlat menüsü: dock'taki Başlat'a sağ tıkla veya Ctrl+Esc.", "Start menu: right-click Start on the dock, or press Ctrl+Esc."))
}

fn updates(p: &Painter, c: &Config, look: &Look) -> Result<()> {
    let state = look.update.unwrap_or(&State::Idle);
    title(p, 22.0, &format!("Tünek {}", update::CURRENT))?;
    let v = state.offer().map_or("", |o| &o.version);
    let ready = |v: &str| if crate::i18n::english() { format!("Tünek {v} is available") } else { format!("Tünek {v} hazır") };
    let (line, button) = match state {
        State::Idle => (t("Yeni sürüm var mı diye bakılmadı.", "Not checked yet.").to_string(), Some(t("Şimdi denetle", "Check now"))),
        State::Checking => (t("Bakılıyor…", "Checking…").into(), None),
        State::Latest => (t("En yeni sürümü kullanıyorsun.", "You have the latest version.").into(), Some(t("Yeniden denetle", "Check again"))),
        State::Found(_) if look.portable => (ready(v), Some(t("İndirme sayfasını aç", "Open download page"))),
        State::Found(_) => (ready(v), Some(t("Şimdi güncelle", "Update now"))),
        State::Loading(_, n) => (if crate::i18n::english() { format!("Downloading {v}: {n}%") } else { format!("{v} iniyor: %{n}") }, None),
        State::Ready(..) => (ready(v), Some(t("Şimdi kur", "Install now"))),
        State::Installing(_) => (t("Kuruluyor, Tünek birazdan yeniden açılacak…", "Installing. Tünek will reopen in a moment…").into(), None),
        State::Failed(w, _) => (match w {
            Why::Offline => t("Bağlanılamadı, bir şey değişmedi.", "Could not connect."),
            Why::Untrusted => t("Dosya doğrulanamadı, kurulmadı.", "Could not verify it; not installed."),
            Why::Broken => t("Kurulamadı, eski sürüm çalışıyor.", "Install failed; nothing changed."),
        }.into(), Some(t("Yeniden dene", "Try again"))),
    };
    let r = Rect::new(LEFT, 50.0, WIDTH, 52.0);
    p.fill(r, 12.0, p.pal.card)?;
    p.text(&line, Rect::new(r.x + 14.0, r.y, r.w - if button.is_some() { 200.0 } else { 28.0 }, r.h - 1.0), 14.0, false, Align::Left, p.pal.text)?;
    if let Some(name) = button {
        let b = Rect::new(r.x + r.w - 180.0, r.y + 10.0, 168.0, 32.0);
        if state.offer().is_some() {
            crate::welcome::primary(p, b, name, Action::Update)?;
        } else {
            widgets::button(p, b, name, Action::Update)?;
            p.outline(b, 16.0, 1.0, p.pal.faint)?;
        }
    }
    if let State::Loading(_, n) = state {
        p.fill(Rect::new(r.x + 14.0, r.y + r.h - 9.0, (r.w - 28.0) * f32::from(*n) / 100.0, 3.0), 1.5, p.pal.accent)?;
    }
    let mut y = 116.0;
    if let Some(o) = state.offer() {
        title(p, y, t("Yenilikler", "What's new"))?;
        for (i, s) in o.news().take(4).enumerate() {
            p.text(&format!("•  {s}"), Rect::new(LEFT, y + 26.0 + i as f32 * 22.0, WIDTH, 22.0), 13.0, false, Align::Left, p.pal.muted)?;
        }
        y = 248.0;
    }
    title(p, y, t("Yeni sürüm çıkınca", "When a new version is out"))?;
    let item = |v: Update, s| (s, c.update == v, with(c, |c| c.update = v));
    widgets::segments(p, Rect::new(LEFT, y + 28.0, WIDTH, 38.0), &[
        item(Update::Tell, t("Haber ver", "Tell me")),
        item(Update::Auto, t("Kendiliğinden kur", "Install it")),
        item(Update::Off, t("Bakma", "Don't check")),
    ])?;
    let lines = match c.update {
        Update::Tell => [t("Bildirim gösterilir, kurmak için sen düğmeye basarsın.", "You get a notification and choose when to install."), ""],
        Update::Auto if look.portable => [t("Bu kopya kurulu değil, kendini güncelleyemez; yalnızca haber verir.", "This copy is not installed, so it can only tell you."), ""],
        Update::Auto => [t("İner ve bilgisayar 5 dakika kullanılmayınca kurulur.", "Downloads, then installs once the PC is idle for 5 minutes."), t("Bu sırada dock birkaç saniye kapanıp açılır.", "The dock closes and reopens for a few seconds.")],
        Update::Off => [t("Yalnızca yukarıdaki düğmeye basınca bakılır.", "Checks only when you press the button above."), ""],
    };
    let privacy = t("Açılışta ve günde bir kez GitHub'a bakılır. Hakkında hiçbir bilgi gönderilmez.", "Asks GitHub at start and once a day. Nothing about you is sent.");
    let privacy = if c.update == Update::Off { "" } else { privacy };
    for (i, s) in lines.into_iter().chain([privacy]).filter(|s| !s.is_empty()).enumerate() {
        p.text(s, Rect::new(LEFT, y + 74.0 + i as f32 * 20.0, WIDTH, 20.0), 12.0, false, Align::Left, p.pal.muted)?;
    }
    Ok(())
}

fn item_name(i: Item) -> &'static str {
    match i {
        Item::Tasks => t("Görev görünümü", "Task view"),
        Item::Tray => t("Program simgeleri", "App icons"),
        Item::Lang => t("Klavye dili", "Keyboard language"),
        Item::Net => t("Ağ", "Network"),
        Item::Sound => t("Ses", "Volume"),
        Item::Battery => t("Pil", "Battery"),
        Item::Clock => t("Saat", "Clock"),
        Item::Notes => t("Bildirimler", "Notifications"),
        Item::Desktop => t("Masaüstünü göster", "Show desktop"),
    }
}

fn buttons(p: &Painter, c: &Config) -> Result<()> {
    title(p, 22.0, t("Boyut", "Size"))?;
    let item = |v: DockSize, s| (s, c.dock_size == v, with(c, |c| c.dock_size = v));
    widgets::segments(p, Rect::new(LEFT, 50.0, WIDTH, 38.0), &[
        item(DockSize::Small, t("Küçük", "Small")),
        item(DockSize::Medium, t("Orta", "Medium")),
        item(DockSize::Large, t("Büyük", "Large")),
    ])?;
    title(p, 104.0, t("Yeri", "Position"))?;
    let item = |v: DockSide, s| (s, c.dock_side == v, with(c, |c| c.dock_side = v));
    widgets::segments(p, Rect::new(LEFT, 132.0, WIDTH, 38.0), &[
        item(DockSide::Left, t("Solda", "Left")),
        item(DockSide::Center, t("Ortada", "Centre")),
    ])?;
    title(p, 186.0, t("Düğmeler", "Buttons"))?;
    let w = (WIDTH - 10.0) / 2.0;
    for (i, &b) in Item::ALL.iter().enumerate() {
        let r = Rect::new(LEFT + (i % 2) as f32 * (w + 10.0), 214.0 + (i / 2) as f32 * 42.0, w, 36.0);
        widgets::switch_row(p, r, item_name(b), !c.dock_off.contains(&b), with(c, |c| c.toggle_item(b)))?;
    }
    // Dokuz düğmenin yanında kalan son göz.
    let r = Rect::new(LEFT + w + 10.0, 214.0 + 4.0 * 42.0, w, 36.0);
    widgets::switch_row(p, r, t("Tünek simgeleri", "Tünek icon set"), c.dock_art, with(c, |c| c.dock_art = !c.dock_art))?;
    let s = t("Pil ve klavye dili yalnızca bilgisayarda varsa görünür.", "Battery and keyboard language appear only when present.");
    p.text(s, Rect::new(LEFT, 426.0, WIDTH, 20.0), 12.0, false, Align::Left, p.pal.muted)
}

fn tabs(p: &Painter, c: &Config) -> Result<()> {
    title(p, 22.0, t("Sekmeler ve sıraları", "Tabs and their order"))?;
    // Açık sekmeler kendi sırasıyla, kapalılar altta.
    let b = Rect::new(LEFT + WIDTH - 178.0, 16.0, 178.0, 30.0);
    widgets::button(p, b, t("Özel sekme ekle…", "Add your own tab…"), Action::TabsFolder)?;
    let all = PanelId::all();
    let closed = all.iter().filter(|i| !c.tabs.contains(i));
    let step = ((SIZE.1 - 52.0 - 14.0) / all.len() as f32).min(50.0);
    for (i, &id) in c.tabs.iter().chain(closed).enumerate() {
        let on = i < c.tabs.len();
        let r = Rect::new(LEFT, 52.0 + i as f32 * step, WIDTH, step - 6.0);
        p.fill(r, 10.0, p.pal.card)?;
        let ink = if on { p.pal.text } else { p.pal.muted };
        p.icon(id.glyph(), Rect::new(r.x + 14.0, r.y, 22.0, r.h), 16.0, ink)?;
        p.text(id.name(), Rect::new(r.x + 50.0, r.y, 200.0, r.h - 1.0), 14.0, false, Align::Left, ink)?;
        if on && i > 0 {
            let up = Rect::new(r.x + r.w - 104.0, r.y, 40.0, r.h);
            p.icon('\u{E70E}', up, 13.0, p.pal.muted)?;
            p.hit(up, with(c, |c| c.move_up(i)));
        }
        widgets::switch(p, Rect::new(r.x + r.w - 60.0, r.y, 56.0, r.h), on, with(c, |c| c.toggle(id)))?;
    }
    Ok(())
}
