use husky_tokens::{
    backup_path, palette, read_backup, remove_backup, suite_root, write_backup_if_absent,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};
use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

const RECYCLE_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon";
const THIS_PC_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\DefaultIcon";

#[derive(Clone, Copy)]
enum IconKind {
    RecycleEmpty,
    RecycleFull,
    ThisPc,
    Folder,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct IconsBackup {
    /// Maps `"subkey|value_name"` -> previous value (`None` = absent before `apply`).
    entries: BTreeMap<String, Option<String>>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn render_icon_rgba(kind: IconKind, size: u32) -> Vec<u8> {
    let mut bgra = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let put = |buf: &mut [u8], x: u32, y: u32, r: u8, g: u8, b: u8, a: f32| {
        let a = a.clamp(0.0, 1.0);
        if a <= 0.004 {
            return;
        }
        let idx = ((y * size + x) * 4) as usize;
        let inv = 1.0 - a;
        let da = buf[idx + 3] as f32 / 255.0;
        let out_a = a + da * inv;
        if out_a <= 0.001 {
            return;
        }
        buf[idx] = ((b as f32 * a + buf[idx] as f32 * da * inv) / out_a) as u8;
        buf[idx + 1] = ((g as f32 * a + buf[idx + 1] as f32 * da * inv) / out_a) as u8;
        buf[idx + 2] = ((r as f32 * a + buf[idx + 2] as f32 * da * inv) / out_a) as u8;
        buf[idx + 3] = (out_a * 255.0) as u8;
    };

    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / s;
            let v = (y as f32 + 0.5) / s;
            match kind {
                IconKind::RecycleEmpty | IconKind::RecycleFull => {
                    // Cozy frosty dog bowl in slate/ice-blue (full adds bone!).
                    let in_bowl = v >= 0.44
                        && v <= 0.84
                        && (u - 0.5).abs() <= 0.32 + (v - 0.44) * 0.20;
                    let rim_d = (((u - 0.5) / 0.34).powi(2) + ((v - 0.45) / 0.09).powi(2)).sqrt();
                    if matches!(kind, IconKind::RecycleFull) {
                        let bone = (v - 0.34).abs() < 0.06 && (u - 0.5).abs() < 0.22;
                        let k1 = ((u - 0.28).powi(2) + (v - 0.30).powi(2)).sqrt() < 0.08;
                        let k2 = ((u - 0.28).powi(2) + (v - 0.39).powi(2)).sqrt() < 0.08;
                        let k3 = ((u - 0.72).powi(2) + (v - 0.30).powi(2)).sqrt() < 0.08;
                        let k4 = ((u - 0.72).powi(2) + (v - 0.39).powi(2)).sqrt() < 0.08;
                        if bone || k1 || k2 || k3 || k4 {
                            put(&mut bgra, x, y, 242, 238, 224, 1.0);
                        }
                    }
                    if in_bowl {
                        let edge = (u - 0.5).abs() > 0.27 + (v - 0.44) * 0.20 || v > 0.79;
                        if edge {
                            put(&mut bgra, x, y, palette::INK.0, palette::INK.1, palette::INK.2, 1.0);
                        } else if (v - 0.62).abs() < 0.045 {
                            put(&mut bgra, x, y, palette::ICE_BLUE.0, palette::ICE_BLUE.1, palette::ICE_BLUE.2, 1.0);
                        } else {
                            put(&mut bgra, x, y, 48, 56, 68, 1.0);
                        }
                    }
                    if rim_d <= 1.0 {
                        let inner = rim_d < 0.74;
                        if inner {
                            let c = if matches!(kind, IconKind::RecycleFull) { (186, 134, 72) } else { (28, 34, 42) };
                            put(&mut bgra, x, y, c.0, c.1, c.2, 1.0);
                        } else {
                            put(&mut bgra, x, y, palette::SNOW.0, palette::SNOW.1, palette::SNOW.2, 0.92);
                        }
                    }
                }
                IconKind::ThisPc => {
                    // Sleek dark monitor frame with ice-blue screen & Husky ear badge.
                    let in_frame = u >= 0.10 && u <= 0.90 && v >= 0.16 && v <= 0.70;
                    let in_screen = u >= 0.15 && u <= 0.85 && v >= 0.21 && v <= 0.64;
                    let in_stand = u >= 0.42 && u <= 0.58 && v > 0.70 && v <= 0.82;
                    let in_base = u >= 0.30 && u <= 0.70 && v >= 0.80 && v <= 0.86;
                    if in_stand || in_base {
                        put(&mut bgra, x, y, 66, 76, 92, 1.0);
                    }
                    if in_frame {
                        put(&mut bgra, x, y, palette::CHARCOAL.0, palette::CHARCOAL.1, palette::CHARCOAL.2, 1.0);
                    }
                    if in_screen {
                        put(&mut bgra, x, y, 22, 32, 46, 1.0);
                        let dx = (u - 0.5).abs();
                        let ear = v < 0.39 && v > 0.27 && dx > 0.04 && dx < 0.14 - (0.39 - v) * 0.6;
                        let head = ((u - 0.5) / 0.15).powi(2) + ((v - 0.46) / 0.12).powi(2) <= 1.0;
                        if ear || head {
                            put(&mut bgra, x, y, palette::ICE_BLUE.0, palette::ICE_BLUE.1, palette::ICE_BLUE.2, 0.95);
                        }
                        if ((u - 0.44).powi(2) + (v - 0.45).powi(2)).sqrt() < 0.025
                            || ((u - 0.56).powi(2) + (v - 0.45).powi(2)).sqrt() < 0.025
                        {
                            put(&mut bgra, x, y, palette::SNOW.0, palette::SNOW.1, palette::SNOW.2, 1.0);
                        }
                    }
                }
                IconKind::Folder => {
                    let tab = u >= 0.10 && u <= 0.44 && v >= 0.20 && v <= 0.32;
                    let body = u >= 0.10 && u <= 0.90 && v >= 0.28 && v <= 0.82;
                    if tab || body {
                        let stripe = v >= 0.28 && v <= 0.34;
                        if stripe {
                            put(&mut bgra, x, y, palette::ICE_BLUE.0, palette::ICE_BLUE.1, palette::ICE_BLUE.2, 1.0);
                        } else if tab {
                            put(&mut bgra, x, y, 52, 62, 76, 1.0);
                        } else {
                            put(&mut bgra, x, y, 36, 43, 54, 1.0);
                        }
                    }
                    let ear = v < 0.50 && v > 0.39 && (u - 0.5).abs() > 0.04 && (u - 0.5).abs() < 0.13 - (0.50 - v) * 0.6;
                    let head = ((u - 0.5) / 0.13).powi(2) + ((v - 0.56) / 0.10).powi(2) <= 1.0;
                    if ear || head {
                        put(&mut bgra, x, y, palette::SNOW.0, palette::SNOW.1, palette::SNOW.2, 0.92);
                    }
                }
            }
        }
    }
    bgra
}

/// Encodes a multi-size standard Windows `.ico` (32-bit BGRA DIB frames at 16, 32, 48, 64 px).
fn build_ico(kind: IconKind) -> Vec<u8> {
    let sizes: &[u32] = &[16, 32, 48, 64];
    let mut frames: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());

    for &sz in sizes {
        let top_down = render_icon_rgba(kind, sz);
        let mask_stride = ((sz + 31) / 32) * 4;
        let mut dib = Vec::with_capacity(40 + (sz * sz * 4) as usize + (mask_stride * sz) as usize);
        // BITMAPINFOHEADER (height doubled for XOR + AND masks)
        dib.extend_from_slice(&40u32.to_le_bytes());
        dib.extend_from_slice(&(sz as i32).to_le_bytes());
        dib.extend_from_slice(&((sz * 2) as i32).to_le_bytes());
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&32u16.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        dib.extend_from_slice(&(sz * sz * 4).to_le_bytes());
        dib.extend_from_slice(&[0u8; 16]);
        // Bottom-up BGRA rows
        for y in (0..sz).rev() {
            let start = (y * sz * 4) as usize;
            let end = start + (sz * 4) as usize;
            dib.extend_from_slice(&top_down[start..end]);
        }
        // Zero AND mask (alpha channel controls transparency)
        dib.resize(dib.len() + (mask_stride * sz) as usize, 0);
        frames.push((sz, dib));
    }

    let mut out = Vec::new();
    // ICONDIR header
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes());

    let mut offset = 6 + (16 * frames.len()) as u32;
    for (sz, data) in &frames {
        out.push(*sz as u8);
        out.push(*sz as u8);
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in frames {
        out.extend_from_slice(&data);
    }
    out
}

pub fn export_all(out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed to create {}: {e}", out_dir.display()))?;
    let specs = [
        ("recycle_empty.ico", IconKind::RecycleEmpty),
        ("recycle_full.ico", IconKind::RecycleFull),
        ("this_pc.ico", IconKind::ThisPc),
        ("husky_folder.ico", IconKind::Folder),
    ];
    let mut out = Vec::with_capacity(specs.len());
    for (name, kind) in specs {
        let p = out_dir.join(name);
        std::fs::write(&p, build_ico(kind))
            .map_err(|e| format!("Failed to write {}: {e}", p.display()))?;
        out.push(p);
    }
    Ok(out)
}

fn reg_read(subkey: &str, name: &str) -> Option<String> {
    unsafe {
        let wk = wide(subkey);
        let wn = wide(name);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(wk.as_ptr()), 0, KEY_READ, &mut hkey)
            != ERROR_SUCCESS
        {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut bytes = (buf.len() * 2) as u32;
        let pname = if name.is_empty() { PCWSTR::null() } else { PCWSTR(wn.as_ptr()) };
        let res = RegQueryValueExW(
            hkey,
            pname,
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut bytes),
        );
        let _ = RegCloseKey(hkey);
        if res != ERROR_SUCCESS || bytes < 2 {
            return None;
        }
        let slice = &buf[..(bytes as usize / 2).min(buf.len())];
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        Some(String::from_utf16_lossy(&slice[..end]))
    }
}

fn reg_write(subkey: &str, name: &str, value: Option<&str>) -> Result<(), String> {
    unsafe {
        let wk = wide(subkey);
        let wn = wide(name);
        let pname = if name.is_empty() { PCWSTR::null() } else { PCWSTR(wn.as_ptr()) };
        let mut hkey = HKEY::default();
        let st = match value {
            Some(_) => RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(wk.as_ptr()), &mut hkey),
            None => RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(wk.as_ptr()), 0, KEY_WRITE, &mut hkey),
        };
        if st != ERROR_SUCCESS {
            if value.is_none() {
                return Ok(());
            }
            return Err(format!("RegCreateKeyW failed for {subkey}: {st:?}"));
        }
        let res = match value {
            Some(v) => {
                let wv = wide(v);
                let bytes = std::slice::from_raw_parts(wv.as_ptr() as *const u8, wv.len() * 2);
                let wr = RegSetValueExW(hkey, pname, 0, REG_SZ, Some(bytes));
                if wr == ERROR_SUCCESS {
                    Ok(())
                } else {
                    Err(format!("RegSetValueExW failed for {subkey}\\{name}: {wr:?}"))
                }
            }
            None => {
                let _ = RegDeleteValueW(hkey, pname);
                Ok(())
            }
        };
        let _ = RegCloseKey(hkey);
        res
    }
}

fn refresh_shell() {
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

fn apply_icons() -> Result<(), String> {
    let dir = suite_root()?.join("icons");
    let bpath = backup_path("icons")?;
    let targets = [
        (RECYCLE_KEY, "", "recycle_empty.ico"),
        (RECYCLE_KEY, "empty", "recycle_empty.ico"),
        (RECYCLE_KEY, "full", "recycle_full.ico"),
        (THIS_PC_KEY, "", "this_pc.ico"),
    ];

    if !bpath.exists() {
        let mut backup = IconsBackup::default();
        for (subkey, name, _) in targets {
            backup.entries.insert(format!("{subkey}|{name}"), reg_read(subkey, name));
        }
        write_backup_if_absent(&bpath, &backup)?;
    }

    export_all(&dir)?;
    for (subkey, name, file) in targets {
        let val = format!("{},0", dir.join(file).display());
        reg_write(subkey, name, Some(&val))?;
    }
    refresh_shell();
    println!("APPLIED Husky desktop icons -> {}", dir.display());
    Ok(())
}

fn restore_icons() -> Result<(), String> {
    let bpath = backup_path("icons")?;
    if !bpath.exists() {
        println!("NO_BACKUP: Husky desktop icons are not currently applied.");
        return Ok(());
    }
    let backup: IconsBackup = read_backup(&bpath)?;
    for (k, prev) in &backup.entries {
        if let Some((subkey, name)) = k.split_once('|') {
            reg_write(subkey, name, prev.as_deref())?;
        }
    }
    refresh_shell();
    remove_backup(&bpath)?;
    println!("RESTORED desktop icons.");
    Ok(())
}

fn print_status() -> Result<(), String> {
    let bpath = backup_path("icons")?;
    println!("{}", if bpath.exists() { "APPLIED" } else { "DEFAULT" });
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("status");
    let res = match cmd {
        "apply" => apply_icons(),
        "restore" => restore_icons(),
        "status" => print_status(),
        "export" => {
            let out = args
                .windows(2)
                .find(|w| w[0] == "--out")
                .map(|w| PathBuf::from(&w[1]))
                .unwrap_or_else(|| PathBuf::from("husky-icons-export"));
            export_all(&out).map(|v| println!("EXPORTED {} ICO files -> {}", v.len(), out.display()))
        }
        _ => Err(format!("Usage: husky-icons <apply|restore|status|export --out DIR> (got '{cmd}')")),
    };
    if let Err(e) = res {
        eprintln!("ERROR: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_size_ico_headers_are_valid() {
        let dir = std::env::temp_dir().join("husky_icons_export_test");
        let _ = std::fs::remove_dir_all(&dir);
        let files = export_all(&dir).unwrap();
        assert_eq!(files.len(), 4);
        for f in &files {
            let bytes = std::fs::read(f).unwrap();
            assert_eq!(&bytes[0..4], &[0, 0, 1, 0]); // ICO header
            let count = u16::from_le_bytes([bytes[4], bytes[5]]);
            assert_eq!(count, 4); // 16, 32, 48, 64
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
