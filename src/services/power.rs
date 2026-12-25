//! Pil, kalan süre ve Windows'un güç kipi.

use crate::dock::status::{self, Battery};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::core::GUID;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Saver,
    Balanced,
    Fast,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub battery: Option<Battery>,
    /// Pilde kalan saniye; Windows hesaplayana kadar yoktur.
    pub left: Option<u32>,
    pub plugged: bool,
    /// Pil tasarrufu açık.
    pub saver: bool,
    /// Bu Windows'ta kip yoksa `None`.
    pub mode: Option<Mode>,
}

const SAVER: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const FAST: GUID = GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238);

// Ayarlar > Güç'teki "Güç kipi"nin kendisi. Belgesizdir ama Windows 10
// 1709'dan beri aynıdır ve yönetici izni istemez.
windows::core::link!("powrprof.dll" "system" fn PowerGetActualOverlayScheme(scheme: *mut GUID) -> u32);
windows::core::link!("powrprof.dll" "system" fn PowerSetActiveOverlayScheme(scheme: GUID) -> u32);

pub fn read() -> State {
    let mut s = SYSTEM_POWER_STATUS::default();
    let known = unsafe { GetSystemPowerStatus(&mut s).is_ok() };
    let mut g = GUID::zeroed();
    let mode = unsafe { PowerGetActualOverlayScheme(&mut g) == 0 }.then(|| match g {
        SAVER => Mode::Saver,
        g if g == GUID::zeroed() => Mode::Balanced,
        // Windows 10'un "daha iyi" ve "en iyi başarım" basamakları.
        _ => Mode::Fast,
    });
    State {
        battery: status::battery(),
        left: (known && s.BatteryLifeTime != u32::MAX).then_some(s.BatteryLifeTime),
        plugged: known && s.ACLineStatus == 1,
        saver: known && s.SystemStatusFlag == 1,
        mode,
    }
}

/// Uygulandıysa `true`.
pub fn set(m: Mode) -> bool {
    let g = match m {
        Mode::Saver => SAVER,
        Mode::Balanced => GUID::zeroed(),
        Mode::Fast => FAST,
    };
    unsafe { PowerSetActiveOverlayScheme(g) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "gerçek güç kipini kısaca değiştirir, eskisine döner"]
    fn gercek_guc_kipi() {
        let old = read();
        println!("{old:?}");
        for m in [Mode::Saver, Mode::Fast, Mode::Balanced] {
            println!("{m:?} {} -> {:?}", set(m), read().mode);
        }
        set(old.mode.unwrap());
        assert_eq!(read().mode, old.mode);
    }
}
