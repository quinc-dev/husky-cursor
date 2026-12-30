use crate::style::CursorStyle;
use std::ffi::c_void;
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CopyIcon, DestroyCursor, SetSystemCursor, SystemParametersInfoW, HCURSOR, ICONINFO,
    OCR_NORMAL, SPIF_SENDCHANGE, SPI_SETCURSORS, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

/// Manages swapping the Windows normal arrow (`OCR_NORMAL`) to a procedural
/// toy pointer (Bone, Yarn, Tennis Ball, Laser Dot) with guaranteed restoration.
pub struct CursorManager {
    active: CursorStyle,
    swapped: bool,
}

impl CursorManager {
    pub fn new() -> Self {
        // Install a panic hook so even an unexpected panic restores the OS pointer.
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore_system_cursors();
            prev(info);
        }));
        Self {
            active: CursorStyle::Default,
            swapped: false,
        }
    }

    pub fn apply(&mut self, style: CursorStyle, enabled: bool) {
        let want = if enabled { style } else { CursorStyle::Default };
        if want == self.active && (want == CursorStyle::Default) == !self.swapped {
            return;
        }
        if want == CursorStyle::Default {
            restore_system_cursors();
            self.swapped = false;
            self.active = CursorStyle::Default;
            return;
        }
        if let Some(hcur) = build_cursor(want) {
            unsafe {
                // SetSystemCursor consumes the handle; pass a fresh copy.
                if let Ok(copy) = CopyIcon(hcur) {
                    let _ = SetSystemCursor(HCURSOR(copy.0), OCR_NORMAL);
                    self.swapped = true;
                    self.active = want;
                }
                let _ = DestroyCursor(hcur);
            }
        }
    }
}

impl Drop for CursorManager {
    fn drop(&mut self) {
        if self.swapped {
            restore_system_cursors();
            self.swapped = false;
        }
    }
}

pub fn restore_system_cursors() {
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETCURSORS,
            0,
            None,
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_SENDCHANGE.0),
        );
    }
}

/// Rasterize a crisp 32x32 ARGB procedural cursor for headless testing or Win32 installation.
pub fn render_cursor_pixels(style: CursorStyle) -> (i32, i32, Vec<u8>) {
    let size = 32i32;
    let mut bgra = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let (r, g, b, a) = match style {
                CursorStyle::Yarn => sample_yarn(fx, fy),
                CursorStyle::Bone => sample_bone(fx, fy),
                CursorStyle::Tennis => sample_tennis(fx, fy),
                CursorStyle::Laser => sample_laser(fx, fy),
                CursorStyle::Default => (0.0, 0.0, 0.0, 0.0),
            };
            let idx = ((y * size + x) * 4) as usize;
            let aa = a.clamp(0.0, 1.0);
            bgra[idx] = (b.clamp(0.0, 1.0) * aa * 255.0) as u8;
            bgra[idx + 1] = (g.clamp(0.0, 1.0) * aa * 255.0) as u8;
            bgra[idx + 2] = (r.clamp(0.0, 1.0) * aa * 255.0) as u8;
            bgra[idx + 3] = (aa * 255.0) as u8;
        }
    }
    (size, size, bgra)
}

fn build_cursor(style: CursorStyle) -> Option<HCURSOR> {
    let (w, h, pixels) = render_cursor_pixels(style);
    let (hx, hy) = match style {
        CursorStyle::Laser => (16, 16),
        CursorStyle::Bone => (6, 6),
        _ => (12, 12),
    };
    unsafe {
        let dc: HDC = CreateCompatibleDC(HDC::default());
        if dc.is_invalid() {
            return None;
        }
        let bi = BITMAPINFO {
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
        let mut bits: *mut c_void = std::ptr::null_mut();
        let color_bmp: HBITMAP = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());

        let mask_bytes = vec![0u8; ((w * h) / 8) as usize];
        let mask_bmp: HBITMAP = CreateBitmap(w, h, 1, 1, Some(mask_bytes.as_ptr() as *const c_void));

        let info = ICONINFO {
            fIcon: false.into(),
            xHotspot: hx,
            yHotspot: hy,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let handle = windows::Win32::UI::WindowsAndMessaging::CreateIconIndirect(&info).ok();
        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);
        let _ = DeleteDC(dc);
        handle.map(|h| HCURSOR(h.0))
    }
}

fn cover(d: f32, aa: f32) -> f32 {
    (0.5 - d / aa).clamp(0.0, 1.0)
}

fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (pax, pay) = (px - ax, py - ay);
    let (bax, bay) = (bx - ax, by - ay);
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-4)).clamp(0.0, 1.0);
    ((pax - bax * h).powi(2) + (pay - bay * h).powi(2)).sqrt()
}

fn sample_yarn(x: f32, y: f32) -> (f32, f32, f32, f32) {
    let (cx, cy, rad) = (13.0, 13.0, 9.2);
    let dx = x - cx;
    let dy = y - cy;
    let dist = (dx * dx + dy * dy).sqrt();
    let d_ball = dist - rad;
    let tail = sd_segment(x, y, 19.0, 19.0, 28.0, 27.0) - 1.3;
    let d = d_ball.min(tail);
    let inside = cover(d_ball, 1.2);
    let rim = cover(d - 1.3, 1.2);
    if rim <= 0.01 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    // Base warm crimson + yarn strand curves
    let light = (1.0 - ((dx + 3.0).powi(2) + (dy + 3.5).powi(2)).sqrt() / 16.0).clamp(0.6, 1.15);
    let s1 = ((dx * 0.72 + dy * 0.68) * 0.95 + (dy * 0.35).sin() * 1.6).sin().abs();
    let s2 = ((dx * -0.58 + dy * 0.81) * 1.1).sin().abs();
    let groove = if s1 < 0.20 || s2 < 0.16 { 0.76 } else { 1.0 };
    let (mut r, mut g, mut b) = (0.86 * light * groove, 0.22 * light * groove, 0.24 * light * groove);
    if tail < d_ball {
        r = 0.82; g = 0.20; b = 0.22;
    }
    let ink = (0.14, 0.06, 0.07);
    let cr = ink.0 * (1.0 - inside) + r * inside;
    let cg = ink.1 * (1.0 - inside) + g * inside;
    let cb = ink.2 * (1.0 - inside) + b * inside;
    (cr, cg, cb, rim)
}

fn sample_bone(x: f32, y: f32) -> (f32, f32, f32, f32) {
    // Diagonal bone tilted from top-left hotspot toward bottom-right
    let shaft = sd_segment(x, y, 9.0, 9.0, 22.0, 22.0) - 3.0;
    let knobs = [
        (8.0, 12.2), (12.2, 8.0),
        (23.0, 18.8), (18.8, 23.0),
    ];
    let mut d = shaft;
    for (kx, ky) in knobs {
        let dk = ((x - kx).powi(2) + (y - ky).powi(2)).sqrt() - 3.5;
        d = d.min(dk);
    }
    let inside = cover(d, 1.1);
    let rim = cover(d - 1.4, 1.1);
    if rim <= 0.01 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let shade = (1.0 - ((x + y - 20.0) * 0.008)).clamp(0.84, 1.04);
    let (r, g, b) = (0.97 * shade, 0.94 * shade, 0.87 * shade);
    let ink = (0.16, 0.14, 0.13);
    (
        ink.0 * (1.0 - inside) + r * inside,
        ink.1 * (1.0 - inside) + g * inside,
        ink.2 * (1.0 - inside) + b * inside,
        rim,
    )
}

fn sample_tennis(x: f32, y: f32) -> (f32, f32, f32, f32) {
    let (cx, cy, rad) = (13.0, 13.0, 9.2);
    let (dx, dy) = (x - cx, y - cy);
    let d = (dx * dx + dy * dy).sqrt() - rad;
    let inside = cover(d, 1.1);
    let rim = cover(d - 1.3, 1.1);
    if rim <= 0.01 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let seam_a = (((dx + 6.5).powi(2) + (dy - 4.0).powi(2)).sqrt() - 7.5).abs() - 0.9;
    let seam_b = (((dx - 6.5).powi(2) + (dy + 4.0).powi(2)).sqrt() - 7.5).abs() - 0.9;
    let seam = cover(seam_a.min(seam_b), 0.9);
    let light = (1.0 - ((dx + 3.0).powi(2) + (dy + 3.0).powi(2)).sqrt() / 16.0).clamp(0.75, 1.12);
    let mut r = 0.78 * light;
    let mut g = 0.91 * light;
    let mut b = 0.22 * light;
    r = r * (1.0 - seam) + 0.98 * seam;
    g = g * (1.0 - seam) + 0.98 * seam;
    b = b * (1.0 - seam) + 0.96 * seam;
    let ink = (0.14, 0.18, 0.08);
    (
        ink.0 * (1.0 - inside) + r * inside,
        ink.1 * (1.0 - inside) + g * inside,
        ink.2 * (1.0 - inside) + b * inside,
        rim,
    )
}

fn sample_laser(x: f32, y: f32) -> (f32, f32, f32, f32) {
    let dist = ((x - 16.0).powi(2) + (y - 16.0).powi(2)).sqrt();
    let core = cover(dist - 3.6, 1.2);
    let glow = (1.0 - dist / 11.0).clamp(0.0, 1.0).powf(2.0) * 0.55;
    let a = core.max(glow);
    if a <= 0.01 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let hot = cover(dist - 1.6, 1.0);
    let r = 1.0;
    let g = 0.12 * (1.0 - hot) + 0.92 * hot;
    let b = 0.16 * (1.0 - hot) + 0.92 * hot;
    (r, g, b, a)
}
