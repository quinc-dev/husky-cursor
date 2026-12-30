use husky_tokens::{
    backup_path, read_backup, remove_backup, suite_root, write_backup_if_absent,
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
const USER_PROFILE_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{59031A47-3F72-44A7-89C5-5595FE6B30EE}\DefaultIcon";

// Authentic multi-resolution (16..256px) 2D flat-vector Husky ICO assets (full 12-icon pack).
const RECYCLE_EMPTY_ICO: &[u8] = include_bytes!("../../../assets/icons/recycle_empty.ico");
const RECYCLE_FULL_ICO: &[u8] = include_bytes!("../../../assets/icons/recycle_full.ico");
const THIS_PC_ICO: &[u8] = include_bytes!("../../../assets/icons/this_pc.ico");
const HUSKY_FOLDER_ICO: &[u8] = include_bytes!("../../../assets/icons/husky_folder.ico");
const USER_PROFILE_ICO: &[u8] = include_bytes!("../../../assets/icons/user_profile.ico");
const DOWNLOADS_ICO: &[u8] = include_bytes!("../../../assets/icons/downloads.ico");
const PICTURES_ICO: &[u8] = include_bytes!("../../../assets/icons/pictures.ico");
const MUSIC_ICO: &[u8] = include_bytes!("../../../assets/icons/music.ico");
const DOCUMENTS_ICO: &[u8] = include_bytes!("../../../assets/icons/documents.ico");
const VIDEOS_ICO: &[u8] = include_bytes!("../../../assets/icons/videos.ico");
const DESKTOP_ICO: &[u8] = include_bytes!("../../../assets/icons/desktop.ico");
const DRIVE_ICO: &[u8] = include_bytes!("../../../assets/icons/drive.ico");

#[derive(Debug, Default, Serialize, Deserialize)]
struct IconsBackup {
    /// Maps `"subkey|value_name"` -> previous value (`None` = absent before `apply`).
    entries: BTreeMap<String, Option<String>>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn export_all(out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed to create {}: {e}", out_dir.display()))?;
    let specs: [(&str, &[u8]); 12] = [
        ("recycle_empty.ico", RECYCLE_EMPTY_ICO),
        ("recycle_full.ico", RECYCLE_FULL_ICO),
        ("this_pc.ico", THIS_PC_ICO),
        ("husky_folder.ico", HUSKY_FOLDER_ICO),
        ("user_profile.ico", USER_PROFILE_ICO),
        ("downloads.ico", DOWNLOADS_ICO),
        ("pictures.ico", PICTURES_ICO),
        ("music.ico", MUSIC_ICO),
        ("documents.ico", DOCUMENTS_ICO),
        ("videos.ico", VIDEOS_ICO),
        ("desktop.ico", DESKTOP_ICO),
        ("drive.ico", DRIVE_ICO),
    ];
    let mut out = Vec::with_capacity(specs.len());
    for (name, bytes) in specs {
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
        (USER_PROFILE_KEY, "", "user_profile.ico"),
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
    println!("APPLIED authentic Husky desktop icons -> {}", dir.display());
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
    fn embedded_multi_size_icos_are_valid() {
        let dir = std::env::temp_dir().join("husky_icons_export_test");
        let _ = std::fs::remove_dir_all(&dir);
        let files = export_all(&dir).unwrap();
        assert_eq!(files.len(), 12);
        for f in &files {
            let bytes = std::fs::read(f).unwrap();
            assert_eq!(&bytes[0..4], &[0, 0, 1, 0]); // ICO magic
            let count = u16::from_le_bytes([bytes[4], bytes[5]]);
            assert!(count >= 4, "expected multi-size ICO in {}, got {count}", f.display());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
