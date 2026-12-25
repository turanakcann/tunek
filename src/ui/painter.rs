//! Direct2D üzerinde ince bir çizim katmanı. Ölçüler DIP.

use super::theme::{self, Palette};
use crate::action::Action;
use crate::island::layout::Rect;
use crate::services::media::Cover;
use std::cell::RefCell;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::{HSTRING, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Painter<'a> {
    pub dc: &'a ID2D1DeviceContext,
    pub write: &'a IDWriteFactory,
    pub pal: Palette,
    pub hits: RefCell<Hits>,
}

/// Tıklanabilir yerler; çizerken toplanır, üstteki sonra eklenendir.
#[derive(Default)]
pub struct Hits(Vec<(Rect, Action)>);

impl Hits {
    pub fn at(&self, x: f32, y: f32) -> Option<(Rect, Action)> {
        self.0.iter().rev().find(|(r, _)| r.contains(x, y)).cloned()
    }
}

impl Painter<'_> {
    /// Bütün yüzeyi tek renge boyar; saydam olmayan pencereler için.
    pub fn clear(&self, color: u32) {
        unsafe { self.dc.Clear(Some(&theme::rgba(color, 1.0))) };
    }

    pub fn hit(&self, r: Rect, action: Action) {
        self.hits.borrow_mut().0.push((r, action));
    }

    /// Resmin ortasından kare kesip yuvarlak köşeli çizer.
    pub fn image(&self, i: &Cover, r: Rect, radius: f32) -> Result<()> {
        let scale = (r.w / i.w as f32).max(r.h / i.h as f32);
        unsafe {
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            let size = D2D_SIZE_U { width: i.w, height: i.h };
            let target: &ID2D1RenderTarget = self.dc;
            let bitmap = target.CreateBitmap(size, Some(i.pixels.as_ptr().cast()), i.w * 4, &props)?;
            let brush = target.CreateBitmapBrush(&bitmap, None, None)?;
            brush.SetTransform(&Matrix3x2 {
                m11: scale, m12: 0.0, m21: 0.0, m22: scale,
                m31: r.x + (r.w - i.w as f32 * scale) / 2.0,
                m32: r.y + (r.h - i.h as f32 * scale) / 2.0,
            });
            let shape = D2D1_ROUNDED_RECT { rect: d2d(r), radiusX: radius, radiusY: radius };
            self.dc.FillRoundedRectangle(&shape, &brush);
        }
        Ok(())
    }

    /// Metin kutularının yazı biçimi; `wrap` satır kaydırır.
    pub fn format(&self, size: f32, wrap: bool) -> Result<IDWriteTextFormat> {
        unsafe {
            let f = self.write.CreateTextFormat(
                &HSTRING::from(theme::text_font()), None, DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("tr-TR"),
            )?;
            f.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            if !wrap {
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            }
            Ok(f)
        }
    }

    pub fn layout(&self, l: &IDWriteTextLayout, x: f32, y: f32, color: D2D1_COLOR_F) -> Result<()> {
        unsafe {
            let brush = self.dc.CreateSolidColorBrush(&color, None)?;
            let target: &ID2D1RenderTarget = self.dc;
            target.DrawTextLayout(Vector2 { x, y }, l, &brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
        Ok(())
    }

    /// `r` dışına taşan çizim görünmez.
    pub fn clipped(&self, r: Rect, f: impl FnOnce() -> Result<()>) -> Result<()> {
        unsafe { self.dc.PushAxisAlignedClip(&d2d(r), D2D1_ANTIALIAS_MODE_ALIASED) };
        let done = f();
        unsafe { self.dc.PopAxisAlignedClip() };
        done
    }

    /// Yazının kaplayacağı genişlik.
    pub fn width(&self, s: &str, size: f32) -> Result<f32> {
        let wide: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let mut m = DWRITE_TEXT_METRICS::default();
            self.write.CreateTextLayout(&wide, &self.format(size, false)?, 9999.0, 99.0)?.GetMetrics(&mut m)?;
            Ok(m.widthIncludingTrailingWhitespace)
        }
    }

    /// Pencere zemini. `least`: düz görünümde yazının okunduğu en az doluluk.
    /// Camda kenar daha saydamdır ve ışık alır; ortası yazı için dolar.
    pub fn sheet(&self, r: Rect, radius: f32, least: f32) -> Result<()> {
        let c = self.pal;
        if !c.liquid {
            self.fill(r, radius, theme::rgba(c.glass, c.glass_alpha.max(least)))?;
            return self.outline(r, radius, 1.0, theme::rgba(if c.light { 0 } else { 0xFFFFFF }, 0.12));
        }
        // Üst üste binen katmanlar ortada tam `glass_alpha` eder.
        const STEPS: i32 = 5;
        let each = 1.0 - (1.0 - c.glass_alpha).powf(1.0 / STEPS as f32);
        for i in 0..STEPS {
            let d = i as f32;
            self.fill(r.inset(d), (radius - d).max(1.0), theme::rgba(c.glass, each))?;
        }
        let white = |a| theme::rgba(0xFFFFFF, a);
        let top = Rect::new(r.x, r.y, r.w, (r.h * 0.5).min(90.0));
        unsafe {
            let shape = D2D1_ROUNDED_RECT { rect: d2d(r), radiusX: radius, radiusY: radius };
            let sheen = self.gradient((top.x, top.y), (top.x, top.y + top.h), &[(0.0, white(theme::SHEEN)), (1.0, white(0.0))])?;
            self.dc.FillRoundedRectangle(&shape, &sheen);
            if c.light {
                self.dc.DrawRoundedRectangle(&shape, &self.dc.CreateSolidColorBrush(&theme::rgba(0, 0.16), None)?, 1.0, None);
            }
            // Işık sol üstten gelir, sağ altta yansır.
            let rim = [(0.0, white(0.75)), (0.35, white(0.12)), (0.65, white(0.08)), (1.0, white(0.5))];
            let rim = self.gradient((r.x, r.y), (r.x + r.w, r.y + r.h), &rim)?;
            let i = r.inset(if c.light { 1.0 } else { 0.0 });
            let shape = D2D1_ROUNDED_RECT { rect: d2d(i), radiusX: radius - 0.5, radiusY: radius - 0.5 };
            self.dc.DrawRoundedRectangle(&shape, &rim, 1.2, None);
        }
        Ok(())
    }

    fn gradient(&self, from: (f32, f32), to: (f32, f32), stops: &[(f32, D2D1_COLOR_F)]) -> Result<ID2D1LinearGradientBrush> {
        let stops: Vec<_> = stops.iter().map(|&(position, color)| D2D1_GRADIENT_STOP { position, color }).collect();
        let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { x: from.0, y: from.1 }, endPoint: Vector2 { x: to.0, y: to.1 },
        };
        unsafe {
            let target: &ID2D1RenderTarget = self.dc;
            let stops = target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            target.CreateLinearGradientBrush(&line, None, &stops)
        }
    }

    pub fn outline(&self, r: Rect, radius: f32, width: f32, color: D2D1_COLOR_F) -> Result<()> {
        unsafe {
            let brush = self.dc.CreateSolidColorBrush(&color, None)?;
            let shape = D2D1_ROUNDED_RECT { rect: d2d(r), radiusX: radius, radiusY: radius };
            self.dc.DrawRoundedRectangle(&shape, &brush, width, None);
        }
        Ok(())
    }

    pub fn fill(&self, r: Rect, radius: f32, color: D2D1_COLOR_F) -> Result<()> {
        unsafe {
            let brush = self.dc.CreateSolidColorBrush(&color, None)?;
            let shape = D2D1_ROUNDED_RECT { rect: d2d(r), radiusX: radius, radiusY: radius };
            self.dc.FillRoundedRectangle(&shape, &brush);
        }
        Ok(())
    }

    pub fn text(&self, s: &str, r: Rect, size: f32, bold: bool, align: Align, color: D2D1_COLOR_F) -> Result<()> {
        self.put(s, theme::text_font(), r, size, bold, align, false, color)
    }

    /// Kutuya sığdığı kadar satır; üstten başlar.
    pub fn lines(&self, s: &str, r: Rect, size: f32, color: D2D1_COLOR_F) -> Result<()> {
        self.put(s, theme::text_font(), r, size, false, Align::Left, true, color)
    }

    pub fn icon(&self, glyph: char, r: Rect, size: f32, color: D2D1_COLOR_F) -> Result<()> {
        self.put(glyph.encode_utf8(&mut [0; 4]), theme::icon_font(), r, size, false, Align::Center, false, color)
    }

    #[allow(clippy::too_many_arguments)]
    fn put(&self, s: &str, font: &str, r: Rect, size: f32, bold: bool, align: Align, wrap: bool, color: D2D1_COLOR_F) -> Result<()> {
        let weight = if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let wide: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let f = self.write.CreateTextFormat(
                &HSTRING::from(font), None, weight,
                DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("tr-TR"),
            )?;
            f.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(if wrap { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER })?;
            f.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            // Sığmayan yazı ortadan kesilmek yerine üç noktayla biter.
            let trim = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
            f.SetTrimming(&trim, &self.write.CreateEllipsisTrimmingSign(&f)?)?;
            let brush = self.dc.CreateSolidColorBrush(&color, None)?;
            self.dc.DrawText(&wide, &f, &d2d(r), &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
        }
        Ok(())
    }
}

fn d2d(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h }
}
