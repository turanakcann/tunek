//! `data\config.toml`: her anahtar isteğe bağlıdır, tanınmayan değer
//! varsayılana döner, geri kalanı yine geçerlidir.

use crate::hotkey::Hotkey;
use crate::panels::PanelId;
use std::path::{Path, PathBuf};
use std::{fs, io};
use toml::{Table, Value};

/// Dosyadaki adıyla birlikte bir seçenek listesi.
macro_rules! choice {
    ($(#[$doc:meta])* $name:ident { $($item:ident = $key:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($item),+ }
        impl $name {
            pub const ALL: &[Self] = &[$(Self::$item),+];
            pub fn key(self) -> &'static str { match self { $(Self::$item => $key),+ } }
            pub fn from_key(key: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|c| c.key() == key)
            }
        }
    };
}

choice!(Theme { Dark = "koyu", Light = "acik", System = "sistem" });
choice!(Accent { Amber = "kehribar", Blue = "mavi", Green = "yesil", Purple = "mor", Orange = "turuncu" });
choice!(
    /// Pencerelerin zemini: arkası bulanık cam veya düz renk.
    Glass { Liquid = "sivi", Plain = "duz" }
);
choice!(Lang { System = "sistem", Turkish = "tr", English = "en" });
choice!(OpenOn { Hover = "uzerine", Click = "tikla" });
choice!(Screen { Main = "ana", Pointer = "fare" });

choice!(
    /// Yeni sürüm çıkınca ne olsun?
    Update { Tell = "haber", Auto = "kendiliginden", Off = "kapali" }
);

choice!(DockSize { Small = "kucuk", Medium = "orta", Large = "buyuk" });
choice!(DockSide { Center = "orta", Left = "sol" });
choice!(
    /// Dock'ta açılıp kapatılabilen düğmeler.
    Item {
        Tasks = "gorev_gorunumu", Tray = "simgeler", Lang = "dil", Net = "ag", Sound = "ses", Battery = "pil",
        Clock = "saat", Notes = "bildirimler", Desktop = "masaustu",
    }
);

impl DockSize {
    pub fn factor(self) -> f32 {
        match self {
            Self::Small => 0.85,
            Self::Medium => 1.0,
            Self::Large => 1.2,
        }
    }
}

pub const OPACITY: (u8, u8) = (30, 100);
/// Kullanıcı saydamlık görür, dosyada opaklık durur.
pub const CLEAREST: u8 = OPACITY.1 - OPACITY.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub theme: Theme,
    pub accent: Accent,
    pub glass: Glass,
    pub opacity: u8,
    /// Liquid Glass'ın kendi saydamlığı, 0..=`CLEAREST`. En üstte bile yazı okunur.
    pub liquid_clear: u8,
    pub lang: Lang,
    pub open_on: OpenOn,
    pub screen: Screen,
    /// Çalan parça kapalı adada görünsün.
    pub closed_music: bool,
    /// Ses, parlaklık ve Caps Lock değişince kısa bildirim.
    pub popups: bool,
    /// Aramayı ve panoyu açan genel kısayollar.
    pub search_key: Option<Hotkey>,
    pub clip_key: Option<Hotkey>,
    pub clip_history: bool,
    pub update: Update,
    pub dock: bool,
    /// Kullanılmayınca kenara gizlenir.
    pub dock_auto: bool,
    /// Windows görev çubuğu gizlenir.
    pub dock_alone: bool,
    /// Windows tuşu Başlat yerine dock'un aramasını açar.
    pub dock_win: bool,
    pub dock_size: DockSize,
    pub dock_side: DockSide,
    /// Tünek'in kendi uygulama simgeleri.
    pub dock_art: bool,
    /// Gösterilmeyen düğmeler.
    pub dock_off: Vec<Item>,
    /// Açık sekmeler, sırasıyla. Hiç boş olmaz.
    pub tabs: Vec<PanelId>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            accent: Accent::Amber,
            glass: Glass::Liquid,
            opacity: 93,
            liquid_clear: CLEAREST,
            lang: Lang::System,
            open_on: OpenOn::Hover,
            screen: Screen::Main,
            closed_music: true,
            popups: true,
            search_key: Hotkey::parse("Alt+Space"),
            clip_key: None,
            clip_history: true,
            update: Update::Tell,
            dock: false,
            dock_auto: true,
            dock_alone: false,
            dock_win: true,
            dock_size: DockSize::Medium,
            dock_side: DockSide::Center,
            dock_art: true,
            dock_off: vec![Item::Tasks],
            tabs: PanelId::BUILTIN.to_vec(),
        }
    }
}

impl Config {
    /// Yeni kurulumun ayarları: dock hep görünür ve Windows çubuğunun yerini
    /// alır. `default` ise eksik anahtarlar içindir ve temkinlidir: eski bir
    /// ayar dosyası güncellemeden sonra kimsenin görev çubuğunu gizlemesin.
    pub fn fresh() -> Self {
        Self { dock: true, dock_auto: false, dock_alone: true, ..Self::default() }
    }

    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        let t: Table = text.parse()?;
        let word = |k: &str| t.get(k).and_then(Value::as_str);
        let flag = |k: &str, d: bool| t.get(k).and_then(Value::as_bool).unwrap_or(d);
        let d = Self::default();
        let mut tabs = Vec::new();
        for id in t.get("sekmeler").and_then(Value::as_array).into_iter().flatten() {
            if let Some(id) = id.as_str().and_then(PanelId::from_key).filter(|i| !tabs.contains(i)) {
                tabs.push(id);
            }
        }
        Ok(Self {
            theme: word("tema").and_then(Theme::from_key).unwrap_or(d.theme),
            accent: word("renk").and_then(Accent::from_key).unwrap_or(d.accent),
            opacity: t.get("opaklik").and_then(Value::as_integer)
                .map_or(d.opacity, |v| v.clamp(OPACITY.0.into(), OPACITY.1.into()) as u8),
            glass: word("cam").and_then(Glass::from_key).unwrap_or(d.glass),
            liquid_clear: t.get("cam_saydamligi").and_then(Value::as_integer)
                .map_or(d.liquid_clear, |v| v.clamp(0, CLEAREST.into()) as u8),
            lang: word("dil").and_then(Lang::from_key).unwrap_or(d.lang),
            open_on: word("acilma").and_then(OpenOn::from_key).unwrap_or(d.open_on),
            screen: word("ekran").and_then(Screen::from_key).unwrap_or(d.screen),
            closed_music: flag("kapali_muzik", d.closed_music),
            popups: flag("bildirimler", d.popups),
            // Boş yazı kısayolu kapatır.
            search_key: word("arama_kisayolu").map_or(d.search_key, Hotkey::parse),
            clip_key: word("pano_kisayolu").map_or(d.clip_key, Hotkey::parse),
            clip_history: flag("pano_gecmisi", d.clip_history),
            update: word("guncelleme").and_then(Update::from_key).unwrap_or(d.update),
            dock: flag("dock", d.dock),
            dock_auto: flag("dock_gizlenir", d.dock_auto),
            dock_alone: flag("gorev_cubugunu_gizle", d.dock_alone),
            dock_win: flag("windows_tusu_arama", d.dock_win),
            dock_size: word("dock_boyu").and_then(DockSize::from_key).unwrap_or(d.dock_size),
            dock_art: flag("dock_tunek_simgeleri", d.dock_art),
            dock_side: word("dock_yeri").and_then(DockSide::from_key).unwrap_or(d.dock_side),
            dock_off: t.get("dock_gizli_dugmeler").and_then(Value::as_array)
                .map_or(d.dock_off, |l| l.iter().filter_map(|i| Item::from_key(i.as_str()?)).collect()),
            tabs: if tabs.is_empty() { d.tabs } else { tabs },
        })
    }

    pub fn write(&self) -> String {
        let mut t = Table::new();
        let mut put = |k: &str, v: Value| t.insert(k.into(), v);
        put("tema", self.theme.key().into());
        put("renk", self.accent.key().into());
        put("opaklik", i64::from(self.opacity).into());
        put("cam", self.glass.key().into());
        put("cam_saydamligi", i64::from(self.liquid_clear).into());
        put("dil", self.lang.key().into());
        put("acilma", self.open_on.key().into());
        put("ekran", self.screen.key().into());
        put("kapali_muzik", self.closed_music.into());
        put("bildirimler", self.popups.into());
        let name = |k: Option<Hotkey>| Value::from(k.map_or(String::new(), |k| k.name()));
        put("arama_kisayolu", name(self.search_key));
        put("pano_kisayolu", name(self.clip_key));
        put("pano_gecmisi", self.clip_history.into());
        put("guncelleme", self.update.key().into());
        put("dock", self.dock.into());
        put("dock_gizlenir", self.dock_auto.into());
        put("gorev_cubugunu_gizle", self.dock_alone.into());
        put("windows_tusu_arama", self.dock_win.into());
        put("dock_boyu", self.dock_size.key().into());
        put("dock_tunek_simgeleri", self.dock_art.into());
        put("dock_yeri", self.dock_side.key().into());
        put("dock_gizli_dugmeler", Value::Array(self.dock_off.iter().map(|i| i.key().into()).collect()));
        put("sekmeler", Value::Array(self.tabs.iter().map(|i| i.key().into()).collect()));
        t.to_string()
    }

    /// Seçili zeminin saydamlığı, yüzde: 0 dolu, `CLEAREST` en saydam.
    pub fn clear(&self) -> u8 {
        match self.glass {
            Glass::Liquid => self.liquid_clear,
            Glass::Plain => OPACITY.1 - self.opacity,
        }
    }

    pub fn set_clear(&mut self, percent: u32) {
        let v = percent.min(CLEAREST.into()) as u8;
        match self.glass {
            Glass::Liquid => self.liquid_clear = v,
            Glass::Plain => self.opacity = OPACITY.1 - v,
        }
    }

    /// Sekmeyi açar veya kapatır; son kalan kapatılamaz.
    pub fn toggle(&mut self, id: PanelId) {
        match self.tabs.iter().position(|t| *t == id) {
            Some(i) if self.tabs.len() > 1 => {
                self.tabs.remove(i);
            }
            Some(_) => {}
            None => self.tabs.push(id),
        }
    }

    pub fn toggle_item(&mut self, i: Item) {
        match self.dock_off.iter().position(|o| *o == i) {
            Some(at) => {
                self.dock_off.remove(at);
            }
            None => self.dock_off.push(i),
        }
    }

    pub fn move_up(&mut self, i: usize) {
        if i > 0 && i < self.tabs.len() {
            self.tabs.swap(i - 1, i);
        }
    }

    /// `None`: dosya yok veya okunamıyor.
    pub fn load(dir: &Path) -> Option<Self> {
        Self::parse(&fs::read_to_string(dir.join(FILE)).ok()?).ok()
    }

    /// Ya tamamı yazılır ya hiçbiri. Okunamayan eski dosya `.bad` olarak kalır.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join(FILE);
        if path.exists() && Self::load(dir).is_none() {
            fs::copy(&path, dir.join("config.toml.bad"))?;
        }
        let part = dir.join("config.toml.part");
        fs::write(&part, self.write())?;
        fs::rename(part, path)
    }
}

const FILE: &str = "config.toml";

/// Her şey exe'nin yanındaki `data` klasöründe durur.
pub fn data_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent().unwrap_or(Path::new(".")).join("data")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yazilan_ayar_aynen_okunur() {
        let c = Config {
            theme: Theme::Light, accent: Accent::Purple, glass: Glass::Plain, opacity: 80, liquid_clear: 12, lang: Lang::English,
            open_on: OpenOn::Click, screen: Screen::Pointer, closed_music: false, popups: false, search_key: None,
            clip_key: Hotkey::parse("Ctrl+Alt+V"), clip_history: false, update: Update::Auto,
            dock: true, dock_auto: false, dock_alone: true, dock_win: false,
            dock_size: DockSize::Large, dock_side: DockSide::Left, dock_art: false, dock_off: vec![Item::Clock, Item::Net],
            tabs: vec![PanelId::Notes, PanelId::Today],
        };
        assert_eq!(Config::parse(&c.write()).unwrap(), c);
    }

    #[test]
    fn bozuk_deger_digerlerini_bozmaz() {
        let c = Config::parse("tema = 5\nrenk = 'mavi'\nopaklik = 3\nsekmeler = ['yok', 'notlar', 'notlar']").unwrap();
        assert_eq!((c.theme, c.accent, c.opacity), (Theme::Dark, Accent::Blue, 30));
        assert_eq!(c.tabs, [PanelId::Notes]);
        assert_eq!(Config::parse("").unwrap(), Config::default());
        assert!(Config::parse("tema = = ").is_err());
    }

    #[test]
    fn yeni_kurulum_docku_acar_eski_dosya_acmaz() {
        let c = Config::fresh();
        assert!(c.dock && !c.dock_auto && c.dock_alone && c.dock_win && c.dock_art);
        assert_eq!((c.accent, c.dock_side), (Accent::Amber, DockSide::Center));
        assert_eq!(Config::parse(&c.write()).unwrap(), c);
        let old = Config::parse("tema = 'koyu'").unwrap();
        assert!(!old.dock && !old.dock_alone);
    }

    #[test]
    fn saydamlik_sinirda_kalir() {
        let mut c = Config { glass: Glass::Plain, ..Config::default() };
        assert_eq!(c.clear(), 7);
        c.set_clear(250);
        assert_eq!((c.clear(), c.opacity), (70, 30));
        c.set_clear(0);
        assert_eq!(c.opacity, 100);
        // İki zemin birbirinin saydamlığını değiştirmez.
        c.glass = Glass::Liquid;
        c.set_clear(20);
        assert_eq!((c.clear(), c.opacity), (20, 100));
    }

    #[test]
    fn son_sekme_kapanmaz_ve_siralama_calisir() {
        let mut c = Config { tabs: vec![PanelId::Today], ..Config::default() };
        c.toggle(PanelId::Today);
        assert_eq!(c.tabs, [PanelId::Today]);
        c.toggle(PanelId::Music);
        c.move_up(1);
        c.move_up(0);
        assert_eq!(c.tabs, [PanelId::Music, PanelId::Today]);
    }

    #[test]
    fn okunamayan_dosya_saklanir() {
        let dir = std::env::temp_dir().join(format!("tunek-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), "bozuk = = 1").unwrap();
        assert!(Config::load(&dir).is_none());
        Config::default().save(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("config.toml.bad")).unwrap(), "bozuk = = 1");
        assert_eq!(Config::load(&dir), Some(Config::default()));
        fs::remove_dir_all(dir).unwrap();
    }
}
