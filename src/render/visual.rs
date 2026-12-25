//! Adanın görselleri. Boyut ve saydamlık animasyonlarını Windows yürütür;
//! uygulama kare başına iş yapmaz.

use super::core::{Core, Layer};
use super::glass::Backdrop;
use crate::island::layout::{self, CLOSED_H, CLOSED_WIDE, Face, OPEN, TALL_H, WINDOW_H, WINDOW_W};
use crate::island::state::Mode;
use crate::ui::painter::{Hits, Painter};
use crate::ui::theme::Palette;
use std::rc::Rc;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::Foundation::HWND;
use windows::core::{Result, h};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

pub struct Visuals {
    core: Rc<Core>,
    // Bırakılırsa pencere boş kalır.
    _target: DesktopWindowTarget,
    geometry: CompositionRoundedRectangleGeometry,
    root: ContainerVisual,
    /// Bulanık zemin, onun üstünde renk, en üstte kenar ışığı.
    back: Backdrop,
    glass: SpriteVisual,
    rim: ShapeVisual,
    /// Açık temada beyaz pencerenin üstünde de sınırı belli eden ince çizgi.
    edge: CompositionColorBrush,
    tint: CompositionColorBrush,
    closed: Layer,
    open: Layer,
    scale: f32,
}

fn ms(v: i64) -> TimeSpan {
    TimeSpan { duration: v * 10_000 }
}

/// Kenar ışığı. Aynı geometriyi kullandığı için ada büyürken onunla gider.
fn rim(c: &Compositor, shape: &CompositionRoundedRectangleGeometry, edge: &CompositionColorBrush) -> Result<ShapeVisual> {
    let v = c.CreateShapeVisual()?;
    // Çizginin dış yarısı kırpılır; görünen bunun yarısıdır.
    for (width, stops) in [(9.0, [16, 6, 14]), (2.4, [90, 28, 130])] {
        let brush = c.CreateLinearGradientBrush()?;
        brush.SetStartPoint(Vector2 { x: 0.0, y: 0.0 })?;
        brush.SetEndPoint(Vector2 { x: 1.0, y: 1.0 })?;
        for (i, a) in stops.into_iter().enumerate() {
            let white = Color { A: a, R: 255, G: 255, B: 255 };
            brush.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(i as f32 / 2.0, white)?)?;
        }
        let s = c.CreateSpriteShapeWithGeometry(shape)?;
        s.SetStrokeBrush(&brush)?;
        s.SetStrokeThickness(width)?;
        v.Shapes()?.Append(&s)?;
    }
    let s = c.CreateSpriteShapeWithGeometry(shape)?;
    s.SetStrokeBrush(edge)?;
    s.SetStrokeThickness(1.8)?;
    v.Shapes()?.Append(&s)?;
    Ok(v)
}

impl Visuals {
    pub fn new(core: Rc<Core>, hwnd: HWND, scale: f32) -> Result<Self> {
        let target = core.target(hwnd)?;
        let compositor = &core.compositor;
        let root = compositor.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let geometry = compositor.CreateRoundedRectangleGeometry()?;
        root.SetClip(&compositor.CreateGeometricClipWithGeometry(&geometry)?)?;
        let tint = compositor.CreateColorBrush()?;
        let glass = compositor.CreateSpriteVisual()?;
        glass.SetBrush(&tint)?;
        let back = Backdrop::new(&core, hwnd)?;
        let edge = compositor.CreateColorBrush()?;
        let rim = rim(compositor, &geometry, &edge)?;
        let (closed, open) = (core.layer((CLOSED_WIDE, CLOSED_H))?, core.layer((OPEN.0, TALL_H))?);
        let children = root.Children()?;
        children.InsertAtTop(&back.visual)?;
        children.InsertAtTop(&glass)?;
        for l in [&closed, &open] {
            l.visual.SetOpacity(0.0)?;
            children.InsertAtTop(&l.visual)?;
        }
        children.InsertAtTop(&rim)?;
        let mut v = Self { core, _target: target, geometry, root, back, glass, rim, edge, tint, closed, open, scale };
        v.set_scale(scale)?;
        Ok(v)
    }

    pub fn set_glass(&mut self, pal: Palette) -> Result<()> {
        self.back.set(&self.core, pal.liquid)?;
        self.rim.SetIsVisible(pal.liquid)?;
        self.edge.SetColor(Color { A: if pal.light { 48 } else { 0 }, R: 0, G: 0, B: 0 })?;
        let c = pal.glass;
        self.tint.SetColor(Color {
            A: (pal.glass_alpha * 255.0) as u8,
            R: (c >> 16) as u8,
            G: (c >> 8) as u8,
            B: c as u8,
        })
    }

    pub fn set_scale(&mut self, scale: f32) -> Result<()> {
        self.scale = scale;
        let all = Vector2 { x: WINDOW_W * scale, y: WINDOW_H * scale };
        self.root.SetSize(all)?;
        self.back.visual.SetSize(all)?;
        self.glass.SetSize(all)?;
        self.rim.SetSize(all)?;
        for l in [&mut self.closed, &mut self.open] {
            l.set_scale(scale)?;
            // Tam piksele oturmayan yüzey bulanık görünür.
            l.visual.SetOffset(Vector3 { x: ((WINDOW_W - l.size.0) / 2.0 * scale).round(), y: 0.0, z: 0.0 })?;
        }
        Ok(())
    }

    /// Şekli yeni hale götürür. Üst köşeler ekranın dışında kalsın diye şekil
    /// yarıçap kadar yukarıdan başlar: ada kenara asılı görünür.
    pub fn morph(&self, face: Face) -> Result<()> {
        let mode = face.mode;
        let s = self.scale;
        let r = layout::shape(face);
        let radius = layout::radius(mode);
        let opening = mode == Mode::Open;
        self.glide(h!("Offset"), Vector2 { x: r.x * s, y: -radius * s }, opening)?;
        self.glide(h!("Size"), Vector2 { x: r.w * s, y: (r.h + radius) * s }, opening)?;
        self.glide(h!("CornerRadius"), Vector2 { x: radius * s, y: radius * s }, opening)?;
        self.fade(&self.closed, mode == Mode::Closed)?;
        self.fade(&self.open, mode == Mode::Open)
    }

    /// Açılırken hedefi biraz aşıp döner. Windows'un kendi yay animasyonu
    /// kullanılmaz: geometri üzerinde hiç bitmiyor ve boşta %4 işlemci yakıyor.
    fn glide(&self, name: &windows::core::HSTRING, to: Vector2, opening: bool) -> Result<()> {
        let (first, time) = if opening { (1.18, 340) } else { (0.9, 240) };
        let ease = self.core.compositor.CreateCubicBezierEasingFunction(
            Vector2 { x: 0.22, y: first },
            Vector2 { x: 0.36, y: 1.0 },
        )?;
        let a = self.core.compositor.CreateVector2KeyFrameAnimation()?;
        a.InsertKeyFrameWithEasingFunction(1.0, to, &ease)?;
        a.SetDuration(ms(time))?;
        self.geometry.StartAnimation(name, &a)
    }

    fn fade(&self, l: &Layer, on: bool) -> Result<()> {
        let a = self.core.compositor.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, if on { 1.0 } else { 0.0 })?;
        a.SetDuration(ms(if on { 220 } else { 90 }))?;
        l.visual.StartAnimation(h!("Opacity"), &a)
    }

    pub fn draw(&mut self, open: bool, pal: Palette, f: impl FnOnce(&Painter) -> Result<()>) -> Result<Hits> {
        let layer = if open { &mut self.open } else { &mut self.closed };
        self.core.draw(layer, pal, f)
    }

    /// Açık halin yüzeyini ve aygıtın önbelleklerini bırakır.
    pub fn rest(&mut self) -> Result<()> {
        self.open.release()?;
        self.core.rest();
        Ok(())
    }
}
