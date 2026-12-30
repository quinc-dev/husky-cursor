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
    Collar = 1,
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
    /// Chubby Baby Husky pup: bigger head, big sparkling eyes, plump paws, short fluffy tail.
    pub fn husky_baby() -> Self {
        Self {
            id: "husky_baby".into(),
            name: "Baby Husky".into(),
            animal: Animal::Husky,
            pattern: Pattern::Husky,
            fur: "2B323C".into(),       // soft charcoal wolf-gray
            fur2: "F6F8FB".into(),      // snow white mask, chest, paws
            eye: "4CC3FF".into(),       // piercing ice blue
            pupil: "0D131A".into(),
            pupil_size: 0.72,
            eye_size: 1.16,
            outline: "181D24".into(),   // sleek thin dark ink (zero ugly white sticker border)
            outline_width: 0.40,
            inner: "E7B4B8".into(),
            nose: true,
            heterochromia: true,        // 1 ice-blue + 1 warm amber
            accessory: Accessory::Collar,
            accessory_color: "C8322F".into(),
            chub: 1.18,
            head: 1.24,
            ears: 0.90,
            tail: 0.78,
            fluff: 1.85,
        }
    }

    /// Sleek Adult Siberian Husky: athletic body, taller wolf ears, lush curled tail.
    pub fn husky_adult() -> Self {
        Self {
            id: "husky_adult".into(),
            name: "Adult Husky".into(),
            chub: 0.98,
            head: 0.96,
            ears: 1.16,
            tail: 1.18,
            fluff: 2.15,
            eye_size: 0.90,
            pupil_size: 0.58,
            outline_width: 0.38,
            ..Self::husky_baby()
        }
    }

    pub fn builtins() -> Vec<Self> {
        vec![
            Self::husky_baby(),
            Self {
                id: "husky_baby_silver".into(),
                name: "Baby Husky (Silver)".into(),
                fur: "6D7784".into(),
                outline: "232830".into(),
                heterochromia: false,
                eye: "4DC3FF".into(),
                accessory_color: "2E6FD8".into(),
                ..Self::husky_baby()
            },
            Self::husky_adult(),
            Self {
                id: "husky_adult_silver".into(),
                name: "Adult Husky (Silver)".into(),
                fur: "6A7482".into(),
                outline: "212730".into(),
                heterochromia: false,
                eye: "4DC3FF".into(),
                accessory_color: "2E6FD8".into(),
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
    /// Active Husky preset (`husky_baby`, `husky_baby_silver`, `husky_adult`, `husky_adult_silver`).
    pub preset: String,
    /// Visual scale percentage (default 58% — compact desktop companion).
    pub size: f64,
    /// Pointer replacement style while overlay is active (`bone`, `yarn`, `tennis`, `laser`, `default`).
    pub cursor_style: CursorStyle,
    pub allow_sleep: bool,
    pub sleep_after_sec: f64,
    pub hide_while_typing: bool,
    pub custom_style: Option<Style>,
    pub active_fps: u32,
    pub idle_fps: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            preset: "husky_baby".into(),
            size: 58.0,
            cursor_style: CursorStyle::Bone,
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
        self.size = self.size.clamp(35.0, 140.0);
        self.sleep_after_sec = self.sleep_after_sec.clamp(5.0, 600.0);
        self.active_fps = self.active_fps.clamp(20, 144);
        self.idle_fps = self.idle_fps.clamp(4, 30);
        self
    }
}
