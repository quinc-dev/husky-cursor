#![allow(dead_code)]
use crate::renderer::{pcwstr, wide};
use crate::style::{AppConfig, CursorStyle};
use std::cell::RefCell;
use std::ffi::c_void;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, EndPaint, InvalidateRect, SelectObject, SetBkMode, SetTextColor, BitBlt,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, HDC, HFONT, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW,
    SetForegroundWindow, ShowWindow, CW_USEDEFAULT, HICON, SW_HIDE, SW_SHOW, WM_CLOSE,
    WM_DESTROY, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WNDCLASSW, WS_CAPTION, WS_SYSMENU,
};

#[derive(Clone, Copy, Debug)]
pub enum SettingsEvent {
    Preset(&'static str),
    Cursor(CursorStyle),
    Size(f64),
    Fps(u32),
    ToggleSleep,
    ToggleHideTyping,
    ToggleSound,
    TestDizzy,
    TestPurr,
    TestSleep,
    TestYawn,
    TestBow,
    TestHowl,
    OpenConfig,
    ToggleVisible,
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PillKind {
    Segment,
    Toggle,
    Action,
    Primary,
    Danger,
}

#[derive(Clone, Copy)]
struct Pill {
    rect: [i32; 4], // x, y, w, h
    label: &'static str,
    event: SettingsEvent,
    active: bool,
    kind: PillKind,
}

struct SettingsState {
    hwnd: Option<HWND>,
    pills: Vec<Pill>,
    hover_idx: Option<usize>,
    pending: Vec<SettingsEvent>,
    cfg_preset: String,
    cfg_cursor: CursorStyle,
    cfg_size: f64,
    cfg_fps: u32,
    cfg_sleep: bool,
    cfg_hide_typing: bool,
    cfg_sound: bool,
    visible: bool,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            hwnd: None,
            pills: Vec::new(),
            hover_idx: None,
            pending: Vec::new(),
            cfg_preset: "husky_baby".into(),
            cfg_cursor: CursorStyle::Bone,
            cfg_size: 58.0,
            cfg_fps: 90,
            cfg_sleep: true,
            cfg_hide_typing: true,
            cfg_sound: true,
            visible: true,
        }
    }
}

thread_local! {
    static UI: RefCell<SettingsState> = RefCell::new(SettingsState::default());
}

const HUSKY_ICON_BGRA: &[u8] = include_bytes!("../assets/husky_32.bgra");

// Exact CLIENT area dimensions (window frame added via AdjustWindowRectEx!)
const CW: i32 = 440;
const CH: i32 = 486;
const PAD: i32 = 22;
const INNER: i32 = CW - PAD * 2; // 396px exact unified grid width!

fn row_rects(y: i32, h: i32, count: usize, gap: i32) -> Vec<[i32; 4]> {
    let total_gap = gap * (count as i32 - 1);
    let base_w = (INNER - total_gap) / count as i32;
    let rem = (INNER - total_gap) % count as i32;
    let mut out = Vec::with_capacity(count);
    let mut x = PAD;
    for i in 0..count {
        let w = base_w + if (i as i32) < rem { 1 } else { 0 };
        out.push([x, y, w, h]);
        x += w + gap;
    }
    out
}

fn rebuild_pills(st: &mut SettingsState) {
    let mut p = Vec::with_capacity(24);

    // Row 1: Baby Husky Outfit (2 equal columns across 396px)
    let forms = [
        ("With Shirt", "husky_baby"),
        ("No Shirt", "husky_baby_dark"),
    ];
    for (r, (lbl, id)) in row_rects(86, 32, 2, 8).into_iter().zip(forms) {
        p.push(Pill { rect: r, label: lbl, event: SettingsEvent::Preset(id), active: st.cfg_preset == id, kind: PillKind::Segment });
    }

    // Row 2: Pointer Toy (5 equal columns across 396px)
    let toys = [
        ("Bone", CursorStyle::Bone),
        ("Yarn", CursorStyle::Yarn),
        ("Tennis", CursorStyle::Tennis),
        ("Laser", CursorStyle::Laser),
        ("Arrow", CursorStyle::Default),
    ];
    for (r, (lbl, cs)) in row_rects(152, 32, 5, 6).into_iter().zip(toys) {
        p.push(Pill { rect: r, label: lbl, event: SettingsEvent::Cursor(cs), active: st.cfg_cursor == cs, kind: PillKind::Segment });
    }

    // Row 3: Size (4 equal columns across 396px)
    let sizes = [("45%", 45.0), ("58%", 58.0), ("75%", 75.0), ("92%", 92.0)];
    for (r, (lbl, val)) in row_rects(218, 32, 4, 6).into_iter().zip(sizes) {
        p.push(Pill { rect: r, label: lbl, event: SettingsEvent::Size(val), active: (st.cfg_size - val).abs() < 3.0, kind: PillKind::Segment });
    }

    // Row 4: Framerate (3 equal columns across 396px)
    let fps_opts = [("60 FPS", 60u32), ("90 FPS", 90u32), ("120 FPS", 120u32)];
    for (r, (lbl, val)) in row_rects(284, 32, 3, 6).into_iter().zip(fps_opts) {
        p.push(Pill { rect: r, label: lbl, event: SettingsEvent::Fps(val), active: st.cfg_fps == val, kind: PillKind::Segment });
    }

    // Row 5: Quiet behavior toggles (3 equal columns with status dot)
    let tr = row_rects(324, 30, 3, 6);
    p.push(Pill { rect: tr[0], label: "Auto Sleep", event: SettingsEvent::ToggleSleep, active: st.cfg_sleep, kind: PillKind::Toggle });
    p.push(Pill { rect: tr[1], label: "Hide Typing", event: SettingsEvent::ToggleHideTyping, active: st.cfg_hide_typing, kind: PillKind::Toggle });
    p.push(Pill { rect: tr[2], label: "Sound FX", event: SettingsEvent::ToggleSound, active: st.cfg_sound, kind: PillKind::Toggle });

    // Row 6: Preview Reactions & Toy (compact 7-button clean strip split across 2 aligned tiers? Keep 1 crisp 6-col row!)
    let rx = [
        ("Dizzy", SettingsEvent::TestDizzy),
        ("Happy", SettingsEvent::TestPurr),
        ("Sleep", SettingsEvent::TestSleep),
        ("Yawn", SettingsEvent::TestYawn),
        ("Bow", SettingsEvent::TestBow),
        ("Howl", SettingsEvent::TestHowl),
    ];
    for (r, (lbl, ev)) in row_rects(386, 30, 6, 5).into_iter().zip(rx) {
        p.push(Pill { rect: r, label: lbl, event: ev, active: false, kind: PillKind::Action });
    }

    // Footer actions (3 equal balanced columns aligned to grid)
    let ft = row_rects(434, 36, 3, 8);
    p.push(Pill { rect: ft[0], label: if st.visible { "Hide Husky" } else { "Show Husky" }, event: SettingsEvent::ToggleVisible, active: false, kind: PillKind::Primary });
    p.push(Pill { rect: ft[1], label: "Open JSON", event: SettingsEvent::OpenConfig, active: false, kind: PillKind::Action });
    p.push(Pill { rect: ft[2], label: "Quit", event: SettingsEvent::Quit, active: false, kind: PillKind::Danger });

    st.pills = p;
}

pub fn sync_state(cfg: &AppConfig, visible: bool) {
    UI.with(|ui| {
        let mut st = ui.borrow_mut();
        st.cfg_preset = cfg.preset.clone();
        st.cfg_cursor = cfg.cursor_style;
        st.cfg_size = cfg.size;
        st.cfg_fps = cfg.active_fps;
        st.cfg_sleep = cfg.allow_sleep;
        st.cfg_hide_typing = cfg.hide_while_typing;
        st.cfg_sound = cfg.sound_enabled;
        st.visible = visible;
        rebuild_pills(&mut st);
        if let Some(hwnd) = st.hwnd {
            unsafe {
                let _ = InvalidateRect(hwnd, None, false);
            }
        }
    });
}

pub fn drain_events() -> Vec<SettingsEvent> {
    UI.with(|ui| std::mem::take(&mut ui.borrow_mut().pending))
}

pub fn open_or_focus(icon: HICON, cfg: &AppConfig, visible: bool) {
    sync_state(cfg, visible);
    UI.with(|ui| {
        let mut st = ui.borrow_mut();
        if let Some(hwnd) = st.hwnd {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
                let _ = InvalidateRect(hwnd, None, false);
            }
            return;
        }
        unsafe {
            let hinst: HINSTANCE = match GetModuleHandleW(None) {
                Ok(h) => h.into(),
                Err(_) => return,
            };
            let cls = wide("HuskyCursorSettingsWinV2");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(settings_wnd_proc),
                hInstance: hinst,
                hIcon: icon,
                lpszClassName: pcwstr(&cls),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            // Compute exact outer window size so CLIENT area is strictly CW x CH!
            let mut wr = RECT { left: 0, top: 0, right: CW, bottom: CH };
            let style = WS_CAPTION | WS_SYSMENU;
            let _ = AdjustWindowRectEx(&mut wr, style, false, Default::default());
            let title = wide("Husky Cursor");
            let Ok(hwnd) = CreateWindowExW(
                Default::default(),
                pcwstr(&cls),
                pcwstr(&title),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                wr.right - wr.left,
                wr.bottom - wr.top,
                None,
                None,
                hinst,
                None,
            ) else {
                return;
            };
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            st.hwnd = Some(hwnd);
        }
    });
}

pub fn close_window() {
    UI.with(|ui| {
        if let Some(hwnd) = ui.borrow_mut().hwnd.take() {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    });
}

// --- Software anti-aliased rounded-box rasterizer (crisp 1px seams, zero jagged GDI RoundRect!) ---

#[inline]
fn blend_px(buf: &mut [u8], w: i32, h: i32, x: i32, y: i32, r: u8, g: u8, b: u8, a: f32) {
    if x < 0 || y < 0 || x >= w || y >= h || a <= 0.004 {
        return;
    }
    let idx = ((y * w + x) * 4) as usize;
    let inv = 1.0 - a;
    buf[idx] = (buf[idx] as f32 * inv + b as f32 * a) as u8;
    buf[idx + 1] = (buf[idx + 1] as f32 * inv + g as f32 * a) as u8;
    buf[idx + 2] = (buf[idx + 2] as f32 * inv + r as f32 * a) as u8;
    buf[idx + 3] = 255;
}

fn fill_aa_round_rect(
    buf: &mut [u8],
    bw: i32,
    bh: i32,
    rect: [i32; 4],
    radius: f32,
    fill: (u8, u8, u8),
    border: (u8, u8, u8),
    border_w: f32,
) {
    let [rx, ry, rw, rh] = rect;
    let cx = rx as f32 + rw as f32 * 0.5;
    let cy = ry as f32 + rh as f32 * 0.5;
    let hx = rw as f32 * 0.5 - radius;
    let hy = rh as f32 * 0.5 - radius;
    let y0 = (ry - 2).max(0);
    let y1 = (ry + rh + 2).min(bh - 1);
    let x0 = (rx - 2).max(0);
    let x1 = (rx + rw + 2).min(bw - 1);

    for y in y0..=y1 {
        for x in x0..=x1 {
            let qx = (x as f32 + 0.5 - cx).abs() - hx;
            let qy = (y as f32 + 0.5 - cy).abs() - hy;
            let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            let inn = qx.max(qy).min(0.0);
            let d = out + inn - radius;
            let outer_a = (0.5 - d).clamp(0.0, 1.0);
            if outer_a <= 0.004 {
                continue;
            }
            let inner_a = (0.5 - (d + border_w)).clamp(0.0, 1.0);
            blend_px(buf, bw, bh, x, y, border.0, border.1, border.2, outer_a);
            if inner_a > 0.004 {
                blend_px(buf, bw, bh, x, y, fill.0, fill.1, fill.2, inner_a);
            }
        }
    }
}

fn fill_aa_circle(buf: &mut [u8], bw: i32, bh: i32, cx: f32, cy: f32, rad: f32, col: (u8, u8, u8)) {
    let x0 = (cx - rad - 2.0).floor().max(0.0) as i32;
    let x1 = (cx + rad + 2.0).ceil().min((bw - 1) as f32) as i32;
    let y0 = (cy - rad - 2.0).floor().max(0.0) as i32;
    let y1 = (cy + rad + 2.0).ceil().min((bh - 1) as f32) as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() - rad;
            let a = (0.5 - d).clamp(0.0, 1.0);
            blend_px(buf, bw, bh, x, y, col.0, col.1, col.2, a);
        }
    }
}

fn blit_header_icon(buf: &mut [u8], bw: i32, bh: i32, ox: i32, oy: i32) {
    for y in 0..32 {
        for x in 0..32 {
            let si = ((y * 32 + x) * 4) as usize;
            let (b, g, r, a) = (
                HUSKY_ICON_BGRA[si],
                HUSKY_ICON_BGRA[si + 1],
                HUSKY_ICON_BGRA[si + 2],
                HUSKY_ICON_BGRA[si + 3] as f32 / 255.0,
            );
            blend_px(buf, bw, bh, ox + x, oy + y, r, g, b, a);
        }
    }
}

#[inline]
const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

unsafe fn make_font(height: i32, weight: i32) -> HFONT {
    let face = wide("Segoe UI");
    CreateFontW(height, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, pcwstr(&face))
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc: HDC = BeginPaint(hwnd, &mut ps);

    let mem_dc = CreateCompatibleDC(hdc);
    let bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: CW,
            biHeight: -CH,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let Ok(dib) = CreateDIBSection(mem_dc, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
        let _ = DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
        return;
    };
    let old_bmp = SelectObject(mem_dc, dib);

    // Fill matte obsidian background #12151B
    let buf = std::slice::from_raw_parts_mut(bits as *mut u8, (CW * CH * 4) as usize);
    for px in buf.chunks_exact_mut(4) {
        px[0] = 27; // B
        px[1] = 21; // G
        px[2] = 18; // R
        px[3] = 255;
    }

    // Header Husky icon + subtle divider lines
    blit_header_icon(buf, CW, CH, PAD, 16);
    for x in PAD..(CW - PAD) {
        blend_px(buf, CW, CH, x, 58, 38, 44, 54, 1.0);
        blend_px(buf, CW, CH, x, 424, 38, 44, 54, 1.0);
    }

    // Draw all anti-aliased pills first
    let pills_copy = UI.with(|ui| {
        let st = ui.borrow();
        (st.pills.clone(), st.hover_idx)
    });
    for (idx, pill) in pills_copy.0.iter().enumerate() {
        let hover = pills_copy.1 == Some(idx);
        let (fill, border) = match pill.kind {
            PillKind::Segment => {
                if pill.active {
                    ((238, 242, 248), (238, 242, 248)) // crisp ivory-white active pill (Linear/Raycast style!)
                } else if hover {
                    ((36, 42, 54), (66, 76, 94))
                } else {
                    ((26, 30, 38), (44, 51, 63))
                }
            }
            PillKind::Toggle => {
                if hover {
                    ((36, 42, 54), (68, 78, 96))
                } else {
                    ((24, 28, 36), (42, 48, 60))
                }
            }
            PillKind::Action => {
                if hover {
                    ((38, 45, 58), (70, 82, 102))
                } else {
                    ((26, 30, 38), (44, 51, 63))
                }
            }
            PillKind::Primary => {
                if hover {
                    ((62, 122, 232), (88, 144, 244))
                } else {
                    ((44, 102, 214), (66, 122, 230))
                }
            }
            PillKind::Danger => {
                if hover {
                    ((64, 32, 36), (132, 54, 62))
                } else {
                    ((32, 24, 28), (58, 42, 48))
                }
            }
        };
        fill_aa_round_rect(buf, CW, CH, pill.rect, 7.0, fill, border, 1.0);
        if pill.kind == PillKind::Toggle {
            let dot_col = if pill.active { (74, 214, 128) } else { (82, 92, 108) };
            fill_aa_circle(
                buf,
                CW,
                CH,
                pill.rect[0] as f32 + 16.0,
                pill.rect[1] as f32 + pill.rect[3] as f32 * 0.5,
                3.8,
                dot_col,
            );
        }
    }

    // Crisp Segoe UI text overlay (with DT_NOPREFIX so '&' never turns into '_')
    SetBkMode(mem_dc, TRANSPARENT);
    let font_title = make_font(-17, 700);
    let font_sub = make_font(-11, 500);
    let font_sec = make_font(-11, 700);
    let font_btn = make_font(-12, 600);
    let flags_l = DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
    let flags_c = DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;

    SelectObject(mem_dc, font_title);
    SetTextColor(mem_dc, rgb(242, 245, 250));
    let mut tr = RECT { left: PAD + 42, top: 14, right: CW - PAD, bottom: 34 };
    let mut title_w = wide("Husky Cursor");
    DrawTextW(mem_dc, &mut title_w, &mut tr, flags_l);

    SelectObject(mem_dc, font_sub);
    SetTextColor(mem_dc, rgb(128, 140, 158));
    let mut sr = RECT { left: PAD + 42, top: 33, right: CW - PAD, bottom: 49 };
    let mut sub_w = wide("Ctrl + Alt + Shift + C  to toggle");
    DrawTextW(mem_dc, &mut sub_w, &mut sr, flags_l);

    SelectObject(mem_dc, font_sec);
    SetTextColor(mem_dc, rgb(122, 134, 152));
    for (y, label) in [
        (66, "FORM"),
        (132, "POINTER TOY"),
        (198, "SIZE"),
        (264, "FRAMERATE & BEHAVIOR"),
        (366, "PREVIEW REACTION"),
    ] {
        let mut r = RECT { left: PAD, top: y, right: CW - PAD, bottom: y + 16 };
        let mut w = wide(label);
        DrawTextW(mem_dc, &mut w, &mut r, flags_l);
    }

    SelectObject(mem_dc, font_btn);
    for pill in &pills_copy.0 {
        let [x, y, w, h] = pill.rect;
        let text_col = match pill.kind {
            PillKind::Segment if pill.active => rgb(16, 20, 26),
            PillKind::Primary => rgb(255, 255, 255),
            PillKind::Danger => rgb(235, 165, 172),
            _ => rgb(214, 221, 232),
        };
        SetTextColor(mem_dc, text_col);
        let left_pad = if pill.kind == PillKind::Toggle { 14 } else { 0 };
        let mut pr = RECT { left: x + left_pad, top: y, right: x + w, bottom: y + h };
        let mut txt = wide(pill.label);
        DrawTextW(mem_dc, &mut txt, &mut pr, flags_c);
    }

    let _ = BitBlt(hdc, 0, 0, CW, CH, mem_dc, 0, 0, SRCCOPY);

    let _ = DeleteObject(font_title);
    let _ = DeleteObject(font_sub);
    let _ = DeleteObject(font_sec);
    let _ = DeleteObject(font_btn);
    SelectObject(mem_dc, old_bmp);
    let _ = DeleteObject(dib);
    let _ = DeleteDC(mem_dc);
    let _ = EndPaint(hwnd, &ps);
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let changed = UI.with(|ui| {
                let mut st = ui.borrow_mut();
                let hit = st.pills.iter().position(|p| {
                    x >= p.rect[0] && x <= p.rect[0] + p.rect[2]
                        && y >= p.rect[1] && y <= p.rect[1] + p.rect[3]
                });
                if hit != st.hover_idx {
                    st.hover_idx = hit;
                    true
                } else {
                    false
                }
            });
            if changed {
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            UI.with(|ui| {
                let mut st = ui.borrow_mut();
                let hit = st
                    .pills
                    .iter()
                    .find(|p| {
                        x >= p.rect[0] && x <= p.rect[0] + p.rect[2]
                            && y >= p.rect[1] && y <= p.rect[1] + p.rect[3]
                    })
                    .map(|p| p.event);
                if let Some(ev) = hit {
                    st.pending.push(ev);
                }
            });
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        WM_DESTROY => {
            UI.with(|ui| ui.borrow_mut().hwnd = None);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
