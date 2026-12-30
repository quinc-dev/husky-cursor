use husky_tokens::{backup_path, build_wav, read_backup, remove_backup, suite_root, write_backup_if_absent};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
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
        std::fs::write(&p, synthesize_event_wav(ev.filename))
            .map_err(|e| format!("Failed to write {}: {e}", p.display()))?;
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
        let slice = &buf[..(bytes as usize / 2).min(buf.len())];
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
            return if value.is_none() { Ok(()) } else { Err(format!("RegCreateKeyW failed: {st:?}")) };
        }
        let result = match value {
            Some(val) => {
                let wv = wide(val);
                let byte_slice = std::slice::from_raw_parts(wv.as_ptr() as *const u8, wv.len() * 2);
                if RegSetValueExW(hkey, PCWSTR::null(), 0, REG_SZ, Some(byte_slice)) == ERROR_SUCCESS {
                    Ok(())
                } else {
                    Err("RegSetValueExW failed".into())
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

pub fn is_applied() -> bool {
    backup_path("sounds").map(|p| p.exists()).unwrap_or(false)
}

pub fn apply() -> Result<String, String> {
    let sounds_dir = suite_root()?.join("sounds");
    let bpath = backup_path("sounds")?;
    if !bpath.exists() {
        let mut backup = SoundsBackup::default();
        for ev in EVENTS {
            backup.entries.insert(ev.reg_event.into(), reg_read_default(&event_key_path(ev.reg_event)));
        }
        write_backup_if_absent(&bpath, &backup)?;
    }
    export_all(&sounds_dir)?;
    let mut ok = 0usize;
    let mut failed = 0usize;
    for ev in EVENTS {
        let wav_path = sounds_dir.join(ev.filename);
        match reg_write_default(&event_key_path(ev.reg_event), Some(&wav_path.to_string_lossy())) {
            Ok(()) => ok += 1,
            Err(_) => failed += 1,
        }
    }
    if failed == 0 {
        Ok(format!("OK: {ok}/{} sound events applied (0 failed).", EVENTS.len()))
    } else {
        Err(format!("PARTIAL: {ok}/{} sounds applied ({failed} failed).", EVENTS.len()))
    }
}

pub fn restore() -> Result<String, String> {
    let bpath = backup_path("sounds")?;
    if !bpath.exists() {
        return Ok("Sounds are already default.".into());
    }
    let backup: SoundsBackup = read_backup(&bpath)?;
    let total = backup.entries.len();
    let mut ok = 0usize;
    let mut failed = 0usize;
    for (event, prev) in &backup.entries {
        match reg_write_default(&event_key_path(event), prev.as_deref()) {
            Ok(()) => ok += 1,
            Err(_) => failed += 1,
        }
    }
    if failed == 0 {
        remove_backup(&bpath)?;
        Ok(format!("OK: {ok}/{total} sound events restored (0 failed)."))
    } else {
        Err(format!("PARTIAL: {ok}/{total} sounds restored ({failed} failed)."))
    }
}

pub fn preview() -> Result<String, String> {
    let wav = synthesize_event_wav("husky_notify.wav");
    // Leak once in static storage so SND_ASYNC memory remains valid during playback.
    let leaked: &'static [u8] = Box::leak(wav.into_boxed_slice());
    unsafe {
        let _ = PlaySoundW(
            PCWSTR(leaked.as_ptr() as *const u16),
            None,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
    Ok("Playing notification chime...".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_event_wavs_valid() {
        let dir = std::env::temp_dir().join("husky_single_sounds_test");
        let _ = std::fs::remove_dir_all(&dir);
        let files = export_all(&dir).unwrap();
        assert_eq!(files.len(), EVENTS.len());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
