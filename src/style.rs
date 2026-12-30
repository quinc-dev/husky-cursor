use crate::math::V4;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Animal {
    Cat = 0,
    Fox = 1,
    Bunny = 2,
    Bear = 3,
    Dog = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pattern {
    Solid = 0,
    Tabby = 1,
    Tuxedo = 2,
    Patches = 3,
    Points = 4,
    Spots = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accessory {
    None = 0,
    Collar = 1,
    Bow = 2,
    Santa = 3,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub id: String,
    pub name: String,
    pub animal: Animal,
    pub pattern: Pattern,
    pub fur: String,
    pub fur2: String,
    pub eye: String,
    pub pupil: String,
    pub pupil_size: f32,
    pub eye_size: f32,
    pub outline: String,
    pub outline_width: f32,
    pub inner: String,
    pub nose: bool,
    pub accessory: Accessory,
    pub accessory_color: String,
    pub chub: f32,
    pub head: f32,
    pub ears: f32,
    pub tail: f32,
    pub fluff: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            id: "midnight".into(),
            name: "Midnight".into(),
            animal: Animal::Cat,
            pattern: Pattern::Solid,
            fur: "0B0B0D".into(),
            fur2: "2A2A2A".into(),
            eye: "E5B437".into(),
            pupil: "050505".into(),
            pupil_size: 0.68,
            eye_size: 1.0,
            outline: "FAFAF7".into(),
            outline_width: 1.0,
            inner: "2C2626".into(),
            nose: false,
            accessory: Accessory::None,
            accessory_color: "D8392F".into(),
            chub: 1.0,
            head: 1.0,
            ears: 1.0,
            tail: 1.0,
            fluff: 1.0,
        }
    }
}

impl Style {
    pub fn builtins() -> Vec<Self> {
        vec![
            Self::default(),
            Self {
                id: "marmalade".into(),
                name: "Marmalade".into(),
                pattern: Pattern::Tabby,
                fur: "F08C2E".into(),
                fur2: "B9531A".into(),
                eye: "FFFFFF".into(),
                pupil: "1A1210".into(),
                pupil_size: 0.84,
                inner: "F6B07A".into(),
                ..Self::default()
            },
            Self {
                id: "tuxedo".into(),
                name: "Tuxedo".into(),
                pattern: Pattern::Tuxedo,
                fur: "17181C".into(),
                fur2: "FBFAF6".into(),
                eye: "8CCB5E".into(),
                pupil: "0B0B0B".into(),
                pupil_size: 0.70,
                outline: "D9DCE3".into(),
                inner: "E9A7A7".into(),
                nose: true,
                accessory: Accessory::Bow,
                ..Self::default()
            },
            Self {
                id: "calico".into(),
                name: "Calico".into(),
                pattern: Pattern::Patches,
                fur: "FBF5EA".into(),
                fur2: "E58A3A".into(),
                eye: "5B9E6B".into(),
                pupil: "171310".into(),
                pupil_size: 0.74,
                outline: "C9BBA6".into(),
                inner: "F2B6AC".into(),
                nose: true,
                ..Self::default()
            },
            Self {
                id: "siamese".into(),
                name: "Siamese".into(),
                pattern: Pattern::Points,
                fur: "EFE2CC".into(),
                fur2: "4A382F".into(),
                eye: "6FB6E8".into(),
                pupil: "14202B".into(),
                pupil_size: 0.62,
                inner: "6B5145".into(),
                ..Self::default()
            },
            Self {
                id: "fox".into(),
                name: "Fox".into(),
                animal: Animal::Fox,
                pattern: Pattern::Tuxedo,
                fur: "E2642B".into(),
                fur2: "FFF6EA".into(),
                eye: "2A1712".into(),
                pupil: "1A0E0A".into(),
                pupil_size: 0.90,
                eye_size: 0.85,
                inner: "3A2019".into(),
                nose: true,
                ears: 1.05,
                tail: 1.05,
                fluff: 2.6,
                ..Self::default()
            },
            Self {
                id: "bunny".into(),
                name: "Bunny".into(),
                animal: Animal::Bunny,
                fur: "FFF9F3".into(),
                fur2: "F3DCD3".into(),
                eye: "3A2B2B".into(),
                pupil: "241919".into(),
                pupil_size: 0.90,
                outline: "D9C6BF".into(),
                inner: "F6B8BE".into(),
                nose: true,
                ..Self::default()
            },
            Self {
                id: "santa".into(),
                name: "Santa Paws".into(),
                accessory: Accessory::Santa,
                ..Self::default()
            },
        ]
    }

    pub fn by_id(id: &str) -> Self {
        Self::builtins()
            .into_iter()
            .find(|s| s.id.eq_ignore_ascii_case(id))
            .unwrap_or_default()
    }
}

pub fn hex_to_v4(hex: &str) -> V4 {
    let cleaned = hex.trim().trim_start_matches('#');
    let val = u32::from_str_radix(cleaned, 16).unwrap_or(0xFFFFFF);
    let r = ((val >> 16) & 0xFF) as f32 / 255.0;
    let g = ((val >> 8) & 0xFF) as f32 / 255.0;
    let b = (val & 0xFF) as f32 / 255.0;
    V4::new(r, g, b, 1.0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Active preset id (`midnight`, `marmalade`, `tuxedo`, `calico`, `siamese`, `fox`, `bunny`, `santa`).
    pub preset: String,
    /// Visual scale percentage (50..=200).
    pub size: f64,
    /// Allow sleeping after idle timeout.
    pub allow_sleep: bool,
    /// Seconds before entering sleep loaf pose.
    pub sleep_after_sec: f64,
    /// Fade out while user is actively typing.
    pub hide_while_typing: bool,
    /// Optional custom style override (when `Some`, overrides `preset`).
    pub custom_style: Option<Style>,
    /// Target FPS when moving/animating (default 60).
    pub active_fps: u32,
    /// Target FPS when idle/sleeping (default 12; near-0% CPU).
    pub idle_fps: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            preset: "marmalade".into(),
            size: 100.0,
            allow_sleep: true,
            sleep_after_sec: 35.0,
            hide_while_typing: true,
            custom_style: None,
            active_fps: 60,
            idle_fps: 12,
        }
    }
}

impl AppConfig {
    pub fn active_style(&self) -> Style {
        self.custom_style
            .clone()
            .unwrap_or_else(|| Style::by_id(&self.preset))
    }

    pub fn config_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("cat-cursor-win").join("config.json")
    }

    pub fn load_or_create() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let trimmed = raw.trim_start_matches('\u{feff}');
            if let Ok(cfg) = serde_json::from_str::<Self>(trimmed) {
                return cfg.sanitized();
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, json)
    }

    pub fn sanitized(mut self) -> Self {
        self.size = self.size.clamp(40.0, 220.0);
        self.sleep_after_sec = self.sleep_after_sec.clamp(5.0, 600.0);
        self.active_fps = self.active_fps.clamp(20, 144);
        self.idle_fps = self.idle_fps.clamp(4, 30);
        self
    }
}
