use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};

/// Unified Siberian Husky palette (4-role Swiss matte obsidian + snow + ice-blue + amber).
pub mod palette {
    pub const OBSIDIAN: (u8, u8, u8) = (0x12, 0x15, 0x1B);   // Ground
    pub const SURFACE: (u8, u8, u8) = (0x1A, 0x1E, 0x26);    // Subtle elevated plane
    pub const HAIRLINE: (u8, u8, u8) = (0x26, 0x2C, 0x36);   // 1px hairline rule
    pub const CHARCOAL: (u8, u8, u8) = (0x25, 0x2A, 0x32);   // Husky mask
    pub const INK: (u8, u8, u8) = (0x1A, 0x1F, 0x26);        // Thin outline
    pub const SNOW: (u8, u8, u8) = (0xF4, 0xF6, 0xF9);       // Primary ink / blaze
    pub const MUTED: (u8, u8, u8) = (0xA3, 0xB0, 0xC2);      // Secondary text (>= 7.5:1 on OBSIDIAN)
    pub const ICE_BLUE: (u8, u8, u8) = (0x4D, 0xC3, 0xFF);   // Left eye / accent
    pub const AMBER: (u8, u8, u8) = (0xE5, 0xB4, 0x37);      // Right eye / warm highlight
    pub const OK_GREEN: (u8, u8, u8) = (0x4A, 0xD6, 0x80);   // Active status dot
    pub const DANGER_INK: (u8, u8, u8) = (0xEB, 0xA5, 0xAC); // Destructive label
}

/// Pinned root directory `%LOCALAPPDATA%\HuskySuite` (zero dependency on CWD).
pub fn suite_root() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| "LOCALAPPDATA environment variable is missing".to_string())?;
    Ok(PathBuf::from(base).join("HuskySuite"))
}

pub fn backups_dir() -> Result<PathBuf, String> {
    Ok(suite_root()?.join("backups"))
}

pub fn backup_path(name: &str) -> Result<PathBuf, String> {
    Ok(backups_dir()?.join(format!("{name}-backup.json")))
}

/// Fail-closed backup writer: NEVER overwrites an existing backup file on repeat `apply`.
/// Returns `Ok(true)` if a new backup was written, `Ok(false)` if one already existed.
pub fn write_backup_if_absent<T: Serialize>(path: &Path, data: &T) -> Result<bool, String> {
    if path.exists() {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create backup dir {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| format!("Failed to serialize backup JSON: {e}"))?;
    std::fs::write(path, json)
        .map_err(|e| format!("Failed to write backup {}: {e}", path.display()))?;
    Ok(true)
}

pub fn read_backup<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read backup {}: {e}", path.display()))?;
    let trimmed = raw.trim_start_matches('\u{feff}');
    serde_json::from_str(trimmed)
        .map_err(|e| format!("Failed to parse backup {}: {e}", path.display()))
}

pub fn remove_backup(path: &Path) -> Result<(), String> {
    if path.exists() {
        std::fs::remove_file(path)
            .map_err(|e| format!("Failed to remove backup {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Encodes normalized mono `[-1.0, 1.0]` samples into a 16-bit PCM RIFF WAV buffer.
pub fn build_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let file_size = 36 + data_bytes;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let pcm = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&pcm.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_writer_never_clobbers_existing() {
        let tmp = std::env::temp_dir().join("husky_tokens_test_backup.json");
        let _ = std::fs::remove_file(&tmp);
        assert!(write_backup_if_absent(&tmp, &serde_json::json!({"orig": "A"})).unwrap());
        assert!(!write_backup_if_absent(&tmp, &serde_json::json!({"orig": "B"})).unwrap());
        let val: serde_json::Value = read_backup(&tmp).unwrap();
        assert_eq!(val["orig"], "A");
        remove_backup(&tmp).unwrap();
        assert!(!tmp.exists());
    }

    #[test]
    fn wav_encoder_emits_valid_riff() {
        let wav = build_wav(&[0.0, 0.5, -0.5, 0.25], 22_050);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + 8);
    }
}
