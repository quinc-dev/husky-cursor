use crate::math::P2;
use crate::renderer::{pcwstr, wide, Surface};
use crate::style::CursorStyle;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::BLENDFUNCTION;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, ShowWindow,
    UpdateLayeredWindow, HWND_TOPMOST, SetWindowPos, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

pub const TOY_SIZE: i32 = 44;

/// Active thrown toy physics state (in logical coordinates where +Y points UP).
#[derive(Clone, Debug)]
pub struct ThrownToy {
    pub pos: P2,
    pub vel: P2,
    pub angle: f32,
    pub spin: f32,
    pub style: CursorStyle,
    pub age: f64,
    pub bounces: u32,
}

impl ThrownToy {
    pub fn spawn(origin: P2, style: CursorStyle, launch_dir_x: f64) -> Self {
        let dir = if launch_dir_x >= 0.0 { 1.0 } else { -1.0 };
        let visual = if style == CursorStyle::Default {
            CursorStyle::Tennis
        } else {
            style
        };
        Self {
            pos: origin,
            vel: P2::new(dir * 380.0, 340.0),
            angle: 0.0,
            spin: dir as f32 * 8.5,
            style: visual,
            age: 0.0,
            bounces: 0,
        }
    }

    /// Steps gravity, edge/floor bounces, friction, and returns `false` when expired.
    pub fn step(&mut self, dt: f64, min_x: f64, max_x: f64, floor_y: f64, ceil_y: f64) -> bool {
        let dt = dt.clamp(0.001, 0.05);
        self.age += dt;
        if self.age > 9.0 {
            return false;
        }
        const GRAVITY: f64 = 1080.0;
        let pad = 22.0;

        self.vel.y -= GRAVITY * dt;
        self.pos.x += self.vel.x * dt;
        self.pos.y += self.vel.y * dt;
        self.angle += self.spin * dt as f32;

        if self.pos.x < min_x + pad {
            self.pos.x = min_x + pad;
            self.vel.x = self.vel.x.abs() * 0.72;
            self.spin = -self.spin * 0.8;
            self.bounces += 1;
        } else if self.pos.x > max_x - pad {
            self.pos.x = max_x - pad;
            self.vel.x = -self.vel.x.abs() * 0.72;
            self.spin = -self.spin * 0.8;
            self.bounces += 1;
        }
        if self.pos.y > ceil_y - pad {
            self.pos.y = ceil_y - pad;
            self.vel.y = -self.vel.y.abs() * 0.65;
            self.bounces += 1;
        }
        if self.pos.y < floor_y + pad {
            self.pos.y = floor_y + pad;
            if self.vel.y.abs() > 85.0 {
                self.vel.y = self.vel.y.abs() * 0.62;
                self.vel.x *= 0.86;
                self.spin *= 0.82;
                self.bounces += 1;
            } else {
                self.vel.y = 0.0;
                self.vel.x *= (1.0 - 4.5 * dt).max(0.0);
                self.spin *= (1.0 - 5.0 * dt).max(0.0) as f32;
            }
        }
        true
    }
}

/// Click-through layered overlay window for rendering the thrown toy anywhere on screen.
pub struct ToyWindow {
    hwnd: HWND,
    surface: Surface,
    visible: bool,
}

impl ToyWindow {
    pub fn new() -> Result<Self, String> {
        let surface = Surface::new(TOY_SIZE, TOY_SIZE)?;
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None)
                .map_err(|e| format!("GetModuleHandleW toy failed: {e}"))?
                .into();
            let cls = wide("HuskyCursorToyOverlay");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(toy_wnd_proc),
                hInstance: hinst,
                lpszClassName: pcwstr(&cls),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let title = wide("Husky Toy");
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                pcwstr(&cls),
                pcwstr(&title),
                WS_POPUP,
                0,
                0,
                TOY_SIZE,
                TOY_SIZE,
                None,
                None,
                hinst,
                None,
            )
            .map_err(|e| format!("CreateWindowExW toy failed: {e}"))?;
            Ok(Self { hwnd, surface, visible: false })
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false;
        }
    }

    pub fn present(&mut self, toy: &ThrownToy, dpi: f64) {
        self.surface.clear();
        rasterize_toy(&mut self.surface, toy.style, toy.angle);
        let x = (toy.pos.x * dpi).round() as i32 - TOY_SIZE / 2;
        let y = (-toy.pos.y * dpi).round() as i32 - TOY_SIZE / 2;
        let at = POINT { x, y };
        let zero = POINT { x: 0, y: 0 };
        let size = SIZE { cx: TOY_SIZE, cy: TOY_SIZE };
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1,
        };
        unsafe {
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                self.visible = true;
            }
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&at),
                Some(&size),
                self.surface.dc,
                Some(&zero),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }
}

impl Drop for ToyWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn toy_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[inline]
fn blend_premul(buf: &mut [u8], x: i32, y: i32, r: f32, g: f32, b: f32, a: f32) {
    let a = a.clamp(0.0, 1.0);
    if a <= 0.004 || x < 0 || y < 0 || x >= TOY_SIZE || y >= TOY_SIZE {
        return;
    }
    let idx = ((y * TOY_SIZE + x) * 4) as usize;
    let inv = 1.0 - a;
    let dst_b = buf[idx] as f32 / 255.0;
    let dst_g = buf[idx + 1] as f32 / 255.0;
    let dst_r = buf[idx + 2] as f32 / 255.0;
    let dst_a = buf[idx + 3] as f32 / 255.0;
    buf[idx] = ((b * a + dst_b * inv).clamp(0.0, 1.0) * 255.0) as u8;
    buf[idx + 1] = ((g * a + dst_g * inv).clamp(0.0, 1.0) * 255.0) as u8;
    buf[idx + 2] = ((r * a + dst_r * inv).clamp(0.0, 1.0) * 255.0) as u8;
    buf[idx + 3] = ((a + dst_a * inv).clamp(0.0, 1.0) * 255.0) as u8;
}

fn sd_capsule(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> f32 {
    let (pax, pay) = (px - ax, py - ay);
    let (bax, bay) = (bx - ax, by - ay);
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(0.001)).clamp(0.0, 1.0);
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    (dx * dx + dy * dy).sqrt() - r
}

fn rasterize_toy(surface: &mut Surface, style: CursorStyle, angle: f32) {
    let buf = unsafe {
        std::slice::from_raw_parts_mut(surface.bits as *mut u8, (TOY_SIZE * TOY_SIZE * 4) as usize)
    };
    let (ca, sa) = (angle.cos(), angle.sin());
    let half = TOY_SIZE as f32 * 0.5;

    for y in 0..TOY_SIZE {
        for x in 0..TOY_SIZE {
            let ux = x as f32 + 0.5 - half;
            let uy = y as f32 + 0.5 - half;
            let lx = ux * ca + uy * sa;
            let ly = -ux * sa + uy * ca;

            match style {
                CursorStyle::Bone | CursorStyle::Default => {
                    let shaft = sd_capsule(lx, ly, -8.5, 0.0, 8.5, 0.0, 3.6);
                    let k1 = ((lx + 9.0).powi(2) + (ly - 3.6).powi(2)).sqrt() - 3.8;
                    let k2 = ((lx + 9.0).powi(2) + (ly + 3.6).powi(2)).sqrt() - 3.8;
                    let k3 = ((lx - 9.0).powi(2) + (ly - 3.6).powi(2)).sqrt() - 3.8;
                    let k4 = ((lx - 9.0).powi(2) + (ly + 3.6).powi(2)).sqrt() - 3.8;
                    let d = shaft.min(k1).min(k2).min(k3).min(k4);
                    let out_a = (0.7 - d).clamp(0.0, 1.0);
                    let in_a = (0.2 - (d + 1.5)).clamp(0.0, 1.0);
                    let shade = (1.0 - ly * 0.032).clamp(0.82, 1.08);
                    blend_premul(buf, x, y, 0.14, 0.16, 0.20, out_a);
                    blend_premul(buf, x, y, 0.96 * shade, 0.93 * shade, 0.87 * shade, in_a);
                }
                CursorStyle::Yarn => {
                    let d = (ux * ux + uy * uy).sqrt() - 11.5;
                    let out_a = (0.7 - d).clamp(0.0, 1.0);
                    let in_a = (0.2 - (d + 1.5)).clamp(0.0, 1.0);
                    let stripe = ((lx + ly * 0.8) * 0.72).sin().abs();
                    let col = if stripe < 0.26 { (0.68, 0.14, 0.18) } else { (0.90, 0.26, 0.30) };
                    let light = (1.0 - (ux * 0.02 + uy * 0.03)).clamp(0.75, 1.15);
                    blend_premul(buf, x, y, 0.15, 0.10, 0.12, out_a);
                    blend_premul(buf, x, y, col.0 * light, col.1 * light, col.2 * light, in_a);
                }
                CursorStyle::Tennis => {
                    let d = (ux * ux + uy * uy).sqrt() - 11.5;
                    let out_a = (0.7 - d).clamp(0.0, 1.0);
                    let in_a = (0.2 - (d + 1.5)).clamp(0.0, 1.0);
                    let seam = ((lx * lx - ly * ly * 0.5).abs() - 48.0).abs() < 11.0;
                    let col = if seam { (0.96, 0.98, 0.92) } else { (0.76, 0.92, 0.18) };
                    let light = (1.0 - (ux * 0.018 + uy * 0.026)).clamp(0.78, 1.14);
                    blend_premul(buf, x, y, 0.14, 0.18, 0.10, out_a);
                    blend_premul(buf, x, y, col.0 * light, col.1 * light, col.2 * light, in_a);
                }
                CursorStyle::Laser => {
                    let r = (ux * ux + uy * uy).sqrt();
                    let glow = (1.0 - r / 17.0).max(0.0).powf(2.2) * 0.65;
                    let core = (0.7 - (r - 6.0)).clamp(0.0, 1.0);
                    blend_premul(buf, x, y, 1.0, 0.16, 0.18, glow);
                    blend_premul(buf, x, y, 1.0, 0.42, 0.42, core);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toy_bounces_on_floor_and_expires() {
        let mut toy = ThrownToy::spawn(P2::new(200.0, -100.0), CursorStyle::Bone, 1.0);
        for _ in 0..110 {
            assert!(toy.step(0.016, 0.0, 1280.0, -720.0, 0.0));
        }
        assert!(toy.bounces >= 1, "toy should have bounced off an edge or floor");
        assert!(toy.pos.y >= -720.0 + 20.0, "toy fell below floor: {}", toy.pos.y);
        assert!(toy.pos.x >= 0.0 && toy.pos.x <= 1280.0);

        toy.age = 9.1;
        assert!(!toy.step(0.016, 0.0, 1280.0, -720.0, 0.0));
    }
}
