use crate::math::{clamp, hypot, wrap_angle, Rng, P2};
use crate::pose::{Act, Animator};
use crate::rig::Rig;
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, Default)]
pub struct MouseSample {
    pub p: P2,
    pub left: bool,
    pub right: bool,
    pub other: bool,
    pub left_clicks: u32,
    pub right_clicks: u32,
    pub other_clicks: u32,
    pub scroll: f64,
    pub busy: bool,
    pub small: bool,
}

pub struct Follower {
    pub anim: Animator,
    pub pos: P2,
    pub size: f64,
    pub allow_sleep: bool,
    pub sleep_after_sec: f64,
    pub shrink: f64,
    pub idle: f64,
    pub gap: f64,
    pub last_cue: Option<Act>,
    last: Option<P2>,
    trail: Option<P2>,
    down_at: Option<P2>,
    velocity: f64,
    scroll_idle: f64,
    dir_x: f64,
    run_x: f64,
    run_start: f64,
    clock: f64,
    cooldown: f64,
    next_stretch: f64,
    wanted: f32,
    dragging: bool,
    reversals: Vec<(f64, f64)>,
    rng: Rng,
}

impl Default for Follower {
    fn default() -> Self {
        Self {
            anim: Animator::default(),
            pos: P2::new(400.0, 400.0),
            size: 1.0,
            allow_sleep: true,
            sleep_after_sec: 35.0,
            shrink: 1.0,
            idle: 0.0,
            gap: 0.0,
            last_cue: None,
            last: None,
            trail: None,
            down_at: None,
            velocity: 0.0,
            scroll_idle: 9.0,
            dir_x: 0.0,
            run_x: 0.0,
            run_start: 0.0,
            clock: 0.0,
            cooldown: 0.0,
            next_stretch: 14.0,
            wanted: -2.3,
            dragging: false,
            reversals: Vec::with_capacity(8),
            rng: Rng::new(0xF011_0EED),
        }
    }
}

impl Follower {
    pub fn jump(&mut self, p: P2) {
        self.pos = p;
        self.last = Some(p);
        self.trail = None;
    }

    pub fn is_resting(&self) -> bool {
        self.idle > 2.0
            && matches!(self.anim.act, Act::Idle | Act::Sit | Act::Sleep)
            && self.gap < 60.0 * self.size
    }

    /// Instant state trigger for tray preview or hotkeys.
    pub fn trigger_state(&mut self, act: Act) {
        self.anim.play(act, true);
        if act == Act::Sleep {
            self.idle = self.sleep_after_sec + 1.0;
        } else if act == Act::Fall {
            self.anim.heading = if self.anim.heading.cos() <= 0.0 { -2.75 } else { -0.4 };
            self.wanted = self.anim.heading;
        }
    }

    /// Maps current animated state to diegetic shader FX `(kind, phase_time)`.
    pub fn fx_state(&self) -> (u8, f32) {
        match self.anim.act {
            Act::Sleep => (1, self.anim.time),
            Act::Fall => (2, self.anim.t),
            Act::Purr => (3, self.anim.t),
            Act::LeftPaw | Act::RightPaw | Act::BothPaws if self.anim.t < 0.38 => (4, self.anim.t),
            Act::Howl => (5, self.anim.t),
            _ => (0, 0.0),
        }
    }

    pub fn step(&mut self, dt: f64, m: MouseSample) {
        let dt = dt.clamp(0.001, 0.05);
        self.clock += dt;
        self.cooldown -= dt;
        self.last_cue = None;

        let from = self.last.unwrap_or(m.p);
        self.last = Some(m.p);
        let dx = m.p.x - from.x;
        let moved = hypot(dx, m.p.y - from.y);
        let was_idle = self.idle;
        if moved > 0.5 || (m.left_clicks + m.right_clicks + m.other_clicks) > 0 || m.scroll != 0.0 {
            self.idle = 0.0;
        } else {
            self.idle += dt;
        }
        if self.idle < was_idle {
            self.next_stretch = self.rng.range(12.0, 17.0) as f64;
        }

        let target_shrink = if m.small { 0.62 } else { 1.0 };
        self.shrink += (target_shrink - self.shrink) * (1.0 - (-12.0 * dt).exp());
        let k = self.size * self.shrink;
        let act = self.anim.act;

        // Intentional petting/shake detector (6 brisk >=45px reversals within 0.95s).
        if dx != 0.0 {
            if dx * self.dir_x < 0.0 {
                if self.run_x.abs() > 45.0 && (self.clock - self.run_start) < 0.42 {
                    let speed = self.run_x.abs() / (self.clock - self.run_start).max(0.01);
                    self.reversals.push((self.clock, speed));
                }
                self.run_x = 0.0;
                self.run_start = self.clock;
            }
            if self.run_x == 0.0 {
                self.run_start = self.clock - dt;
            }
            self.run_x += dx;
            self.dir_x = dx;
        }
        let clock = self.clock;
        self.reversals.retain(|&(at, _)| clock - at <= 0.95);
        let mut shake = None;
        if self.reversals.len() >= 6 && self.cooldown <= 0.0 && !m.left {
            let avg = self.reversals.iter().map(|&(_, s)| s).sum::<f64>()
                / self.reversals.len() as f64;
            shake = Some(if avg > 1050.0 { Act::Fall } else { Act::Purr });
            self.reversals.clear();
            self.cooldown = 6.5;
        }

        // Leash-follow heading: paws sit just behind the cursor tip.
        let dist = hypot(m.p.x - self.pos.x, m.p.y - self.pos.y);
        let tail = self.trail.unwrap_or(m.p);
        let (px, py) = (m.p.x - tail.x, m.p.y - tail.y);
        let leash = hypot(px, py);
        let reach_leash = 12.0 * k;
        self.trail = Some(tail);
        if leash > reach_leash {
            self.trail = Some(P2::new(
                m.p.x - px / leash * reach_leash,
                m.p.y - py / leash * reach_leash,
            ));
            self.wanted = (py / 0.62).atan2(px) as f32;
        } else if self.idle > 0.35 && !m.left && act != Act::Fall && act != Act::Purr {
            self.wanted = if self.wanted.cos() <= 0.0 { -2.35 } else { -0.8 };
        }

        let locked = (act == Act::Fall || act == Act::Purr) && !self.anim.finished();
        if !locked {
            let mut turn = wrap_angle(self.wanted - self.anim.heading);
            if turn.abs() > 2.2
                && self.wanted.sin() < 0.4
                && (self.anim.heading + turn * 0.5).sin() > 0.1
            {
                turn -= if turn > 0.0 { 2.0 * PI } else { -2.0 * PI };
            }
            let max_turn = (dt as f32) * 15.0;
            let now = clamp(turn * (1.0 - (-18.0 * dt as f32).exp()), -max_turn, max_turn);
            self.anim.heading = wrap_angle(self.anim.heading + now);
            self.anim.turn_rate +=
                (now / (dt as f32) - self.anim.turn_rate) * (1.0 - (-20.0 * dt as f32).exp());
        } else {
            self.anim.turn_rate = 0.0;
        }

        let g = Rig::project_ground(self.anim.heading.cos() * 33.0, self.anim.heading.sin() * 33.0);
        let ex = m.p.x - (g.x as f64) * k - self.pos.x;
        let ey = m.p.y - ((g.y as f64) * k - 1.0) - self.pos.y;
        let err = hypot(ex, ey);
        let mut speed = 0.0;
        self.gap = dist;

        let pull_in = if locked {
            (1.0 - 90.0 / err.max(1.0)).max(0.0)
        } else {
            1.0
        };
        if pull_in > 0.0 {
            let rate = if m.left { 28.0 } else { 18.0 };
            let f = (1.0 - (-rate * dt).exp()) * pull_in;
            self.pos.x += ex * f;
            self.pos.y += ey * f;
            speed = err * f / dt;
        }

        let unit = speed / k;
        let push = (unit - self.velocity) * (1.0 - (-9.0 * dt).exp());
        self.velocity += push;
        self.anim.push = clamp((push / dt) as f32 / 2200.0, -1.0, 1.0);

        self.anim.held = m.left || m.right || m.other;
        if m.left_clicks > 0 {
            self.down_at = Some(m.p);
        }
        if !m.left {
            self.down_at = None;
            self.dragging = false;
        } else if let Some(d) = self.down_at {
            if hypot(m.p.x - d.x, m.p.y - d.y) > 6.0 {
                self.dragging = true;
            }
        }

        self.scroll_idle = if m.scroll != 0.0 { 0.0 } else { self.scroll_idle + dt };
        let moving = unit > 26.0 || err > 9.0 * k;

        if let Some(s) = shake {
            if s == Act::Fall {
                self.anim.heading = if self.anim.heading.cos() <= 0.0 { -2.75 } else { -0.4 };
                self.wanted = self.anim.heading;
            }
            self.anim.play(s, true);
            self.last_cue = Some(s);
        } else if m.left_clicks > 0 {
            self.anim.play(Act::LeftPaw, true);
            self.last_cue = Some(Act::LeftPaw);
        } else if m.right_clicks > 0 {
            self.anim.play(Act::RightPaw, true);
            self.last_cue = Some(Act::RightPaw);
        } else if m.other_clicks > 0 {
            self.anim.play(Act::BothPaws, true);
            self.last_cue = Some(Act::BothPaws);
        } else if self.dragging {
            self.anim.play(Act::Drag, false);
        } else if act.duration().is_some()
            && !self.anim.finished()
            && !(moving && matches!(act, Act::Stretch | Act::Wake) && dist > 70.0 * k)
        {
            // Keep playing one-shot reaction.
        } else if self.scroll_idle < 0.32 && (m.scroll.abs() > 0.0 || act == Act::Roll) {
            if act != Act::Roll {
                self.last_cue = Some(Act::Roll);
            }
            self.anim.play(Act::Roll, false);
        } else if moving {
            if act == Act::Sleep && self.anim.t > 3.0 && dist < 90.0 * k {
                self.anim.play(Act::Wake, false);
            } else {
                let threshold = if act == Act::Run { 190.0 } else { 260.0 };
                let target = if unit > threshold { Act::Run } else { Act::Walk };
                self.anim.play(target, false);
            }
        } else if m.busy {
            self.anim.play(Act::Loading, false);
        } else if act == Act::Sleep && self.idle < 0.1 {
            self.anim.play(Act::Wake, false);
        } else if self.idle > self.sleep_after_sec && self.allow_sleep {
            self.anim.play(Act::Sleep, false);
        } else if self.idle > (self.sleep_after_sec - 2.2).max(8.0) && self.allow_sleep && act != Act::Yawn && act != Act::Sleep {
            self.anim.play(Act::Yawn, true);
        } else if self.idle > 6.0 {
            if self.idle > self.next_stretch {
                self.next_stretch = self.idle + self.rng.range(14.0, 24.0) as f64;
                self.anim.play(Act::Stretch, true);
            } else {
                self.anim.play(Act::Sit, false);
            }
        } else {
            self.anim.play(Act::Idle, false);
        }

        self.anim.gait = if self.anim.act == Act::Run {
            (unit / 120.0).clamp(2.0, 3.4) as f32
        } else {
            (unit / 55.0).clamp(1.1, 2.6) as f32
        };
        if m.scroll != 0.0 {
            let mag = (m.scroll.abs() * 1.1 + 4.0).clamp(4.0, 16.0) as f32;
            self.anim.roll_speed = if m.scroll > 0.0 { -mag } else { mag };
        }
        self.anim.step(dt as f32);
    }
}
