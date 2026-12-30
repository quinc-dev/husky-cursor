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
    Husky = 5,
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
    Husky = 6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accessory {
    None = 0,
    Collar = 1, // For Husky: renders the iconic soft black plush shirt band
    Bow = 2,
    Santa = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorStyle {
    Bone,
    Yarn,
    Tennis,
    Laser,
    Default,
}

impl CursorStyle {
    pub fn all() -> &'static [(CursorStyle, &'static str)] {
        &[
            (CursorStyle::Bone, "Bone"),
            (CursorStyle::Yarn, "Yarn Ball"),
            (CursorStyle::Tennis, "Tennis Ball"),
            (CursorStyle::Laser, "Laser Dot"),
            (CursorStyle::Default, "System Arrow"),
        ]
    }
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
    pub heterochromia: bool,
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
        Self::husky_baby()
    }
}

impl Style {
    /// Baby Plush Husky: ONE cohesive soft rounded bean (no detached lollipop head!).
    pub fn husky_baby() -> Self {
        Self {
            id: "husky_baby".into(),
            name: "Baby Husky".into(),
            animal: Animal::Husky,
            pattern: Pattern::Husky,
            fur: "7E858E".into(),       // soft plush wolf-gray
            fur2: "F4F5F7".into(),      // snow-white snout, cheeks, brows, paws, belly, tail
            eye: "2B90E6".into(),       // vivid Husky blue
            pupil: "11151B".into(),
            pupil_size: 0.56,
            eye_size: 1.12,
            outline: "23272E".into(),   // crisp thin dark charcoal seam
            outline_width: 0.34,
            inner: "DFE1E5".into(),     // soft pale gray inner ear
            nose: true,
            heterochromia: false,
            accessory: Accessory::Collar,
            accessory_color: "1E2229".into(), // plush shirt starting softly behind shoulders
            chub: 1.16,
            head: 1.08,                 // integrated into plump shoulders — NOT a giant pasted-on ball!
            ears: 0.90,
            tail: 0.56,
            fluff: 1.45,
        }
    }

    /// Adult Plush Husky: longer plush sausage body, taller ears, longer sweeping tail.
    pub fn husky_adult() -> Self {
        Self {
            id: "husky_adult".into(),
            name: "Adult Husky".into(),
            chub: 1.08,
            head: 0.98,
            ears: 1.10,
            tail: 0.72,
            fluff: 1.65,
            eye_size: 1.00,
            pupil_size: 0.52,
            outline_width: 0.34,
            ..Self::husky_baby()
        }
    }

    pub fn builtins() -> Vec<Self> {
        vec![
            Self::husky_baby(),
            Self {
                id: "husky_baby_dark".into(),
                name: "Baby Husky (No Shirt)".into(),
                accessory: Accessory::None,
                fur: "69717B".into(),
                ..Self::husky_baby()
            },
            Self::husky_adult(),
            Self {
                id: "husky_adult_dark".into(),
                name: "Adult Husky (No Shirt)".into(),
                accessory: Accessory::None,
                fur: "646C76".into(),
                ..Self::husky_adult()
            },
        ]
    }

    pub fn by_id(id: &str) -> Self {
        Self::builtins()
            .into_iter()
            .find(|s| s.id.eq_ignore_ascii_case(id))
            .unwrap_or_else(Self::husky_baby)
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
    pub preset: String,
    pub size: f64,
    pub cursor_style: CursorStyle,
    pub allow_sleep: bool,
    pub sleep_after_sec: f64,
    pub hide_while_typing: bool,
    pub sound_enabled: bool,
    pub custom_style: Option<Style>,
    pub active_fps: u32,
    pub idle_fps: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            preset: "husky_baby".into(),
            size: 62.0,
            cursor_style: CursorStyle::Bone,
            allow_sleep: true,
            sleep_after_sec: 35.0,
            hide_while_typing: true,
            sound_enabled: true,
            custom_style: None,
            active_fps: 90,
            idle_fps: 15,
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
        self.size = self.size.clamp(35.0, 140.0);
        self.sleep_after_sec = self.sleep_after_sec.clamp(5.0, 600.0);
        self.active_fps = self.active_fps.clamp(20, 144);
        self.idle_fps = self.idle_fps.clamp(4, 30);
        self
    }
}
