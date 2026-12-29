//! One premultiplied BGRA surface for both the layered HWND and the comparison page.
use crate::model::CountdownSkin as Skin;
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
    core::{Error, Result, w},
};
use std::{collections::HashMap, io::Cursor, ptr::null_mut};
use windows_sys::Win32::Graphics::Gdi as gdi;

const FORMAT: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT {
    format: DXGI_FORMAT_B8G8R8A8_UNORM,
    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
};
fn color(rgb: u32) -> D2D1_COLOR_F {
    let channel = |n: u32| ((rgb >> n) & 255) as f32 / 255.;
    D2D1_COLOR_F {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.,
    }
}

struct Dib {
    dc: gdi::HDC,
    bitmap: gdi::HBITMAP,
    bits: *mut u8,
}
impl Dib {
    fn new(width: i32, height: i32) -> Result<Self> {
        let info = gdi::BITMAPINFO {
            bmiHeader: gdi::BITMAPINFOHEADER {
                biSize: size_of::<gdi::BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: the top-down 32-bit DIB is selected only into our private memory DC.
        unsafe {
            let dc = gdi::CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(Error::from_thread());
            }
            let mut bits = null_mut();
            let bitmap =
                gdi::CreateDIBSection(dc, &info, gdi::DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let result = Self {
                dc,
                bitmap,
                bits: bits.cast(),
            };
            if bitmap.is_null() || gdi::SelectObject(dc, bitmap).is_null() {
                return Err(Error::from_thread());
            }
            Ok(result)
        }
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: deleting our DC deselects the bitmap before we free it.
        unsafe {
            gdi::DeleteDC(self.dc);
            gdi::DeleteObject(self.bitmap);
        }
    }
}

pub struct Surface {
    target: ID2D1DCRenderTarget,
    text: IDWriteTextFormat,
    chinese: IDWriteTextFormat,
    small: IDWriteTextFormat,
    bubble: IDWriteTextFormat,
    images: HashMap<&'static str, ID2D1Bitmap>,
    brush: ID2D1SolidColorBrush,
    dib: Dib,
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
    pub logical_height: u32,
}

impl Surface {
    #[cfg(any(test, feature = "native-preview"))]
    pub fn new(chick: bool, dpi: u32) -> Result<Self> {
        Self::sized(if chick { 82 } else { 27 }, dpi)
    }
    pub(crate) fn sized(height: u32, dpi: u32) -> Result<Self> {
        let dpi = dpi.clamp(96, 480);
        let pixels = |n: u32| ((n * dpi + 48) / 96) as i32;
        let width = pixels(102);
        let logical_height = height;
        let height = pixels(height);
        let dib = Dib::new(width, height)?;
        // SAFETY: the target is thread-local and is dropped before its bound DIB.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: FORMAT,
                dpiX: dpi as f32,
                dpiY: dpi as f32,
                ..Default::default()
            })?;
            target.BindDC(
                HDC(dib.dc),
                &RECT {
                    left: 0,
                    top: 0,
                    right: width,
                    bottom: height,
                },
            )?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let font = |name, size| -> Result<_> {
                let format = dw.CreateTextFormat(
                    name,
                    None,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("zh-CN"),
                )?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                Ok(format)
            };
            Ok(Self {
                brush: target.CreateSolidColorBrush(&color(0xc6cbcc), None)?,
                target,
                text: font(w!("Consolas"), 14.)?,
                chinese: font(w!("Microsoft YaHei UI"), 14.)?,
                small: font(w!("Consolas"), 12.)?,
                bubble: font(w!("Microsoft YaHei UI"), 11.)?,
                images: HashMap::new(),
                dib,
                width,
                height,
                dpi,
                logical_height,
            })
        }
    }

    fn image(&mut self, key: &'static str) -> Result<ID2D1Bitmap> {
        if let Some(image) = self.images.get(key) {
            return Ok(image.clone());
        }
        let data: &[u8] = match key {
            "cat" => include_bytes!("../../../src/resting-tabby.png"),
            "cat-alert" => include_bytes!("../../../src/assets/countdown/cat-alert.png"),
            "cat-sleeping" => include_bytes!("../../../src/assets/countdown/cat-sleeping.png"),
            "cat-stretch" => include_bytes!("../../../src/assets/countdown/cat-stretch.png"),
            "chick-sitting" => include_bytes!("../../../src/assets/countdown/chick-sitting.png"),
            "chick-alert" => include_bytes!("../../../src/assets/countdown/chick-alert.png"),
            "chick-sleeping" => include_bytes!("../../../src/assets/countdown/chick-sleeping.png"),
            "chick-bounce" => include_bytes!("../../../src/assets/countdown/chick-bounce.png"),
            "chick-moves" => include_bytes!("../../../src/assets/countdown/chick-moves.png"),
            "chick-encore" => include_bytes!("../../../src/assets/countdown/chick-encore.png"),
            "dragon-reading" => include_bytes!("../../../src/assets/countdown/dragon-reading.png"),
            "dragon-alert" => include_bytes!("../../../src/assets/countdown/dragon-alert.png"),
            "dragon-sleeping" => {
                include_bytes!("../../../src/assets/countdown/dragon-sleeping.png")
            }
            "dragon-closing" => include_bytes!("../../../src/assets/countdown/dragon-closing.png"),
            "dog-standing" | "tail" | "body" => {
                include_bytes!("../../../src/assets/countdown/dog-standing.png")
            }
            "dog-sitting" => include_bytes!("../../../src/assets/countdown/dog-sitting.png"),
            "dog-sleeping" => include_bytes!("../../../src/assets/countdown/dog-sleeping.png"),
            "basketball" => include_bytes!("../../../src/assets/countdown/basketball.png"),
            "festivals" => include_bytes!("../../../src/assets/countdown/festivals.png"),
            _ => {
                return Err(Error::new(
                    ::windows::Win32::Foundation::E_FAIL,
                    "未知桌宠素材",
                ));
            }
        };
        let mut reader = png::Decoder::new(Cursor::new(data))
            .read_info()
            .map_err(|_| Error::new(::windows::Win32::Foundation::E_FAIL, "无法读取鸡哥图片"))?;
        let mut pixels = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader
            .next_frame(&mut pixels)
            .map_err(|_| Error::new(::windows::Win32::Foundation::E_FAIL, "无法解码鸡哥图片"))?;
        if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
            return Err(Error::new(
                ::windows::Win32::Foundation::E_FAIL,
                "需要 RGBA 图片",
            ));
        }
        // Split the original standing pose at the tail joint for the wag animation.
        if matches!(key, "tail" | "body") {
            for (i, p) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x = (i % 368) as f32 / 368.;
                let y = (i / 368) as f32 / 160.;
                let tail = x >= 0.58 && y < (0.34 + (x - 0.58) * 0.83).min(0.49);
                if tail != (key == "tail") {
                    p[3] = 0;
                }
            }
        }
        for p in pixels.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            let alpha = u16::from(p[3]);
            for ch in &mut p[..3] {
                *ch = ((u16::from(*ch) * alpha + 127) / 255) as u8;
            }
        }
        // Average the original 4x artwork to 2x before bilinear filtering at desktop DPI.
        let (width, height) = if self.dpi <= 192 && info.width == 368 && info.height == 160 {
            for y in 0..80 {
                for x in 0..184 {
                    for c in 0..4 {
                        let i = (2 * y * 368 + 2 * x) * 4 + c;
                        let sum: u16 = [i, i + 4, i + 1472, i + 1476]
                            .iter()
                            .map(|&p| u16::from(pixels[p]))
                            .sum();
                        pixels[(y * 184 + x) * 4 + c] = ((sum + 2) / 4) as u8;
                    }
                }
            }
            (184, 80)
        } else {
            (info.width, info.height)
        };
        // SAFETY: CreateBitmap copies the checked 32-bit pixel rows synchronously.
        let image = unsafe {
            self.target.CreateBitmap(
                D2D_SIZE_U { width, height },
                Some(pixels.as_ptr().cast()),
                width * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: FORMAT,
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )
        }?;
        self.images.insert(key, image.clone());
        Ok(image)
    }

    #[cfg(any(test, feature = "native-preview"))]
    pub fn draw(&mut self, seconds: Option<i32>, hover: bool) -> Result<()> {
        self.paint(&Frame {
            seconds,
            hover,
            skin: if self.logical_height == 27 {
                Skin::Classic
            } else {
                Skin::Chick
            },
            ..Default::default()
        })
    }
    pub(crate) fn paint(&mut self, frame: &Frame) -> Result<()> {
        if self.paint_once(frame).is_err() {
            // All cached bitmaps and the brush belong to the failed target.
            // Repaint the same frame once, without restarting the HWND or animation.
            *self = Self::sized(self.logical_height, self.dpi)?;
            self.paint_once(frame)?;
        }
        Ok(())
    }
    fn paint_once(&mut self, frame: &Frame) -> Result<()> {
        // SAFETY: finish the drawing transaction even if decoding an asset fails.
        unsafe {
            self.target.BeginDraw();
            self.target.Clear(Some(&D2D1_COLOR_F::default()));
            let result = self.content(frame);
            self.target.EndDraw(None, None)?;
            gdi::GdiFlush();
            result
        }
    }
    pub fn pixels(&self) -> &[u8] {
        // SAFETY: the DIB is top-down with four bytes per pixel and no row padding.
        unsafe {
            std::slice::from_raw_parts(self.dib.bits, (self.width * self.height * 4) as usize)
        }
    }
    pub fn dc(&self) -> gdi::HDC {
        self.dib.dc
    }
}
#[derive(Default)]
pub(crate) struct Frame<'a> {
    pub game: Option<&'a crate::court::Game>,
    pub skin: Skin,
    pub seconds: Option<i32>,
    pub badge: Option<&'a str>,
    pub hover: bool,
    pub motion: bool,
    pub pressed: bool,
    pub peek: Option<&'static str>,
    pub hat: Option<usize>,
    pub speech: Option<&'a str>,
    pub action: Option<(Action, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Idle,
    Celebrate,
    Dribble,
    Dance,
    Rap,
    Spin,
}

impl Action {
    pub const MOVES: [Self; 4] = [Self::Dribble, Self::Dance, Self::Rap, Self::Spin];
    pub fn duration_ms(self) -> u32 {
        match self {
            Self::Idle => 1500,
            Self::Celebrate => 1200,
            Self::Dribble => 2400,
            Self::Dance => 2600,
            Self::Rap => 2800,
            Self::Spin => 2700,
        }
    }
}

#[path = "art.rs"]
mod art;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn court_keeps_clock_pixels_and_suppresses_peek() {
        for height in [82, 102] {
            let mut canvas = Surface::sized(height, 96).unwrap();
            let mut frame = Frame {
                skin: Skin::Classic,
                seconds: Some(-3600),
                ..Default::default()
            };
            canvas.paint(&frame).unwrap();
            let before = canvas.pixels().to_vec();
            let game = crate::court::Game::default();
            frame.skin = Skin::Chick;
            frame.game = Some(&game);
            frame.peek = Some("right");
            canvas.paint(&frame).unwrap();
            let start = (height as usize - 27) * 102 * 4;
            assert!(before[start..] == canvas.pixels()[start..]);
            assert!(before[..start] != canvas.pixels()[..start]);
        }
    }
    #[test]
    fn break_badges_change_only_the_pet_area() {
        for (skin, height) in [
            (Skin::Classic, 27),
            (Skin::Dog, 64),
            (Skin::Cat, 78),
            (Skin::Dragon, 102),
            (Skin::Chick, 82),
        ] {
            let mut canvas = Surface::sized(height, 96).unwrap();
            let frame = Frame {
                skin,
                seconds: Some(1200),
                ..Default::default()
            };
            canvas.paint(&frame).unwrap();
            let normal = canvas.pixels().to_vec();
            let bar = (height as usize - 27) * 102 * 4;
            for badge in ["周五", "节前"] {
                canvas
                    .paint(&Frame {
                        badge: Some(badge),
                        ..frame
                    })
                    .unwrap();
                assert!(canvas.pixels()[bar..] == normal[bar..]);
                assert_eq!(
                    canvas.pixels()[..bar] != normal[..bar],
                    skin != Skin::Classic
                );
            }
        }
    }
    #[test]
    fn lost_drawing_resources_repaint_the_same_frame_at_the_same_scale() {
        let mut surface = Surface::sized(102, 120).unwrap();
        let frame = Frame {
            skin: Skin::Chick,
            seconds: Some(1800),
            hover: true,
            ..Frame::default()
        };
        surface.paint(&frame).unwrap();
        let expected = surface.pixels().to_vec();
        // A brush owned by a different target makes EndDraw fail deterministically.
        let other = Surface::sized(102, 120).unwrap();
        surface.brush = other.brush.clone();
        surface.paint(&frame).unwrap();
        assert_eq!((surface.width, surface.height), (128, 128));
        assert!(surface.pixels() == expected);
        surface.draw(Some(1799), false).unwrap();
        assert!(surface.pixels() != expected);
    }

    #[test]
    fn every_skin_and_pose_draws_above_the_clock() {
        let mut surface = Surface::new(false, 96).unwrap();
        surface.draw(Some(60), false).unwrap();
        assert_eq!(surface.pixels().len(), 102 * 27 * 4);
        for skin in [Skin::Cat, Skin::Dog, Skin::Chick, Skin::Dragon] {
            let mut surface = Surface::sized(102, 120).unwrap();
            for seconds in [Some(3600), Some(60), Some(-10), None] {
                let frame = Frame {
                    skin,
                    seconds,
                    ..Frame::default()
                };
                surface.paint(&frame).unwrap();
                let head = surface.pixels()[..128 * 84 * 4].to_vec();
                assert!(
                    head.as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[3] > 128)
                        .count()
                        > 120
                );
                surface
                    .paint(&Frame {
                        speech: Some("喝口水吧"),
                        hat: Some(1),
                        ..frame
                    })
                    .unwrap();
                assert_ne!(&surface.pixels()[..128 * 84 * 4], head.as_slice());
                for side in ["left", "right"] {
                    surface
                        .paint(&Frame {
                            peek: Some(side),
                            ..frame
                        })
                        .unwrap();
                    assert!(surface.pixels()[..128 * 98 * 4].iter().all(|&x| x == 0));
                }
            }
            for action in Action::MOVES
                .into_iter()
                .filter(|_| skin == Skin::Chick)
                .chain([Action::Celebrate, Action::Idle])
            {
                let mut last = Vec::new();
                for t in [0.12, 0.45, 0.81] {
                    surface
                        .paint(&Frame {
                            skin,
                            seconds: Some(-1),
                            action: Some((action, t)),
                            ..Frame::default()
                        })
                        .unwrap();
                    let head = &surface.pixels()[..128 * 90 * 4];
                    assert!(head.iter().any(|&p| p != 0));
                    assert!(head != last, "{skin:?} {action:?} did not move");
                    last = head.to_vec();
                }
            }
        }
    }
}
