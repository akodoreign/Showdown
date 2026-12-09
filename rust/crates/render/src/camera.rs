//! Camera math: an off-axis (lens-shifted) reverse-Z perspective camera and
//! the fighting-game side camera that frames both fighters.
//!
//! Design reference: js/game.js (VIEW = 2.0, feet at ~82% of the frame via
//! `setViewOffset`, fighters at half size). ADR-012 unlocks the framing, so
//! this is an upgrade rather than a port:
//!
//! * the feet line is pinned with a **lens shift** (an asymmetric frustum,
//!   like the JS `setViewOffset`), so verticals stay vertical and the
//!   fighters keep their size when the composition moves;
//! * the camera **zooms with separation**: the distance is the largest of
//!   "tallest fighter fills `fighter_screen_frac` of the frame",
//!   "both fighters plus a reach margin fit inside the horizontal safe area"
//!   and "the highest point of any (jumping) fighter stays under the head
//!   room line" — each a closed-form solve, so framing is exact, not iterated;
//! * the framed centre is clamped so the camera never looks past the arena;
//! * [`FightCamera`] eases toward the framed target with frame-rate
//!   independent exponential smoothing.
//!
//! All of this is pure f32 math with no GPU dependency, so it is unit tested.

use glam::{Mat4, Vec2, Vec3, Vec4};

/// A perspective camera with a vertical lens shift.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    /// Vertical field of view in radians.
    pub fov_y: f32,
    /// Vertical lens shift in NDC units. Negative moves the image down
    /// (the subject's feet sit lower in the frame).
    pub lens_shift: f32,
    pub near: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            eye: Vec3::new(0.0, 1.4, 8.0),
            target: Vec3::new(0.0, 1.4, 0.0),
            up: Vec3::Y,
            fov_y: 28f32.to_radians(),
            lens_shift: 0.0,
            near: 0.1,
        }
    }
}

impl Camera {
    pub fn view(&self) -> Mat4 {
        glam::camera::rh::view::look_at_mat4(self.eye, self.target, self.up)
    }

    /// Reverse-Z infinite-far perspective (depth 1 at `near`, 0 at infinity)
    /// with the lens shift applied in clip space (`y' = y + shift * w`).
    pub fn projection(&self, aspect: f32) -> Mat4 {
        let p = glam::camera::rh::proj::directx::perspective_infinite_reverse(self.fov_y, aspect, self.near);
        lens_shift_matrix(self.lens_shift) * p
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.projection(aspect) * self.view()
    }

    /// Project a world point to screen fractions: x in 0..1 left to right,
    /// y in 0..1 top to bottom. `None` behind the camera.
    pub fn project(&self, p: Vec3, aspect: f32) -> Option<Vec2> {
        let c = self.view_proj(aspect) * p.extend(1.0);
        if c.w <= 1e-6 {
            return None;
        }
        let ndc = c.truncate() / c.w;
        Some(Vec2::new(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y))
    }
}

/// Clip-space vertical shift: `y' = y + shift * w`.
pub fn lens_shift_matrix(shift: f32) -> Mat4 {
    Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::Z, Vec4::new(0.0, shift, 0.0, 1.0))
}

/// One fighter as the camera sees it: feet position (world, metres) and
/// current standing height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FighterFrame {
    pub position: Vec3,
    pub height: f32,
}

/// Tunables for [`frame_fighters`]. Defaults are the upgraded side camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
    pub fov_y_deg: f32,
    /// Camera eye height above the floor (metres) when nobody is airborne.
    pub eye_height: f32,
    /// Where the floor under the fighters sits, as a fraction of the frame
    /// height from the top (JS: ~0.82).
    pub feet_screen_y: f32,
    /// Extra feet-line drop (frame fraction) per metre of airborne height,
    /// capped by `max_air_drop`, so jumps pan up a little as well as zoom.
    pub air_drop_per_m: f32,
    pub max_air_drop: f32,
    /// Smallest screen-y (from the top) the top of any fighter may reach.
    pub head_room: f32,
    /// Target share of the frame height for the tallest fighter at the
    /// closest zoom (JS "half size" is ~0.23; 2026 side cams sit ~0.4-0.5).
    pub fighter_screen_frac: f32,
    /// Horizontal padding (metres) beyond each fighter's centre: body width
    /// plus weapon reach.
    pub side_margin: f32,
    /// Horizontal safe-area inset on each side (fraction of the width).
    pub edge_safe: f32,
    pub min_distance: f32,
    pub max_distance: f32,
    /// Half-width (metres) of the scenery the camera may show; the framed
    /// centre is clamped so the view stays inside it while it can.
    pub scenery_half_width: f32,
}

impl Default for Framing {
    fn default() -> Self {
        Framing {
            fov_y_deg: 28.0,
            eye_height: 2.05,
            feet_screen_y: 0.83,
            air_drop_per_m: 0.04,
            max_air_drop: 0.08,
            head_room: 0.08,
            fighter_screen_frac: 0.50,
            side_margin: 1.1,
            edge_safe: 0.05,
            min_distance: 4.5,
            max_distance: 20.0,
            scenery_half_width: 8.0,
        }
    }
}

/// The framed camera state that [`FightCamera`] smooths. Converting to a
/// [`Camera`] is cheap and deterministic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraRig {
    pub center_x: f32,
    pub focus_z: f32,
    pub distance: f32,
    pub eye_height: f32,
    pub lens_shift: f32,
    pub fov_y: f32,
}

impl CameraRig {
    /// The camera looks straight down -Z (no tilt: the lens shift does the
    /// composition, so verticals stay vertical).
    pub fn camera(&self) -> Camera {
        let eye = Vec3::new(self.center_x, self.eye_height, self.focus_z + self.distance);
        Camera {
            eye,
            target: eye - Vec3::Z,
            up: Vec3::Y,
            fov_y: self.fov_y,
            lens_shift: self.lens_shift,
            near: 0.1,
        }
    }
}

/// Frame every fighter for a viewport of the given aspect (width / height).
/// Empty input frames the stage centre at the closest distance.
pub fn frame_fighters(f: &Framing, fighters: &[FighterFrame], aspect: f32) -> CameraRig {
    let fov_y = f.fov_y_deg.to_radians();
    let ty = (fov_y * 0.5).tan();
    let tx = ty * aspect.max(0.1);

    let (mut lo_x, mut hi_x) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut sum_z, mut max_z) = (0.0, f32::NEG_INFINITY);
    let (mut max_h, mut max_top, mut air) = (0.0f32, 0.0f32, 0.0f32);
    for k in fighters {
        lo_x = lo_x.min(k.position.x);
        hi_x = hi_x.max(k.position.x);
        sum_z += k.position.z;
        max_z = max_z.max(k.position.z);
        max_h = max_h.max(k.height);
        max_top = max_top.max(k.position.y.max(0.0) + k.height);
        air = air.max(k.position.y.max(0.0));
    }
    if fighters.is_empty() {
        (lo_x, hi_x, max_z, max_h, max_top) = (0.0, 0.0, 0.0, 1.8, 1.8);
    }
    let focus_z = if fighters.is_empty() { 0.0 } else { sum_z / fighters.len() as f32 };

    // Feet line in NDC (+1 top, -1 bottom), dropped a little while airborne.
    let feet_y = (f.feet_screen_y + (air * f.air_drop_per_m).min(f.max_air_drop)).min(0.98);
    let ndc_feet = 1.0 - 2.0 * feet_y;
    let ndc_top = 1.0 - 2.0 * f.head_room;

    // (1) size: the tallest fighter spans fighter_screen_frac of the frame.
    let d_size = max_h / (f.fighter_screen_frac * 2.0 * ty);
    // (2) head room: with the floor pinned at ndc_feet, a point of height h
    //     at distance d projects to h / (d * ty) + ndc_feet.
    let d_top = max_top / (ty * (ndc_top - ndc_feet).max(0.05));
    // (3) width: both fighters plus margin inside the horizontal safe area.
    //     The nearest fighter is closest to the camera, so measure there.
    let half_w = 0.5 * (hi_x - lo_x) + f.side_margin;
    let d_width = half_w / (tx * (1.0 - 2.0 * f.edge_safe)) + (max_z - focus_z);
    let distance = d_size.max(d_top).max(d_width).clamp(f.min_distance, f.max_distance);

    // Keep the view inside the scenery while the scenery is wider than it.
    let visible_half = tx * distance;
    let room = (f.scenery_half_width - visible_half).max(0.0);
    let center_x = (0.5 * (lo_x + hi_x)).clamp(-room, room);

    // Eye rises a little with jumps; the lens shift then re-pins the floor.
    let eye_height = f.eye_height + 0.35 * air;
    let lens_shift = ndc_feet + eye_height / (distance * ty);
    CameraRig { center_x, focus_z, distance, eye_height, lens_shift, fov_y }
}

/// Smoothed side camera: call [`FightCamera::update`] once per frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FightCamera {
    pub framing: Framing,
    pub rig: CameraRig,
    /// Exponential approach rates (1/s) for pan and zoom.
    pub pan_rate: f32,
    pub zoom_rate: f32,
}

impl FightCamera {
    /// Start already framed (no ease-in on the first frame).
    pub fn new(framing: Framing, fighters: &[FighterFrame], aspect: f32) -> FightCamera {
        FightCamera { framing, rig: frame_fighters(&framing, fighters, aspect), pan_rate: 7.0, zoom_rate: 4.0 }
    }

    pub fn update(&mut self, fighters: &[FighterFrame], aspect: f32, dt: f32) -> Camera {
        let goal = frame_fighters(&self.framing, fighters, aspect);
        let kp = 1.0 - (-self.pan_rate * dt.max(0.0)).exp();
        let kz = 1.0 - (-self.zoom_rate * dt.max(0.0)).exp();
        let r = &mut self.rig;
        r.center_x += (goal.center_x - r.center_x) * kp;
        r.focus_z += (goal.focus_z - r.focus_z) * kp;
        r.eye_height += (goal.eye_height - r.eye_height) * kp;
        r.distance += (goal.distance - r.distance) * kz;
        r.fov_y = goal.fov_y;
        // Re-pin the floor exactly for the current (smoothed) distance so the
        // feet never bob while zooming.
        let ty = (r.fov_y * 0.5).tan();
        let ndc_feet = goal.lens_shift - goal.eye_height / (goal.distance * ty);
        r.lens_shift = ndc_feet + r.eye_height / (r.distance * ty);
        r.camera()
    }

    pub fn camera(&self) -> Camera {
        self.rig.camera()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASPECT: f32 = 16.0 / 9.0;

    fn pair(dist: f32, h: f32) -> [FighterFrame; 2] {
        [
            FighterFrame { position: Vec3::new(-dist * 0.5, 0.0, 0.0), height: h },
            FighterFrame { position: Vec3::new(dist * 0.5, 0.0, 0.0), height: h },
        ]
    }

    #[test]
    fn lens_shift_moves_only_y() {
        let cam = Camera { lens_shift: -0.3, ..Camera::default() };
        let base = Camera::default();
        let p = Vec3::new(0.7, 0.2, -1.0);
        let a = base.project(p, ASPECT).unwrap();
        let b = cam.project(p, ASPECT).unwrap();
        assert!((a.x - b.x).abs() < 1e-6);
        // NDC shift of -0.3 is 0.15 of the frame height downward.
        assert!(((b.y - a.y) - 0.15).abs() < 1e-5, "{a} {b}");
    }

    #[test]
    fn reverse_z_depth_range() {
        let cam = Camera::default();
        let vp = cam.view_proj(ASPECT);
        let near = vp * (cam.eye - Vec3::Z * cam.near).extend(1.0);
        let far = vp * (cam.eye - Vec3::Z * 1.0e6).extend(1.0);
        assert!((near.z / near.w - 1.0).abs() < 1e-4);
        assert!(far.z / far.w < 1e-5 && far.z / far.w >= 0.0);
    }

    #[test]
    fn feet_are_pinned_at_the_feet_line() {
        let f = Framing::default();
        for dist in [0.8, 2.2, 4.0, 7.5, 11.0] {
            let fs = pair(dist, 1.85);
            let cam = frame_fighters(&f, &fs, ASPECT).camera();
            for k in &fs {
                let s = cam.project(k.position, ASPECT).unwrap();
                assert!((s.y - f.feet_screen_y).abs() < 1e-4, "dist {dist}: feet at {}", s.y);
            }
        }
    }

    #[test]
    fn both_fighters_stay_inside_the_safe_area() {
        let f = Framing::default();
        for dist in [0.5, 1.5, 3.0, 6.0, 10.0, 12.4] {
            let fs = pair(dist, 1.9);
            let cam = frame_fighters(&f, &fs, ASPECT).camera();
            for k in &fs {
                for dx in [-f.side_margin, f.side_margin] {
                    let s = cam.project(k.position + Vec3::new(dx, 0.0, 0.0), ASPECT).unwrap();
                    assert!(s.x >= f.edge_safe - 1e-4 && s.x <= 1.0 - f.edge_safe + 1e-4, "dist {dist}: x {}", s.x);
                }
                let top = cam.project(k.position + Vec3::Y * k.height, ASPECT).unwrap();
                assert!(top.y >= f.head_room - 1e-4, "dist {dist}: head at {}", top.y);
            }
        }
    }

    #[test]
    fn close_fighters_fill_the_target_share_of_the_frame() {
        let f = Framing::default();
        let fs = pair(1.0, 1.9);
        let rig = frame_fighters(&f, &fs, ASPECT);
        let cam = rig.camera();
        let feet = cam.project(fs[0].position, ASPECT).unwrap();
        let head = cam.project(fs[0].position + Vec3::Y * 1.9, ASPECT).unwrap();
        assert!(((feet.y - head.y) - f.fighter_screen_frac).abs() < 1e-3, "share {}", feet.y - head.y);
    }

    #[test]
    fn zoom_grows_with_separation_and_clamps() {
        let f = Framing::default();
        let mut last = 0.0;
        for dist in [0.5, 2.0, 4.0, 6.0, 8.0, 10.0, 12.4] {
            let d = frame_fighters(&f, &pair(dist, 1.8), ASPECT).distance;
            assert!(d >= last - 1e-6, "distance shrank at {dist}");
            assert!((f.min_distance..=f.max_distance).contains(&d));
            last = d;
        }
        let far = frame_fighters(&f, &pair(60.0, 1.8), ASPECT);
        assert_eq!(far.distance, f.max_distance);
    }

    #[test]
    fn jumps_zoom_out_to_keep_head_room() {
        let f = Framing::default();
        let mut fs = pair(2.0, 1.85);
        let ground = frame_fighters(&f, &fs, ASPECT);
        fs[1].position.y = 2.2;
        let air = frame_fighters(&f, &fs, ASPECT);
        assert!(air.distance > ground.distance);
        let cam = air.camera();
        let top = cam.project(fs[1].position + Vec3::Y * fs[1].height, ASPECT).unwrap();
        assert!(top.y >= f.head_room - 1e-4, "jumping head at {}", top.y);
    }

    #[test]
    fn centre_is_clamped_to_the_scenery() {
        let f = Framing::default();
        let fs = [
            FighterFrame { position: Vec3::new(5.4, 0.0, 0.0), height: 1.8 },
            FighterFrame { position: Vec3::new(6.2, 0.0, 0.0), height: 1.8 },
        ];
        let rig = frame_fighters(&f, &fs, ASPECT);
        let visible_half = (rig.fov_y * 0.5).tan() * ASPECT * rig.distance;
        assert!(rig.center_x + visible_half <= f.scenery_half_width + 1e-4);
    }

    #[test]
    fn smoothing_converges_and_keeps_feet_pinned() {
        let f = Framing::default();
        let mut cam = FightCamera::new(f, &pair(1.0, 1.8), ASPECT);
        let target = pair(8.0, 1.8);
        for _ in 0..600 {
            let c = cam.update(&target, ASPECT, 1.0 / 60.0);
            let s = c.project(target[0].position, ASPECT).unwrap();
            assert!((s.y - f.feet_screen_y).abs() < 1e-3, "feet bob to {}", s.y);
        }
        let goal = frame_fighters(&f, &target, ASPECT);
        assert!((cam.rig.distance - goal.distance).abs() < 1e-3);
        assert!((cam.rig.center_x - goal.center_x).abs() < 1e-3);
    }
}
