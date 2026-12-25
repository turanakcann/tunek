//! Liquid Glass: pencerenin arkasını bulanık ve doygun gösteren zemin.
//! Bulanıklığı DWM ekran kartında yapar; uygulama kare başına iş yapmaz.
//!
//! Gerçek mercek kırılması yok: Windows arka plan fırçasını kaydırmaya izin
//! vermiyor ("Backdrop brushes cannot be transformed"). Kenardaki ışık çizilir.

use super::core::{Core, Layer};
use crate::ui::theme::Palette;
use crate::winver;
use windows::Foundation::{IPropertyValue, PropertyValue, TypedEventHandler};
use windows::Graphics::Effects::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::UI::ViewManagement::UISettings;
use windows::Win32::Foundation::{E_NOTIMPL, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct2D::CLSID_D2D1Saturation;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::Win32::UI::WindowsAndMessaging::{SendNotifyMessageW, WM_SETTINGCHANGE};
use windows::core::{BOOL, GUID, HSTRING, Interface, PCWSTR, Result, h, implement, s, w};
use windows_numerics::Vector2;

/// Camın arkasındaki renkler ne kadar canlansın; 1 olduğu gibi.
const VIVID: f32 = 1.7;

/// Kullanıcı saydamlığı kapattıysa veya pil tasarrufundaysa Windows zemini siyah verir.
pub fn allowed() -> bool {
    UISettings::new().and_then(|s| s.AdvancedEffectsEnabled()).unwrap_or(false)
}

/// Pil tasarrufu bu ayarı `WM_SETTINGCHANGE` göndermeden değiştirir; aynı iletiyle bildirilir.
pub fn watch(hwnd: HWND) -> Result<UISettings> {
    let s = UISettings::new()?;
    let to = hwnd.0 as isize;
    s.AdvancedEffectsEnabledChanged(&TypedEventHandler::new(move |_, _| {
        unsafe {
            let _ = SendNotifyMessageW(HWND(to as _), WM_SETTINGCHANGE, WPARAM(0), LPARAM(0));
        }
        Ok(())
    }))?;
    Ok(s)
}

/// Yalnızca tarif tutar: `implement` nesnenin iş parçacıkları arasında taşınabilmesini ister.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Saturate;

impl IGraphicsEffect_Impl for Saturate_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectSource_Impl for Saturate_Impl {}

impl IGraphicsEffectD2D1Interop_Impl for Saturate_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(CLSID_D2D1Saturation)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(1)
    }
    fn GetProperty(&self, _: u32) -> Result<IPropertyValue> {
        PropertyValue::CreateSingle(VIVID)?.cast()
    }
    fn GetSource(&self, _: u32) -> Result<IGraphicsEffectSource> {
        CompositionEffectSourceParameter::Create(h!("arka"))?.cast()
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

/// Windows 11 bunun için belgeli bir özellik verir; 10'da görev çubuğunun
/// kullandığı belgesiz çağrı gerekir. İkisi de olmazsa zemin siyah kalır.
fn admit(hwnd: HWND, on: bool) -> bool {
    unsafe {
        if winver::is_11() {
            let on = BOOL::from(on);
            return DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, (&raw const on).cast(), 4).is_ok();
        }
        #[repr(C)]
        struct Accent([u32; 4]);
        #[repr(C)]
        struct Data {
            kind: u32,
            value: *mut Accent,
            size: usize,
        }
        const ACCENT_POLICY: u32 = 19;
        const HOST_BACKDROP: u32 = 5;
        type Set = unsafe extern "system" fn(HWND, *mut Data) -> BOOL;
        let Some(f) = GetModuleHandleW(w!("user32.dll")).ok().and_then(|m| GetProcAddress(m, s!("SetWindowCompositionAttribute"))) else {
            return false;
        };
        let f: Set = std::mem::transmute(f);
        let mut a = Accent([if on { HOST_BACKDROP } else { 0 }, 0, 0, 0]);
        f(hwnd, &mut Data { kind: ACCENT_POLICY, value: &mut a, size: size_of::<Accent>() }).as_bool()
    }
}

/// Bir pencerenin bulanık zemini. Düz görünümde fırçası yoktur, bir şey tüketmez.
pub struct Backdrop {
    pub visual: SpriteVisual,
    hwnd: HWND,
    on: bool,
}

impl Backdrop {
    pub fn new(core: &Core, hwnd: HWND) -> Result<Self> {
        Ok(Self { visual: core.compositor.CreateSpriteVisual()?, hwnd, on: false })
    }

    pub fn set(&mut self, core: &Core, on: bool) -> Result<()> {
        if self.on == on {
            return Ok(());
        }
        self.on = on;
        if !on || !admit(self.hwnd, true) {
            admit(self.hwnd, false);
            return self.visual.SetBrush(None::<&CompositionBrush>);
        }
        let c = &core.compositor;
        let brush = c.CreateEffectFactory(&IGraphicsEffect::from(Saturate))?.CreateBrush()?;
        brush.SetSourceParameter(h!("arka"), &c.CreateHostBackdropBrush()?)?;
        self.visual.SetBrush(&brush)
    }
}

/// Dock ve üstünde açılan pencerelerin görsel ağacı: altta cam, üstte içerik.
pub struct Pane {
    pub root: ContainerVisual,
    back: Backdrop,
    shape: CompositionRoundedRectangleGeometry,
    _target: DesktopWindowTarget,
}

impl Pane {
    pub fn new(core: &Core, hwnd: HWND) -> Result<Self> {
        let target = core.target(hwnd)?;
        let c = &core.compositor;
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let back = Backdrop::new(core, hwnd)?;
        let shape = c.CreateRoundedRectangleGeometry()?;
        back.visual.SetClip(&c.CreateGeometricClipWithGeometry(&shape)?)?;
        Ok(Self { root, back, shape, _target: target })
    }

    /// İçerik yüzeyi değişti.
    pub fn hold(&self, l: &Layer) -> Result<()> {
        let all = self.root.Children()?;
        all.RemoveAll()?;
        all.InsertAtTop(&self.back.visual)?;
        all.InsertAtTop(&l.visual)
    }

    /// `size` ve `radius` DIP. Zemin, çizilen kenarın dışına taşmasın diye yarım birim içeridedir.
    pub fn fit(&mut self, core: &Core, pal: Palette, size: (f32, f32), radius: f32, scale: f32) -> Result<()> {
        self.back.set(core, pal.liquid)?;
        self.back.visual.SetSize(Vector2 { x: size.0 * scale, y: size.1 * scale })?;
        let half = 0.5 * scale;
        self.shape.SetOffset(Vector2 { x: half, y: half })?;
        self.shape.SetSize(Vector2 { x: size.0 * scale - 2.0 * half, y: size.1 * scale - 2.0 * half })?;
        self.shape.SetCornerRadius(Vector2 { x: radius * scale, y: radius * scale })
    }
}
