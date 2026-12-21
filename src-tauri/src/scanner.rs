//! Foreground game client only. Automatic reads never return pixels.
use crate::{catalog::Channel, live, mining, windows_host::Game};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    mem::{size_of, zeroed},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

type Result<T> = std::result::Result<T, &'static str>;
const FOCUS: &str = "Game focus required";
const FAILED: &str = "Cannot read game window";
const OCR: &str = "Windows OCR unavailable";
static BUSY: Mutex<()> = Mutex::new(());
#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Signal,
    Preview,
}
#[derive(Serialize)]
pub struct Reading {
    at: u64,
    size: [i32; 2],
    image: Option<String>,
    passes: Vec<Vec<Line>>,
}
#[derive(Serialize)]
struct Line {
    text: String,
}
struct Pixels {
    w: i32,
    h: i32,
    bgra: Vec<u8>,
}
fn bounds([width, height]: [i32; 2], area: Option<[f64; 4]>, kind: Kind) -> Result<[i32; 4]> {
    if !(320..=16384).contains(&width) || !(200..=8640).contains(&height) {
        return Err(FAILED);
    }
    if kind != Kind::Signal {
        return Ok([0, 0, width, height]);
    }
    let [x, y, w, h] = area.unwrap_or_else(|| {
        let r = height as f64 / width as f64;
        [0.5 - 0.09 * r, 0.30, 0.18 * r, 0.18]
    });
    let w = (width as f64 * w).round() as i32;
    let h = (height as f64 * h).round() as i32;
    let x = (width as f64 * x).round() as i32;
    let y = (height as f64 * y).round() as i32;
    if w < 20
        || h < 12
        || w > width
        || h > height
        || x < 0
        || y < 0
        || x > width - w + 1
        || y > height - h + 1
        || w > width / 3
        || h > height / 3
    {
        return Err("Check scan area");
    }
    Ok([x.min(width - w), y.min(height - h), w, h])
}
pub(crate) fn game_window(game: &Game) -> Result<(HWND, RECT)> {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut pid = 0;
        let mut rect = zeroed();
        if hwnd.is_null()
            || GetWindowThreadProcessId(hwnd, &mut pid) == 0
            || pid != game.pid
            || IsIconic(hwnd) != 0
            || GetClientRect(hwnd, &mut rect) == 0
        {
            return Err(FOCUS);
        }
        Ok((hwnd, rect))
    }
}
fn pixels(hwnd: HWND, [x, y, w, h]: [i32; 4], limit: i32) -> Result<Pixels> {
    let scale = (limit as f64 / w.max(h) as f64).min(1.0);
    let (dw, dh) = (
        (w as f64 * scale).round() as i32,
        (h as f64 * scale).round() as i32,
    );
    if dw < 1 || dh < 1 {
        return Err(FAILED);
    }
    unsafe {
        // A DirectX swap chain can return all black from the window DC.
        // Read only the visible client rectangle and reject a move or focus
        // change during the copy, including on monitors with negative origins.
        let visible = || -> Result<POINT> {
            let mut start = POINT { x, y };
            let mut rect = zeroed();
            if GetForegroundWindow() != hwnd
                || IsIconic(hwnd) != 0
                || GetClientRect(hwnd, &mut rect) == 0
                || x < 0
                || y < 0
                || x + w > rect.right
                || y + h > rect.bottom
                || ClientToScreen(hwnd, &mut start) == 0
            {
                return Err(FOCUS);
            }
            for (dx, dy) in [
                (2, 2),
                (w - 3, 2),
                (w / 2, h / 2),
                (2, h - 3),
                (w - 3, h - 3),
            ] {
                let at = WindowFromPoint(POINT {
                    x: start.x + dx,
                    y: start.y + dy,
                });
                if at != hwnd && IsChild(hwnd, at) == 0 {
                    return Err(FOCUS);
                }
            }
            Ok(start)
        };
        let origin = visible()?;
        let src = GetDC(std::ptr::null_mut());
        if src.is_null() {
            return Err(FAILED);
        }
        let dc = CreateCompatibleDC(src);
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = dw;
        info.bmiHeader.biHeight = -dh;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut data = std::ptr::null_mut();
        let map = CreateDIBSection(
            src,
            &info,
            DIB_RGB_COLORS,
            &mut data,
            std::ptr::null_mut(),
            0,
        );
        let mut output = Err(FAILED);
        if !dc.is_null() && !map.is_null() && !data.is_null() {
            let old = SelectObject(dc, map);
            if !old.is_null() {
                let success = if w == dw && h == dh {
                    BitBlt(dc, 0, 0, w, h, src, origin.x, origin.y, SRCCOPY)
                } else {
                    SetStretchBltMode(dc, HALFTONE);
                    StretchBlt(dc, 0, 0, dw, dh, src, origin.x, origin.y, w, h, SRCCOPY)
                };
                GdiFlush();
                if success != 0 {
                    let bgra =
                        std::slice::from_raw_parts(data as *const u8, (dw * dh * 4) as usize)
                            .to_vec();
                    if bgra.chunks_exact(4).any(|p| p[0] | p[1] | p[2] != 0) {
                        output = Ok(Pixels { w: dw, h: dh, bgra });
                    }
                }
                SelectObject(dc, old);
            }
        }
        if !map.is_null() {
            DeleteObject(map);
        }
        if !dc.is_null() {
            DeleteDC(dc);
        }
        ReleaseDC(std::ptr::null_mut(), src);
        let after = visible()?;
        if (after.x, after.y) != (origin.x, origin.y) {
            return Err(FOCUS);
        }
        output
    }
}
impl Pixels {
    fn png(&self) -> Result<String> {
        let mut data = Vec::new();
        let mut enc = png::Encoder::new(&mut data, self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let rgb: Vec<_> = self
            .bgra
            .chunks_exact(4)
            .flat_map(|p| [p[2], p[1], p[0]])
            .collect();
        enc.write_header()
            .map_err(|_| FAILED)?
            .write_image_data(&rgb)
            .map_err(|_| FAILED)?;
        Ok(format!("data:image/png;base64,{}", STANDARD.encode(data)))
    }
    // HUD palettes vary between ships. Skip only nearly flat crops.
    fn has_contrast(&self) -> bool {
        let (mut lo, mut hi) = ([u8::MAX; 3], [u8::MIN; 3]);
        self.bgra.chunks_exact(4).any(|p| {
            (0..3).any(|i| {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
                hi[i] - lo[i] >= 18
            })
        })
    }
    fn read(&self) -> windows::core::Result<Vec<Vec<Line>>> {
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
        let limit = OcrEngine::MaxImageDimension()? as i32;
        let scale = (limit.min(1650) / self.w.max(self.h)).clamp(1, 6);
        let w = self.w * scale;
        let h = self.h * scale;
        let mut passes = vec![];
        for contrast in [1.0, 2.4] {
            let mut gray = Vec::with_capacity((w * h) as usize);
            for row in self.bgra.chunks_exact((self.w * 4) as usize) {
                let start = gray.len();
                for p in row.chunks_exact(4) {
                    let l = if contrast == 1.0 {
                        p[0].max(p[1]).max(p[2]) as f32
                    } else {
                        (p[0] as f32 + 2. * p[1] as f32 + p[2] as f32) * 0.25
                    };
                    let value = (127.5 + (165.75 - l) * contrast) as u8;
                    gray.extend(std::iter::repeat_n(value, scale as usize));
                }
                for _ in 1..scale {
                    gray.extend_from_within(start..start + w as usize)
                }
            }
            let writer = DataWriter::new()?;
            writer.WriteBytes(&gray)?;
            let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
                &writer.DetachBuffer()?,
                BitmapPixelFormat::Gray8,
                w,
                h,
            )?;
            let result = engine.RecognizeAsync(&bitmap)?.join()?;
            bitmap.Close()?;
            let mut lines = vec![];
            for line in result.Lines()? {
                let words = line.Words()?;
                if words.Size()? == 0 {
                    continue;
                }
                let first = words.GetAt(0)?;
                let pos = first.BoundingRect()?;
                let mut text = line.Text()?.to_string();
                if words.Size()? > 1 {
                    // Windows sometimes sees the separated pin as a digit.
                    // Use the word boxes before OCR can join it to the RS.
                    let next = words.GetAt(1)?.BoundingRect()?;
                    let gap = next.X - pos.X - pos.Width;
                    if first.Text()?.to_string().chars().count() == 1 && gap >= next.Height * 0.38 {
                        let mut tail = Vec::new();
                        for i in 1..words.Size()? {
                            tail.push(words.GetAt(i)?.Text()?.to_string());
                        }
                        let number = tail.join(" ");
                        if numeric_label(&number) {
                            text = number;
                        }
                    }
                }
                lines.push(Line { text });
            }
            passes.push(lines);
        }
        Ok(passes)
    }
}
fn numeric_label(text: &str) -> bool {
    let digits = text.bytes().filter(u8::is_ascii_digit).count();
    (4..=5).contains(&digits)
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_whitespace() || matches!(c, ',' | '.'))
}
fn context(kind: Kind, channel: Channel) -> Result<(Game, String)> {
    let (game, class) = live::scan_context(kind == Kind::Signal).ok_or(FOCUS)?;
    if game.channel != channel {
        return Err(FOCUS);
    }
    if kind == Kind::Signal
        && !mining::equipped(channel, game.build.as_deref().unwrap_or_default(), &class)
    {
        return Err("Mining ship required");
    }
    Ok((game, class))
}
fn process(
    kind: Kind,
    channel: Channel,
    areas: std::collections::HashMap<String, [f64; 4]>,
) -> Result<Reading> {
    let _guard = BUSY.try_lock().map_err(|_| "Scan busy")?;
    let ctx = context(kind, channel)?;
    let (hwnd, rect) = game_window(&ctx.0)?;
    let size = [rect.right, rect.bottom];
    let region = bounds(
        size,
        areas.get(&format!("{}x{}", size[0], size[1])).copied(),
        kind,
    )?;
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let frame = pixels(
        hwnd,
        region,
        match kind {
            Kind::Preview => 1440,
            Kind::Signal => 1800,
        },
    )?;
    if context(kind, channel)? != ctx || game_window(&ctx.0)?.0 != hwnd {
        return Err(FOCUS);
    }
    let signal = kind == Kind::Signal;
    let passes = if !signal || !frame.has_contrast() {
        vec![]
    } else {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| OCR)?;
        struct Runtime;
        impl Drop for Runtime {
            fn drop(&mut self) {
                unsafe { RoUninitialize() }
            }
        }
        let _runtime = Runtime;
        frame.read().map_err(|_| OCR)?
    };
    if signal && context(kind, channel)? != ctx {
        return Err(FOCUS);
    }
    Ok(Reading {
        at,
        size,
        passes,
        image: if signal { None } else { Some(frame.png()?) },
    })
}
#[tauri::command]
pub async fn scan_game(
    window: tauri::WebviewWindow,
    kind: Kind,
    channel: Channel,
    areas: std::collections::HashMap<String, [f64; 4]>,
) -> Result<Reading> {
    if window.label()
        != if kind == Kind::Preview {
            "settings"
        } else {
            "main"
        }
    {
        return Err("Wrong window");
    }
    tauri::async_runtime::spawn_blocking(move || process(kind, channel, areas))
        .await
        .map_err(|_| FAILED)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_rock_scan_and_settings_preview_are_supported() {
        assert!(serde_json::from_str::<Kind>(r#""refinery""#).is_err());
    }
    #[test]
    fn limits() {
        assert_eq!(
            bounds([5120, 1440], None, Kind::Preview).unwrap(),
            [0, 0, 5120, 1440]
        );
        assert_eq!(
            bounds([5120, 1440], Some([0.1, 0.3, 0.2, 0.4]), Kind::Preview).unwrap(),
            [0, 0, 5120, 1440]
        );
        assert!(bounds([1920, 1080], Some([0., 0., 1., 1.]), Kind::Signal).is_err());
        assert!(bounds([1920, 1080], Some([0.9, 0.4, 0.2, 0.1]), Kind::Signal).is_err());
        assert_eq!(
            bounds([1920, 1080], Some([0.25, 0.25, 0.1, 0.1]), Kind::Signal).unwrap(),
            [480, 270, 192, 108]
        );
    }
    #[test]
    fn signal_contrast_accepts_different_huds() {
        assert!(numeric_label("17,080") && numeric_label("10 800") && numeric_label("7.800"));
        assert!(!numeric_label("800") && !numeric_label("910,800") && !numeric_label("17,080 m"));
        let mut crop = Pixels {
            w: 100,
            h: 16,
            bgra: vec![0; 100 * 16 * 4],
        };
        assert!(!crop.has_contrast());
        for color in [
            [255, 135, 210],
            [10, 225, 250],
            [240, 255, 25],
            [0, 255, 0],
            [255, 255, 255],
        ] {
            crop.bgra[..3].copy_from_slice(&color);
            assert!(crop.has_contrast());
        }
    }
    #[test]
    #[ignore = "requires the Windows OCR language pack"]
    fn local_ocr() {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED).unwrap();
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = 480;
            info.bmiHeader.biHeight = -60;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut data = std::ptr::null_mut();
            let map = CreateDIBSection(
                dc,
                &info,
                DIB_RGB_COLORS,
                &mut data,
                std::ptr::null_mut(),
                0,
            );
            let old = SelectObject(dc, map);
            let font = CreateFontW(
                -32,
                0,
                0,
                0,
                500,
                0,
                0,
                0,
                1,
                0,
                0,
                4,
                0,
                windows_sys::w!("Segoe UI"),
            );
            let prev = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0xF99FDF);
            TextOutW(dc, 40, 12, windows_sys::w!("3400"), 4);
            GdiFlush();
            let test = Pixels {
                w: 480,
                h: 60,
                bgra: std::slice::from_raw_parts(data as *const u8, 480 * 60 * 4).to_vec(),
            };
            SetTextColor(dc, 0xEEEEEE);
            // A pin read as a separate '2' must not become the high digit.
            PatBlt(dc, 0, 0, 480, 60, BLACKNESS);
            TextOutW(dc, 20, 12, windows_sys::w!("2"), 1);
            TextOutW(dc, 60, 12, windows_sys::w!("17,080"), 6);
            GdiFlush();
            let with_pin = Pixels {
                w: 480,
                h: 60,
                bgra: std::slice::from_raw_parts(data as *const u8, 480 * 60 * 4).to_vec(),
            };
            SelectObject(dc, prev);
            SelectObject(dc, old);
            DeleteObject(font);
            DeleteObject(map);
            DeleteDC(dc);
            let labels = with_pin
                .read()
                .unwrap()
                .into_iter()
                .flatten()
                .map(|line| {
                    line.text
                        .chars()
                        .filter(char::is_ascii_digit)
                        .collect::<String>()
                })
                .collect::<Vec<_>>();
            assert!(
                labels.iter().any(|s| s == "17080") && !labels.iter().any(|s| s == "217080"),
                "{labels:?}"
            );
            let source = test;
            let mut digits = Pixels {
                w: source.w,
                h: source.h,
                bgra: source.bgra.clone(),
            };
            for tint in [
                [255, 145, 211],
                [15, 230, 255],
                [255, 240, 40],
                [0, 255, 0],
                [255, 255, 255],
            ] {
                for (p, src) in digits
                    .bgra
                    .chunks_exact_mut(4)
                    .zip(source.bgra.chunks_exact(4))
                {
                    let light = u16::from(src[0].max(src[1]).max(src[2]));
                    for i in 0..3 {
                        p[i] = (light * tint[i] / 255) as u8;
                    }
                }
                assert!(digits.has_contrast());
                let found = digits.read().unwrap();
                assert!(
                    found.iter().flatten().any(|l| l.text.contains("3400")),
                    "HUD tint {tint:?}"
                );
            }
            RoUninitialize();
        }
    }
}
