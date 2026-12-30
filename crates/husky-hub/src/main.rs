#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use husky_tokens::{palette, suite_root};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, COLORREF, ERROR_SUCCESS, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, EndPaint, InvalidateRect, SelectObject, SetBkMode, SetTextColor, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, HDC, HFONT, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};
use windows::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW,
    PostQuitMessage, RegisterClassW, ShowWindow, SystemParametersInfoW, TranslateMessage,
    CW_USEDEFAULT, MSG, SPIF_SENDCHANGE, SPI_SETCURSORS, SW_SHOW, SW_SHOWNORMAL, WM_DESTROY,
    WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WNDCLASSW, WS_CAPTION, WS_MINIMIZEBOX, WS_SYSMENU,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES_URL: &str = "https://github.com/quinc-dev/husky-cursor/releases/latest";
const RELEASES_API: &str = "https://api.github.com/repos/quinc-dev/husky-cursor/releases/latest";
const HUSKY_ICON_BGRA: &[u8] = include_bytes!("../../../assets/husky_32.bgra");
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "HuskyCursor";

const CW: i32 = 472;
const CH: i32 = 576;
const PAD: i32 = 24;
const INNER: i32 = CW - PAD * 2; // 424px unified grid

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct CursorCfg {
    preset: String,
    size: f64,
    cursor_style: String,
    allow_sleep: bool,
    sleep_after_sec: f64,
    hide_while_typing: bool,
    sound_enabled: bool,
    active_fps: u32,
    idle_fps: u32,
}

impl Default for CursorCfg {
    fn default() -> Self {
        Self {
            preset: "husky_baby".into(),
            size: 62.0,
            cursor_style: "bone".into(),
            allow_sleep: true,
            sleep_after_sec: 35.0,
            hide_while_typing: true,
            sound_enabled: true,
            active_fps: 90,
            idle_fps: 15,
        }
    }
}

impl CursorCfg {
    fn path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("cat-cursor-win").join("config.json")
    }

    fn load() -> Self {
        let p = Self::path();
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(cfg) = serde_json::from_str::<Self>(raw.trim_start_matches('\u{feff}')) {
                return cfg;
            }
        }
        Self::default()
    }

    fn save(&self) -> Result<(), String> {
        let p = Self::path();
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{e}"))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| format!("{e}"))?;
        std::fs::write(&p, json).map_err(|e| format!("{e}"))?;
        signal_event("Local\\HuskyCursorWinReload");
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    CursorStart,
    CursorStop,
    SoundsPreview,
    SoundsApply,
    SoundsRestore,
    IconsApply,
    IconsRestore,
    SetPreset(&'static str),
    SetPointer(&'static str),
    SetSize(u32),
    ToggleSleep,
    ToggleHideTyping,
    ToggleSound,
    ToggleStartup,
    CheckUpdate,
    OpenFolder,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BtnKind {
    Primary,
    Ghost,
    Segment,
    Toggle,
}

#[derive(Clone, Copy)]
struct Button {
    rect: [i32; 4],
    label: &'static str,
    action: Action,
    kind: BtnKind,
    active: bool,
}

struct HubState {
    cfg: CursorCfg,
    sounds_on: bool,
    icons_on: bool,
    startup_on: bool,
    status_line: String,
    hover: Option<usize>,
    buttons: Vec<Button>,
}

impl HubState {
    fn new() -> Self {
        let mut s = Self {
            cfg: CursorCfg::load(),
            sounds_on: false,
            icons_on: false,
            startup_on: false,
            status_line: "Ready — single hub for all Husky modules.".into(),
            hover: None,
            buttons: Vec::new(),
        };
        if repair_startup_path_if_moved() {
            s.status_line = "Updated Start with Windows path to this folder.".into();
        }
        s.refresh();
        s
    }

    fn refresh(&mut self) {
        self.sounds_on = query_module_applied("husky-sounds.exe");
        self.icons_on = query_module_applied("husky-icons.exe");
        self.startup_on = is_startup_enabled();
        self.rebuild_buttons();
    }

    fn rebuild_buttons(&mut self) {
        let mut b = Vec::with_capacity(24);
        let right = CW - PAD;

        // Top section: independent module actions
        b.push(Button { rect: [right - 156, 86, 74, 28], label: "Launch", action: Action::CursorStart, kind: BtnKind::Primary, active: false });
        b.push(Button { rect: [right - 76, 86, 76, 28], label: "Stop", action: Action::CursorStop, kind: BtnKind::Ghost, active: false });

        b.push(Button { rect: [right - 216, 134, 54, 28], label: "Test", action: Action::SoundsPreview, kind: BtnKind::Ghost, active: false });
        b.push(Button { rect: [right - 156, 134, 74, 28], label: "Apply", action: Action::SoundsApply, kind: BtnKind::Primary, active: false });
        b.push(Button { rect: [right - 76, 134, 76, 28], label: "Restore", action: Action::SoundsRestore, kind: BtnKind::Ghost, active: false });

        b.push(Button { rect: [right - 156, 182, 74, 28], label: "Apply", action: Action::IconsApply, kind: BtnKind::Primary, active: false });
        b.push(Button { rect: [right - 76, 182, 76, 28], label: "Restore", action: Action::IconsRestore, kind: BtnKind::Ghost, active: false });

        // Baby Husky unified settings (directly syncs config.json + Named Reload Event!)
        for (r, (lbl, id)) in row_rects(256, 30, 2, 6).into_iter().zip([("With Shirt", "husky_baby"), ("No Shirt", "husky_baby_dark")]) {
            b.push(Button { rect: r, label: lbl, action: Action::SetPreset(id), kind: BtnKind::Segment, active: self.cfg.preset == id });
        }
        let ptrs = [("Bone", "bone"), ("Yarn", "yarn"), ("Tennis", "tennis"), ("Laser", "laser"), ("Arrow", "default")];
        for (r, (lbl, id)) in row_rects(318, 30, 5, 5).into_iter().zip(ptrs) {
            b.push(Button { rect: r, label: lbl, action: Action::SetPointer(id), kind: BtnKind::Segment, active: self.cfg.cursor_style == id });
        }
        for (r, (lbl, sz)) in row_rects(380, 30, 4, 6).into_iter().zip([("45%", 45u32), ("62%", 62u32), ("78%", 78u32), ("94%", 94u32)]) {
            b.push(Button { rect: r, label: lbl, action: Action::SetSize(sz), kind: BtnKind::Segment, active: (self.cfg.size - sz as f64).abs() < 6.0 });
        }
        let tr = row_rects(422, 30, 3, 6);
        b.push(Button { rect: tr[0], label: "Auto Sleep", action: Action::ToggleSleep, kind: BtnKind::Toggle, active: self.cfg.allow_sleep });
        b.push(Button { rect: tr[1], label: "Hide Typing", action: Action::ToggleHideTyping, kind: BtnKind::Toggle, active: self.cfg.hide_while_typing });
        b.push(Button { rect: tr[2], label: "Sound FX", action: Action::ToggleSound, kind: BtnKind::Toggle, active: self.cfg.sound_enabled });

        // Footer (Start with Windows | Check Update | Open Folder)
        let fy = 498;
        let w_startup = 172;
        let gap = 8;
        let w_other = (INNER - w_startup - gap * 2) / 2;
        b.push(Button { rect: [PAD, fy, w_startup, 32], label: "Start with Windows", action: Action::ToggleStartup, kind: BtnKind::Toggle, active: self.startup_on });
        b.push(Button { rect: [PAD + w_startup + gap, fy, w_other, 32], label: "Check Update", action: Action::CheckUpdate, kind: BtnKind::Ghost, active: false });
        b.push(Button { rect: [PAD + w_startup + gap * 2 + w_other, fy, INNER - w_startup - gap * 2 - w_other, 32], label: "Open Folder", action: Action::OpenFolder, kind: BtnKind::Ghost, active: false });

        self.buttons = b;
    }
}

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

thread_local! {
    static HUB: RefCell<Option<HubState>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn signal_event(name: &str) -> bool {
    unsafe {
        let wn = wide(name);
        if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(wn.as_ptr())) {
            let _ = SetEvent(ev);
            let _ = CloseHandle(ev);
            return true;
        }
    }
    false
}

fn sibling_exe(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(name)))
        .unwrap_or_else(|| PathBuf::from(name))
}

fn run_module(exe: &str, args: &[&str]) -> Result<String, String> {
    let path = sibling_exe(exe);
    if !path.exists() {
        return Err(format!("Missing {exe} beside husky-hub.exe"));
    }
    let out = Command::new(&path)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to run {exe}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

fn query_module_applied(exe: &str) -> bool {
    run_module(exe, &["status"]).map(|s| s == "APPLIED").unwrap_or(false)
}

fn read_startup_value() -> Option<String> {
    unsafe {
        let wk = wide(RUN_KEY);
        let wn = wide(RUN_VALUE);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(wk.as_ptr()), 0, KEY_READ, &mut hkey) != ERROR_SUCCESS {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut bytes = (buf.len() * 2) as u32;
        let res = RegQueryValueExW(hkey, PCWSTR(wn.as_ptr()), None, None, Some(buf.as_mut_ptr() as *mut u8), Some(&mut bytes));
        let _ = RegCloseKey(hkey);
        if res != ERROR_SUCCESS || bytes < 2 {
            return None;
        }
        let slice = &buf[..(bytes as usize / 2).min(buf.len())];
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        Some(String::from_utf16_lossy(&slice[..end]))
    }
}

fn is_startup_enabled() -> bool {
    read_startup_value().is_some()
}

fn repair_startup_path_if_moved() -> bool {
    let Some(raw) = read_startup_value() else { return false };
    let current = PathBuf::from(raw.trim().trim_matches('"'));
    let expected = sibling_exe("husky-cursor.exe");
    if !current.exists() && expected.exists() {
        return set_startup(true).is_ok();
    }
    false
}

fn set_startup(enable: bool) -> Result<(), String> {
    unsafe {
        let wk = wide(RUN_KEY);
        let wn = wide(RUN_VALUE);
        let mut hkey = HKEY::default();
        let st = if enable {
            RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(wk.as_ptr()), &mut hkey)
        } else {
            RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(wk.as_ptr()), 0, KEY_WRITE, &mut hkey)
        };
        if st != ERROR_SUCCESS {
            return if !enable { Ok(()) } else { Err(format!("Registry open failed: {st:?}")) };
        }
        let res = if enable {
            let exe = sibling_exe("husky-cursor.exe");
            let val = format!("\"{}\"", exe.display());
            let wv = wide(&val);
            let bytes = std::slice::from_raw_parts(wv.as_ptr() as *const u8, wv.len() * 2);
            if RegSetValueExW(hkey, PCWSTR(wn.as_ptr()), 0, REG_SZ, Some(bytes)) == ERROR_SUCCESS {
                Ok(())
            } else {
                Err("Failed to set Run key".into())
            }
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(wn.as_ptr()));
            Ok(())
        };
        let _ = RegCloseKey(hkey);
        res
    }
}

fn open_folder(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    let w = wide(&path.to_string_lossy());
    let verb = wide("open");
    unsafe {
        ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(w.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

fn open_url(url: &str) {
    let w = wide(url);
    let verb = wide("open");
    unsafe {
        ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(w.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

fn check_github_update() -> Result<String, String> {
    let out = Command::new("curl.exe")
        .args(["-sL", "--max-time", "5", "-H", "User-Agent: husky-hub", RELEASES_API])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("curl.exe failed: {e}"))?;
    if !out.status.success() {
        open_url(RELEASES_URL);
        return Ok("Opened GitHub Releases page.".into());
    }
    let body = String::from_utf8_lossy(&out.stdout);
    let parsed: serde_json::Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(_) => {
            open_url(RELEASES_URL);
            return Ok("Opened GitHub Releases page.".into());
        }
    };
    let latest = parsed.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim();
    let clean_latest = latest.trim_start_matches('v');
    if clean_latest.is_empty() {
        open_url(RELEASES_URL);
        return Ok("Opened GitHub Releases page.".into());
    }
    if clean_latest == APP_VERSION {
        Ok(format!("Up to date (v{APP_VERSION})."))
    } else {
        open_url(RELEASES_URL);
        Ok(format!("Update available: {latest} (you have v{APP_VERSION})."))
    }
}

fn exec_action(st: &mut HubState, action: Action) {
    let msg = match action {
        Action::CursorStart => {
            let p = sibling_exe("husky-cursor.exe");
            Command::new(&p).spawn().map(|_| "Launched husky-cursor.exe".into()).map_err(|e| format!("{e}"))
        }
        Action::CursorStop => {
            let signaled = signal_event("Local\\HuskyCursorWinQuit");
            if signaled {
                std::thread::sleep(std::time::Duration::from_millis(220));
            }
            let _ = Command::new("taskkill").args(["/IM", "husky-cursor.exe", "/F"]).creation_flags(CREATE_NO_WINDOW).output();
            unsafe {
                let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE);
            }
            Ok(if signaled { "Stopped Husky Cursor cleanly & restored pointer.".into() } else { "Restored default Windows pointer.".into() })
        }
        Action::SoundsPreview => run_module("husky-sounds.exe", &["preview"]),
        Action::SoundsApply => run_module("husky-sounds.exe", &["apply"]),
        Action::SoundsRestore => run_module("husky-sounds.exe", &["restore"]),
        Action::IconsApply => run_module("husky-icons.exe", &["apply"]),
        Action::IconsRestore => run_module("husky-icons.exe", &["restore"]),
        Action::SetPreset(id) => {
            st.cfg.preset = id.into();
            st.cfg.save().map(|_| format!("Outfit: {id}"))
        }
        Action::SetPointer(id) => {
            st.cfg.cursor_style = id.into();
            st.cfg.save().map(|_| format!("Pointer: {id}"))
        }
        Action::SetSize(sz) => {
            st.cfg.size = sz as f64;
            st.cfg.save().map(|_| format!("Size: {sz}%"))
        }
        Action::ToggleSleep => {
            st.cfg.allow_sleep = !st.cfg.allow_sleep;
            st.cfg.save().map(|_| if st.cfg.allow_sleep { "Auto Sleep ON" } else { "Auto Sleep OFF" }.into())
        }
        Action::ToggleHideTyping => {
            st.cfg.hide_while_typing = !st.cfg.hide_while_typing;
            st.cfg.save().map(|_| if st.cfg.hide_while_typing { "Hide Typing ON" } else { "Hide Typing OFF" }.into())
        }
        Action::ToggleSound => {
            st.cfg.sound_enabled = !st.cfg.sound_enabled;
            st.cfg.save().map(|_| if st.cfg.sound_enabled { "Sound FX ON" } else { "Sound FX OFF" }.into())
        }
        Action::ToggleStartup => {
            let next = !st.startup_on;
            set_startup(next).map(|_| if next { "Start with Windows enabled." } else { "Start with Windows disabled." }.into())
        }
        Action::CheckUpdate => check_github_update(),
        Action::OpenFolder => {
            if let Ok(root) = suite_root() {
                open_folder(&root);
                Ok(format!("Opened {}", root.display()))
            } else {
                Err("LOCALAPPDATA missing".into())
            }
        }
    };
    st.status_line = match msg {
        Ok(m) => m,
        Err(e) => format!("Error: {e}"),
    };
    st.refresh();
}

// --- Software AA SDF renderer (matte obsidian, hairline grid, zero nested cards) ---

#[inline]
fn blend_px(buf: &mut [u8], w: i32, h: i32, x: i32, y: i32, c: (u8, u8, u8), a: f32) {
    if x < 0 || y < 0 || x >= w || y >= h || a <= 0.004 {
        return;
    }
    let i = ((y * w + x) * 4) as usize;
    let inv = 1.0 - a;
    buf[i] = (buf[i] as f32 * inv + c.2 as f32 * a) as u8;
    buf[i + 1] = (buf[i + 1] as f32 * inv + c.1 as f32 * a) as u8;
    buf[i + 2] = (buf[i + 2] as f32 * inv + c.0 as f32 * a) as u8;
    buf[i + 3] = 255;
}

fn fill_round_rect(buf: &mut [u8], w: i32, h: i32, rect: [i32; 4], rad: f32, fill: (u8, u8, u8), border: (u8, u8, u8)) {
    let [rx, ry, rw, rh] = rect;
    let (cx, cy) = (rx as f32 + rw as f32 * 0.5, ry as f32 + rh as f32 * 0.5);
    let (hx, hy) = (rw as f32 * 0.5 - rad, rh as f32 * 0.5 - rad);
    for y in (ry - 2).max(0)..=(ry + rh + 2).min(h - 1) {
        for x in (rx - 2).max(0)..=(rx + rw + 2).min(w - 1) {
            let qx = (x as f32 + 0.5 - cx).abs() - hx;
            let qy = (y as f32 + 0.5 - cy).abs() - hy;
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
            let oa = (0.5 - d).clamp(0.0, 1.0);
            if oa <= 0.004 { continue; }
            let ia = (0.5 - (d + 1.0)).clamp(0.0, 1.0);
            blend_px(buf, w, h, x, y, border, oa);
            if ia > 0.004 { blend_px(buf, w, h, x, y, fill, ia); }
        }
    }
}

fn fill_circle(buf: &mut [u8], w: i32, h: i32, cx: f32, cy: f32, rad: f32, col: (u8, u8, u8)) {
    for y in (cy - rad - 2.0).floor().max(0.0) as i32..=(cy + rad + 2.0).ceil().min((h - 1) as f32) as i32 {
        for x in (cx - rad - 2.0).floor().max(0.0) as i32..=(cx + rad + 2.0).ceil().min((w - 1) as f32) as i32 {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() - rad;
            blend_px(buf, w, h, x, y, col, (0.5 - d).clamp(0.0, 1.0));
        }
    }
}

fn blit_icon(buf: &mut [u8], w: i32, h: i32, ox: i32, oy: i32) {
    for y in 0..32 {
        for x in 0..32 {
            let si = ((y * 32 + x) * 4) as usize;
            let col = (HUSKY_ICON_BGRA[si + 2], HUSKY_ICON_BGRA[si + 1], HUSKY_ICON_BGRA[si]);
            blend_px(buf, w, h, ox + x, oy + y, col, HUSKY_ICON_BGRA[si + 3] as f32 / 255.0);
        }
    }
}

#[inline]
const fn rgb(c: (u8, u8, u8)) -> COLORREF {
    COLORREF((c.0 as u32) | ((c.1 as u32) << 8) | ((c.2 as u32) << 16))
}

unsafe fn make_font(height: i32, weight: i32) -> HFONT {
    let face = wide("Segoe UI");
    CreateFontW(height, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, PCWSTR(face.as_ptr()))
}

unsafe fn render_into_dc(mem_dc: HDC, bits: *mut c_void, st: &HubState) {
    let buf = std::slice::from_raw_parts_mut(bits as *mut u8, (CW * CH * 4) as usize);
    for px in buf.chunks_exact_mut(4) {
        px[0] = palette::OBSIDIAN.2;
        px[1] = palette::OBSIDIAN.1;
        px[2] = palette::OBSIDIAN.0;
        px[3] = 255;
    }

    blit_icon(buf, CW, CH, PAD, 20);
    for y in [70, 224, 474] {
        for x in PAD..(CW - PAD) {
            blend_px(buf, CW, CH, x, y, palette::HAIRLINE, 1.0);
        }
    }

    let row_active = [true, st.sounds_on, st.icons_on];
    for (idx, y) in [100, 148, 196].iter().enumerate() {
        let dot = if row_active[idx] { palette::OK_GREEN } else { (78, 88, 104) };
        fill_circle(buf, CW, CH, PAD as f32 + 5.0, *y as f32, 3.6, dot);
    }

    for (i, b) in st.buttons.iter().enumerate() {
        let hv = st.hover == Some(i);
        let (fill, border) = match b.kind {
            BtnKind::Primary => if hv { ((255, 255, 255), (255, 255, 255)) } else { (palette::SNOW, palette::SNOW) },
            BtnKind::Segment if b.active => (palette::SNOW, palette::SNOW),
            BtnKind::Segment | BtnKind::Ghost | BtnKind::Toggle => {
                if hv { ((34, 40, 50), (66, 76, 94)) } else { (palette::SURFACE, palette::HAIRLINE) }
            }
        };
        fill_round_rect(buf, CW, CH, b.rect, 6.0, fill, border);
        if b.kind == BtnKind::Toggle {
            let dot = if b.active { palette::ICE_BLUE } else { (78, 88, 104) };
            fill_circle(buf, CW, CH, b.rect[0] as f32 + 15.0, b.rect[1] as f32 + b.rect[3] as f32 * 0.5, 3.6, dot);
        }
    }

    SetBkMode(mem_dc, TRANSPARENT);
    let f_title = make_font(-19, 700);
    let f_sub = make_font(-11, 400);
    let f_sec = make_font(-11, 700);
    let f_row = make_font(-13, 600);
    let f_btn = make_font(-12, 600);
    let fl = DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
    let fc = DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;

    SelectObject(mem_dc, f_title);
    SetTextColor(mem_dc, rgb(palette::SNOW));
    let mut r = RECT { left: PAD + 44, top: 18, right: CW - PAD, bottom: 40 };
    let mut t = wide("Husky Windows Suite");
    DrawTextW(mem_dc, &mut t, &mut r, fl);

    SelectObject(mem_dc, f_sub);
    SetTextColor(mem_dc, rgb(palette::MUTED));
    let mut r = RECT { left: PAD + 44, top: 39, right: CW - PAD, bottom: 56 };
    let mut t = wide("One hub · standalone modules");
    DrawTextW(mem_dc, &mut t, &mut r, fl);

    SelectObject(mem_dc, f_row);
    SetTextColor(mem_dc, rgb(palette::SNOW));
    for (title, y) in [("Husky Cursor", 86), ("Sound Scheme", 134), ("Desktop Icons", 182)] {
        let mut r = RECT { left: PAD + 16, top: y, right: CW - PAD - 220, bottom: y + 28 };
        let mut w = wide(title);
        DrawTextW(mem_dc, &mut w, &mut r, fl);
    }

    SelectObject(mem_dc, f_sec);
    SetTextColor(mem_dc, rgb(palette::MUTED));
    for (label, y) in [("OUTFIT", 236), ("POINTER TOY", 298), ("SIZE & BEHAVIOR", 360)] {
        let mut r = RECT { left: PAD, top: y, right: CW - PAD, bottom: y + 16 };
        let mut w = wide(label);
        DrawTextW(mem_dc, &mut w, &mut r, fl);
    }

    SelectObject(mem_dc, f_btn);
    for b in &st.buttons {
        let [x, y, w, h] = b.rect;
        let col = if b.kind == BtnKind::Primary || (b.kind == BtnKind::Segment && b.active) {
            palette::OBSIDIAN
        } else {
            palette::SNOW
        };
        SetTextColor(mem_dc, rgb(col));
        let lp = if b.kind == BtnKind::Toggle { 14 } else { 0 };
        let mut r = RECT { left: x + lp, top: y, right: x + w, bottom: y + h };
        let mut txt = wide(b.label);
        DrawTextW(mem_dc, &mut txt, &mut r, fc);
    }

    SelectObject(mem_dc, f_sub);
    SetTextColor(mem_dc, rgb(palette::MUTED));
    let mut r = RECT { left: PAD, top: 540, right: CW - PAD, bottom: 562 };
    let mut txt = wide(&st.status_line);
    DrawTextW(mem_dc, &mut txt, &mut r, fl);

    let _ = DeleteObject(f_title);
    let _ = DeleteObject(f_sub);
    let _ = DeleteObject(f_sec);
    let _ = DeleteObject(f_row);
    let _ = DeleteObject(f_btn);
}

fn save_preview_bmp(path: &Path) -> Result<(), String> {
    let st = HubState::new();
    unsafe {
        let mem_dc = CreateCompatibleDC(HDC::default());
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
        let dib = CreateDIBSection(mem_dc, &bi, DIB_RGB_COLORS, &mut bits, None, 0)
            .map_err(|e| format!("CreateDIBSection failed: {e}"))?;
        let old = SelectObject(mem_dc, dib);
        render_into_dc(mem_dc, bits, &st);

        let src = std::slice::from_raw_parts(bits as *const u8, (CW * CH * 4) as usize);
        let stride = ((CW * 3 + 3) & !3) as usize;
        let img_sz = stride * CH as usize;
        let mut bmp = vec![0u8; 54 + img_sz];
        bmp[0..2].copy_from_slice(b"BM");
        bmp[2..6].copy_from_slice(&((54 + img_sz) as u32).to_le_bytes());
        bmp[10..14].copy_from_slice(&54u32.to_le_bytes());
        bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
        bmp[18..22].copy_from_slice(&CW.to_le_bytes());
        bmp[22..26].copy_from_slice(&CH.to_le_bytes());
        bmp[26..28].copy_from_slice(&1u16.to_le_bytes());
        bmp[28..30].copy_from_slice(&24u16.to_le_bytes());
        for y in 0..CH {
            let sy = (CH - 1 - y) as usize;
            let row = 54 + y as usize * stride;
            for x in 0..CW as usize {
                let si = (sy * CW as usize + x) * 4;
                bmp[row + x * 3] = src[si];
                bmp[row + x * 3 + 1] = src[si + 1];
                bmp[row + x * 3 + 2] = src[si + 2];
            }
        }
        SelectObject(mem_dc, old);
        let _ = DeleteObject(dib);
        let _ = DeleteDC(mem_dc);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, bmp).map_err(|e| format!("Failed to write preview: {e}"))?;
    }
    Ok(())
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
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
            if let Ok(dib) = CreateDIBSection(mem_dc, &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
                let old = SelectObject(mem_dc, dib);
                HUB.with(|h| {
                    if let Some(st) = h.borrow().as_ref() {
                        render_into_dc(mem_dc, bits, st);
                    }
                });
                let _ = BitBlt(hdc, 0, 0, CW, CH, mem_dc, 0, 0, SRCCOPY);
                SelectObject(mem_dc, old);
                let _ = DeleteObject(dib);
            }
            let _ = DeleteDC(mem_dc);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            let changed = HUB.with(|h| {
                let mut g = h.borrow_mut();
                if let Some(st) = g.as_mut() {
                    let hit = st.buttons.iter().position(|b| {
                        x >= b.rect[0] && x <= b.rect[0] + b.rect[2]
                            && y >= b.rect[1] && y <= b.rect[1] + b.rect[3]
                    });
                    if hit != st.hover {
                        st.hover = hit;
                        return true;
                    }
                }
                false
            });
            if changed {
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            HUB.with(|h| {
                let mut g = h.borrow_mut();
                if let Some(st) = g.as_mut() {
                    if let Some(act) = st.buttons.iter().find(|b| {
                        x >= b.rect[0] && x <= b.rect[0] + b.rect[2]
                            && y >= b.rect[1] && y <= b.rect[1] + b.rect[3]
                    }).map(|b| b.action) {
                        exec_action(st, act);
                    }
                }
            });
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--render-preview") {
        let out = args.get(pos + 1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("hub_preview.bmp"));
        if let Err(e) = save_preview_bmp(&out) {
            eprintln!("PREVIEW FAILED: {e}");
            std::process::exit(1);
        }
        return;
    }

    HUB.with(|h| *h.borrow_mut() = Some(HubState::new()));
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        let cls = wide("HuskySuiteHubWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut wr = RECT { left: 0, top: 0, right: CW, bottom: CH };
        let _ = AdjustWindowRectEx(&mut wr, style, false, Default::default());
        let title = wide("Husky Windows Suite");
        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            wr.right - wr.left,
            wr.bottom - wr.top,
            None,
            None,
            hinst,
            None,
        )
        .unwrap();
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
