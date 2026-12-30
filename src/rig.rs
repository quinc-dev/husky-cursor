use crate::math::{V2, V3, V4};
use crate::pose::{EyeMode, Pose};
use crate::style::{hex_to_v4, Accessory, Animal, Style};
use std::f32::consts::PI;

pub const CANVAS_W: f32 = 240.0;
pub const CANVAS_H: f32 = 230.0;
pub const ORIGIN_X: f32 = 120.0;
pub const ORIGIN_Y: f32 = 58.0;
const CAM_S: f32 = 0.42;
const CAM_C: f32 = 0.9075;

pub const MAX_PRIMS: usize = 100;

#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Prim {
    pub a: V4,
    pub b: V4,
    pub sh: V4,
    pub up: V4,
    pub info: V4,
}

#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Uniforms {
    pub view: V4,
    pub head_c: V4,
    pub head_f: V4,
    pub head_l: V4,
    pub head_u: V4,
    pub fur: V4,
    pub fur2: V4,
    pub eye: V4,
    pub pupil: V4,
    pub outline: V4,
    pub line: V4,
    pub inner: V4,
    pub acc: V4,
    pub p1: V4,
    pub p2: V4,
    pub p3: V4,
    /// x: state FX id (0 none, 1 sleep Zzz, 2 dizzy stars, 3 purr hearts, 4 tap ring), y: fx time, z: heterochromia, w: halo alpha
    pub fx: V4,
}

#[derive(Clone, Copy, Debug)]
#[repr(u8)]
enum Part {
    Body = 0,
    Neck = 1,
    Head = 2,
    Foreleg = 3,
    Forelow = 4,
    Hindleg = 5,
    Hindlow = 6,
    Paw = 7,
    Ear = 8,
    Tail = 9,
    Acc = 10,
    White = 11,
    Muzzle = 12,
}

pub struct RigFrame {
    pub prims: Vec<Prim>,
    pub u: Uniforms,
}

pub struct Rig<'a> {
    pose: &'a Pose,
    ch: f32,
    sh: f32,
    cx: f32,
    sx: f32,
    cy: f32,
    sy: f32,
    rolling: bool,
    f: V3,
    l: V3,
    u: V3,
    hs: f32,
    prims: Vec<Prim>,
}

impl<'a> Rig<'a> {
    pub fn project_ground(x: f32, y: f32) -> V2 {
        V2::new(x, y * CAM_S)
    }

    pub fn build(
        pose: &'a Pose,
        style: &Style,
        heading: f32,
        eyes: EyeMode,
        spinner: f32,
        time: f32,
        shadow: f32,
        fx_kind: u8,
        fx_time: f32,
    ) -> RigFrame {
        let mut r = Self {
            pose,
            ch: heading.cos(),
            sh: heading.sin(),
            cx: pose.roll_x.cos(),
            sx: pose.roll_x.sin(),
            cy: pose.roll_y.cos(),
            sy: pose.roll_y.sin(),
            rolling: pose.roll_x.abs() > 0.01 || pose.roll_y.abs() > 0.01,
            f: V3::default(),
            l: V3::default(),
            u: V3::default(),
            hs: 1.0,
            prims: Vec::with_capacity(80),
        };
        let uniforms = r.run(style, eyes, spinner, time, shadow, fx_kind, fx_time);
        RigFrame {
            prims: r.prims,
            u: uniforms,
        }
    }

    fn rot(&self, v: V3) -> V3 {
        if !self.rolling {
            return v;
        }
        let a = V3::new(
            v.x * self.cy + v.z * self.sy,
            v.y,
            -v.x * self.sy + v.z * self.cy,
        );
        V3::new(
            a.x,
            a.y * self.cx - a.z * self.sx,
            a.y * self.sx + a.z * self.cx,
        )
    }

    fn world(&self, mut q: V3) -> V3 {
        const PIVOT: f32 = 23.0;
        q.z -= PIVOT;
        q = self.rot(q);
        q.z += PIVOT;
        q.x *= 1.0 - self.pose.squash * 0.5;
        q.y *= 1.0 - self.pose.squash * 0.5;
        q.z = q.z * (1.0 + self.pose.squash) + self.pose.lift;
        V3::new(
            q.x * self.ch - q.y * self.sh,
            q.x * self.sh + q.y * self.ch,
            q.z,
        )
    }

    fn view_dir(&self, d: V3) -> V3 {
        let q = self.rot(d);
        let w = V3::new(
            q.x * self.ch - q.y * self.sh,
            q.x * self.sh + q.y * self.ch,
            q.z,
        );
        V3::new(
            w.x,
            w.y * CAM_S + w.z * CAM_C,
            -w.y * CAM_C + w.z * CAM_S,
        )
    }

    fn proj(w: V3) -> V3 {
        V3::new(
            w.x + ORIGIN_X,
            w.y * CAM_S + w.z * CAM_C + ORIGIN_Y,
            -w.y * CAM_C + w.z * CAM_S,
        )
    }

    fn ground(w: V3) -> V2 {
        V2::new(
            w.x + w.z * 0.24 + ORIGIN_X,
            (w.y - w.z * 0.02) * CAM_S + ORIGIN_Y - 1.0,
        )
    }

    fn h(&self, f: f32, l: f32, u: f32) -> V3 {
        self.pose.head + (self.f * f + self.l * l + self.u * u) * self.hs
    }

    fn add(
        &mut self,
        a: V3,
        ra: f32,
        b: V3,
        rb: f32,
        part: Part,
        k: f32,
        up: Option<V3>,
        t0: f32,
        t1: f32,
        side: f32,
    ) {
        if self.prims.len() >= MAX_PRIMS {
            return;
        }
        let wa = self.world(a);
        let wb = self.world(b);
        let ga = Self::ground(wa);
        let gb = Self::ground(wb);
        let pa = Self::proj(wa);
        let pb = Self::proj(wb);
        self.prims.push(Prim {
            a: V4::from_v3(pa, ra),
            b: V4::from_v3(pb, rb),
            sh: V4::new(ga.x, ga.y, gb.x, gb.y),
            up: V4::from_v3(self.view_dir(up.unwrap_or(V3::new(0.0, 0.0, 1.0))), k),
            info: V4::new(part as u8 as f32, t0, t1, side),
        });
    }

    fn leg(&mut self, root: V3, paw: V3, front: bool) {
        // Chunky plush stubby legs & big soft round white paws!
        let knee = V3::mix(root, paw, 0.50) + V3::new(if front { 1.0 } else { 2.0 }, 0.0, 0.0);
        let foot = paw + V3::new(6.2, 0.0, -0.5);
        self.add(
            root,
            if front { 10.2 } else { 11.2 },
            knee,
            9.2,
            if front { Part::Foreleg } else { Part::Hindleg },
            6.5,
            None,
            0.0,
            0.5,
            0.0,
        );
        self.add(
            knee,
            9.2,
            paw,
            8.8,
            if front { Part::Forelow } else { Part::Hindlow },
            5.0,
            None,
            0.5,
            1.0,
            0.0,
        );
        self.add(paw, 9.2, foot, 8.6, Part::Paw, 3.0, None, 0.0, 1.0, 0.0);
    }

    fn run(
        &mut self,
        s: &Style,
        eyes: EyeMode,
        spinner: f32,
        time: f32,
        shadow: f32,
        fx_kind: u8,
        fx_time: f32,
    ) -> Uniforms {
        let p = self.pose;
        let axis = (p.chest - p.hip).unit();
        let dorsal = (V3::new(-axis.z, 0.0, axis.x) + V3::new(0.0, 0.0, 0.001)).unit();
        let hr = p.hip_r * s.chub;
        let cr = p.chest_r * s.chub;
        self.add(p.hip, hr, p.chest, cr, Part::Body, 0.0, Some(dorsal), 0.0, 1.0, 0.0);

        let (cyaw, syaw) = (p.head_yaw.cos(), p.head_yaw.sin());
        let (cp, sp) = (p.head_pitch.cos(), p.head_pitch.sin());
        let (cr2, sr) = (p.head_roll.cos(), p.head_roll.sin());
        self.f = V3::new(cyaw * cp, syaw * cp, sp);
        let l0 = V3::new(-syaw, cyaw, 0.0);
        let u0 = V3::cross(self.f, l0);
        self.l = l0 * cr2 + u0 * sr;
        self.u = u0 * cr2 - l0 * sr;
        self.hs = s.head * 1.1;
        let hs = self.hs;

        let neck_end = V3::mix(p.chest, p.head, 0.72);
        // Thick seamless shoulder-to-head blend so the Husky reads as ONE plump plush toy (zero pasted-on head!)
        self.add(p.chest, cr * 0.98, neck_end, 16.2 * hs, Part::Neck, 16.0, Some(dorsal), 0.0, 1.0, 0.0);
        let rad = 19.0 * hs;
        self.add(self.h(-1.5, 0.0, 1.5), 18.4 * hs, self.h(2.5, 0.0, -2.5), 16.8 * hs, Part::Head, 14.0, Some(self.u), 0.0, 1.0, 0.0);

        match s.animal {
            Animal::Fox => {
                self.add(self.h(8.0, 0.0, -6.0), 10.0 * hs, self.h(23.0, 0.0, -7.0), 3.2 * hs, Part::Muzzle, 5.0, Some(self.u), 0.0, 1.0, 0.0);
            }
            Animal::Dog => {
                self.add(self.h(8.0, 0.0, -6.0), 10.0 * hs, self.h(19.0, 0.0, -7.0), 7.0 * hs, Part::Muzzle, 5.0, Some(self.u), 0.0, 1.0, 0.0);
            }
            Animal::Husky => {
                // Compact, round plush Husky snout (zero elongated beak distortion in side view!)
                self.add(self.h(4.5, 0.0, -5.0), 12.2 * hs, self.h(14.0, 0.0, -6.0), 9.6 * hs, Part::Muzzle, 7.0, Some(self.u), 0.0, 1.0, 0.0);
            }
            Animal::Bear => {
                self.add(self.h(8.0, 0.0, -6.0), 9.0 * hs, self.h(15.0, 0.0, -6.0), 7.0 * hs, Part::Muzzle, 3.0, Some(self.u), 0.0, 1.0, 0.0);
            }
            _ => {}
        }

        // Ears
        let e = s.ears;
        let back = p.ear_back;
        for side in [1.0f32, -1.0f32] {
            if s.animal == Animal::Bunny {
                let flop = 0.12 + back * 0.7;
                let mid = self.h(-3.0 - 18.0 * flop, side * 9.0, 12.0 + 22.0 * e);
                let tip = self.h(-4.0 - 46.0 * flop, side * (11.0 + 6.0 * flop), 10.0 + 46.0 * e * (1.0 - flop * 0.5));
                self.add(self.h(-1.0, side * 7.0, 11.0), 6.0, mid, 7.2, Part::Ear, 5.0, Some(self.f), 0.0, 0.5, side);
                self.add(mid, 7.2, tip, 3.6, Part::Ear, 3.0, Some(self.f), 0.5, 1.0, side);
            } else if s.animal == Animal::Bear {
                self.add(self.h(-2.0, side * 12.0, 12.0), 7.0 * e, self.h(-3.0 - 4.0 * back, side * 14.0, 17.0), 7.0 * e, Part::Ear, 2.0, Some(self.f), 0.0, 1.0, side);
            } else if s.animal == Animal::Dog {
                let mid = self.h(-3.0 - 6.0 * back, side * 20.0, 6.0);
                self.add(self.h(-2.0, side * 13.0, 12.0), 6.0, mid, 7.5 * e, Part::Ear, 3.0, Some(self.f), 0.0, 0.5, side);
                self.add(mid, 7.5 * e, self.h(-2.0 - 12.0 * back, side * 21.0, 6.0 - 15.0 * e), 6.0 * e, Part::Ear, 2.0, Some(self.f), 0.5, 1.0, side);
            } else if s.animal == Animal::Husky {
                // Soft rounded plush Husky ears (wider base, gently rounded tips, placed slightly outward)
                let tall = (19.0 - 5.0 * back) * e * (1.0 - p.tuck * 0.40);
                let mid = self.h(-2.0 - 3.0 * back, side * (12.8 + 2.0 * back), 10.5 + tall * 0.55);
                let tip = self.h(-2.8 - 8.0 * back, side * (15.5 + 4.0 * back), 10.5 + tall);
                self.add(self.h(-1.5, side * 10.5, 8.5), 10.8, mid, 8.6, Part::Ear, 5.5, Some(self.f), 0.0, 0.5, side);
                self.add(mid, 8.6, tip, 4.8 + p.tuck * 1.5, Part::Ear, 4.0, Some(self.f), 0.5, 1.0, side);
            } else {
                let tall = (24.0 - 6.0 * back) * e * (1.0 - p.tuck * 0.55);
                let mid = self.h(-2.5 - 4.0 * back, side * (11.0 + 2.0 * back), 9.0 + tall * 0.5);
                let tip = self.h(-4.0 - 11.0 * back, side * (13.0 + 6.0 * back), 9.0 + tall);
                self.add(self.h(-2.0, side * 9.0, 7.0), 10.5, mid, 6.9, Part::Ear, 6.0, Some(self.f), 0.0, 0.5, side);
                self.add(mid, 6.9, tip, 1.5 + p.tuck * 3.0, Part::Ear, 5.0, Some(self.f), 0.5, 1.0, side);
            }
        }

        // Legs (wide chubby stance)
        self.leg(p.chest + V3::new(0.0, 10.0, -4.0), p.fl, true);
        self.leg(p.chest + V3::new(0.0, -10.0, -4.0), p.fr, true);
        self.leg(p.hip + V3::new(-1.0, 10.0, -4.0), p.hl, false);
        self.leg(p.hip + V3::new(-1.0, -10.0, -4.0), p.hr, false);

        // Tail (swept plush tapered tail extending out back)
        if s.animal == Animal::Bunny || s.animal == Animal::Bear {
            let n = p.hip + V3::new(-hr * 0.95, 0.0, 4.0);
            let part = if s.animal == Animal::Bunny { Part::White } else { Part::Tail };
            self.add(n, 7.0 * s.tail, n + V3::new(-1.0, 0.0, 1.0), 7.0 * s.tail, part, 1.0, None, 0.0, 1.0, 0.0);
        } else {
            let mut tp = p.hip + p.tail_base;
            let mut el = p.tail_up;
            let mut sd = p.tail_side;
            let n = 14usize;
            let seg = 48.0 * s.tail * (1.0 - p.tuck * 0.45) / (n as f32);
            let rad_at = |t: f32| {
                if s.animal == Animal::Husky {
                    // Plump soft plush tail tapering gently to a rounded tip
                    (7.8 - 4.4 * t) * (0.9 + 0.15 * (PI * t).sin())
                } else {
                    5.4 - 2.2 * t
                        + (s.fluff - 1.0) * 4.4 * (PI * (0.12 + t * 0.86).min(1.0)).sin()
                        + if t == 0.0 { 0.8 } else { 0.0 }
                }
            };
            for i in 0..n {
                let mut q = tp + V3::new(-el.cos() * sd.cos(), el.cos() * sd.sin(), el.sin()) * seg;
                if !self.rolling {
                    q.z = q.z.max(5.5);
                }
                let t0 = i as f32 / n as f32;
                let t1 = (i + 1) as f32 / n as f32;
                self.add(tp, rad_at(t0), q, rad_at(t1), Part::Tail, if i == 0 { 7.0 } else { 1.5 }, Some(V3::new(-1.0, 0.0, 0.0)), t0, t1, 0.0);
                tp = q;
                let w = i as f32 / (n - 1) as f32;
                let share = 5.5 / n as f32 * (0.55 + 0.9 * w);
                el += p.tail_curl * share;
                sd += (p.tail_side_curl + p.tail_wave * (time * 3.0 - w * 3.2).sin()) * share;
            }
        }

        // Accessories (For Husky, Accessory::Collar is drawn as the iconic soft black plush shirt inside cat.hlsl!)
        if s.animal != Animal::Husky && matches!(s.accessory, Accessory::Collar | Accessory::Bow) {
            let n = V3::mix(p.chest, p.head, 0.42);
            let f = (p.head - p.chest).unit();
            let fw = (V3::new(f.z, 0.0, -f.x) + V3::new(0.001, 0.0, 0.0)).unit();
            let rad_c = 12.8 * s.chub.max(hs);
            let mut prev = n + fw * (rad_c * 0.9);
            for i in 1..=10 {
                let a = i as f32 / 10.0 * 2.0 * PI;
                let q = n + (fw * (a.cos() * 0.9) + V3::new(0.0, 1.0, 0.0) * a.sin()) * rad_c;
                self.add(prev, 2.8, q, 2.8, Part::Acc, 0.0, None, 0.0, 1.0, 0.0);
                prev = q;
            }
            let c = n + fw * (rad_c + 2.5) - f;
            if s.accessory == Accessory::Collar {
                // Shiny tag
                self.add(c - f * 2.5, 4.0, c - f * 3.0, 4.0, Part::White, 0.0, None, 0.0, 1.0, 0.0);
            } else {
                for y in [1.0f32, -1.0f32] {
                    self.add(c + V3::new(0.0, y, 0.0), 1.6, c + V3::new(0.0, y * 8.5, 0.0) + f * 0.5, 5.0, Part::Acc, 0.0, None, 0.0, 1.0, 0.0);
                }
                self.add(c + fw * 2.0, 2.6, c + fw * 2.0, 2.5, Part::White, 0.0, None, 0.0, 1.0, 0.0);
            }
        } else if s.accessory == Accessory::Santa {
            let tilt = (time * 2.0).sin() * 2.0;
            let mut prev = self.h(1.0, 12.5, 14.5);
            for i in 1..=10 {
                let a = i as f32 / 10.0 * 2.0 * PI;
                let q = self.h(1.0 - 10.0 * a.sin(), 12.5 * a.cos(), 14.5);
                self.add(prev, 3.6, q, 3.6, Part::White, 0.0, None, 0.0, 1.0, 0.0);
                prev = q;
            }
            self.add(self.h(0.0, 0.0, 17.0), 11.5, self.h(-5.0, 4.0, 33.0), 5.5, Part::Acc, 0.0, None, 0.0, 1.0, 0.0);
            self.add(self.h(-5.0, 4.0, 33.0), 5.5, self.h(-12.0, 14.0 + tilt, 34.0), 2.6, Part::Acc, 1.0, None, 0.0, 1.0, 0.0);
            self.add(self.h(-13.0, 18.0 + tilt, 30.0), 4.8, self.h(-13.0, 18.0 + tilt, 30.1), 4.8, Part::White, 0.0, None, 0.0, 1.0, 0.0);
        }

        let hc = Self::proj(self.world(self.h(1.2, 0.0, 0.0)));
        let fur = hex_to_v4(&s.fur);
        let lum = fur.x * 0.3 + fur.y * 0.59 + fur.z * 0.11;
        let line_ch = |x: f32| if lum < 0.25 { x + (1.0 - x) * 0.24 } else { x * 0.72 };

        Uniforms {
            view: V4::new(1.0, 0.0, self.prims.len() as f32, time),
            head_c: V4::from_v3(hc, rad),
            head_f: V4::from_v3(self.view_dir(self.f), 0.0),
            head_l: V4::from_v3(self.view_dir(self.l), 0.0),
            head_u: V4::from_v3(self.view_dir(self.u), 0.0),
            fur,
            fur2: hex_to_v4(&s.fur2),
            eye: hex_to_v4(&s.eye),
            pupil: hex_to_v4(&s.pupil),
            outline: hex_to_v4(&s.outline),
            line: V4::new(line_ch(fur.x), line_ch(fur.y), line_ch(fur.z), 1.0),
            inner: hex_to_v4(&s.inner),
            acc: hex_to_v4(&s.accessory_color),
            // Thin, crisp ink outline (~1.4px at default 0.42 instead of glaring 3.4px white sticker!)
            p1: V4::new(s.pattern as u8 as f32, 3.2 * s.outline_width, eyes as u8 as f32, p.eye_open),
            p2: V4::new(p.mouth, spinner, if s.nose { 1.0 } else { 0.0 }, s.eye_size),
            p3: V4::new(0.20 * shadow, s.pupil_size, s.animal as u8 as f32, if s.accessory == Accessory::Collar { 1.0 } else { 0.0 }),
            fx: V4::new(fx_kind as f32, fx_time, if s.heterochromia { 1.0 } else { 0.0 }, 0.0),
        }
    }
}
