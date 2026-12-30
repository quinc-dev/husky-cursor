use crate::math::{clamp, clamp01, frac, smooth, wrap_angle, Rng, V3};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Idle,
    Walk,
    Run,
    Sit,
    Loading,
    Sleep,
    Wake,
    LeftPaw,
    RightPaw,
    BothPaws,
    Drag,
    Fall,
    Purr,
    Stretch,
    Meow,
    Roll,
    Yawn,
    PlayBow,
    Howl,
}

impl Act {
    pub fn duration(self) -> Option<f32> {
        match self {
            Act::LeftPaw | Act::RightPaw => Some(0.42),
            Act::BothPaws => Some(0.50),
            Act::Fall => Some(2.60),
            Act::Purr => Some(2.00),
            Act::Stretch => Some(1.30),
            Act::Wake => Some(0.90),
            Act::Meow => Some(1.10),
            Act::Yawn => Some(1.60),
            Act::PlayBow => Some(1.35),
            Act::Howl => Some(1.65),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EyeMode {
    Open = 0,
    Happy = 1,
    Closed = 2,
    Dizzy = 3,
}

/// Number of float lanes in `Pose`.
const POSE_LANES: usize = 40;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    pub hip: V3,
    pub chest: V3,
    pub head: V3,
    pub fl: V3,
    pub fr: V3,
    pub hl: V3,
    pub hr: V3,
    pub tail_base: V3,
    pub head_yaw: f32,
    pub head_pitch: f32,
    pub head_roll: f32,
    pub ear_back: f32,
    pub tail_up: f32,
    pub tail_curl: f32,
    pub tail_side: f32,
    pub tail_side_curl: f32,
    pub roll_x: f32,
    pub roll_y: f32,
    pub lift: f32,
    pub hip_r: f32,
    pub chest_r: f32,
    pub eye_open: f32,
    pub mouth: f32,
    pub tuck: f32,
    pub squash: f32,
    pub tail_wave: f32,
}

impl Pose {
    pub const fn rest() -> Self {
        // One continuous soft plush bean silhouette: head sits flush into plump shoulders.
        Self {
            hip: V3::new(-20.0, 0.0, 20.0),
            chest: V3::new(8.0, 0.0, 21.0),
            head: V3::new(20.0, 0.0, 28.0),
            fl: V3::new(14.0, 11.0, 4.5),
            fr: V3::new(14.0, -11.0, 4.5),
            hl: V3::new(-21.0, 11.0, 4.5),
            hr: V3::new(-21.0, -11.0, 4.5),
            tail_base: V3::new(-14.0, 0.0, 3.0),
            head_yaw: 0.0,
            head_pitch: 0.08,
            head_roll: 0.0,
            ear_back: 0.0,
            tail_up: 0.45,
            tail_curl: 0.08,
            tail_side: 0.0,
            tail_side_curl: 0.0,
            roll_x: 0.0,
            roll_y: 0.0,
            lift: 0.0,
            hip_r: 18.0,
            chest_r: 18.2,
            eye_open: 1.0,
            mouth: 0.0,
            tuck: 0.0,
            squash: 0.0,
            tail_wave: 0.12,
        }
    }

    const SPEED: [f32; POSE_LANES] = [
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.82, 0.82, 0.82, 1.5, 1.5, 1.5, 1.5, 1.5, 1.5, 1.5, 1.5,
        1.5, 1.5, 1.5, 1.5, 1.0, 1.0, 1.0, 0.8, 0.8, 0.7, 0.95, 0.55, 0.42, 0.5, 0.4, 0.8, 0.8,
        1.0, 1.0, 1.0, 2.0, 1.4, 1.2,
    ];

    const CALM: [f32; POSE_LANES] = [
        0.68, 0.68, 0.68, 0.68, 0.68, 0.68, 0.55, 0.55, 0.55, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.6, 0.5, 0.5, 0.35, 0.75, 0.7, 0.5, 0.55, 0.8,
        1.0, 0.8, 0.6, 0.6, 1.0, 0.7, 1.0,
    ];

    fn to_array(self) -> [f32; POSE_LANES + 2] {
        [
            self.hip.x, self.hip.y, self.hip.z,
            self.chest.x, self.chest.y, self.chest.z,
            self.head.x, self.head.y, self.head.z,
            self.fl.x, self.fl.y, self.fl.z,
            self.fr.x, self.fr.y, self.fr.z,
            self.hl.x, self.hl.y, self.hl.z,
            self.hr.x, self.hr.y, self.hr.z,
            self.tail_base.x, self.tail_base.y, self.tail_base.z,
            self.head_yaw, self.head_pitch, self.head_roll, self.ear_back,
            self.tail_up, self.tail_curl, self.tail_side, self.tail_side_curl,
            self.roll_x, self.roll_y, self.lift, self.hip_r, self.chest_r,
            self.eye_open, self.mouth, self.tuck,
            self.squash, self.tail_wave,
        ]
    }

    fn from_array(a: [f32; POSE_LANES + 2]) -> Self {
        Self {
            hip: V3::new(a[0], a[1], a[2]),
            chest: V3::new(a[3], a[4], a[5]),
            head: V3::new(a[6], a[7], a[8]),
            fl: V3::new(a[9], a[10], a[11]),
            fr: V3::new(a[12], a[13], a[14]),
            hl: V3::new(a[15], a[16], a[17]),
            hr: V3::new(a[18], a[19], a[20]),
            tail_base: V3::new(a[21], a[22], a[23]),
            head_yaw: a[24],
            head_pitch: a[25],
            head_roll: a[26],
            ear_back: a[27],
            tail_up: a[28],
            tail_curl: a[29],
            tail_side: a[30],
            tail_side_curl: a[31],
            roll_x: a[32],
            roll_y: a[33],
            lift: a[34],
            hip_r: a[35],
            chest_r: a[36],
            eye_open: a[37],
            mouth: a[38],
            tuck: a[39],
            squash: a[40],
            tail_wave: a[41],
        }
    }

    pub fn spring_step(a: &mut Self, v: &mut Self, goal: Self, rate: f32, dt: f32) {
        let steps = ((dt * 240.0).ceil() as i32).max(1);
        let h = dt / (steps as f32);
        let mut x = a.to_array();
        let mut u = v.to_array();
        let g = goal.to_array();
        for i in 0..x.len() {
            let (spd, clm) = if i < POSE_LANES {
                (Self::SPEED[i], Self::CALM[i])
            } else if i == POSE_LANES {
                (0.9, 0.34)
            } else {
                (0.6, 1.0)
            };
            let w = rate * spd;
            let ww_h = w * w * h;
            let denom = 1.0 + 2.0 * clm * w * h;
            for _ in 0..steps {
                u[i] = (u[i] + ww_h * (g[i] - x[i])) / denom;
                x[i] += u[i] * h;
            }
        }
        *a = Self::from_array(x);
        *v = Self::from_array(u);
    }
}

pub struct Animator {
    pub act: Act,
    pub t: f32,
    pub time: f32,
    pub pose: Pose,
    motion: Pose,
    pub turn_rate: f32,
    pub push: f32,
    pub heading: f32,
    pub phase: f32,
    pub gait: f32,
    pub held: bool,
    pub roll_angle: f32,
    pub roll_speed: f32,
    blink_at: f32,
    twitch_at: f32,
    rng: Rng,
}

impl Default for Animator {
    fn default() -> Self {
        Self {
            act: Act::Idle,
            t: 0.0,
            time: 0.0,
            pose: Pose::rest(),
            motion: Pose::default(),
            turn_rate: 0.0,
            push: 0.0,
            heading: -2.3,
            phase: 0.0,
            gait: 1.3,
            held: false,
            roll_angle: 0.0,
            roll_speed: 5.0,
            blink_at: 2.0,
            twitch_at: 3.0,
            rng: Rng::new(0xCA7C_0450),
        }
    }
}

impl Animator {
    pub fn finished(&self) -> bool {
        self.act.duration().map_or(false, |d| self.t >= d)
    }

    pub fn play(&mut self, a: Act, restart: bool) {
        if a == self.act && !restart {
            return;
        }
        if (self.act == Act::Run && (a == Act::Idle || a == Act::Walk)) || self.act == Act::Roll {
            self.motion.squash -= 2.6;
        } else if self.act == Act::Run {
            self.motion.squash -= 1.6;
        } else if self.act == Act::Sit || self.act == Act::Sleep {
            self.motion.squash -= 1.4;
        } else if self.act == Act::Meow || self.act == Act::Purr {
            self.motion.squash += 1.8;
        } else if self.act == Act::BothPaws {
            self.motion.squash += 2.4;
        } else if self.act == Act::Stretch || self.act == Act::Wake {
            self.motion.squash += 1.0;
        }
        self.act = a;
        self.t = 0.0;
        if a == Act::Roll {
            self.roll_angle = 0.0;
        }
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.001, 0.05);
        self.time += dt;
        if self.held
            && matches!(self.act, Act::LeftPaw | Act::RightPaw | Act::BothPaws)
            && self.t > 0.16
        {
            self.t = 0.16;
        } else {
            self.t += dt;
        }
        if let Some(d) = self.act.duration() {
            if self.t > d {
                self.t = d;
            }
        }
        self.phase = frac(self.phase + self.gait * dt);
        if self.act == Act::Roll {
            self.roll_angle += self.roll_speed * dt;
        }
        if self.time > self.blink_at + 0.16 {
            self.blink_at = self.time + self.rng.range(1.8, 4.5);
        }
        if self.time > self.twitch_at + 0.25 {
            self.twitch_at = self.time + self.rng.range(2.5, 6.0);
        }

        let rate = match self.act {
            Act::LeftPaw | Act::RightPaw | Act::BothPaws => 46.0,
            Act::Walk | Act::Run | Act::Drag | Act::Roll => 34.0,
            Act::Sleep | Act::Sit | Act::Loading => 11.0,
            _ => 19.0,
        };
        if self.act != Act::Roll && self.pose.roll_y.abs() > PI {
            self.pose.roll_y = wrap_angle(self.pose.roll_y);
            self.motion.roll_y = 0.0;
        }
        let goal = self.target();
        Pose::spring_step(&mut self.pose, &mut self.motion, goal, rate, dt);
        if self.act == Act::Roll {
            self.pose.roll_y = goal.roll_y;
            self.motion.roll_y = 0.0;
        }
        self.pose.squash = clamp(self.pose.squash, -0.22, 0.20);
        self.pose.eye_open = clamp01(self.pose.eye_open);
        self.pose.mouth = self.pose.mouth.max(0.0);
        self.pose.tuck = clamp01(self.pose.tuck);
        self.pose.ear_back = clamp(self.pose.ear_back, -0.15, 1.0);
        if self.act != Act::Roll {
            self.pose.tail_up = self.pose.tail_up.max(-0.35);
            self.pose.tail_curl = self.pose.tail_curl.max(-0.12);
        }
    }

    pub fn eyes(&self) -> EyeMode {
        match self.act {
            Act::Sleep => if self.t > 0.8 { EyeMode::Closed } else { EyeMode::Open },
            Act::Purr | Act::Meow => EyeMode::Happy,
            Act::Fall => EyeMode::Dizzy,
            Act::Wake => if self.t < 0.55 { EyeMode::Closed } else { EyeMode::Open },
            Act::Stretch => if self.t > 0.35 && self.t < 0.95 { EyeMode::Closed } else { EyeMode::Open },
            _ => EyeMode::Open,
        }
    }

    pub fn spin(&self) -> f32 {
        match self.act {
            Act::Purr => smooth(self.t / 2.0) * 2.0 * PI,
            Act::Fall => smooth(self.t / 0.8) * 4.0 * PI,
            _ => 0.0,
        }
    }

    fn view_side(&self) -> f32 {
        if self.heading.cos() <= 0.0 { 1.0 } else { -1.0 }
    }

    fn foot(p: f32, amp: f32, lift: f32) -> V3 {
        let p = frac(p);
        if p < 0.55 {
            V3::new(amp * (1.0 - 2.0 * p / 0.55), 0.0, 0.0)
        } else {
            let q = (p - 0.55) / 0.45;
            V3::new(amp * (-1.0 + 2.0 * smooth(q)), 0.0, lift * (PI * q).sin())
        }
    }

    fn target(&self) -> Pose {
        let mut p = Pose::rest();
        let time = self.time;
        let breathe = (time * 2.4).sin();

        match self.act {
            Act::Idle | Act::Purr | Act::Meow | Act::LeftPaw | Act::RightPaw | Act::BothPaws => {
                p.head.z += breathe * 0.7;
                p.chest.z += breathe * 0.4;
                p.tail_up += (time * 1.7).sin() * 0.14;
                p.tail_curl += (time * 1.7 - 0.9).sin() * 0.10;
                p.tail_side = (time * 1.1).sin() * 0.30;
            }
            Act::Walk => self.walk(&mut p),
            Act::Run => self.run(&mut p),
            Act::Sit => self.sit(&mut p),
            Act::Loading => {
                self.sit(&mut p);
                p.head_roll = (time * 2.6).sin() * 0.2;
                p.head.y = -(time * 2.6).sin() * 2.5;
            }
            Act::Sleep => {
                if self.t < 0.45 {
                    self.sit(&mut p);
                } else {
                    self.loaf(&mut p);
                }
            }
            Act::Wake => {
                if self.t < 0.12 {
                    self.loaf(&mut p);
                } else if self.t < 0.65 {
                    self.bow(&mut p);
                }
            }
            Act::Stretch => {
                if self.t < 1.1 {
                    self.bow(&mut p);
                    p.tail_up += (time * 6.0).sin() * 0.1;
                }
            }
            Act::Yawn => {
                self.sit(&mut p);
                let k = smooth(self.t / 0.30) * (1.0 - smooth((self.t - 1.15) / 0.38));
                p.head_pitch = 0.36 * k;
                p.head.z += 2.6 * k;
                p.chest.z += 1.6 * k;
                p.mouth = k;
                p.eye_open = 1.0 - k;
                p.ear_back = 0.28 * k;
                p.squash = -0.06 * k;
            }
            Act::PlayBow => {
                self.bow(&mut p);
                let bounce = (time * 9.5).sin();
                p.hip.z += bounce * 1.4;
                p.tail_up = 1.35 + bounce * 0.18;
                p.tail_side = (time * 14.0).sin() * 0.72;
                p.tail_wave = 0.34;
                p.ear_back = 0.15;
            }
            Act::Howl => {
                self.sit(&mut p);
                let k = smooth(self.t / 0.22) * (1.0 - smooth((self.t - 1.25) / 0.36));
                p.head_pitch = 0.56 * k;
                p.head.z += 4.2 * k;
                p.head.x -= 2.0 * k;
                p.chest.z += 1.8 * k;
                p.mouth = 0.92 * k;
                p.eye_open = 1.0 - 0.85 * k;
                p.ear_back = 0.42 * k;
                p.tail_up = 0.45 + 0.20 * k;
                p.tail_side = (time * 5.0).sin() * 0.22;
            }
            Act::Drag => {
                self.walk(&mut p);
                let (hl, hr) = (p.hl, p.hr);
                self.bow(&mut p);
                p.hl = hl;
                p.hr = hr;
                p.hip = V3::new(-13.0, 0.0, 35.0);
                p.chest = V3::new(15.0, 0.0, 24.0);
                p.head = V3::new(25.0, 0.0, 41.0);
                p.fl = V3::new(32.0, 5.0, 7.0);
                p.fr = V3::new(32.0, -5.0, 7.0);
            }
            Act::Roll => {
                p.hip = V3::new(-6.0, 0.0, 21.0);
                p.chest = V3::new(6.0, 0.0, 23.0);
                p.head = V3::new(9.0, 0.0, 27.0);
                p.hip_r = 18.5;
                p.chest_r = 18.0;
                p.fl = V3::new(12.0, 5.0, 11.0);
                p.fr = V3::new(12.0, -5.0, 11.0);
                p.hl = V3::new(3.0, 7.0, 7.0);
                p.hr = V3::new(3.0, -7.0, 7.0);
                p.head_pitch = -0.7;
                p.ear_back = 0.8;
                p.tuck = 1.0;
                p.tail_base = V3::new(-13.0, 0.0, -4.0);
                p.tail_up = -1.2;
                p.tail_curl = 0.62;
                p.tail_wave = 0.0;
                p.roll_y = self.roll_angle;
            }
            Act::Fall => {
                p.tail_up = 0.45;
                if self.t < 0.7 {
                    self.run(&mut p);
                    p.head.z += 3.0;
                } else if self.t < 2.25 {
                    let k = (time * 8.0).sin() * 1.8;
                    p.roll_x = PI * 0.72;
                    p.lift = 7.0;
                    p.hip = V3::new(-18.0, 0.0, 22.0);
                    p.chest = V3::new(9.0, 0.0, 22.0);
                    p.head = V3::new(22.0, 0.0, 29.0);
                    p.head_pitch = -0.35;
                    p.head_yaw = 0.30 * self.view_side();
                    p.fl = V3::new(14.0 + k, 11.5, 4.0);
                    p.fr = V3::new(12.0 - k, -11.5, 4.0);
                    p.hl = V3::new(-20.0 - k, 11.5, 4.0);
                    p.hr = V3::new(-18.0 + k, -11.5, 4.0);
                    p.tail_up = 0.15;
                    p.tail_curl = 0.04;
                } else {
                    self.loaf(&mut p);
                }
            }
        }

        match self.act {
            Act::LeftPaw | Act::RightPaw | Act::BothPaws => {
                let both = self.act == Act::BothPaws;
                if self.t < 0.07 {
                    let up = V3::new(25.0, 0.0, 32.0);
                    p.squash = 0.07;
                    if both {
                        p.lift = 9.0;
                        p.fl = up + V3::new(4.0, 6.0, -6.0);
                        p.fr = up + V3::new(4.0, -6.0, -6.0);
                        p.chest.z += 6.0;
                        p.head += V3::new(0.0, 0.0, 5.0);
                    } else {
                        p.chest += V3::new(0.0, 0.0, 4.0);
                        p.head += V3::new(-2.0, 0.0, 4.0);
                        if self.act == Act::LeftPaw {
                            p.fl = up + V3::new(0.0, 7.0, 0.0);
                        } else {
                            p.fr = up + V3::new(0.0, -7.0, 0.0);
                        }
                    }
                } else if self.t < 0.30 {
                    p.chest = V3::new(16.0, 0.0, 26.0);
                    p.head = V3::new(28.0, 0.0, 45.0);
                    p.head_pitch = 0.05;
                    if both || self.act == Act::LeftPaw {
                        p.fl = V3::new(32.0, 4.0, 5.0);
                    }
                    if both || self.act == Act::RightPaw {
                        p.fr = V3::new(32.0, -4.0, 5.0);
                    }
                    p.tail_up = 1.5;
                    p.squash = if both { -0.12 } else { -0.07 };
                }
            }
            Act::Meow => {
                let k = smooth(self.t / 0.12) * (1.0 - smooth((self.t - 0.8) / 0.25));
                p.squash = 0.07 * k;
                p.head_pitch = 0.24 + 0.3 * k;
                p.head.z += 3.0 * k;
                p.mouth = k;
                p.ear_back = 0.35 * k;
            }
            Act::Purr => {
                p.head.y = (time * 40.0).sin() * 0.5;
                p.hip.y = -(time * 40.0).sin() * 0.5;
                p.head_pitch = 0.22;
                p.head_yaw = 0.18 * self.view_side();
                let f = self.phase;
                p.fl += Self::foot(f, 3.0, 4.0);
                p.hr += Self::foot(f, 3.0, 4.0);
                p.fr += Self::foot(f + 0.5, 3.0, 4.0);
                p.hl += Self::foot(f + 0.5, 3.0, 4.0);
            }
            _ => {}
        }

        let look = wrap_angle(-PI * 0.5 - self.heading);
        match self.act {
            Act::Sit | Act::Loading | Act::Sleep => {
                p.head_yaw = clamp(look, -0.5, 0.5);
                let s = self.view_side();
                p.tail_side *= s;
                p.tail_side_curl *= s;
            }
            Act::Idle => {
                p.head_yaw = clamp(look, -0.25, 0.25);
            }
            _ => {}
        }

        if matches!(self.act, Act::Idle | Act::Walk | Act::Run) {
            let lean = self.push * 6.0;
            let bend = clamp(self.turn_rate * 0.09, -1.0, 1.0);
            p.chest.x -= lean * 0.4;
            p.head.x -= lean;
            p.head.z -= lean.abs() * 0.3;
            p.hip.z -= (-lean).max(0.0) * 0.6;
            // Expressive ear inertia bouncing with stride and acceleration
            let ear_bob = if self.act == Act::Idle { 0.0 } else { (self.phase * 4.0 * PI).sin() * 0.12 };
            p.ear_back += self.push.max(0.0) * 0.55 + ear_bob + bend.abs() * 0.16;
            p.tail_up -= self.push * 0.12;
            p.tail_side -= bend * 0.8;
            p.tail_side_curl -= bend * 0.05;
            p.head_yaw += bend * 0.35;
            p.head_roll -= bend * 0.16;
            p.head.y += bend * 3.0;
            p.hip.y -= bend * 2.0;
        }

        if matches!(self.act, Act::Idle | Act::Sit | Act::Walk | Act::Loading) {
            if self.time > self.blink_at {
                p.eye_open = 0.0;
            }
            if self.time > self.twitch_at {
                p.ear_back += 0.3;
            }
        }
        p
    }

    fn walk(&self, p: &mut Pose) {
        let a = 9.0;
        let w = self.phase * 2.0 * PI;
        p.fl += Self::foot(self.phase, a, 6.5);
        p.hr += Self::foot(self.phase + 0.08, a, 6.0);
        p.fr += Self::foot(self.phase + 0.50, a, 6.5);
        p.hl += Self::foot(self.phase + 0.58, a, 6.0);
        let bob = (w * 2.0).sin() * 1.6;
        p.hip.z += bob;
        p.chest.z -= bob * 0.5;
        p.head.z -= bob * 0.5;
        p.hip.y = w.sin() * 1.8;
        p.chest.y = -w.sin() * 1.5;
        p.tail_up = 0.52 + (w * 2.0).sin() * 0.10;
        p.tail_side = w.sin() * 0.36;
        p.tail_curl = 0.08;
        p.tail_wave = 0.16;
        p.squash = (w * 2.0 + 0.5).sin() * 0.025;
        p.head_roll = w.sin() * 0.06;
    }

    fn run(&self, p: &mut Pose) {
        let w = self.phase * 2.0 * PI;
        let (s, c) = (w.sin(), w.cos());
        p.hip = V3::new(-20.0 - s * 3.0, 0.0, 19.5 + c * 3.0);
        p.chest = V3::new(9.0 + s * 3.0, 0.0, 20.5 - c * 2.2);
        p.head = V3::new(21.5 + s * 2.0, 0.0, 27.0 - c * 1.8);
        p.lift = s.max(0.0) * 6.0;
        p.fl = V3::new(15.0 + s * 14.0, 10.5, 4.5 + c.max(0.0) * 6.5);
        p.fr = V3::new(15.0 + (w - 0.5).sin() * 14.0, -10.5, 4.5 + (w - 0.5).cos().max(0.0) * 6.5);
        p.hl = V3::new(-19.5 - s * 14.0, 10.5, 4.5 + (-c).max(0.0) * 5.5);
        p.hr = V3::new(-19.5 - (w - 0.4).sin() * 14.0, -10.5, 4.5 + (-(w - 0.4).cos()).max(0.0) * 5.5);
        p.squash = s * 0.045;
        p.tail_up = 0.45 + c * 0.16;
        p.tail_curl = 0.05 + s * 0.04;
        p.tail_wave = 0.18;
        p.ear_back = 0.25;
    }

    fn sit(&self, p: &mut Pose) {
        let b = (self.time * 2.1).sin();
        p.hip = V3::new(-14.0, 0.0, 16.0);
        p.chest = V3::new(5.0, 0.0, 22.0 + b * 0.5);
        p.head = V3::new(15.0, 0.0, 32.0 + b * 0.7);
        p.hip_r = 18.8 + b * 0.2;
        p.chest_r = 18.0;
        p.fl = V3::new(14.0, 10.5, 4.5);
        p.fr = V3::new(14.0, -10.5, 4.5);
        p.hl = V3::new(-6.0, 12.0, 4.5);
        p.hr = V3::new(-6.0, -12.0, 4.5);
        p.tail_base = V3::new(-14.0, 0.0, -4.0);
        p.tail_up = 0.20;
        p.tail_curl = 0.08;
        p.tail_side = 0.68 + (self.time * 0.9).sin() * 0.14;
        p.tail_wave = 0.0;
    }

    fn loaf(&self, p: &mut Pose) {
        let b = (self.time * 1.6).sin();
        // Cozy flat plush sprawl: head rests smoothly on front paws!
        p.hip = V3::new(-19.0, 0.0, 14.5 + b * 0.5);
        p.chest = V3::new(7.0, 0.0, 15.0 + b * 0.3);
        p.head = V3::new(19.5, 1.0, 20.5 + b * 0.4);
        p.hip_r = 18.0 + b * 0.3;
        p.chest_r = 18.0;
        p.fl = V3::new(18.0, 12.0, 4.0);
        p.fr = V3::new(18.0, -12.0, 4.0);
        p.hl = V3::new(-17.0, 12.0, 4.0);
        p.hr = V3::new(-17.0, -12.0, 4.0);
        p.head_pitch = 0.02;
        p.head_roll = 0.08;
        p.tail_base = V3::new(-14.0, 0.0, -2.5);
        p.tail_up = 0.22;
        p.tail_curl = 0.04;
        p.tail_side = 0.65;
        p.tail_side_curl = 0.22;
        p.tail_wave = 0.0;
    }

    fn bow(&self, p: &mut Pose) {
        p.hip = V3::new(-14.0, 0.0, 37.0);
        p.chest = V3::new(15.0, 0.0, 19.0);
        p.head = V3::new(24.0, 0.0, 34.0);
        p.head_pitch = 0.2;
        p.fl = V3::new(35.0, 6.0, 5.0);
        p.fr = V3::new(35.0, -6.0, 5.0);
        p.tail_up = 1.2;
        p.tail_curl = 0.1;
    }
}
