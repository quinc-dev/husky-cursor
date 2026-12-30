use husky_tokens::{backup_path, read_backup, remove_backup, suite_root, write_backup_if_absent};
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
const USER_PROFILE_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{59031A47-3F72-44A7-89C5-5595FE6B30EE}\DefaultIcon";
const NETWORK_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\DefaultIcon";
const CONTROL_PANEL_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}\DefaultIcon";

const ICONS: [(&str, &[u8]); 16] = [
    ("recycle_empty.ico", include_bytes!("../assets/icons/recycle_empty.ico")),
    ("recycle_full.ico", include_bytes!("../assets/icons/recycle_full.ico")),
    ("this_pc.ico", include_bytes!("../assets/icons/this_pc.ico")),
    ("user_profile.ico", include_bytes!("../assets/icons/user_profile.ico")),
    ("network.ico", include_bytes!("../assets/icons/network.ico")),
    ("settings.ico", include_bytes!("../assets/icons/settings.ico")),
    ("local_disk.ico", include_bytes!("../assets/icons/local_disk.ico")),
    ("drive.ico", include_bytes!("../assets/icons/drive.ico")),
    ("husky_folder.ico", include_bytes!("../assets/icons/husky_folder.ico")),
    ("downloads.ico", include_bytes!("../assets/icons/downloads.ico")),
    ("pictures.ico", include_bytes!("../assets/icons/pictures.ico")),
    ("music.ico", include_bytes!("../assets/icons/music.ico")),
    ("documents.ico", include_bytes!("../assets/icons/documents.ico")),
    ("videos.ico", include_bytes!("../assets/icons/videos.ico")),
    ("desktop.ico", include_bytes!("../assets/icons/desktop.ico")),
    ("zip_archive.ico", include_bytes!("../assets/icons/zip_archive.ico")),
];

#[derive(Debug, Default, Serialize, Deserialize)]
struct IconsBackup {
    entries: BTreeMap<String, Option<String>>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn export_all(out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed to create {}: {e}", out_dir.display()))?;
    let mut out = Vec::with_capacity(ICONS.len());
    for (name, bytes) in ICONS {
        let p = out_dir.join(name);
        std::fs::write(&p, bytes).map_err(|e| format!("Failed to write {}: {e}", p.display()))?;
        out.push(p);
    }
    Ok(out)
}

fn reg_read(subkey: &str, name: &str) -> Option<String> {
    unsafe {
        let wk = wide(subkey);
        let wn = wide(name);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(wk.as_ptr()), 0, KEY_READ, &mut hkey) != ERROR_SUCCESS {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut bytes = (buf.len() * 2) as u32;
        let pname = if name.is_empty() { PCWSTR::null() } else { PCWSTR(wn.as_ptr()) };
        let res = RegQueryValueExW(hkey, pname, None, None, Some(buf.as_mut_ptr() as *mut u8), Some(&mut bytes));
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
            return if value.is_none() { Ok(()) } else { Err(format!("RegCreateKeyW failed: {st:?}")) };
        }
        let res = match value {
            Some(v) => {
                let wv = wide(v);
                let bytes = std::slice::from_raw_parts(wv.as_ptr() as *const u8, wv.len() * 2);
                if RegSetValueExW(hkey, pname, 0, REG_SZ, Some(bytes)) == ERROR_SUCCESS {
                    Ok(())
                } else {
                    Err("RegSetValueExW failed".into())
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

pub fn is_applied() -> bool {
    backup_path("icons").map(|p| p.exists()).unwrap_or(false)
}

pub fn apply() -> Result<String, String> {
    let dir = suite_root()?.join("icons");
    let bpath = backup_path("icons")?;
    let targets: [(&str, &str, &str, &str); 7] = [
        ("Recycle(default)", RECYCLE_KEY, "", "recycle_empty.ico"),
        ("Recycle(empty)", RECYCLE_KEY, "empty", "recycle_empty.ico"),
        ("Recycle(full)", RECYCLE_KEY, "full", "recycle_full.ico"),
        ("This PC", THIS_PC_KEY, "", "this_pc.ico"),
        ("User Profile", USER_PROFILE_KEY, "", "user_profile.ico"),
        ("Network", NETWORK_KEY, "", "network.ico"),
        ("Control Panel", CONTROL_PANEL_KEY, "", "settings.ico"),
    ];
    if !bpath.exists() {
        let mut backup = IconsBackup::default();
        for (_, subkey, name, _) in targets {
            backup.entries.insert(format!("{subkey}|{name}"), reg_read(subkey, name));
        }
        write_backup_if_absent(&bpath, &backup)?;
    }
    let exported = export_all(&dir)?.len();
    let mut ok = 0usize;
    let mut failed: Vec<String> = Vec::new();
    for (label, subkey, name, file) in targets {
        let val = format!("{},0", dir.join(file).display());
        match reg_write(subkey, name, Some(&val)) {
            Ok(()) => ok += 1,
            Err(e) => failed.push(format!("{label}: {e}")),
        }
    }
    refresh_shell();
    if failed.is_empty() {
        Ok(format!("OK: {ok}/{} icons applied (0 failed) · {exported}/16 exported.", targets.len()))
    } else {
        Err(format!("PARTIAL: {ok}/{} icons ({} failed) · {exported}/16 exported.", targets.len(), failed.len()))
    }
}

pub fn restore() -> Result<String, String> {
    let bpath = backup_path("icons")?;
    if !bpath.exists() {
        return Ok("Icons are already default.".into());
    }
    let backup: IconsBackup = read_backup(&bpath)?;
    let total = backup.entries.len();
    let mut ok = 0usize;
    let mut failed = 0usize;
    for (k, prev) in &backup.entries {
        if let Some((subkey, name)) = k.split_once('|') {
            match reg_write(subkey, name, prev.as_deref()) {
                Ok(()) => ok += 1,
                Err(_) => failed += 1,
            }
        }
    }
    refresh_shell();
    if failed == 0 {
        remove_backup(&bpath)?;
        Ok(format!("OK: {ok}/{total} icons restored (0 failed)."))
    } else {
        Err(format!("PARTIAL: {ok}/{total} icons restored ({failed} failed)."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_16_icons_valid() {
        let dir = std::env::temp_dir().join("husky_single_icons_test");
        let _ = std::fs::remove_dir_all(&dir);
        let files = export_all(&dir).unwrap();
        assert_eq!(files.len(), 16);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
