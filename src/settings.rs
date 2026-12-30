use crate::renderer::{pcwstr, wide};
use crate::style::{AppConfig, CursorStyle};
use std::cell::RefCell;
use std::ffi::c_void;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject,
    DrawTextW, EndPaint, FillRect, InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor, DT_CENTER,
    DT_LEFT, DT_SINGLELINE, DT_VCENTER, HBRUSH, HDC, HFONT, HPEN, PAINTSTRUCT, PS_SOLID,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, RegisterClassW, SetForegroundWindow,
    ShowWindow, WM_CLOSE, WM_DESTROY, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WNDCLASSW,
    WS_CAPTION, WS_SYSMENU, SW_HIDE, SW_SHOW, CW_USEDEFAULT, HICON,
};

#[derive(Clone, Copy, Debug)]
pub enum SettingsEvent {
    Preset(&'static str),
    Cursor(CursorStyle),
    Size(f64),
    Fps(u32),
    ToggleSleep,
    ToggleHideTyping,
    TestDizzy,
    TestPurr,
    TestSleep,
    TestStretch,
    OpenConfig,
    ToggleVisible,
    Quit,
}

#[derive(Clone, Copy)]
struct Pill {
    rect: [i32; 4], // x, y, w, h
    label: &'static str,
    event: SettingsEvent,
    active: bool,
    accent: bool,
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
            visible: true,
        }
    }
}

thread_local! {
    static UI: RefCell<SettingsState> = RefCell::new(SettingsState::default());
}

const WIN_W: i32 = 432;
const WIN_H: i32 = 456;

fn rebuild_pills(st: &mut SettingsState) {
    let mut p = Vec::with_capacity(24);
    let add = |list: &mut Vec<Pill>, x: i32, y: i32, w: i32, h: i32, label: &'static str, event: SettingsEvent, active: bool, accent: bool| {
        list.push(Pill { rect: [x, y, w, h], label, event, active, accent });
    };

    // Row 1: Husky Form (y = 74)
    let forms = [
        ("Baby", "husky_baby", 92),
        ("Baby Clean", "husky_baby_dark", 104),
        ("Adult", "husky_adult", 90),
        ("Adult Clean", "husky_adult_dark", 100),
    ];
    let mut x = 18;
    for (lbl, id, w) in forms {
        add(&mut p, x, 74, w, 30, lbl, SettingsEvent::Preset(id), st.cfg_preset == id, false);
        x += w + 6;
    }

    // Row 2: Pointer Toy (y = 138)
    let toys = [
        ("Bone", CursorStyle::Bone, 70),
        ("Yarn", CursorStyle::Yarn, 70),
        ("Tennis", CursorStyle::Tennis, 76),
        ("Laser", CursorStyle::Laser, 70),
        ("Arrow", CursorStyle::Default, 74),
    ];
    x = 18;
    for (lbl, cs, w) in toys {
        add(&mut p, x, 138, w, 30, lbl, SettingsEvent::Cursor(cs), st.cfg_cursor == cs, false);
        x += w + 6;
    }

    // Row 3: Size (y = 202)
    let sizes = [("45%", 45.0), ("58%", 58.0), ("75%", 75.0), ("92%", 92.0)];
    x = 18;
    for (lbl, val) in sizes {
        add(&mut p, x, 202, 88, 30, lbl, SettingsEvent::Size(val), (st.cfg_size - val).abs() < 3.0, false);
        x += 94;
    }

    // Row 4: Target FPS (y = 266)
    let fps_opts = [("60 FPS", 60u32), ("90 FPS", 90u32), ("120 FPS", 120u32)];
    x = 18;
    for (lbl, val) in fps_opts {
        add(&mut p, x, 266, 86, 30, lbl, SettingsEvent::Fps(val), st.cfg_fps == val, false);
        x += 92;
    }
    // Behavior toggles right beside FPS
    add(&mut p, 304, 266, 110, 30, if st.cfg_sleep { "Sleep: ON" } else { "Sleep: OFF" }, SettingsEvent::ToggleSleep, st.cfg_sleep, false);

    // Row 5: Test Reaction (y = 330)
    add(&mut p, 18, 330, 88, 30, "Dizzy", SettingsEvent::TestDizzy, false, false);
    add(&mut p, 112, 330, 88, 30, "Happy", SettingsEvent::TestPurr, false, false);
    add(&mut p, 206, 330, 88, 30, "Sleep", SettingsEvent::TestSleep, false, false);
    add(&mut p, 300, 330, 114, 30, if st.cfg_hide_typing { "Type Hide: ON" } else { "Type Hide: OFF" }, SettingsEvent::ToggleHideTyping, st.cfg_hide_typing, false);

    // Footer actions (y = 382)
    add(&mut p, 18, 382, 132, 34, if st.visible { "Hide Husky" } else { "Show Husky" }, SettingsEvent::ToggleVisible, false, true);
    add(&mut p, 158, 382, 136, 34, "Open JSON", SettingsEvent::OpenConfig, false, false);
    add(&mut p, 302, 382, 112, 34, "Quit", SettingsEvent::Quit, false, false);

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
            let cls = wide("HuskyCursorSettingsWin");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(settings_wnd_proc),
                hInstance: hinst,
                hIcon: icon,
                lpszClassName: pcwstr(&cls),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let title = wide("Husky Cursor — Settings");
            let Ok(hwnd) = CreateWindowExW(
                Default::default(),
                pcwstr(&cls),
                pcwstr(&title),
                WS_CAPTION | WS_SYSMENU,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                WIN_W,
                WIN_H,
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

#[inline]
const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

unsafe fn make_font(height: i32, weight: i32) -> HFONT {
    let face = wide("Segoe UI");
    CreateFontW(
        height, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, pcwstr(&face),
    )
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc: HDC = BeginPaint(hwnd, &mut ps);
    let rc = RECT { left: 0, top: 0, right: WIN_W, bottom: WIN_H };
    let bg = CreateSolidBrush(rgb(20, 23, 29));
    FillRect(hdc, &rc, bg);
    let _ = DeleteObject(bg);

    SetBkMode(hdc, TRANSPARENT);
    let font_title = make_font(-18, 700);
    let font_sec = make_font(-12, 600);
    let font_btn = make_font(-13, 600);

    // Header
    SelectObject(hdc, font_title);
    SetTextColor(hdc, rgb(242, 245, 250));
    let mut r = RECT { left: 18, top: 14, right: WIN_W - 18, bottom: 40 };
    let mut t = wide("Husky Cursor");
    DrawTextW(hdc, &mut t, &mut r, DT_LEFT | DT_SINGLELINE | DT_VCENTER);

    SelectObject(hdc, font_sec);
    SetTextColor(hdc, rgb(138, 150, 168));
    let sections = [
        (52, "FORM"),
        (116, "POINTER TOY"),
        (180, "COMPANION SIZE"),
        (244, "FRAMERATE & SLEEP"),
        (308, "TEST REACTION"),
    ];
    for (y, label) in sections {
        let mut sr = RECT { left: 18, top: y, right: WIN_W - 18, bottom: y + 18 };
        let mut st_w = wide(label);
        DrawTextW(hdc, &mut st_w, &mut sr, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    }

    // Subtle divider before footer
    let div_br = CreateSolidBrush(rgb(40, 46, 56));
    let div_rc = RECT { left: 18, top: 370, right: WIN_W - 18, bottom: 371 };
    FillRect(hdc, &div_rc, div_br);
    let _ = DeleteObject(div_br);

    SelectObject(hdc, font_btn);
    UI.with(|ui| {
        let st = ui.borrow();
        for (idx, pill) in st.pills.iter().enumerate() {
            let hover = st.hover_idx == Some(idx);
            let [x, y, w, h] = pill.rect;
            let fill_col = if pill.active || pill.accent {
                if hover { rgb(74, 152, 255) } else { rgb(48, 128, 242) }
            } else if hover {
                rgb(46, 54, 68)
            } else {
                rgb(31, 36, 46)
            };
            let border_col = if pill.active || pill.accent {
                rgb(94, 168, 255)
            } else if hover {
                rgb(86, 98, 118)
            } else {
                rgb(48, 56, 68)
            };
            let br: HBRUSH = CreateSolidBrush(fill_col);
            let pen: HPEN = CreatePen(PS_SOLID, 1, border_col);
            let old_br = SelectObject(hdc, br);
            let old_pen = SelectObject(hdc, pen);
            let _ = RoundRect(hdc, x, y, x + w, y + h, 10, 10);
            SelectObject(hdc, old_br);
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(br);
            let _ = DeleteObject(pen);

            SetTextColor(
                hdc,
                if pill.active || pill.accent {
                    rgb(255, 255, 255)
                } else {
                    rgb(218, 224, 234)
                },
            );
            let mut pr = RECT { left: x, top: y, right: x + w, bottom: y + h };
            let mut txt = wide(pill.label);
            DrawTextW(hdc, &mut txt, &mut pr, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        }
    });

    let _ = DeleteObject(font_title);
    let _ = DeleteObject(font_sec);
    let _ = DeleteObject(font_btn);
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
                let hit = st.pills.iter().find(|p| {
                    x >= p.rect[0] && x <= p.rect[0] + p.rect[2]
                        && y >= p.rect[1] && y <= p.rect[1] + p.rect[3]
                }).map(|p| p.event);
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
        _ => windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
