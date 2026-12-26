//! Bir tıklamanın veya sürüklemenin yapacağı iş.

use crate::config::Config;
use crate::panels::{Act, PanelId};
use crate::services::devices::RadioId;
use crate::services::media::Cmd;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    /// Ayarlardaki saydamlık.
    Clear,
    Volume,
    Mic,
    Brightness(usize),
    Seek,
    /// Ses panelinde bir uygulama.
    Voice(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Tab(PanelId),
    Settings,
    /// Ayarlar penceresinde sayfa.
    Page(usize),
    /// Değişiklik uygulanmış yeni ayarlar.
    Set(Config),
    Slide(Slider),
    /// Saydamlığı elle yazma.
    Edit,
    Media(Cmd),
    /// Hoparlör (`false`) veya mikrofon (`true`) sessizliğini çevirir.
    Mute(bool),
    Radio(RadioId, bool),
    /// Açık sekmenin kendi düğmesi.
    Panel(Act),
    /// Sekmenin metin kutusu.
    Text(u8),
    /// Ayarlarda yeni kısayol bekle (0: arama, 1: pano).
    Capture(u8),
    /// Özel sekmelerin klasörünü açar.
    TabsFolder,
    /// Windows açılınca başlama.
    Startup(bool),
    /// Güncelleme düğmesi: duruma göre denetler, indirip kurar veya sayfayı açar.
    Update,
    /// Tanıtım turunun adımı; sonuncudan sonrası turu bitirir.
    Tour(usize),
    /// Kurulum seçenekleri: devam et (`true`) veya vazgeç.
    Finish(bool),
    /// Sabitlenmeyen pano kayıtlarını siler.
    ClearClips,
}
