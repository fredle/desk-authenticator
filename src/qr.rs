//! QR codes: reading them from the screen or a picture (rqrr, pure Rust)
//! and drawing one for an account (qrcode).

/// A greyscale image, one byte a pixel, row by row.
pub struct Grey {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Grey {
    fn half(&self) -> Grey {
        let (w, h) = (self.width / 2, self.height / 2);
        let mut pixels = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let at = |dx, dy| self.pixels[(y * 2 + dy) * self.width + x * 2 + dx] as u32;
                pixels.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4) as u8);
            }
        }
        Grey { width: w, height: h, pixels }
    }
}

/// Every QR code text found in the image. Tries a half-size copy too,
/// which helps with photos and very large codes.
pub fn decode(image: &Grey) -> Vec<String> {
    let mut found = decode_once(image);
    if found.is_empty() && image.width.min(image.height) >= 400 {
        found = decode_once(&image.half());
    }
    found
}

fn decode_once(image: &Grey) -> Vec<String> {
    if image.width == 0 || image.height == 0 {
        return Vec::new();
    }
    let mut prepared =
        rqrr::PreparedImage::prepare_from_greyscale(image.width, image.height, |x, y| image.pixels[y * image.width + x]);
    let mut out: Vec<String> = Vec::new();
    for grid in prepared.detect_grids() {
        if let Ok((_, text)) = grid.decode()
            && !out.contains(&text)
        {
            out.push(text);
        }
    }
    out
}

/// Reads a picture file (PNG, JPEG or BMP) as greyscale.
pub fn load_picture(path: &std::path::Path) -> Result<Grey, String> {
    let image = image::open(path).map_err(|_| "That file could not be opened as a picture. Use a PNG, JPEG or BMP.".to_owned())?;
    let luma = image.to_luma8();
    Ok(Grey { width: luma.width() as usize, height: luma.height() as usize, pixels: luma.into_raw() })
}

/// The modules of a QR code for `text`: (side length, dark flags row by row).
pub fn encode(text: &str) -> Option<(usize, Vec<bool>)> {
    let code = qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::M).ok()?;
    let width = code.width();
    let dark = code.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect();
    Some((width, dark))
}

/// Every monitor's picture, captured with GDI.
pub fn capture_screens() -> Vec<Grey> {
    screen::monitors().into_iter().filter_map(screen::capture).collect()
}

mod screen {
    use super::Grey;
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, GetDIBits, HDC, HMONITOR, ReleaseDC,
        SRCCOPY, SelectObject,
    };
    use windows::core::BOOL;

    unsafe extern "system" fn collect(_: HMONITOR, _: HDC, rect: *mut RECT, data: LPARAM) -> BOOL {
        unsafe {
            let list = &mut *(data.0 as *mut Vec<RECT>);
            list.push(*rect);
        }
        BOOL(1)
    }

    pub fn monitors() -> Vec<RECT> {
        let mut list: Vec<RECT> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&mut list as *mut _ as isize));
        }
        list
    }

    pub fn capture(rect: RECT) -> Option<Grey> {
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w <= 0 || h <= 0 {
            return None;
        }
        unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(memory, bitmap.into());
            let copied = BitBlt(memory, 0, 0, w, h, Some(screen), rect.left, rect.top, SRCCOPY | CAPTUREBLT).is_ok();
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            // GetDIBits needs the bitmap out of the device context.
            SelectObject(memory, old);
            let mut bgra = vec![0u8; (w * h * 4) as usize];
            let lines = if copied {
                GetDIBits(memory, bitmap, 0, h as u32, Some(bgra.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS)
            } else {
                0
            };
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            if lines != h {
                return None;
            }
            let pixels = bgra
                .chunks_exact(4)
                .map(|p| ((p[2] as u32 * 77 + p[1] as u32 * 150 + p[0] as u32 * 29) >> 8) as u8)
                .collect();
            Some(Grey { width: w as usize, height: h as usize, pixels })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws `text` as a QR code into `canvas` at (x, y), `scale` pixels a
    /// module, with a white quiet zone.
    fn stamp(canvas: &mut Grey, text: &str, x: usize, y: usize, scale: usize) {
        let (n, dark) = encode(text).unwrap();
        let quiet = 4;
        for my in 0..n + quiet * 2 {
            for mx in 0..n + quiet * 2 {
                let inside = mx >= quiet && my >= quiet && mx < n + quiet && my < n + quiet;
                let is_dark = inside && dark[(my - quiet) * n + (mx - quiet)];
                let value = if is_dark { 20 } else { 245 };
                for dy in 0..scale {
                    for dx in 0..scale {
                        let px = x + mx * scale + dx;
                        let py = y + my * scale + dy;
                        canvas.pixels[py * canvas.width + px] = value;
                    }
                }
            }
        }
    }

    fn canvas(width: usize, height: usize) -> Grey {
        // A busy grey background with bands, like a web page.
        let pixels = (0..width * height)
            .map(|i| {
                let (x, y) = (i % width, i / width);
                if (y / 37) % 3 == 0 { 200 } else { 120 + ((x * 7 + y * 3) % 40) as u8 }
            })
            .collect();
        Grey { width, height, pixels }
    }

    const LINK: &str = "otpauth://totp/Northwind%20Mail:alex%40northwind.example?secret=JBSWY3DPEHPK3PXP&issuer=Northwind%20Mail";

    #[test]
    fn reads_a_generated_code() {
        let mut image = canvas(400, 400);
        stamp(&mut image, LINK, 40, 30, 4);
        assert_eq!(decode(&image), vec![LINK.to_owned()]);
    }

    #[test]
    fn finds_a_small_code_on_a_large_screen_and_two_codes_at_once() {
        let mut screen = canvas(1920, 1080);
        stamp(&mut screen, LINK, 1300, 600, 3);
        let other = "otpauth://totp/Contoso%20VPN:sam?secret=MZXW6YTBOI&issuer=Contoso%20VPN";
        stamp(&mut screen, other, 200, 150, 4);
        let mut found = decode(&screen);
        found.sort();
        let mut want = vec![LINK.to_owned(), other.to_owned()];
        want.sort();
        assert_eq!(found, want);
    }

    #[test]
    fn reads_a_transfer_code_and_through_the_picture_loader() {
        let link = crate::migration::tests::build(
            &[crate::migration::tests::Entry { secret: b"made-up secret 9", name: "kim", issuer: "Fabrikam", algorithm: 1, digits: 1, kind: 2, counter: 0 }],
            (0, 1),
        );
        let mut image = canvas(500, 500);
        stamp(&mut image, &link, 20, 20, 4);
        // Through a PNG file, as "Open a picture" does.
        let dir = std::env::temp_dir().join(format!("desk-auth-qr-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("code.png");
        image::GrayImage::from_raw(500, 500, image.pixels.clone()).unwrap().save(&path).unwrap();
        let loaded = load_picture(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(decode(&loaded), vec![link]);
    }

    #[test]
    fn empty_and_blank_images_have_no_codes() {
        assert!(decode(&Grey { width: 0, height: 0, pixels: vec![] }).is_empty());
        assert!(decode(&canvas(600, 500)).is_empty());
        assert!(load_picture(std::path::Path::new("no such file.png")).is_err());
    }

    /// Captures the real monitors. Skips quietly where there is no desktop.
    #[test]
    fn captures_every_monitor_at_full_size() {
        let monitors = screen::monitors();
        let shots = capture_screens();
        if monitors.is_empty() || shots.is_empty() {
            // No desktop to read (a service or a disconnected session).
            eprintln!("no desktop to capture here");
            return;
        }
        eprintln!("monitors: {:?}", monitors.iter().map(|m| (m.left, m.top, m.right, m.bottom)).collect::<Vec<_>>());
        eprintln!("captured: {:?}", shots.iter().map(|s| (s.width, s.height)).collect::<Vec<_>>());
        assert_eq!(shots.len(), monitors.len());
        for (m, s) in monitors.iter().zip(&shots) {
            assert_eq!((s.width as i32, s.height as i32), (m.right - m.left, m.bottom - m.top));
            assert_eq!(s.pixels.len(), s.width * s.height);
            let _ = decode(s);
        }
    }

    #[test]
    fn encoded_codes_are_square() {
        let (n, dark) = encode(LINK).unwrap();
        assert_eq!(dark.len(), n * n);
        assert!(n >= 21);
    }
}
