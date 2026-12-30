use crate::renderer::{pcwstr, wide, Surface};
use crate::style::{CursorStyle, Style};
use std::cell::RefCell;
use std::mem::size_of;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, BLENDFUNCTION, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
    RAWINPUTHEADER, RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEMOUSE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, RegisterHotKey, UnregisterHotKey, LASTINPUTINFO,
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE,
    NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorInfo, GetCursorPos, GetSystemMetrics, LoadCursorW, LoadIconW,
    PeekMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, SetWindowPos,
    ShowWindow, TrackPopupMenu, TranslateMessage, UpdateLayeredWindow,
    CURSORINFO, CW_USEDEFAULT, HMENU, HWND_MESSAGE, HWND_TOPMOST, IDC_ARROW, IDI_APPLICATION,
    MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, PM_REMOVE, SM_SWAPBUTTON,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, ULW_ALPHA, WM_APP, WM_COMMAND, WM_DESTROY, WM_HOTKEY,
    WM_INPUT, WM_RBUTTONUP, WM_LBUTTONDBLCLK, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

pub const HOTKEY_TOGGLE_ID: i32 = 1;
pub const WM_TRAY_ICON: u32 = WM_APP + 1;

pub const CMD_TOGGLE: usize = 1001;
pub const CMD_RELOAD_CONFIG: usize = 1002;
pub const CMD_OPEN_CONFIG: usize = 1003;
pub const CMD_QUIT: usize = 1004;
pub const CMD_PRESET_BASE: usize = 2000;
pub const CMD_CURSOR_BASE: usize = 2100;
pub const CMD_SIZE_BASE: usize = 2200;
pub const CMD_STATE_DIZZY: usize = 2301;
pub const CMD_STATE_PURR: usize = 2302;
pub const CMD_STATE_SLEEP: usize = 2303;
pub const CMD_STATE_STRETCH: usize = 2304;

pub const SIZE_OPTIONS: [(&str, f64); 4] = [
    ("Tiny (45%)", 45.0),
    ("Baby / Normal (58%)", 58.0),
    ("Medium (75%)", 75.0),
    ("Adult / Large (92%)", 92.0),
];

#[derive(Default, Clone, Copy, Debug)]
pub struct InputAccumulator {
    pub left_clicks: u32,
    pub right_clicks: u32,
    pub other_clicks: u32,
    pub scroll: f64,
    pub events: u32,
}

#[derive(Default)]
struct SharedState {
    input: InputAccumulator,
    pending_cmd: Option<usize>,
    active_preset: String,
    active_cursor: Option<CursorStyle>,
    active_size: f64,
    visible: bool,
}

thread_local! {
    static STATE: RefCell<SharedState> = RefCell::new(SharedState {
        visible: true,
        active_size: 58.0,
        ..Default::default()
    });
}

pub fn set_tray_state(preset: &str, cursor: CursorStyle, size: f64, visible: bool) {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.active_preset = preset.to_string();
        st.active_cursor = Some(cursor);
        st.active_size = size;
        st.visible = visible;
    });
}

pub fn drain_input() -> InputAccumulator {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        let out = st.input;
        st.input = InputAccumulator::default();
        out
    })
}

pub fn take_command() -> Option<usize> {
    STATE.with(|s| s.borrow_mut().pending_cmd.take())
}

pub fn cursor_pos() -> (i32, i32) {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

pub fn key_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

pub fn mouse_buttons() -> (bool, bool, bool) {
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 };
    let l = key_down(VK_LBUTTON.0 as i32);
    let r = key_down(VK_RBUTTON.0 as i32);
    let m = key_down(VK_MBUTTON.0 as i32);
    if swapped { (r, l, m) } else { (l, r, m) }
}

pub fn dpi_scale_at(x: i32, y: i32) -> f64 {
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut dx = 96u32;
        let mut dy = 96u32;
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_ok() && dx > 0 {
            dx as f64 / 96.0
        } else {
            1.0
        }
    }
}

pub fn is_cursor_busy() -> bool {
    unsafe {
        let mut ci = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        if GetCursorInfo(&mut ci).is_ok() {
            // Heuristic: busy/app-starting cursors differ from standard IDC_ARROW.
            let std_arrow = LoadCursorW(None, IDC_ARROW).ok();
            ci.flags.0 != 0 && std_arrow.map_or(false, |a| ci.hCursor != a)
        } else {
            false
        }
    }
}

pub fn is_fullscreen_game() -> bool {
    unsafe {
        SHQueryUserNotificationState()
            .map(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN)
            .unwrap_or(false)
    }
}

pub fn last_input_tick() -> u32 {
    unsafe {
        let mut li = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut li).as_bool() {
            li.dwTime
        } else {
            GetTickCount()
        }
    }
}

pub fn open_path_in_shell(path: &std::path::Path) {
    let w = wide(&path.to_string_lossy());
    let verb = wide("open");
    unsafe {
        ShellExecuteW(None, pcwstr(&verb), pcwstr(&w), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
    }
}

pub fn pump_messages() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Transparent, always-on-top, click-through Win32 layered window.
pub struct OverlayWindow {
    pub hwnd: HWND,
    pub host_hwnd: HWND,
    nid: NOTIFYICONDATAW,
}

impl OverlayWindow {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None)
                .map_err(|e| format!("GetModuleHandleW failed: {e}"))?
                .into();
            let class_name = wide("CatCursorWinOverlay");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinst,
                lpszClassName: pcwstr(&class_name),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let title = wide("Cat Cursor Overlay");
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                pcwstr(&class_name),
                pcwstr(&title),
                WS_POPUP,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                240,
                220,
                None,
                None,
                hinst,
                None,
            )
            .map_err(|e| format!("CreateWindowExW overlay failed: {e}"))?;

            // Message-only host window for Raw Input (mouse only) + tray icon + hotkey.
            let host_title = wide("Cat Cursor Host");
            let host_hwnd = CreateWindowExW(
                Default::default(),
                pcwstr(&class_name),
                pcwstr(&host_title),
                WS_POPUP,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                hinst,
                None,
            )
            .map_err(|e| format!("CreateWindowExW host failed: {e}"))?;

            let rid = [RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x02, // Generic Desktop Mouse ONLY (no keyboard access)
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: host_hwnd,
            }];
            let _ = RegisterRawInputDevices(&rid, size_of::<RAWINPUTDEVICE>() as u32);
            let _ = RegisterHotKey(
                host_hwnd,
                HOTKEY_TOGGLE_ID,
                MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                b'C' as u32,
            );

            let mut nid = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: host_hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY_ICON,
                hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
                ..Default::default()
            };
            let tip = "Cat Cursor (Ctrl+Alt+Shift+C)";
            for (i, ch) in tip.encode_utf16().take(nid.szTip.len() - 1).enumerate() {
                nid.szTip[i] = ch;
            }
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

            Ok(Self { hwnd, host_hwnd, nid })
        }
    }

    pub fn present(&self, surface: &Surface, x: i32, y: i32, alpha: f64) {
        let at = POINT { x, y };
        let zero = POINT { x: 0, y: 0 };
        let size = SIZE { cx: surface.w, cy: surface.h };
        let blend = BLENDFUNCTION {
            BlendOp: 0, // AC_SRC_OVER
            BlendFlags: 0,
            SourceConstantAlpha: (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
            AlphaFormat: 1, // AC_SRC_ALPHA
        };
        unsafe {
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&at),
                Some(&size),
                surface.dc,
                Some(&zero),
                windows::Win32::Foundation::COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    pub fn set_visible(&self, on: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }

    pub fn raise(&self) {
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

impl Drop for OverlayWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.nid);
            let _ = UnregisterHotKey(self.host_hwnd, HOTKEY_TOGGLE_ID);
            let _ = DestroyWindow(self.host_hwnd);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let menu: HMENU = match CreatePopupMenu() {
        Ok(m) => m,
        Err(_) => return,
    };
    let (active, active_cursor, active_size, visible) = STATE.with(|s| {
        let st = s.borrow();
        (st.active_preset.clone(), st.active_cursor.unwrap_or(CursorStyle::Bone), st.active_size, st.visible)
    });

    let toggle_label = if visible { "Hide Husky  (Ctrl+Alt+Shift+C)" } else { "Show Husky  (Ctrl+Alt+Shift+C)" };
    let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE, pcwstr(&wide(toggle_label)));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

    // Husky Forms (Baby vs Adult)
    for (i, preset) in Style::builtins().into_iter().enumerate() {
        let flags = if preset.id.eq_ignore_ascii_case(&active) {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING | MF_UNCHECKED
        };
        let _ = AppendMenuW(menu, flags, CMD_PRESET_BASE + i, pcwstr(&wide(&preset.name)));
    }

    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    // Custom Cursor Pointer submenu
    if let Ok(cur_menu) = CreatePopupMenu() {
        for (i, &(cs, label)) in CursorStyle::all().iter().enumerate() {
            let flags = if cs == active_cursor { MF_STRING | MF_CHECKED } else { MF_STRING | MF_UNCHECKED };
            let _ = AppendMenuW(cur_menu, flags, CMD_CURSOR_BASE + i, pcwstr(&wide(label)));
        }
        let _ = AppendMenuW(menu, MF_STRING | windows::Win32::UI::WindowsAndMessaging::MF_POPUP, cur_menu.0 as usize, pcwstr(&wide("Pointer Toy")));
    }
    // Size submenu
    if let Ok(size_menu) = CreatePopupMenu() {
        for (i, &(label, val)) in SIZE_OPTIONS.iter().enumerate() {
            let flags = if (active_size - val).abs() < 3.0 { MF_STRING | MF_CHECKED } else { MF_STRING | MF_UNCHECKED };
            let _ = AppendMenuW(size_menu, flags, CMD_SIZE_BASE + i, pcwstr(&wide(label)));
        }
        let _ = AppendMenuW(menu, MF_STRING | windows::Win32::UI::WindowsAndMessaging::MF_POPUP, size_menu.0 as usize, pcwstr(&wide("Size")));
    }
    // State preview submenu
    if let Ok(st_menu) = CreatePopupMenu() {
        let _ = AppendMenuW(st_menu, MF_STRING, CMD_STATE_DIZZY, pcwstr(&wide("Dizzy (Stars)")));
        let _ = AppendMenuW(st_menu, MF_STRING, CMD_STATE_PURR, pcwstr(&wide("Happy (Hearts)")));
        let _ = AppendMenuW(st_menu, MF_STRING, CMD_STATE_SLEEP, pcwstr(&wide("Sleep (Zzz)")));
        let _ = AppendMenuW(st_menu, MF_STRING, CMD_STATE_STRETCH, pcwstr(&wide("Stretch")));
        let _ = AppendMenuW(menu, MF_STRING | windows::Win32::UI::WindowsAndMessaging::MF_POPUP, st_menu.0 as usize, pcwstr(&wide("Test Reaction")));
    }

    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    let _ = AppendMenuW(menu, MF_STRING, CMD_RELOAD_CONFIG, pcwstr(&wide("Reload config.json")));
    let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN_CONFIG, pcwstr(&wide("Open config folder")));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, pcwstr(&wide("Quit Husky Cursor")));

    let (x, y) = cursor_pos();
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, x, y, 0, hwnd, None);
    let _ = DestroyMenu(menu);
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_INPUT => {
            let mut size = 0u32;
            let raw_handle = HRAWINPUT(lparam.0 as *mut _);
            let head_size = size_of::<RAWINPUTHEADER>() as u32;
            GetRawInputData(raw_handle, RID_INPUT, None, &mut size, head_size);
            if size > 0 && size <= 128 {
                let mut buf = [0u8; 128];
                let read = GetRawInputData(
                    raw_handle,
                    RID_INPUT,
                    Some(buf.as_mut_ptr() as *mut _),
                    &mut size,
                    head_size,
                );
                if read > 0 {
                    let raw = &*(buf.as_ptr() as *const RAWINPUT);
                    if raw.header.dwType == RIM_TYPEMOUSE.0 {
                        let m = raw.data.mouse;
                        let flags = m.Anonymous.Anonymous.usButtonFlags;
                        let wheel = m.Anonymous.Anonymous.usButtonData as i16;
                        STATE.with(|s| {
                            let mut inp = s.borrow_mut().input;
                            inp.events += 1;
                            if (flags & 0x0001) != 0 { inp.left_clicks += 1; }
                            if (flags & 0x0004) != 0 { inp.right_clicks += 1; }
                            if (flags & 0x0010) != 0 { inp.other_clicks += 1; }
                            if (flags & 0x0C00) != 0 {
                                inp.scroll += (wheel as f64 / 120.0) * 6.0;
                            }
                            s.borrow_mut().input = inp;
                        });
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_TOGGLE_ID {
                STATE.with(|s| s.borrow_mut().pending_cmd = Some(CMD_TOGGLE));
            }
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            } else if ev == WM_LBUTTONDBLCLK {
                STATE.with(|s| s.borrow_mut().pending_cmd = Some(CMD_TOGGLE));
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            STATE.with(|s| s.borrow_mut().pending_cmd = Some(id));
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
