//! Equipment overlays on the local-heavy underlay. This module has no other-actor input.
use super::*;
use rokugan_sim::fighter::Move;

pub(super) fn variant(f: &Fighter) -> Option<&Move> {
    let m = f.move_.as_ref()?;
    (!f.hidden
        && !f.disarmed
        && f.state == State::Attack
        && m.normal
        && !m.kick
        && matches!(m.name, "crHeavy" | "jHeavy"))
    .then_some(m)
}

pub(super) fn ease(k: f64, a: f64, b: f64) -> f32 {
    smooth((k - a) / (b - a).max(f64::EPSILON)) as f32
}

// Operate on the controller's returned copy: the next tick and hitstop never
// consume last frame's equipment overlay as a new animation underlay.
pub(super) struct Pose<'a> {
    pub(super) asset: &'a FighterAsset,
    pub(super) frame: &'a mut PoseFrame,
}
impl Pose<'_> {
    pub(super) fn index(&self, name: &str) -> usize {
        self.asset
            .rig
            .bone_index(name)
            .expect("stock equipment rig")
    }
    pub(super) fn world(&self, i: usize) -> Mat4 {
        self.parent(i) * self.frame.bones[i].to_mat4()
    }
    fn parent(&self, i: usize) -> Mat4 {
        let b = &self.asset.rig.bones[i];
        b.parent.map_or_else(|| b.root_base, |p| self.world(p))
    }
    pub(super) fn pos(&self, i: usize) -> Vec3 {
        self.world(i).w_axis.truncate()
    }
    pub(super) fn rot(&self, i: usize) -> Quat {
        rotation(self.world(i))
    }
    pub(super) fn set_rot(&mut self, i: usize, q: Quat) {
        self.frame.bones[i].rotation = (rotation(self.parent(i)).inverse() * q).normalize();
    }
    pub(super) fn aim(&mut self, i: usize, child: usize, goal: Vec3) {
        let p = self.pos(i);
        if let (Some(a), Some(b)) = (
            (self.pos(child) - p).try_normalize(),
            (goal - p).try_normalize(),
        ) {
            self.set_rot(i, Quat::from_rotation_arc(a, b) * self.rot(i));
        }
    }
    pub(super) fn finish(&mut self) {
        for i in 0..self.frame.bones.len() {
            self.frame.skinning[i] = self.world(i) * self.asset.rig.bones[i].inverse_bind;
        }
    }
    pub(super) fn model_floor(&self, f: &Fighter) -> f32 {
        // The root already carries animation seating; remove it, not world zero.
        f.y as f32 - self.frame.root.position.y
    }
    fn bind_ray(&self, i: usize) -> Vec3 {
        self.asset.rig.bones[i].local.translation
    }
}

pub(super) fn rotation(m: Mat4) -> Quat {
    m.to_scale_rotation_translation().1
}
fn reject(v: Vec3, axis: Vec3) -> Vec3 {
    v - axis * v.dot(axis)
}
fn perpendicular(v: Vec3, axis: Vec3) -> Vec3 {
    reject(v, axis)
        .try_normalize()
        .unwrap_or_else(|| axis.any_orthonormal_vector())
}
pub(super) fn basis(x: Vec3, guide: Vec3) -> Quat {
    let y = perpendicular(guide, x);
    Quat::from_mat3(&glam::Mat3::from_cols(x, y, x.cross(y)))
}

pub(super) fn triangle(a: f32, b: f32, distance: f32, margin: f32) -> (f32, f32, f32) {
    let reach = distance.clamp((a - b).abs() + margin, a + b - margin);
    let along = (a * a + reach * reach - b * b) / (2. * reach);
    (reach, along, (a * a - along * along).max(0.).sqrt())
}

#[derive(Clone, Copy)]
pub(super) struct Arm {
    pub(super) upper: usize,
    pub(super) fore: usize,
    pub(super) hand: usize,
    left: bool,
}
impl Arm {
    pub(super) fn new(p: &Pose<'_>, left: bool) -> Self {
        let [upper, fore, hand] = if left {
            ["LeftArm", "LeftForeArm", "LeftHand"]
        } else {
            ["RightArm", "RightForeArm", "RightHand"]
        }
        .map(|n| p.index(n));
        Self {
            upper,
            fore,
            hand,
            left,
        }
    }
    fn digit(self, p: &Pose<'_>, name: &str) -> usize {
        p.index(&format!(
            "{}Hand{name}",
            if self.left { "Left" } else { "Right" }
        ))
    }
    fn long(self, p: &Pose<'_>) -> Vec3 {
        p.bind_ray(self.digit(p, "Middle1")).normalize()
    }
    fn close(self, p: &Pose<'_>) -> (Vec3, Vec3) {
        let long = self.long(p);
        let across = perpendicular(
            p.bind_ray(self.digit(p, "Index1")) - p.bind_ray(self.digit(p, "Pinky1")),
            long,
        );
        let close = across.cross(long);
        (across, close * close.z.signum())
    }
    pub(super) fn lengths(self, p: &Pose<'_>) -> (f32, f32) {
        (
            p.frame.bones[self.fore].translation.length(),
            p.frame.bones[self.hand].translation.length(),
        )
    }
    fn max(self, p: &Pose<'_>, room: f32) -> f32 {
        let (a, b) = self.lengths(p);
        a + b - room
    }
    pub(super) fn solve(self, p: &mut Pose<'_>, target: Vec3, bend: Vec3, margin: f32) {
        let shoulder = p.pos(self.upper);
        let ray = target - shoulder;
        let axis = ray.normalize_or(Vec3::Z);
        let (a, b) = self.lengths(p);
        let (reach, along, height) = triangle(a, b, ray.length(), margin);
        let elbow = shoulder + axis * along + perpendicular(bend, axis) * height;
        p.aim(self.upper, self.fore, elbow);
        p.aim(self.fore, self.hand, shoulder + axis * reach);
    }
    fn grip(
        self,
        p: &mut Pose<'_>,
        center: Vec3,
        station: Vec3,
        q: Quat,
        weight: f32,
        swivel: f32,
    ) {
        if weight <= 0. {
            return;
        }
        let source = p.rot(self.hand);
        let hand = source.slerp(q, ease(weight.into(), 0., 0.76));
        let mut goal = (p.pos(self.hand) + source * center).lerp(station, weight) - hand * center;
        if weight < 1. {
            let (_, close) = self.close(p);
            goal -= q * close * (0.085 * (std::f32::consts::PI * weight).sin());
        }
        let shoulder = p.pos(self.upper);
        let axis = (goal - shoulder).normalize_or(Vec3::Z);
        let (_, length) = self.lengths(p);
        let bent = (goal - hand * self.long(p) * length).lerp(p.pos(self.fore), 1. - weight);
        let bend = Quat::from_axis_angle(axis, swivel * weight) * (bent - shoulder);
        self.solve(p, goal, bend, 0.001);
        let lower = (p.pos(self.hand) - p.pos(self.fore)).normalize_or(axis);
        // Share axial palm orientation with the forearm; don’t write a second
        // twist into the hand to compensate for an unrelated sampled roll.
        let fore = Quat::from_rotation_arc(hand * self.long(p), lower)
            * hand
            * Quat::from_rotation_arc(p.bind_ray(self.hand).normalize(), self.long(p));
        p.set_rot(self.fore, p.rot(self.fore).slerp(fore, weight));
        p.set_rot(self.hand, hand);
    }
    fn wrap(
        self,
        p: &mut Pose<'_>,
        rows: [[f32; 4]; 5],
        splay: [Vec3; 5],
        weight: f32,
        fixed: bool,
    ) {
        let (across, close) = self.close(p);
        for (d, name) in ["Thumb", "Index", "Middle", "Ring", "Pinky"]
            .into_iter()
            .enumerate()
        {
            let toward = if d == 0 {
                (close * 0.55 - across * 0.85).normalize()
            } else {
                close
            };
            for j in 0..3 {
                let i = self.digit(p, &format!("{name}{}", j + 1));
                let Some(child) = p.asset.rig.bone_index(&format!(
                    "{}Hand{name}{}",
                    if self.left { "Left" } else { "Right" },
                    j + 2
                )) else {
                    continue;
                };
                let hinge = p.bind_ray(child).cross(toward).normalize_or(Vec3::X);
                let mut q = Quat::from_axis_angle(hinge, rows[d][j]);
                if j == 0 {
                    q = Quat::from_scaled_axis(splay[d] + close * rows[d][3]) * q;
                }
                let source = if fixed {
                    p.asset.rig.bones[i].local.rotation
                } else {
                    p.frame.bones[i].rotation
                };
                p.frame.bones[i].rotation = source.slerp(q, weight);
            }
        }
    }
}

pub(super) const BO_RIGHT: Vec3 = Vec3::new(-0.027117, -0.092249, 0.022275);
pub(super) const BO_LEFT: Vec3 = Vec3::new(0.032326, -0.108586, 0.016907);
const BO_SHAFT: [Vec3; 2] = [
    Vec3::new(-0.981359, 0.158894, 0.108110),
    Vec3::new(-0.716469, -0.592288, -0.368600),
];

// haruki-bo.js: two opposing fitted wrist frames around the actual +Y bo.
pub(super) fn bo(f: &Fighter, m: &Move, scale: f32, p: &mut Pose<'_>) {
    const GUARD: [f32; 9] = [
        -0.103, -0.251, 0.320, 0.60, 1.253, -2.981, -0.657, 1.811, 1.145,
    ];
    const LOAD: [f32; 9] = [
        -0.185, -0.180, 0.275, 0.60, 1.550, -3.155, -0.786, 1.443, 1.021,
    ];
    const DRIVE: [f32; 9] = [
        -0.130, -0.310, 0.320, 0.60, 0.586, -3.157, -0.770, 1.991, 1.039,
    ];
    let k = f.mf;
    let first = m.startup + 1.;
    let peak = first * 0.36;
    let wind = ease(k, 0., peak) * (1. - ease(k, peak, first));
    let hit = ease(k, peak, first) * (1. - ease(k, m.startup + m.active, m.total - 1.));
    let [x, y, z, dx, dy, r_roll, r_swivel, l_roll, l_swivel] = std::array::from_fn(|i| {
        GUARD[i] + wind * (LOAD[i] - GUARD[i]) + hit * (DRIVE[i] - GUARD[i])
    });
    let axis = Vec3::new(dx, dy, 1.).normalize();
    let hands = [Arm::new(p, false), Arm::new(p, true)];
    let centers = [BO_RIGHT, BO_LEFT];
    let spacing = axis * (0.27 * scale);
    let mut rear = p.pos(hands[0].upper).lerp(p.pos(hands[1].upper), 0.5) + Vec3::new(x, y, z);
    let q = std::array::from_fn::<_, 2, _>(|i| {
        Quat::from_axis_angle(axis, [r_roll, l_roll][i])
            * basis(axis, Vec3::Y)
            * basis(BO_SHAFT[i].normalize(), hands[i].long(p)).inverse()
    });
    // Bring the shared prop inside both wrist-reach spheres. Alternate
    // projections so moving toward one shoulder cannot break the other grip.
    let spheres = std::array::from_fn::<_, 2, _>(|i| {
        (
            p.pos(hands[i].upper) + q[i] * centers[i] - spacing * i as f32,
            hands[i].max(p, 0.008),
        )
    });
    for _ in 0..4 {
        for (center, radius) in spheres {
            rear = center + (rear - center).clamp_length_max(radius);
        }
    }
    for (i, h) in hands.into_iter().enumerate() {
        let wrist = rear + spacing * i as f32 - q[i] * centers[i];
        let ray = (wrist - p.pos(h.upper)).normalize_or(Vec3::Z);
        let pole = Quat::from_axis_angle(ray, [r_swivel, l_swivel][i])
            * Vec3::new(if i == 0 { -0.6 } else { 0.6 }, -1., -0.2);
        h.solve(p, wrist, pole, 0.0001);
        let upper = (p.pos(h.fore) - p.pos(h.upper)).normalize();
        let lower = (p.pos(h.hand) - p.pos(h.fore)).normalize();
        let bind = basis(p.bind_ray(h.fore).normalize(), p.bind_ray(h.hand)).inverse();
        p.set_rot(h.upper, basis(upper, lower) * bind);
        let long = h.long(p);
        p.set_rot(
            h.fore,
            Quat::from_rotation_arc(q[i] * long, lower)
                * q[i]
                * Quat::from_rotation_arc(p.bind_ray(h.hand).normalize(), long),
        );
        p.set_rot(h.hand, q[i]);
        let curls = if i == 0 {
            [
                [0.463, 0.799, 0.599, -0.113],
                [0.581, 0.990, 0.710, 0.116],
                [1.246, 1.271, 0.991, -0.010],
                [1.315, 1.017, 0.737, 0.148],
                [0.703, 1.311, 1.031, -0.037],
            ]
        } else {
            [
                [0.347, 0.220, 0.020, -0.437],
                [0.548, 1.167, 0.887, 0.252],
                [0.402, 1.652, 1.372, 0.238],
                [0.200, 1.073, 0.793, 0.437],
                [0.410, 1.360, 1.080, 0.249],
            ]
        };
        h.wrap(p, curls, [Vec3::ZERO; 5], 1., true);
    }
}

pub(super) const YARI_CUP: Vec3 = Vec3::new(0.019, -0.110023, 0.037861);

pub(super) fn yari(f: &Fighter, m: &Move, scale: f32, grip: Socket, p: &mut Pose<'_>) -> Mat4 {
    let r = Arm::new(p, false);
    let l = Arm::new(p, true);
    let k = f.mf;
    let end = m.startup + m.active;
    let entry = ease(k + 1., 0., 8.);
    let wide = ease(k, 0., m.startup) * entry;
    let back = ease(k, end, end + 12_f64.min(m.recovery * 0.46)) * entry;
    let guide = ease(entry.into(), 0.12, 0.94) * (1. - ease(back.into(), 0., 0.72));
    let lead = (1. - ease(k, m.startup * 0.69, m.startup))
        * ease(k, 3., 8.)
        * ease(guide.into(), 0.65, 1.);
    let (yaw, pitch) = (
        0.55 + 2.93 * back,
        (-0.21 - 0.16 * wide) * (1. - back) + 0.55 * back,
    );
    let cue = Vec3::new(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    );
    let hand_bind = p.asset.rig.bones[r.hand].inverse_bind;
    let mount = p.world(r.hand) * hand_bind * grip.1;
    let carry = mount.transform_vector3(Vec3::Y).normalize_or(cue);
    let axis = carry.lerp(cue, entry).normalize_or(cue);
    let mut rear = p.pos(r.upper).lerp(p.pos(l.upper), 0.5)
        + Vec3::new(
            -0.18 - 0.02 * wide - 0.29 * back,
            -0.20 + 0.16 * wide + 0.25 * back,
            0.10 - 0.16 * back,
        );
    rear = mount.w_axis.truncate().lerp(rear, entry);
    let spacing = 0.27 + 0.03 * wide;
    let right_center = YARI_GRIP * scale;
    let left_center = YARI_CUP * scale;
    let right_shaft = YARI_BARREL.normalize();
    let mut rq = basis(axis, Vec3::new(0.83, 0.30, 0.08)) * basis(right_shaft, r.long(p)).inverse();
    // Pick the shaft roll near the straight-elbow solution, then steer toward
    // the reference wrap as the follow-through gives way to the free stance.
    let first = m.startup + 1.;
    let thrust = ease(k, first * 0.28, first) * (1. - ease(k, end, m.total - 1.));
    let guard = 1. - thrust;
    let (ra, rb) = r.lengths(p);
    let from = rq * (right_center + r.long(p) * rb);
    let to = rear - p.pos(r.upper);
    let along = (from.length_squared() + to.length_squared() - ra * ra) * 0.5
        - from.dot(axis) * to.dot(axis);
    let (from, to) = (reject(from, axis), reject(to, axis));
    let phi = from.cross(to).dot(axis).atan2(from.dot(to));
    let arc = (along / (from.length() * to.length()).max(1e-8))
        .clamp(-1., 1.)
        .acos();
    let free = phi - arc.copysign(phi);
    let shift = -1.08 - free;
    rq = Quat::from_axis_angle(axis, free + guard * shift.sin().atan2(shift.cos())) * rq;
    let (_, close) = l.close(p);
    let lq = Quat::from_axis_angle(axis, 0.30)
        * basis(axis, Vec3::Y)
        * basis(Vec3::new(0.87209, 0.46193, -0.16148).normalize(), close).inverse();
    let rc = p.pos(r.upper) + rq * right_center;
    let lc = p.pos(l.upper) + lq * left_center - axis * spacing;
    for _ in 0..4 {
        rear = rc + (rear - rc).clamp_length_max(r.max(p, 0.006));
        if guide > 0. {
            rear = rear.lerp(lc + (rear - lc).clamp_length_max(l.max(p, 0.006)), guide);
        }
    }
    let chain = [r.upper, r.fore, r.hand];
    let sampled = chain.map(|i| p.frame.bones[i].rotation);
    r.grip(p, right_center, rear, rq, 1., -0.28 * guard);
    let right = p.world(r.hand).transform_point3(right_center);
    l.grip(p, left_center, right + axis * spacing, lq, guide, -0.407);
    let left = p.world(l.hand).transform_point3(left_center) - axis * spacing;
    let seat = right.lerp(left, lead) + axis * (0.04 * scale);
    if lead > 0. {
        // The guide is now driving the mounted shaft. Refit the free wrist
        // along the authored release path, not through the handoff station.
        for (i, q) in chain.into_iter().zip(sampled) {
            p.frame.bones[i].rotation = q;
        }
        let released = rear + Vec3::new(-0.09, -0.16, -0.08) * lead;
        r.grip(p, right_center, released, rq, 1., -0.28 * guard);
    }
    let rows = [
        [0.48, 0.63, 0.42, 0.],
        [0.85, 1.03, 0.79, 0.],
        [0.85, 1.03, 0.79, 0.],
        [0.85, 1.03, 0.79, 0.],
        [0.85, 1.03, 0.79, 0.],
    ];
    r.wrap(
        p,
        rows,
        [
            Vec3::new(0.245, -0.061, -0.149),
            Vec3::new(-0.023, -0.326, 0.129),
            Vec3::new(0.460, 0.208, -0.121),
            Vec3::new(0.379, -0.172, -0.038),
            Vec3::new(0.031, -0.120, -0.069),
        ],
        1. - lead,
        false,
    );
    l.wrap(
        p,
        rows,
        [
            Vec3::ZERO,
            Vec3::new(-0.022, -0.010, -0.135),
            Vec3::new(0.030, -0.118, 0.158),
            Vec3::new(0.174, 0.065, 0.026),
            Vec3::new(0.004, 0.005, 0.001),
        ],
        guide,
        false,
    );
    Mat4::from_scale_rotation_translation(
        Vec3::splat(scale),
        Quat::from_rotation_arc(Vec3::Y, axis),
        seat,
    )
}

// Circumscribed sectional support of the actual stock tetsubo mesh (axial
// station, radial maximum); includes the raised studs as well as both rims.
const CLUB_HULL: [(f32, f32); 11] = [
    (1.3405, 0.076225),
    (1.33665, 0.085646),
    (1.26214, 0.091253),
    (1.25228, 0.091253),
    (1.1594675, 0.089186),
    (0.9738425, 0.080821),
    (0.88103, 0.076151),
    (-0.1256696, 0.024791),
    (-0.15631, 0.022531),
    (-0.1595, 0.020053),
    (-0.16, 0.002001),
];
fn club_low(axis: Vec3) -> f32 {
    let rad = axis.x.hypot(axis.z);
    CLUB_HULL
        .iter()
        .map(|(y, r)| (y - 0.15) * axis.y - r * rad)
        .fold(f32::INFINITY, f32::min)
}

pub(super) fn club(f: &Fighter, cache: Vec3, p: &mut Pose<'_>) {
    let palms = [Arm::new(p, false), Arm::new(p, true)];
    let center = palms.map(|a| p.bind_ray(a.digit(p, "Middle1")) * 0.72);
    let q = palms.map(|a| p.rot(a.hand));
    let pts =
        std::array::from_fn::<_, 2, _>(|i| p.world(palms[i].hand).transform_point3(center[i]));
    let delta = pts[0] - pts[1];
    let gap = delta.length();
    let valid = 0.045 < gap && gap < 0.49;
    let own = if valid {
        delta / gap
    } else {
        (q[0] * cache).normalize_or(Vec3::Y)
    };
    let floor = p.model_floor(f) + 0.008;
    let cut = f.grounded() && f.move_.as_ref().is_some_and(|m| m.name == "crHeavy");
    if valid && (!cut || pts[0].y + club_low(own) >= floor) {
        return;
    }
    let len = gap.clamp(0.095, 0.40);
    let mut axis = own;
    if cut && pts[0].y + club_low(own) < floor {
        let flat = Vec3::new(own.x, 0., own.z).normalize_or(Vec3::Z);
        let (mut low, mut high) = (0., 1.);
        for _ in 0..12 {
            let t = (low + high) * 0.5;
            let dir = own.lerp(flat, t).normalize_or(flat);
            if pts[0].y + club_low(dir) < floor {
                low = t;
            } else {
                high = t;
            }
        }
        axis = own.lerp(flat, high).normalize_or(flat);
    }
    let lift = if cut {
        (floor - (pts[0].y + club_low(axis))).max(0.)
    } else {
        0.
    };
    let mut front = pts[0] + Vec3::Y * lift;
    let spacing = axis * len;
    // Keep the primary palm unless the guide would be unreachable; then move
    // the pair, never float the rigid club below the displayed hands.
    let spheres = std::array::from_fn::<_, 2, _>(|i| {
        (
            p.pos(palms[i].upper) + q[i] * center[i] + spacing * i as f32,
            palms[i].max(p, 0.004),
        )
    });
    for _ in 0..4 {
        for (c, radius) in spheres {
            front = c + (front - c).clamp_length_max(radius);
        }
        if cut {
            front.y = front.y.max(floor - club_low(axis));
        }
    }
    for (i, a) in palms.into_iter().enumerate() {
        let goal = front - spacing * i as f32 - q[i] * center[i];
        let bend = p.pos(a.fore) - p.pos(a.upper);
        a.solve(p, goal, bend, 0.001);
        p.set_rot(a.hand, q[i]);
    }
}
