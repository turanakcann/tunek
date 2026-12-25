//! Ana ses ve mikrofon düzeyi. Değişiklikleri Windows bildirir.

use super::Bell;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{GUID, PCWSTR, Result, implement};

/// Bizim yaptığımız değişikliğin işareti; ona bildirim gösterilmez.
const OURS: GUID = GUID::from_u128(0x6f0b7c52_3c1e_4a57_9d0e_5b1f0c7a9e21);

/// Zil sesleri: hangi şey değişti.
pub const RING_VOLUME: usize = 0;
pub const RING_MIC: usize = 1;
pub const RING_DEVICE: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub value: f32,
    pub muted: bool,
}

struct Endpoint {
    volume: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        unsafe {
            let _ = self.volume.UnregisterControlChangeNotify(&self.callback);
        }
    }
}

pub struct Audio {
    devices: IMMDeviceEnumerator,
    watcher: IMMNotificationClient,
    bell: Bell,
    /// Hoparlör ve mikrofon; bilgisayarda olmayabilir.
    ends: [Option<Endpoint>; 2],
}

impl Audio {
    pub fn new(bell: Bell) -> Result<Self> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
            let watcher: IMMNotificationClient = Devices { bell }.into();
            devices.RegisterEndpointNotificationCallback(&watcher)?;
            let mut a = Self { devices, watcher, bell, ends: [None, None] };
            a.reconnect();
            Ok(a)
        }
    }

    /// Varsayılan aygıt değişince yeniden bağlanır.
    pub fn reconnect(&mut self) {
        self.ends = [self.connect(eRender, RING_VOLUME).ok(), self.connect(eCapture, RING_MIC).ok()];
    }

    fn connect(&self, flow: EDataFlow, ring: usize) -> Result<Endpoint> {
        unsafe {
            let volume: IAudioEndpointVolume =
                self.devices.GetDefaultAudioEndpoint(flow, eConsole)?.Activate(CLSCTX_INPROC_SERVER, None)?;
            let callback: IAudioEndpointVolumeCallback = Changed { bell: self.bell, ring }.into();
            volume.RegisterControlChangeNotify(&callback)?;
            Ok(Endpoint { volume, callback })
        }
    }

    pub fn level(&self, mic: bool) -> Option<Level> {
        let v = &self.ends[usize::from(mic)].as_ref()?.volume;
        unsafe { Some(Level { value: v.GetMasterVolumeLevelScalar().ok()?, muted: v.GetMute().ok()?.as_bool() }) }
    }

    pub fn set(&self, mic: bool, value: f32) {
        if let Some(e) = &self.ends[usize::from(mic)] {
            unsafe {
                let _ = e.volume.SetMasterVolumeLevelScalar(value.clamp(0.0, 1.0), &OURS);
                // Sesi açmak isteyen, sessizde kalmak istemez.
                if !mic && value > 0.0 {
                    let _ = e.volume.SetMute(false, &OURS);
                }
            }
        }
    }

    pub fn toggle_mute(&self, mic: bool) {
        if let (Some(l), Some(e)) = (self.level(mic), &self.ends[usize::from(mic)]) {
            unsafe {
                let _ = e.volume.SetMute(!l.muted, &OURS);
            }
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        unsafe {
            let _ = self.devices.UnregisterEndpointNotificationCallback(&self.watcher);
        }
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct Changed {
    bell: Bell,
    ring: usize,
}

impl IAudioEndpointVolumeCallback_Impl for Changed_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if !data.is_null() && unsafe { (*data).guidEventContext } != OURS {
            self.bell.ring(self.ring);
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct Devices {
    bell: Bell,
}

impl IMMNotificationClient_Impl for Devices_Impl {
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if role == eConsole {
            self.bell.ring(RING_DEVICE);
        }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}
