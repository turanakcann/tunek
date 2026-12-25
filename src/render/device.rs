//! Direct3D/Direct2D aygıtı ve metin fabrikası.

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct2D::{D2D1CreateDevice, ID2D1Device};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGIDevice3};
use windows::core::{Interface, Result};

pub struct Device {
    pub d2d: ID2D1Device,
    pub write: IDWriteFactory,
    dxgi: IDXGIDevice,
}

impl Device {
    pub fn new() -> Result<Self> {
        // Ekran kartı sürücüsü bu sürece 20 MB'tan fazla ekler. Biz yalnızca
        // içerik değişince çizeriz; animasyonu DWM zaten ekran kartında yapar.
        let d3d = make(D3D_DRIVER_TYPE_WARP).or_else(|_| make(D3D_DRIVER_TYPE_HARDWARE))?;
        let dxgi: IDXGIDevice = d3d.cast()?;
        unsafe {
            Ok(Self {
                d2d: D2D1CreateDevice(&dxgi, None)?,
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                dxgi,
            })
        }
    }

    /// Ada kapanınca sürücünün ve Direct2D'nin sakladıklarını geri verir.
    pub fn rest(&self) {
        unsafe {
            self.d2d.ClearResources(0);
            if let Ok(d) = self.dxgi.cast::<IDXGIDevice3>() {
                d.Trim();
            }
        }
    }
}

fn make(kind: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
    let mut out = None;
    unsafe {
        D3D11CreateDevice(
            None, kind, HMODULE::default(),
            // Sürücünün kendi iş parçacıkları bu kadar az çizim için gereksiz bellek.
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
            None, D3D11_SDK_VERSION, Some(&mut out), None, None,
        )?;
    }
    Ok(out.unwrap())
}
