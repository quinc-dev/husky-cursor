use husky_tokens::{
    backup_path, palette, read_backup, remove_backup, suite_root, write_backup_if_absent,
};
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETDESKWALLPAPER,
    SPI_SETDESKWALLPAPER,
};

#[derive(Debug, Serialize, Deserialize)]
struct ThemeBackup {
    prev_wallpaper: String,
    theme_file: PathBuf,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Renders a crisp, minimal 1920x1080 Siberian Husky dark wallpaper into a 24-bit BMP.
pub fn generate_wallpaper_bmp(w: u32, h: u32) -> Vec<u8> {
    let row_stride = ((w * 3 + 3) & !3) as usize;
    let img_size = row_stride * h as usize;
    let file_size = 54 + img_size;
    let mut out = vec![0u8; file_size];

    // BMP File header
    out[0..2].copy_from_slice(b"BM");
    out[2..6].copy_from_slice(&(file_size as u32).to_le_bytes());
    out[10..14].copy_from_slice(&54u32.to_le_bytes());
    // DIB BITMAPINFOHEADER
    out[14..18].copy_from_slice(&40u32.to_le_bytes());
    out[18..22].copy_from_slice(&(w as i32).to_le_bytes());
    out[22..26].copy_from_slice(&(h as i32).to_le_bytes()); // bottom-up
    out[26..28].copy_from_slice(&1u16.to_le_bytes());
    out[28..30].copy_from_slice(&24u16.to_le_bytes());
    out[34..38].copy_from_slice(&(img_size as u32).to_le_bytes());

    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.52;
    let s = h as f32 / 1080.0;

    for y in 0..h {
        let fy = (h - 1 - y) as f32; // top-down y
        let ny = fy / h as f32;
        let row_off = 54 + y as usize * row_stride;

        for x in 0..w {
            let fx = x as f32;
            let dx = (fx - cx) / s;
            let dy = (fy - cy) / s;
            let dist = (dx * dx + dy * dy).sqrt();

            // Subtle matte obsidian -> slate vignette
            let glow = (1.0 - (dist / 680.0).min(1.0)).powf(2.1);
            let mut r = palette::OBSIDIAN.0 as f32 + glow * 14.0 + ny * 4.0;
            let mut g = palette::OBSIDIAN.1 as f32 + glow * 19.0 + ny * 6.0;
            let mut b = palette::OBSIDIAN.2 as f32 + glow * 28.0 + ny * 10.0;

            // Quiet ice-blue frost halo ring behind the Husky emblem
            let ring_d = (dist - 192.0).abs();
            if ring_d < 2.2 {
                let a = (1.0 - ring_d / 2.2).powf(1.5) * 0.24;
                r = r * (1.0 - a) + palette::ICE_BLUE.0 as f32 * a;
                g = g * (1.0 - a) + palette::ICE_BLUE.1 as f32 * a;
                b = b * (1.0 - a) + palette::ICE_BLUE.2 as f32 * a;
            }

            // Minimal geometric Husky head silhouette (left/right upright ears + face + blaze)
            let ax = dx.abs();
            let in_ear = dy < -42.0
                && dy > -145.0
                && ax > 28.0 + (-42.0 - dy) * 0.16
                && ax < 96.0 - (-42.0 - dy) * 0.42;
            let in_inner_ear = dy < -54.0
                && dy > -120.0
                && ax > 42.0 + (-54.0 - dy) * 0.14
                && ax < 80.0 - (-54.0 - dy) * 0.36;
            let head_d = ((dx / 106.0).powi(2) + ((dy - 14.0) / 92.0).powi(2)).sqrt();
            let in_head = head_d <= 1.0;

            if in_ear || in_head {
                let is_blaze = dy > -26.0 && dy < 92.0 && ax < 28.0 + (dy + 26.0).max(0.0) * 0.22;
                let is_muzzle = dy > 18.0 && ((dx / 68.0).powi(2) + ((dy - 58.0) / 42.0).powi(2)) <= 1.0;
                if in_inner_ear {
                    r = 46.0;
                    g = 56.0;
                    b = 70.0;
                } else if is_blaze || is_muzzle {
                    r = 236.0;
                    g = 240.0;
                    b = 246.0;
                } else {
                    r = 42.0;
                    g = 48.0;
                    b = 58.0;
                }

                // Nose
                let nose_d = ((dx / 18.0).powi(2) + ((dy - 48.0) / 12.0).powi(2)).sqrt();
                if nose_d <= 1.0 {
                    r = 24.0;
                    g = 28.0;
                    b = 34.0;
                }

                // Subtle heterochromia eyes (left ice-blue, right warm amber)
                let eye_dx = ax - 42.0;
                let eye_dy = dy + 4.0;
                let eye_d = (eye_dx * eye_dx + eye_dy * eye_dy).sqrt();
                if eye_d <= 11.5 {
                    let (er, eg, eb) = if dx < 0.0 {
                        palette::ICE_BLUE
                    } else {
                        palette::AMBER
                    };
                    r = er as f32;
                    g = eg as f32;
                    b = eb as f32;
                    if eye_d <= 5.2 {
                        r = 17.0;
                        g = 21.0;
                        b = 27.0;
                    }
                }
            }

            let px = row_off + x as usize * 3;
            out[px] = b.clamp(0.0, 255.0) as u8;
            out[px + 1] = g.clamp(0.0, 255.0) as u8;
            out[px + 2] = r.clamp(0.0, 255.0) as u8;
        }
    }
    out
}

pub fn build_theme_manifest(wallpaper_path: &Path) -> String {
    format!(
        "[Theme]\r\nDisplayName=Siberian Husky Dark\r\n\r\n\
         [Control Panel\\Desktop]\r\nWallpaper={}\r\nWallpaperStyle=10\r\nTileWallpaper=0\r\n\r\n\
         [VisualStyles]\r\nPath=%ResourceDir%\\Themes\\Aero\\Aero.msstyles\r\nColorStyle=NormalColor\r\n\
         Size=NormalSize\r\nAutoColorization=0\r\nColorizationColor=0XC44DC3FF\r\nSystemMode=Dark\r\nAppMode=Dark\r\n",
        wallpaper_path.display()
    )
}

pub fn export_all(out_dir: &Path) -> Result<(PathBuf, PathBuf), String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed to create {}: {e}", out_dir.display()))?;
    let wp = out_dir.join("husky_wallpaper.bmp");
    let theme = out_dir.join("Husky.theme");
    std::fs::write(&wp, generate_wallpaper_bmp(1920, 1080))
        .map_err(|e| format!("Failed to write {}: {e}", wp.display()))?;
    std::fs::write(&theme, build_theme_manifest(&wp))
        .map_err(|e| format!("Failed to write {}: {e}", theme.display()))?;
    Ok((wp, theme))
}

fn get_current_wallpaper() -> String {
    let mut buf = [0u16; 512];
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut c_void),
            Default::default(),
        );
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn set_wallpaper(path: &str) -> Result<(), String> {
    let w = wide(path);
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(w.as_ptr() as *mut c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| format!("SPI_SETDESKWALLPAPER failed: {e}"))
    }
}

fn apply_theme() -> Result<(), String> {
    let theme_dir = suite_root()?.join("theme");
    let bpath = backup_path("theme")?;
    let theme_file = theme_dir.join("Husky.theme");

    if !bpath.exists() {
        let backup = ThemeBackup {
            prev_wallpaper: get_current_wallpaper(),
            theme_file,
        };
        write_backup_if_absent(&bpath, &backup)?;
    }

    let (wp, _) = export_all(&theme_dir)?;
    set_wallpaper(&wp.to_string_lossy())?;
    println!("APPLIED Husky wallpaper & theme -> {}", theme_dir.display());
    Ok(())
}

fn restore_theme() -> Result<(), String> {
    let bpath = backup_path("theme")?;
    if !bpath.exists() {
        println!("NO_BACKUP: Husky theme is not currently applied.");
        return Ok(());
    }
    let backup: ThemeBackup = read_backup(&bpath)?;
    set_wallpaper(&backup.prev_wallpaper)?;
    if backup.theme_file.exists() {
        let _ = std::fs::remove_file(&backup.theme_file);
    }
    remove_backup(&bpath)?;
    println!("RESTORED previous wallpaper.");
    Ok(())
}

fn print_status() -> Result<(), String> {
    let bpath = backup_path("theme")?;
    println!("{}", if bpath.exists() { "APPLIED" } else { "DEFAULT" });
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("status");
    let res = match cmd {
        "apply" => apply_theme(),
        "restore" => restore_theme(),
        "status" => print_status(),
        "export" => {
            let out = args
                .windows(2)
                .find(|w| w[0] == "--out")
                .map(|w| PathBuf::from(&w[1]))
                .unwrap_or_else(|| PathBuf::from("husky-theme-export"));
            export_all(&out).map(|(wp, th)| {
                println!("EXPORTED {} + {}", wp.display(), th.display());
            })
        }
        _ => Err(format!("Usage: husky-theme-pack <apply|restore|status|export --out DIR> (got '{cmd}')")),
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
    fn wallpaper_and_theme_manifest_are_valid() {
        let bmp = generate_wallpaper_bmp(320, 180);
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(bmp.len(), 54 + 320 * 3 * 180);
        let manifest = build_theme_manifest(Path::new("C:\\Husky\\husky_wallpaper.bmp"));
        assert!(manifest.contains("[Theme]"));
        assert!(manifest.contains("ColorizationColor=0XC44DC3FF"));
        assert!(manifest.contains("SystemMode=Dark"));
    }
}
