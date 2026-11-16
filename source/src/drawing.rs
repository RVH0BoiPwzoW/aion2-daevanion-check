//! Own BGRA surfaces only; never reads screen/game pixels.
use daevanion_check::calculation::Progress;
use std::{ffi::c_void, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, SIZE},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    pub bits: *mut u8,
    pub width: i32,
    pub height: i32,
}
impl Surface {
    pub unsafe fn new(width: i32, height: i32) -> Result<Self, String> {
        unsafe {
            if width <= 0 || height <= 0 || width as i64 * height as i64 > 16777216 {
                return Err("창 크기를 줄여 주세요".into());
            }
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err("메모리 DC 생성 실패".into());
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: 40,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return Err("비트맵 생성 실패".into());
            }
            let old = SelectObject(dc, bitmap);
            Ok(Self {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                width,
                height,
            })
        }
    }
    pub unsafe fn present(&self, hwnd: HWND, x: i32, y: i32) -> Result<(), String> {
        unsafe {
            let dest = POINT { x, y };
            let size = SIZE {
                cx: self.width,
                cy: self.height,
            };
            let source = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &dest,
                &size,
                self.dc,
                &source,
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                Err(format!(
                    "화면 합성 실패: {}",
                    std::io::Error::last_os_error()
                ))
            } else {
                Ok(())
            }
        }
    }
    pub unsafe fn copy(&self, pixels: &[u8]) {
        unsafe {
            assert_eq!(pixels.len(), (self.width * self.height * 4) as usize);
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), self.bits, pixels.len());
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
#[repr(C)]
struct Startup {
    version: u32,
    callback: *mut c_void,
    suppress_thread: i32,
    suppress_codecs: i32,
}
#[repr(C)]
struct RectF {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}
#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const Startup, output: *mut c_void) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateBitmapFromScan0(
        w: i32,
        h: i32,
        stride: i32,
        format: i32,
        data: *mut u8,
        image: *mut *mut c_void,
    ) -> i32;
    fn GdipGetImageGraphicsContext(image: *mut c_void, graphics: *mut *mut c_void) -> i32;
    fn GdipCreateFontFamilyFromName(
        name: *const u16,
        collection: *mut c_void,
        family: *mut *mut c_void,
    ) -> i32;
    fn GdipCreateFont(
        family: *mut c_void,
        size: f32,
        style: i32,
        unit: i32,
        font: *mut *mut c_void,
    ) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
    fn GdipCreateStringFormat(flags: i32, language: u16, format: *mut *mut c_void) -> i32;
    fn GdipSetStringFormatLineAlign(format: *mut c_void, align: i32) -> i32;
    fn GdipSetStringFormatTrimming(format: *mut c_void, trimming: i32) -> i32;
    fn GdipSetTextRenderingHint(graphics: *mut c_void, hint: i32) -> i32;
    fn GdipDrawString(
        graphics: *mut c_void,
        text: *const u16,
        len: i32,
        font: *mut c_void,
        rect: *const RectF,
        format: *mut c_void,
        brush: *mut c_void,
    ) -> i32;
    fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
    fn GdipDeleteFontFamily(family: *mut c_void) -> i32;
    fn GdipDeleteFont(font: *mut c_void) -> i32;
    fn GdipDeleteBrush(brush: *mut c_void) -> i32;
    fn GdipDeleteStringFormat(format: *mut c_void) -> i32;
}
pub struct GdiPlus(usize);
impl GdiPlus {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let mut token = 0;
            let input = Startup {
                version: 1,
                callback: null_mut(),
                suppress_thread: 0,
                suppress_codecs: 0,
            };
            if GdiplusStartup(&mut token, &input, null_mut()) != 0 {
                Err("GDI+ 초기화 실패".into())
            } else {
                Ok(Self(token))
            }
        }
    }
}
impl Drop for GdiPlus {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) }
    }
}
pub unsafe fn frame(
    surface: &Surface,
    top: i32,
    edge: i32,
    text: &str,
    progress: Option<&Progress>,
    font_name: &[u16],
) {
    unsafe {
        let width = surface.width;
        let height = surface.height;
        let pixels = std::slice::from_raw_parts_mut(surface.bits, (width * height * 4) as usize);
        pixels.fill(0);
        for y in 0..height {
            for x in 0..width {
                if y < top || x < edge || x >= width - edge || y >= height - edge {
                    let at = ((y * width + x) * 4) as usize;
                    pixels[at..at + 4].copy_from_slice(&[175, 140, 100, 255]);
                }
            }
        }
        let bar = if progress.is_some() {
            (top / 8).max(1)
        } else {
            0
        };
        if let Some(p) = progress {
            for y in top - bar..top {
                for x in 0..width {
                    let color = if x < width * p.percent as i32 / 100 {
                        [255, 225, 30, 255]
                    } else {
                        [125, 95, 65, 255]
                    };
                    let at = ((y * width + x) * 4) as usize;
                    pixels[at..at + 4].copy_from_slice(&color);
                }
            }
        }
        if text.is_empty() {
            return;
        }
        let (mut image, mut graphics, mut family, mut font, mut brush, mut format) = (
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        GdipCreateBitmapFromScan0(width, top, width * 4, 0x000E200B, surface.bits, &mut image);
        GdipGetImageGraphicsContext(image, &mut graphics);
        GdipSetTextRenderingHint(graphics, 3);
        GdipCreateFontFamilyFromName(font_name.as_ptr(), null_mut(), &mut family);
        GdipCreateFont(family, (top as f32 * 0.65).max(8.), 0, 2, &mut font);
        GdipCreateSolidFill(0xff0a141e, &mut brush);
        GdipCreateStringFormat(0x1000, 0, &mut format);
        GdipSetStringFormatLineAlign(format, 1);
        GdipSetStringFormatTrimming(format, 3);
        let text = wide(text);
        let inset = edge + (top / 4).max(2);
        let rect = RectF {
            x: inset as f32,
            y: 0.,
            width: (width - inset * 2).max(1) as f32,
            height: (top - bar).max(1) as f32,
        };
        GdipDrawString(
            graphics,
            text.as_ptr(),
            text.len() as i32 - 1,
            font,
            &rect,
            format,
            brush,
        );
        GdipDeleteStringFormat(format);
        GdipDeleteBrush(brush);
        GdipDeleteFont(font);
        GdipDeleteFontFamily(family);
        GdipDeleteGraphics(graphics);
        GdipDisposeImage(image);
        // GDI+ may alter alpha at antialiasing edges; the entire drag band stays opaque.
        for y in 0..top {
            for x in 0..width {
                pixels[((y * width + x) * 4 + 3) as usize] = 255;
            }
        }
    }
}
