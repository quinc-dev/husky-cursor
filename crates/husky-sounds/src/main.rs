use husky_tokens::{backup_path, build_wav, read_backup, remove_backup, suite_root, write_backup_if_absent};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};

const SAMPLE_RATE: u32 = 22_050;
const BASE_KEY: &str = r"AppEvents\Schemes\Apps\.Default";

struct EventSpec {
    reg_event: &'static str,
    filename: &'static str,
}

const EVENTS: &[EventSpec] = &[
    EventSpec { reg_event: "SystemNotification", filename: "husky_notify.wav" },
    EventSpec { reg_event: "SystemExclamation", filename: "husky_alert.wav" },
    EventSpec { reg_event: "SystemHand", filename: "husky_error.wav" },
    EventSpec { reg_event: "DeviceConnect", filename: "husky_usb_in.wav" },
    EventSpec { reg_event: "DeviceDisconnect", filename: "husky_usb_out.wav" },
    EventSpec { reg_event: "WindowsLogon", filename: "husky_startup.wav" },
];

#[derive(Debug, Default, Serialize, Deserialize)]
struct SoundsBackup {
    /// Maps Windows event name -> exact previous `(Default)` value (`None` means absent before `apply`).
    entries: BTreeMap<String, Option<String>>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn synth_tone_seq(notes: &[(f32, f32, f32)], amp: f32) -> Vec<f32> {
    let mut out = Vec::new();
    for &(f0, f1, dur) in notes {
        let n = (SAMPLE_RATE as f32 * dur) as usize;
        let mut phase = 0.0f32;
        for i in 0..n {
            let u = i as f32 / n.max(1) as f32;
            let f = f0 + (f1 - f0) * u;
            phase += TAU * f / SAMPLE_RATE as f32;
            let env = (u * 10.0).min(1.0) * (1.0 - u).powf(1.8);
            out.push((phase.sin() * 0.78 + (phase * 2.0).sin() * 0.16) * env * amp);
        }
    }
    out
}

pub fn synthesize_event_wav(filename: &str) -> Vec<u8> {
    let samples = match filename {
        "husky_notify.wav" => synth_tone_seq(&[(523.25, 587.33, 0.09), (659.25, 783.99, 0.14)], 0.22),
        "husky_alert.wav" => synth_tone_seq(&[(440.0, 620.0, 0.11), (520.0, 390.0, 0.12)], 0.24),
        "husky_error.wav" => synth_tone_seq(&[(320.0, 210.0, 0.14), (240.0, 165.0, 0.18)], 0.25),
        "husky_usb_in.wav" => synth_tone_seq(&[(392.0, 523.25, 0.08), (659.25, 783.99, 0.12)], 0.22),
        "husky_usb_out.wav" => synth_tone_seq(&[(659.25, 523.25, 0.08), (392.0, 293.66, 0.12)], 0.20),
        "husky_startup.wav" => synth_tone_seq(
            &[(392.0, 392.0, 0.11), (493.88, 523.25, 0.12), (659.25, 783.99, 0.24)],
            0.22,
        ),
        _ => synth_tone_seq(&[(480.0, 520.0, 0.08)], 0.18),
    };
    build_wav(&samples, SAMPLE_RATE)
}

pub fn export_all(out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed to create {}: {e}", out_dir.display()))?;
    let mut written = Vec::with_capacity(EVENTS.len());
    for ev in EVENTS {
        let p = out_dir.join(ev.filename);
        let bytes = synthesize_event_wav(ev.filename);
        std::fs::write(&p, bytes).map_err(|e| format!("Failed to write {}: {e}", p.display()))?;
        written.push(p);
    }
    Ok(written)
}

fn event_key_path(reg_event: &str) -> String {
    format!(r"{BASE_KEY}\{reg_event}\.Current")
}

fn reg_read_default(subkey: &str) -> Option<String> {
    unsafe {
        let wk = wide(subkey);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(wk.as_ptr()), 0, KEY_READ, &mut hkey)
            != ERROR_SUCCESS
        {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut bytes = (buf.len() * 2) as u32;
        let res = RegQueryValueExW(
            hkey,
            PCWSTR::null(),
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut bytes),
        );
        let _ = RegCloseKey(hkey);
        if res != ERROR_SUCCESS || bytes < 2 {
            return None;
        }
        let u16_len = (bytes as usize / 2).min(buf.len());
        let slice = &buf[..u16_len];
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        Some(String::from_utf16_lossy(&slice[..end]))
    }
}

fn reg_write_default(subkey: &str, value: Option<&str>) -> Result<(), String> {
    unsafe {
        let wk = wide(subkey);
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
        let result = match value {
            Some(val) => {
                let wv = wide(val);
                let byte_slice =
                    std::slice::from_raw_parts(wv.as_ptr() as *const u8, wv.len() * 2);
                let wr = RegSetValueExW(hkey, PCWSTR::null(), 0, REG_SZ, Some(byte_slice));
                if wr == ERROR_SUCCESS {
                    Ok(())
                } else {
                    Err(format!("RegSetValueExW failed for {subkey}: {wr:?}"))
                }
            }
            None => {
                let _ = RegDeleteValueW(hkey, PCWSTR::null());
                Ok(())
            }
        };
        let _ = RegCloseKey(hkey);
        result
    }
}

fn apply_scheme() -> Result<(), String> {
    let sounds_dir = suite_root()?.join("sounds");
    let bpath = backup_path("sounds")?;

    // Fail-closed: capture exact prior values BEFORE mutating; never overwrite existing backup.
    if !bpath.exists() {
        let mut backup = SoundsBackup::default();
        for ev in EVENTS {
            backup.entries.insert(ev.reg_event.into(), reg_read_default(&event_key_path(ev.reg_event)));
        }
        write_backup_if_absent(&bpath, &backup)?;
    }

    export_all(&sounds_dir)?;
    for ev in EVENTS {
        let wav_path = sounds_dir.join(ev.filename);
        reg_write_default(&event_key_path(ev.reg_event), Some(&wav_path.to_string_lossy()))?;
    }
    println!("APPLIED {} Husky sound events -> {}", EVENTS.len(), sounds_dir.display());
    Ok(())
}

fn restore_scheme() -> Result<(), String> {
    let bpath = backup_path("sounds")?;
    if !bpath.exists() {
        println!("NO_BACKUP: Husky sound scheme is not currently applied.");
        return Ok(());
    }
    let backup: SoundsBackup = read_backup(&bpath)?;
    for (event, prev) in &backup.entries {
        reg_write_default(&event_key_path(event), prev.as_deref())?;
    }
    remove_backup(&bpath)?;
    println!("RESTORED {} Windows sound events.", backup.entries.len());
    Ok(())
}

fn print_status() -> Result<(), String> {
    let bpath = backup_path("sounds")?;
    if bpath.exists() {
        println!("APPLIED");
    } else {
        println!("DEFAULT");
    }
    Ok(())
}

fn preview_sound() -> Result<(), String> {
    let wav = synthesize_event_wav("husky_notify.wav");
    unsafe {
        let _ = PlaySoundW(
            PCWSTR(wav.as_ptr() as *const u16),
            None,
            SND_MEMORY | SND_SYNC | SND_NODEFAULT,
        );
    }
    println!("PREVIEWED husky_notify.wav");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("status");
    let res = match cmd {
        "apply" => apply_scheme(),
        "restore" => restore_scheme(),
        "preview" => preview_sound(),
        "status" => print_status(),
        "export" => {
            let out = args
                .windows(2)
                .find(|w| w[0] == "--out")
                .map(|w| PathBuf::from(&w[1]))
                .unwrap_or_else(|| PathBuf::from("husky-sounds-export"));
            export_all(&out).map(|v| println!("EXPORTED {} WAV files -> {}", v.len(), out.display()))
        }
        _ => Err(format!("Usage: husky-sounds <apply|restore|preview|status|export --out DIR> (got '{cmd}')")),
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
    fn all_event_wavs_are_valid_and_nonzero() {
        let dir = std::env::temp_dir().join("husky_sounds_export_test");
        let _ = std::fs::remove_dir_all(&dir);
        let files = export_all(&dir).unwrap();
        assert_eq!(files.len(), EVENTS.len());
        for f in &files {
            let bytes = std::fs::read(f).unwrap();
            assert_eq!(&bytes[0..4], b"RIFF");
            assert_eq!(&bytes[8..12], b"WAVE");
            assert!(bytes.len() > 2000, "wav too small: {}", f.display());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
