#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod cursor;
mod follower;
mod hub;
mod icons;
mod math;
mod pose;
mod renderer;
mod rig;
mod settings;
mod sounds;
mod style;
mod toy;
mod win32;

use audio::{Sfx, SoundBank};
use cursor::CursorManager;
use follower::{Follower, MouseSample};
use math::P2;
use pose::Act;
use renderer::{pcwstr, wide, Renderer, Surface};
use rig::{Rig, CANVAS_H, CANVAS_W, ORIGIN_X, ORIGIN_Y};
use settings::SettingsEvent;
use style::{AppConfig, CursorStyle, Style};
use toy::{ThrownToy, ToyWindow};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{GetLastError, CloseHandle, ERROR_ALREADY_EXISTS, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, WaitForSingleObject};

fn main() {
    // Razor-sharp Per-Monitor DPI v2 rendering on 125% / 150% / 200% displays (zero blurry bitmap stretch!).
    unsafe {
        use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--self-test") {
        if let Err(e) = run_self_test() {
            eprintln!("SELF-TEST FAILED: {e}");
            std::process::exit(1);
        }
        return;
    }
    if !args.iter().any(|a| a == "--cursor") {
        hub::run();
        return;
    }

    let mutex_name = wide("Local\\HuskyCursorWinSingleInstance");
    let _mutex = unsafe { CreateMutexW(None, false, pcwstr(&mutex_name)) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return;
    }

    // Named quit & reload events so husky-hub controls husky-cursor cleanly (single UI!).
    let quit_name = wide("Local\\HuskyCursorWinQuit");
    let quit_event = unsafe { CreateEventW(None, true, false, pcwstr(&quit_name)) }.ok();
    let reload_name = wide("Local\\HuskyCursorWinReload");
    let reload_event = unsafe { CreateEventW(None, false, false, pcwstr(&reload_name)) }.ok();

    // Unlock 1ms Windows sleep resolution -> rock-solid 60 / 90 / 120 FPS!
    let _timer_guard = win32::TimerGuard::new();

    let mut cfg = AppConfig::load_or_create();
    let mut style = cfg.active_style();
    let mut enabled = true;
    win32::set_tray_state(&cfg.preset, cfg.cursor_style, cfg.size, enabled);
    settings::sync_state(&cfg, enabled);

    let mut cursor_mgr = CursorManager::new();
    cursor_mgr.apply(cfg.cursor_style, enabled);

    let mut sounds = SoundBank::new();
    let mut toy_win = ToyWindow::new().ok();
    let mut active_toy: Option<ThrownToy> = None;

    let overlay = match win32::OverlayWindow::new() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("Overlay init error: {e}");
            return;
        }
    };

    let mut renderer = match Renderer::new() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("D3D11 init error: {e}");
            return;
        }
    };

    let (mx0, my0) = win32::cursor_pos();
    let mut dpi = win32::dpi_scale_at(mx0, my0);
    let mut follower = Follower::default();
    follower.jump(P2::new(mx0 as f64 / dpi + 42.0, -(my0 as f64) / dpi + 16.0));

    let init_scale = (cfg.size / 100.0 * dpi) as f32;
    let init_w = (CANVAS_W * init_scale).ceil().max(16.0) as i32;
    let init_h = (CANVAS_H * init_scale).ceil().max(16.0) as i32;
    let mut surface = match Surface::new(init_w, init_h) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Surface init error: {e}");
            return;
        }
    };

    let mut last_tick = Instant::now();
    let mut slow_timer = 1.0f64;
    let mut raise_timer = 0.0f64;
    let mut last_input = win32::last_input_tick();
    let mut away = false;
    let mut typing = false;
    let mut busy = false;
    let mut fade = 1.0f64;
    let mut was_hidden = false;
    let mut quit = false;

    while !quit {
        let frame_start = Instant::now();
        win32::pump_messages();

        if let Some(cmd) = win32::take_command() {
            match cmd {
                win32::CMD_SETTINGS => {
                    // Single unified exe: re-open ourselves with no args (opens the Hub UI).
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = std::process::Command::new(exe).spawn();
                    }
                }
                win32::CMD_THROW_TOY => {
                    let (cx, cy) = win32::cursor_pos();
                    let origin = P2::new(cx as f64 / dpi, -(cy as f64) / dpi);
                    let dir = if follower.pos.x <= origin.x { 1.0 } else { -1.0 };
                    active_toy = Some(ThrownToy::spawn(origin, cfg.cursor_style, dir));
                    sounds.play(Sfx::Bark, cfg.sound_enabled);
                }
                win32::CMD_TOGGLE => {
                    enabled = !enabled;
                    overlay.set_visible(enabled && !away);
                    cursor_mgr.apply(cfg.cursor_style, enabled && !away);
                    win32::set_tray_state(&cfg.preset, cfg.cursor_style, cfg.size, enabled);
                    settings::sync_state(&cfg, enabled);
                }
                win32::CMD_RELOAD_CONFIG => {
                    cfg = AppConfig::load_or_create();
                    style = cfg.active_style();
                    cursor_mgr.apply(cfg.cursor_style, enabled && !away);
                    win32::set_tray_state(&cfg.preset, cfg.cursor_style, cfg.size, enabled);
                    settings::sync_state(&cfg, enabled);
                }
                win32::CMD_OPEN_CONFIG => {
                    let path = AppConfig::config_path();
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                        win32::open_path_in_shell(parent);
                    }
                }
                win32::CMD_QUIT => quit = true,
                _ => {}
            }
        }

        for ev in settings::drain_events() {
            match ev {
                SettingsEvent::Preset(id) => {
                    cfg.preset = id.into();
                    cfg.custom_style = None;
                    style = Style::by_id(id);
                    let _ = cfg.save();
                }
                SettingsEvent::Cursor(cs) => {
                    cfg.cursor_style = cs;
                    cursor_mgr.apply(cs, enabled && !away);
                    let _ = cfg.save();
                }
                SettingsEvent::Size(val) => {
                    cfg.size = val;
                    let _ = cfg.save();
                }
                SettingsEvent::Fps(val) => {
                    cfg.active_fps = val;
                    let _ = cfg.save();
                }
                SettingsEvent::ToggleSleep => {
                    cfg.allow_sleep = !cfg.allow_sleep;
                    let _ = cfg.save();
                }
                SettingsEvent::ToggleHideTyping => {
                    cfg.hide_while_typing = !cfg.hide_while_typing;
                    let _ = cfg.save();
                }
                SettingsEvent::ToggleSound => {
                    cfg.sound_enabled = !cfg.sound_enabled;
                    let _ = cfg.save();
                    if cfg.sound_enabled {
                        sounds.play(Sfx::Tap, true);
                    }
                }
                SettingsEvent::TestDizzy => {
                    follower.trigger_state(Act::Fall);
                    sounds.play(Sfx::Dizzy, cfg.sound_enabled);
                }
                SettingsEvent::TestPurr => {
                    follower.trigger_state(Act::Purr);
                    sounds.play(Sfx::Purr, cfg.sound_enabled);
                }
                SettingsEvent::TestSleep => follower.trigger_state(Act::Sleep),
                SettingsEvent::TestYawn => follower.trigger_state(Act::Yawn),
                SettingsEvent::TestBow => follower.trigger_state(Act::PlayBow),
                SettingsEvent::TestHowl => {
                    follower.trigger_state(Act::Howl);
                    sounds.play(Sfx::Bark, cfg.sound_enabled);
                }
                SettingsEvent::OpenConfig => {
                    let path = AppConfig::config_path();
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                        win32::open_path_in_shell(parent);
                    }
                }
                SettingsEvent::ToggleVisible => {
                    enabled = !enabled;
                    overlay.set_visible(enabled && !away);
                    cursor_mgr.apply(cfg.cursor_style, enabled && !away);
                }
                SettingsEvent::Quit => quit = true,
            }
            win32::set_tray_state(&cfg.preset, cfg.cursor_style, cfg.size, enabled);
            settings::sync_state(&cfg, enabled);
        }

        if let Some(ev) = quit_event {
            if unsafe { WaitForSingleObject(ev, 0) } == WAIT_OBJECT_0 {
                quit = true;
            }
        }
        if let Some(rev) = reload_event {
            if unsafe { WaitForSingleObject(rev, 0) } == WAIT_OBJECT_0 {
                cfg = AppConfig::load_or_create();
                style = cfg.active_style();
                cursor_mgr.apply(cfg.cursor_style, enabled && !away);
                win32::set_tray_state(&cfg.preset, cfg.cursor_style, cfg.size, enabled);
                settings::sync_state(&cfg, enabled);
            }
        }
        if quit {
            break;
        }

        let dt = last_tick.elapsed().as_secs_f64().clamp(0.001, 0.05);
        last_tick = frame_start;
        slow_timer += dt;
        raise_timer += dt;

        let (cx, cy) = win32::cursor_pos();
        // Slow Shell queries spaced to 0.85s to avoid periodic micro-stutters during fast sweeps.
        if slow_timer > 0.85 {
            slow_timer = 0.0;
            let new_dpi = win32::dpi_scale_at(cx, cy);
            if (new_dpi - dpi).abs() > 0.01 {
                follower.jump(P2::new(
                    follower.pos.x * dpi / new_dpi,
                    follower.pos.y * dpi / new_dpi,
                ));
                dpi = new_dpi;
            }
            busy = win32::is_cursor_busy();
            let was_away = away;
            away = win32::is_fullscreen_game();
            if was_away != away {
                cursor_mgr.apply(cfg.cursor_style, enabled && !away);
            }
        }
        // Only raise z-order every 2.5s (minimizes DWM compositor churn during fast motion).
        if raise_timer > 2.5 {
            raise_timer = 0.0;
            if enabled && !away && !typing {
                overlay.raise();
            }
        }

        let inp = win32::drain_input();
        let cur_input = win32::last_input_tick();
        let typed = cur_input != last_input && inp.events == 0;
        last_input = cur_input;

        if typed && cfg.hide_while_typing && follower.idle > 0.3 {
            typing = true;
        }
        if inp.events > 0 || follower.idle < 0.05 {
            typing = false;
        }

        let (left, right, other) = win32::mouse_buttons();
        // Middle-click anywhere throws the active toy!
        if inp.other_clicks > 0 && enabled && !away {
            let origin = P2::new(cx as f64 / dpi, -(cy as f64) / dpi);
            let dir = if follower.pos.x <= origin.x { 1.0 } else { -1.0 };
            active_toy = Some(ThrownToy::spawn(origin, cfg.cursor_style, dir));
            sounds.play(Sfx::Bark, cfg.sound_enabled);
        }

        let mut follow_target = P2::new(cx as f64 / dpi, -(cy as f64) / dpi);
        if let Some(toy) = active_toy.as_mut() {
            let (min_x, max_x, floor_y, ceil_y) = win32::work_area_at(cx, cy, dpi);
            let alive = toy.step(dt, min_x, max_x, floor_y, ceil_y);
            let dx = toy.pos.x - follower.pos.x;
            let dy = toy.pos.y - follower.pos.y;
            let dist = (dx * dx + dy * dy).sqrt();
            let catch_r = 44.0 * (cfg.size / 100.0).max(0.45);
            if !alive || (toy.age > 0.35 && dist < catch_r) {
                if alive {
                    follower.trigger_state(Act::Purr);
                    sounds.play(Sfx::Catch, cfg.sound_enabled);
                }
                active_toy = None;
                if let Some(tw) = toy_win.as_mut() {
                    tw.hide();
                }
            } else {
                follow_target = toy.pos;
                if enabled && !away {
                    if let Some(tw) = toy_win.as_mut() {
                        tw.present(toy, dpi);
                    }
                } else if let Some(tw) = toy_win.as_mut() {
                    tw.hide();
                }
            }
        } else if let Some(tw) = toy_win.as_mut() {
            tw.hide();
        }

        let sample = MouseSample {
            p: follow_target,
            left,
            right,
            other,
            left_clicks: inp.left_clicks,
            right_clicks: inp.right_clicks,
            other_clicks: inp.other_clicks,
            scroll: inp.scroll,
            busy,
            small: false,
        };

        let k = cfg.size / 100.0;
        follower.size = k;
        follower.allow_sleep = cfg.allow_sleep;
        follower.sleep_after_sec = cfg.sleep_after_sec;
        follower.step(dt, sample);

        if let Some(cue) = follower.last_cue {
            match cue {
                Act::LeftPaw | Act::RightPaw => sounds.play(Sfx::Tap, cfg.sound_enabled),
                Act::Fall => sounds.play(Sfx::Dizzy, cfg.sound_enabled),
                Act::Purr => sounds.play(Sfx::Purr, cfg.sound_enabled),
                Act::Wake | Act::Howl => sounds.play(Sfx::Bark, cfg.sound_enabled),
                _ => {}
            }
        }

        let target_fade = if enabled && !away && !typing { 1.0 } else { 0.0 };
        fade += (target_fade - fade) * (1.0 - (-10.0 * dt).exp());

        if fade > 0.02 {
            let scale = (k * follower.shrink * dpi) as f32;
            let px_w = (CANVAS_W * scale).ceil().max(16.0) as i32;
            let px_h = (CANVAS_H * scale).ceil().max(16.0) as i32;
            if surface.w != px_w || surface.h != px_h {
                if let Ok(s) = Surface::new(px_w, px_h) {
                    surface = s;
                }
            }
            surface.clear();

            let heading = follower.anim.heading + follower.anim.spin();
            let spinner = if follower.anim.act == Act::Loading {
                (follower.anim.time * 1.4).fract()
            } else {
                -1.0
            };
            let (fx_kind, fx_time) = follower.fx_state();
            let rig = Rig::build(
                &follower.anim.pose,
                &style,
                heading,
                follower.anim.eyes(),
                spinner,
                follower.anim.time,
                1.0,
                fx_kind,
                fx_time,
            );
            let _ = renderer.draw(&rig, &mut surface, scale);

            let win_x = ((follower.pos.x * dpi) - (ORIGIN_X * scale) as f64).round() as i32;
            let win_y = ((-follower.pos.y * dpi) - ((CANVAS_H - ORIGIN_Y) * scale) as f64).round() as i32;
            if was_hidden {
                overlay.set_visible(true);
                was_hidden = false;
            }
            overlay.present(&surface, win_x, win_y, fade);
        } else if !was_hidden {
            overlay.set_visible(false);
            was_hidden = true;
        }

        // Hybrid pacing: spin-wait tail ONLY during active high-FPS motion; pure sleep (0% CPU) at rest!
        let resting = follower.is_resting() && active_toy.is_none();
        let target_fps = if !enabled || away || typing {
            4
        } else if resting {
            cfg.idle_fps
        } else {
            cfg.active_fps
        };
        let frame_budget = Duration::from_secs_f64(1.0 / target_fps as f64);
        let spent = frame_start.elapsed();
        if spent < frame_budget {
            let rem = frame_budget - spent;
            if !resting && enabled && !away && !typing && target_fps >= 60 {
                if rem > Duration::from_micros(2200) {
                    std::thread::sleep(rem - Duration::from_micros(1500));
                }
                while frame_start.elapsed() < frame_budget {
                    std::hint::spin_loop();
                }
            } else {
                // Sleep in 8ms slices when resting so moving the mouse wakes instantly (no 66ms hitch!).
                let mut left = rem;
                while left > Duration::from_millis(8) {
                    std::thread::sleep(Duration::from_millis(8));
                    let (nx, ny) = win32::cursor_pos();
                    if nx != cx || ny != cy {
                        break;
                    }
                    left = frame_budget.saturating_sub(frame_start.elapsed());
                }
                if !left.is_zero() {
                    let (nx, ny) = win32::cursor_pos();
                    if nx == cx && ny == cy {
                        std::thread::sleep(left.min(Duration::from_millis(8)));
                    }
                }
            }
        }
    }

    settings::close_window();
    if let Some(ev) = quit_event {
        unsafe {
            let _ = CloseHandle(ev);
        }
    }
    if let Some(rev) = reload_event {
        unsafe {
            let _ = CloseHandle(rev);
        }
    }
    drop(cursor_mgr);
}

fn run_self_test() -> Result<(), String> {
    let mut renderer = Renderer::new()?;
    let out_dir = PathBuf::from(".");
    let mut surface = Surface::new(240, 230)?;

    let cases: [(&str, &str, Act, f32, f32); 6] = [
        ("husky_baby", "baby_shirt", Act::Idle, 0.5, -1.75),
        ("husky_baby_dark", "baby_clean", Act::Idle, 0.5, -2.0),
        ("husky_baby", "baby_yawn", Act::Yawn, 0.75, -1.8),
        ("husky_baby", "baby_bow", Act::PlayBow, 0.5, -2.1),
        ("husky_baby", "baby_howl", Act::Howl, 0.75, -1.9),
        ("husky_baby", "baby_dizzy", Act::Fall, 1.2, -2.1),
    ];

    for (preset, label, act, seek, base_heading) in cases {
        let style = Style::by_id(preset);
        let mut f = Follower::default();
        f.trigger_state(act);
        let steps = (seek / 0.016).ceil() as usize;
        for _ in 0..steps {
            f.anim.step(0.016);
        }
        surface.clear();
        let (fx_kind, fx_time) = f.fx_state();
        let rig = Rig::build(
            &f.anim.pose,
            &style,
            base_heading + f.anim.spin(),
            f.anim.eyes(),
            -1.0,
            f.anim.time,
            1.0,
            fx_kind,
            fx_time,
        );
        renderer.draw(&rig, &mut surface, 1.0)?;
        let cov = surface.opaque_coverage();
        let path = out_dir.join(format!("selftest_{label}.bmp"));
        surface
            .save_preview_bmp(&path)
            .map_err(|e| format!("save bmp failed: {e}"))?;
        if cov < 0.02 || cov > 0.85 {
            return Err(format!("Unexpected alpha coverage for {label}: {:.3}", cov));
        }
    }

    for &(cs, name) in CursorStyle::all() {
        if cs == CursorStyle::Default {
            continue;
        }
        let (_, _, px) = cursor::render_cursor_pixels(cs);
        let lit = px.chunks_exact(4).filter(|c| c[3] > 20).count();
        if lit < 25 {
            return Err(format!("Cursor {name} rendered too few pixels: {lit}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follower_transitions_walk_click_and_sleep() {
        let mut f = Follower::default();
        f.sleep_after_sec = 10.0;
        f.jump(P2::new(0.0, 0.0));
        for _ in 0..10 {
            f.step(0.016, MouseSample { p: P2::new(500.0, 0.0), ..Default::default() });
        }
        assert!(matches!(f.anim.act, Act::Walk | Act::Run));
        f.step(0.016, MouseSample { p: P2::new(500.0, 0.0), left: true, left_clicks: 1, ..Default::default() });
        assert_eq!(f.anim.act, Act::LeftPaw);
        assert_eq!(f.fx_state().0, 4);
        for _ in 0..900 {
            f.step(0.016, MouseSample { p: P2::new(500.0, 0.0), ..Default::default() });
        }
        assert_eq!(f.anim.act, Act::Sleep);
        assert_eq!(f.fx_state().0, 1);
    }

    #[test]
    fn husky_presets_stay_within_prim_budget() {
        let f = Follower::default();
        for style in Style::builtins() {
            let rig = Rig::build(&f.anim.pose, &style, -2.3, f.anim.eyes(), -1.0, 1.0, 1.0, 2, 0.5);
            assert!(rig.prims.len() >= 20 && rig.prims.len() <= rig::MAX_PRIMS);
        }
    }

    #[test]
    fn procedural_cursors_have_visible_pixels() {
        for &(cs, name) in CursorStyle::all() {
            if cs == CursorStyle::Default {
                continue;
            }
            let (_, _, px) = cursor::render_cursor_pixels(cs);
            let lit = px.chunks_exact(4).filter(|c| c[3] > 20).count();
            assert!(lit >= 25, "cursor {name} too empty: {lit}");
        }
    }

    #[test]
    fn config_roundtrip_and_sanitize() {
        let mut cfg = AppConfig::default();
        cfg.size = 999.0;
        cfg.active_fps = 5;
        let json = serde_json::to_string(&cfg).unwrap();
        let parsed: AppConfig = serde_json::from_str::<AppConfig>(&json).unwrap().sanitized();
        assert_eq!(parsed.size, 140.0);
        assert_eq!(parsed.active_fps, 20);
        assert_eq!(parsed.preset, "husky_baby");
        assert_eq!(parsed.cursor_style, CursorStyle::Bone);
    }
}
