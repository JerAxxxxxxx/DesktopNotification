//! A software-backed window target keeps the dashboard independent of a browser/GPU process.
use crate::widget::render::{Frame, Surface};
use ::windows::{
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::HDC,
        },
    },
    core::{Result, w},
};
use std::collections::HashMap;
use windows_numerics::{Matrix3x2, Vector2};

pub type Area = [f32; 4];

fn label_size(size: u8, scale: f32) -> u8 {
    // The 12-DIP captions need at least 13 pixels at normal desktop size.
    // Keep the smaller calendar tiers distinct without widening body text.
    if size <= 12 && 12. * scale < 13. {
        size + 1
    } else {
        size
    }
}

fn preview_area(x: f32, y: f32, [sx, sy]: [f32; 2], [w, h]: [i32; 2]) -> Area {
    // The widget surface is already rendered at the window's DPI. Only
    // resample if the window had to shrink below its design size.
    if sx < 1. || sy < 1. {
        return [x, y, 102., 102.];
    }
    [
        (x * sx).round() / sx,
        (y * sy).round() / sy,
        w as f32 / sx,
        h as f32 / sy,
    ]
}

fn rect([x, y, w, h]: Area) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn color(rgb: u32) -> D2D1_COLOR_F {
    let c = |n: u32| ((rgb >> n) & 255) as f32 / 255.;
    D2D1_COLOR_F {
        r: c(16),
        g: c(8),
        b: c(0),
        a: 1.,
    }
}
fn bitmap(
    target: &ID2D1DCRenderTarget,
    width: u32,
    height: u32,
    data: &[u8],
) -> Result<ID2D1Bitmap> {
    assert_eq!(data.len(), width as usize * height as usize * 4);
    // SAFETY: CreateBitmap copies the full BGRA buffer before returning.
    unsafe {
        target.CreateBitmap(
            D2D_SIZE_U { width, height },
            Some(data.as_ptr().cast()),
            width * 4,
            &D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.,
                dpiY: 96.,
            },
        )
    }
}
use std::time::Instant;
#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Scene {
    Morning,
    Sunset,
    Soon,
    Night,
}
impl Scene {
    pub fn at(left: Option<i32>, hour: u32) -> Self {
        match left {
            None => Self::Morning,
            Some(..=0) => Self::Night,
            Some(1..=1800) => Self::Soon,
            _ if hour < 12 => Self::Morning,
            _ => Self::Sunset,
        }
    }
}
fn decode(target: &ID2D1DCRenderTarget, bytes: &[u8]) -> Result<ID2D1Bitmap> {
    let mut png = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .map_err(|_| ::windows::core::Error::empty())?;
    let mut pixels = vec![
        0;
        png.output_buffer_size()
            .ok_or_else(::windows::core::Error::empty)?
    ];
    let info = png
        .next_frame(&mut pixels)
        .map_err(|_| ::windows::core::Error::empty())?;
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        let a = p[3] as u16;
        for c in &mut p[..3] {
            *c = ((*c as u16 * a + 127) / 255) as u8;
        }
    }

    bitmap(target, info.width, info.height, &pixels)
}
struct Banner {
    scene: Scene,
    background: ID2D1Bitmap,
    train: Option<ID2D1Bitmap>,
    arrival: Option<Instant>,
}
pub struct Canvas {
    target: ID2D1DCRenderTarget,
    scale: [f32; 2],
    brush: ID2D1SolidColorBrush,
    fonts: HashMap<(u8, bool), IDWriteTextFormat>,
    dw: IDWriteFactory,
    text_error: Option<::windows::core::Error>,
    banner: Option<Banner>,
    pet: Surface,
}
impl Canvas {
    pub fn new(width: u32, height: u32) -> Result<Self> {
        let scale = [width as f32 / 820., height as f32 / 670.];
        // SAFETY: the single dashboard HWND and all resources live on the UI thread.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.,
                dpiY: 96.,
                ..Default::default()
            })?;
            target.SetTransform(&Matrix3x2 {
                M11: scale[0],
                M22: scale[1],
                ..Default::default()
            });
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = target.CreateSolidColorBrush(&color(0), None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            // Smooth horizontal as well as vertical strokes on small Chinese
            // glyphs. Keep system gamma and contrast, with no RGB subpixels.
            if let Ok(params) = dw.CreateRenderingParams().and_then(|system| {
                dw.CreateCustomRenderingParams(
                    system.GetGamma(),
                    system.GetEnhancedContrast(),
                    0.,
                    DWRITE_PIXEL_GEOMETRY_FLAT,
                    DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
                )
            }) {
                target.SetTextRenderingParams(&params);
            }
            let pet = Surface::sized(102, (scale[0] * 96.).round() as u32)?;
            Ok(Self {
                target,
                scale,
                brush,
                dw,
                text_error: None,
                banner: None,
                pet,
                fonts: HashMap::new(),
            })
        }
    }
    pub fn begin(
        &self,
        dc: windows_sys::Win32::Graphics::Gdi::HDC,
        width: i32,
        height: i32,
    ) -> Result<()> {
        unsafe {
            self.target.BindDC(
                HDC(dc),
                &RECT {
                    left: 0,
                    top: 0,
                    right: width,
                    bottom: height,
                },
            )?;
            self.target.BeginDraw();
            self.target.Clear(Some(&color(0xf6f6fb)));
        }
        Ok(())
    }
    pub fn end(&mut self) -> Result<()> {
        unsafe {
            self.target.EndDraw(None, None)?;
        }
        self.text_error.take().map_or(Ok(()), Err)
    }
    pub fn fill(&self, area: Area, r: f32, rgb: u32) {
        unsafe {
            self.brush.SetColor(&color(rgb));
            self.target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect(area),
                    radiusX: r,
                    radiusY: r,
                },
                &self.brush,
            );
        }
    }
    pub fn line(&self, x: f32, y: f32, x2: f32, y2: f32, width: f32, rgb: u32) {
        unsafe {
            self.brush.SetColor(&color(rgb));
            self.target.DrawLine(
                Vector2 { X: x, Y: y },
                Vector2 { X: x2, Y: y2 },
                &self.brush,
                width,
                None,
            );
        }
    }
    pub fn label_size(&self, size: u8) -> u8 {
        label_size(size, self.scale[1])
    }
    pub fn text(&mut self, x: f32, cy: f32, s: &str, size: u8, bold: bool, rgb: u32) {
        let size = self.label_size(size);
        let x = (x * self.scale[0]).round() / self.scale[0];
        // SAFETY: cached formats are immutable and DrawText only borrows this UTF-16 slice.
        unsafe {
            let make_font = || -> Result<IDWriteTextFormat> {
                let f = self.dw.CreateTextFormat(
                    if size >= 40 {
                        w!("Segoe UI")
                    } else {
                        w!("Microsoft YaHei UI")
                    },
                    None,
                    if bold {
                        DWRITE_FONT_WEIGHT_BOLD
                    } else {
                        DWRITE_FONT_WEIGHT_NORMAL
                    },
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size as f32,
                    w!("zh-CN"),
                )?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                Ok(f)
            };
            let font = match self.fonts.entry((size, bold)) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => match make_font() {
                    Ok(f) => e.insert(f),
                    Err(error) => {
                        self.text_error = Some(error);
                        return;
                    }
                },
            };
            self.brush.SetColor(&color(rgb));
            self.target.DrawText(
                &s.encode_utf16().collect::<Vec<_>>(),
                &*font,
                &rect([x, cy - 40., 820., 80.]),
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
    fn blit(&self, b: &ID2D1Bitmap, a: Area) {
        unsafe {
            self.target.DrawBitmap(
                b,
                Some(&rect(a)),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            )
        }
    }
    pub fn moving(&self) -> bool {
        self.banner
            .as_ref()
            .and_then(|b| b.arrival)
            .is_some_and(|t| t.elapsed().as_secs() < 4)
    }
    pub fn city(&mut self, scene: Scene) -> Result<()> {
        if self.banner.as_ref().is_none_or(|b| b.scene != scene) {
            // Keep only the current time of day's artwork decoded.
            let bytes: &[u8] = match scene {
                Scene::Morning => include_bytes!("morning.png"),
                Scene::Sunset => include_bytes!("sunset.png"),
                Scene::Night => include_bytes!("overtime.png"),
                Scene::Soon => include_bytes!("soon.png"),
            };
            let soon = scene == Scene::Soon;
            self.banner = Some(Banner {
                scene,
                background: decode(&self.target, bytes)?,
                train: soon
                    .then(|| decode(&self.target, include_bytes!("train.png")))
                    .transpose()?,
                arrival: (soon && crate::widget::motion_enabled()).then(Instant::now),
            });
        }
        if let Some(b) = &self.banner {
            self.blit(&b.background, [20., 58., 780., 140.]);
            if let Some(train) = &b.train {
                let t = b
                    .arrival
                    .map_or(1., |a| (a.elapsed().as_secs_f32() / 4.).min(1.));
                let dx = 360. * (1. - t).powi(2);
                // Fade in beyond the timer so the train never covers the digits.
                unsafe {
                    self.target.DrawBitmap(
                        train,
                        Some(&rect([453. - dx, 145., 248., 19.])),
                        ((290. - dx) / 200.).clamp(0., 1.),
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    )
                }
            }
        }
        Ok(())
    }
    pub fn pet(&mut self, x: f32, y: f32, frame: &Frame) -> Result<()> {
        self.pet.paint(frame)?;
        let b = bitmap(
            &self.target,
            self.pet.width as u32,
            self.pet.height as u32,
            self.pet.pixels(),
        )?;
        let offset = if frame.skin == crate::model::CountdownSkin::Classic {
            20.
        } else {
            0.
        };
        let area = preview_area(
            x,
            y - offset - 20.,
            self.scale,
            [self.pet.width, self.pet.height],
        );
        self.blit(&b, area);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_labels_grow_at_100_percent_without_widening_body_text() {
        assert_eq!(label_size(12, 1.), 13);
        assert_eq!(label_size(11, 1.), 12);
        assert_eq!(label_size(10, 1.), 11);
        assert_eq!(label_size(13, 1.), 13);
        assert_eq!(label_size(48, 1.), 48);
        assert_eq!(label_size(12, 1.25), 12);
        assert_eq!(label_size(11, 1.5), 11);
    }

    #[test]
    fn clock_preview_maps_one_source_pixel_to_one_screen_pixel() {
        for (width, height, side) in [(820., 670., 102), (1025., 838., 128), (1230., 1005., 153)] {
            let scale = [width / 820., height / 670.];
            for (x, y) in [(535., 331.), (456., 131.)] {
                let [left, top, w, h] = preview_area(x, y, scale, [side, side]);
                assert!((left * scale[0] - (x * scale[0]).round()).abs() < 0.001);
                assert!((top * scale[1] - (y * scale[1]).round()).abs() < 0.001);
                assert!((w * scale[0] - side as f32).abs() < 0.001);
                assert!((h * scale[1] - side as f32).abs() < 0.001);
            }
        }
        // A work area too small for 100% must still contain the preview.
        assert_eq!(
            preview_area(535., 331., [0.9, 0.9], [102, 102]),
            [535., 331., 102., 102.]
        );
    }
}
