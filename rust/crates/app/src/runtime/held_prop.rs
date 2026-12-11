use super::*;
use glam::Quat;
use rokugan_render::assets::RigidAsset;
use rokugan_sim::fighter::{Fighter, State};

mod heavy_mounts;
mod mitsue;
mod tamotsu;
mod stock;
use stock::{Extras, Palm};

const YARI: &str = "art/True3d/natsuko/weapons/natsuko_yari.glb";
const YARI_GRIP: Vec3 = Vec3::new(-0.02332, -0.11555, 0.03289);
const YARI_BARREL: Vec3 = Vec3::new(0.8234, -0.5281, 0.2075);
const RIGID_PALETTE: &[Mat4] = &[Mat4::IDENTITY];

#[derive(Clone, Copy)]
pub(super) struct Uploaded {
    handle: FighterId,
    drop_center: Vec3,
    source: Mat4,
}
impl Uploaded {
    fn new(path: &str, handle: FighterId, model: &RigidAsset) -> Self {
        let source = stock::source_transform(path);
        let (lo, hi) = model.bounds_with_transform(source);
        // Bounds after quarter-turn about Z: X=-Y, Y=X.
        Self {
            handle,
            drop_center: Vec3::new((lo.y + hi.y) * 0.5, -lo.x, 0.),
            source,
        }
    }
}
// Bind-space stations. Apply the final body placement exactly once, after all pose layers.
#[derive(Clone, Copy)]
struct Socket(usize, Mat4);
impl Socket {
    fn at(self, body: &FighterInstance<'_>) -> Option<Mat4> {
        Some(*body.palette.get(self.0)? * self.1)
    }
    fn new(a: &FighterAsset, name: &str) -> Option<Self> {
        let i = a.rig.bone_index(name)?;
        Some(Self(i, a.rig.bones[i].inverse_bind.inverse()))
    }
}
fn palm_grip(a: &FighterAsset, left: bool, scale: f32) -> Result<Socket, String> {
    let (hand, middle, thumb, pinky) = if left {
        (
            "LeftHand",
            "LeftHandMiddle1",
            "LeftHandThumb1",
            "LeftHandPinky1",
        )
    } else {
        (
            "RightHand",
            "RightHandMiddle1",
            "RightHandThumb1",
            "RightHandPinky1",
        )
    };
    let mut grip = Socket::new(a, hand).ok_or_else(|| format!("missing {hand}"))?;
    let digit = |n| {
        Socket::new(a, n)
            .map(|s| grip.1.inverse().transform_point3(s.1.w_axis.truncate()))
            .ok_or_else(|| format!("missing grip digit {n}"))
    };
    let pos = digit(middle)? * 0.83;
    let dir = (digit(thumb)? - digit(pinky)?)
        .try_normalize()
        .ok_or("invalid palm axis")?;
    grip.1 *= Mat4::from_scale_rotation_translation(
        Vec3::splat(scale),
        Quat::from_rotation_arc(Vec3::Y, dir),
        pos,
    );
    Ok(grip)
}

struct Saya {
    handle: FighterId,
    hip: Socket,
    withdrawal: f32,
}
struct Club {
    left: Palm,
    right: Palm,
    wrist_axis: Vec3,
}
impl Club {
    fn axis(&self, body: &FighterInstance<'_>) -> Option<(Vec3, Vec3, Mat4, bool)> {
        let palm = self.right.at(body, 0.72)?;
        let shaft = palm - self.left.at(body, 0.72)?;
        let wrist = self.right.wrist(body)?;
        let gap = shaft.length();
        let valid = 0.045 < gap && gap < 0.49;
        let axis = if valid { shaft / gap } else { wrist.transform_vector3(self.wrist_axis).normalize_or(Vec3::Y) };
        Some((palm, axis, wrist, valid))
    }
}
enum Mount {
    Yari { palms: Option<[Socket; 4]> },
    Blade(Saya),
    Palm,
    Club(Club),
}
pub(super) struct HeldProp {
    art: Uploaded,
    grip: Socket,
    mount: Mount,
    scale: f32,
    extra: Extras,
    sweep: Option<(u64, Mat4)>,
    scimitar: Option<tamotsu::Scimitar>,
}
fn smooth(u: f64) -> f64 {
    let u = u.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn hand_blend(amount: f32) -> f32 {
    smooth(f64::from((amount - 0.55) / 0.45)) as f32
}

fn draw(f: &Fighter) -> f32 {
    if f.state == State::Win {
        let (open, close, span) = match f.def.id {
            "chihaya" => (10., 10., 18.),
            "mitsue" => (14., 14., 18.),
            _ => (10., 44., 22.),
        };
        return (if f.sf < open {
            smooth(smooth(f.sf / open) * 2.5)
        } else {
            1. - smooth(smooth((f.sf - close) / span) * 1.6 - 0.6)
        }) as f32;
    }
    let Some(m) = f.move_.as_ref().filter(|_| f.state == State::Attack) else {
        return 0.;
    };
    if if m.normal {
        m.kick || m.name == "throw" || m.name.to_ascii_lowercase().contains("kick")
    } else {
        matches!(
            m.mv_type,
            Some("buff" | "heal" | "counter" | "shout" | "teleport" | "pillar")
        )
    } {
        return 0.;
    }
    let end = match m.name {
        "trackingStrike" => (m.startup * 0.45).round(),
        "risingMid" => (m.startup * 0.40).round(),
        _ => m.startup * 0.8,
    };
    smooth((f.mf / end.max(1.)).min((m.total - f.mf) / (m.recovery * 0.58).max(1.))) as f32
}
fn upload(
    path: &str,
    root: &Path,
    r: &mut Renderer,
    cache: Option<&mut RenderCache>,
) -> Result<Uploaded, String> {
    if let Some(v) = cache.as_ref().and_then(|c| c.held_props.get(path)) {
        return Ok(*v);
    }
    let model = RigidAsset::load(&root.join(path)).map_err(|e| e.to_string())?;
    let art = Uploaded::new(path, r.add_rigid_accessory(path, &model), &model);
    if let Some(c) = cache {
        c.held_props.insert(path.to_owned(), art);
    }
    Ok(art)
}
impl HeldProp {
    pub(super) fn supported(f: &Fighter) -> bool {
        matches!(
            (f.def.id, f.def.weapon),
            ("natsuko", "yari")
                | (
                    "rensei" | "yasurugi" | "shizue" | "sayo" | "shogen",
                    "katana"
                )
                | ("mitsue", "tanto")
                | ("chihaya", "kodachi")
                | ("katsuo", "nodachi")
                | ("gendo" | "haruki", "bo")
                | ("sachiko", "tetsubo")
                | ("tamotsu", "yumi")
        )
    }
    pub(super) fn load(
        root: &Path,
        a: &FighterAsset,
        f: &Fighter,
        r: &mut Renderer,
        mut cache: Option<&mut RenderCache>,
    ) -> Result<Self, String> {
        Self::load_with(root, a, f, |path| upload(path, root, r, cache.as_deref_mut()))
    }

    /// Headless CPU capture loads the same asset and bind as the GPU path,
    /// using local packet IDs instead of allocating renderer resources.
    pub(super) fn load_cpu(
        root: &Path,
        a: &FighterAsset,
        f: &Fighter,
        next: &mut usize,
    ) -> Result<Self, String> {
        Self::load_with(root, a, f, |path| {
            let model = RigidAsset::load(&root.join(path)).map_err(|e| e.to_string())?;
            let handle = FighterId(*next);
            *next += 1;
            Ok(Uploaded::new(path, handle, &model))
        })
    }

    pub(super) fn blade_capture(&self, f: &Fighter) -> Option<(FighterId, FighterId, f32)> {
        if let Mount::Blade(s) = &self.mount {
            Some((self.art.handle, s.handle, draw(f)))
        } else {
            None
        }
    }

    // Production and the socketless mount contract share this resolution path.
    fn load_with(
        root: &Path,
        a: &FighterAsset,
        f: &Fighter,
        mut upload: impl FnMut(&str) -> Result<Uploaded, String>,
    ) -> Result<Self, String> {
        let id = f.def.id;
        let weapon = f.def.weapon;
        if weapon == "yari" {
            let art = upload(YARI)?;
            let socket = a.rig.bone_index("RightHand").ok_or("missing RightHand")?;
            let mut p = Self::yari(a, art.handle, socket);
            p.art = art;
            return Ok(p);
        }
        let path = |part: &str| format!("art/True3d/{id}/weapons/{id}_{part}.glb");
        // Tamotsu's combat weapon remains yumi. The frozen Stock visual uses
        // the scimitar unless the current special is horsearcher.
        let art = if id == "tamotsu" {
            upload(stock::SCIMITAR)?
        } else {
            upload(&path(weapon))?
        };
        let saya = if matches!(weapon, "katana" | "tanto" | "kodachi") {
            Some(upload(&path("saya"))?.handle)
        } else {
            None
        };
        let mut prop = Self::blade(a, id, art, saya)?;
        if id == "haruki" {
            // The authored wrist-local station, independent of the later
            // animation lane's two-hand contact correction.
            prop.grip = Socket::new(a, "RightHand").ok_or("missing RightHand")?;
            let center = heavy_mounts::BO_RIGHT;
            let axis = Vec3::new(-0.981_359, 0.158_894, 0.108_110).normalize();
            prop.grip.1 *= Mat4::from_scale_rotation_translation(
                Vec3::splat(prop.scale),
                Quat::from_rotation_arc(Vec3::Y, axis),
                center,
            );
        } else if id == "sachiko" {
            // The JS club is authored in display metres, with the right palm
            // closer to the studded end. Use the current palms, not a second rig.
            prop.scale = 1.0;
            prop.grip = palm_grip(a, false, prop.scale)?;
            prop.mount = Mount::Club(Club {
                left: Palm::new(a, true).ok_or("missing left palm")?,
                right: Palm::new(a, false).ok_or("missing right palm")?,
                wrist_axis: Vec3::Y,
            });
        }
        if id == "tamotsu" {
            prop.scimitar = Some(tamotsu::Scimitar::new(root));
        }
        prop.extra = Extras::load(id, a, |part| {
            let path = path(part);
            match upload(&path) {
                Ok(art) => Some(art.handle),
                Err(e) => {
                    eprintln!("app: {path} unavailable ({e}); skipping this stock prop");
                    None
                }
            }
        });
        Ok(prop)
    }
    pub(super) fn yari(a: &FighterAsset, handle: FighterId, socket: usize) -> Self {
        let scale = a.bind_scale();
        let grip = Socket(
            socket,
            a.rig.bones[socket].inverse_bind.inverse()
                * Mat4::from_scale_rotation_translation(
                    Vec3::splat(scale),
                    Quat::from_rotation_arc(Vec3::Y, -YARI_BARREL.normalize()),
                    YARI_GRIP * scale,
                ),
        );
        let palms = match [
            "RightHand",
            "RightHandMiddle1",
            "LeftHand",
            "LeftHandMiddle1",
        ]
        .map(|n| Socket::new(a, n))
        {
            [Some(r), Some(rm), Some(l), Some(lm)] => Some([r, rm, l, lm]),
            _ => None,
        };
        Self {
            art: Uploaded {
                handle,
                drop_center: Vec3::ZERO,
                source: Mat4::IDENTITY,
            },
            grip,
            mount: Mount::Yari { palms },
            scale,
            extra: Extras::default(),
            sweep: None,
            scimitar: None,
        }
    }
    fn blade(
        a: &FighterAsset,
        id: &str,
        art: Uploaded,
        saya: Option<FighterId>,
    ) -> Result<Self, String> {
        let scale = a.bind_scale();
        let grip = palm_grip(a, false, scale)?;
        let mount = if let Some(handle) = saya {
            let (pos, withdrawal) = match id {
                "mitsue" => (Vec3::new(0.225, 0.035, 0.074), 0.326),
                "chihaya" => (Vec3::new(0.193, 0.045, 0.077), 0.495),
                // The exact JS mount is depth-occluded by the native idle
                // silhouette. Keep the left-hip parent and shaft angle; ease
                // the authored mount outward toward the front of the belt.
                "rensei" => (Vec3::new(0.186, 0.018, 0.173), 0.849),
                "sayo" => (Vec3::new(0.181, 0.045, 0.100), 0.849),
                _ => (Vec3::new(0.205, 0.018, 0.027), 0.849),
            };
            let mut hip = Socket::new(a, "Hips").ok_or("missing hip for saya")?;
            hip.1 *= Mat4::from_scale_rotation_translation(
                Vec3::splat(scale),
                Quat::from_rotation_x(-2.10),
                pos * scale,
            );
            Mount::Blade(Saya {
                handle,
                hip,
                withdrawal,
            })
        } else {
            Mount::Palm
        };
        Ok(Self {
            art,
            grip,
            mount,
            scale,
            extra: Extras::default(),
            sweep: None,
            scimitar: None,
        })
    }
    pub(super) fn preload_scimitar(&mut self, c: &mut AnimationController, a: &FighterAsset) {
        if let Some(s) = &mut self.scimitar {
            s.prepare(c.library_mut(), a);
        }
    }

    fn carried(&self, f: &Fighter, body: &FighterInstance<'_>) -> Option<Mat4> {
        let held = self.grip.at(body)?;
        let route = heavy_mounts::variant(f);
        let local = match &self.mount {
            Mount::Yari { .. } if f.grounded() && route.is_some_and(|m| m.name == "crHeavy") => {
                self.sweep.filter(|(serial, _)| *serial == f.move_serial).map_or(held, |(_, mount)| mount)
            }
            Mount::Yari { palms: Some(palms) }
                if matches!(f.state, State::Dash | State::Backstep)
                    || route.is_some_and(|m| m.name == "jHeavy" || !f.grounded()) =>
            {
                let p = |i: usize| palms[i].at(body).map(|m| m.w_axis.truncate());
                let right = p(0)?.lerp(p(1)?, 0.76);
                let left = p(2)?.lerp(p(3)?, 0.76);
                let dir = (left - right)
                    .try_normalize()
                    .unwrap_or_else(|| held.transform_vector3(Vec3::Y).normalize());
                Mat4::from_scale_rotation_translation(
                    Vec3::splat(self.scale),
                    Quat::from_rotation_arc(Vec3::Y, dir),
                    right,
                )
            }
            Mount::Blade(s) => {
                let d = draw(f);
                if d >= 0.999 {
                    held
                } else {
                    let seated =
                        s.hip.at(body)? * Mat4::from_translation(-Vec3::Y * (d * s.withdrawal));
                    let w = hand_blend(d);
                    let (_, a, p) = seated.to_scale_rotation_translation();
                    let (_, b, q) = held.to_scale_rotation_translation();
                    Mat4::from_scale_rotation_translation(
                        Vec3::splat(self.scale),
                        a.slerp(b, w),
                        p.lerp(q, w),
                    )
                }
            }
            Mount::Club(club) => {
                let (right, axis, _, _) = club.axis(body)?;
                Mat4::from_rotation_translation(
                    Quat::from_rotation_arc(Vec3::Y, axis),
                    right - axis * 0.15,
                )
            }
            _ => held,
        };
        Some(body.transform * local * self.art.source)
    }
}
fn rigid<'a>(id: FighterId, transform: Mat4, tint: Vec3) -> FighterInstance<'a> {
    FighterInstance {
        fighter: id,
        transform,
        palette: RIGID_PALETTE,
        tint,
        flash: 0.,
        wardrobe_offset: Vec3::ZERO,
    }
}
#[derive(Clone, Copy)]
pub(super) struct DropPose {
    id: u64,
    x0: f32,
    pub(super) ticks: u8,
}
impl MatchRuntime {
    pub(super) fn allow_heavy_equipment_underlay(&self, i: usize) -> bool {
        let f = &self.m.f[i];
        self.m.phase == "fight" && self.held_props[i].is_some()
            && matches!(f.def.id, "natsuko" | "haruki" | "sachiko" | "tamotsu")
            && heavy_mounts::variant(f).is_some()
    }

    pub(super) fn apply_heavy_equipment(&mut self) {
        if self.m.phase != "fight" { return; }
        for i in 0..2 {
            let f = &self.m.f[i];
            let (Some(prop), Some(asset), Some(frame)) = (
                &mut self.held_props[i], &self.assets[i], &mut self.poses[i],
            ) else { continue; };
            prop.sweep = None;
            let mut pose = heavy_mounts::Pose { asset, frame };
            if let Some(scimitar) = &mut prop.scimitar {
                if let Some(c) = &mut self.ctrls[i]
                    && scimitar.apply(f, &mut pose, prop.grip, prop.art.source, c.library_mut())
                {
                    pose.finish();
                }
                continue;
            }
            let Some(m) = heavy_mounts::variant(f) else { continue; };
            match (f.def.id, m.name, f.grounded(), &prop.mount) {
                ("natsuko", "crHeavy", true, Mount::Yari { .. }) => {
                    let shaft = heavy_mounts::yari(f, m, prop.scale, prop.grip, &mut pose);
                    prop.sweep = Some((f.move_serial, shaft));
                }
                ("haruki", "crHeavy", true, Mount::Palm) => heavy_mounts::bo(f, m, prop.scale, &mut pose),
                ("sachiko", _, _, Mount::Club(club)) => heavy_mounts::club(f, club.wrist_axis, &mut pose),
                _ => continue,
            }
            pose.finish();
        }
    }

    pub(super) fn apply_idle_equipment(&mut self) {
        if self.m.phase != "fight" {
            return;
        }
        for i in 0..2 {
            let f = &self.m.f[i];
            if f.state != State::Idle || !f.grounded() || f.hidden || f.disarmed {
                continue;
            }
            let (Some(prop), Some(c), Some(p)) =
                (&self.held_props[i], &mut self.ctrls[i], &mut self.poses[i])
            else {
                continue;
            };
            if f.def.id == "haruki" {
                c.apply_haruki_idle_staff(p, prop.scale);
            }
        }
    }

    pub(super) fn apply_club_contact(&mut self) {
        if self.m.phase != "fight" { return; }
        // Collect both targets before either actor's equipment layer runs. Even
        // in a mirror match the result cannot depend on the player update order.
        let targets = std::array::from_fn::<_, 2, _>(|i| {
            let f = &self.m.f[i];
            let m = f.move_.as_ref().filter(|m| f.def.id == "sachiko" && !f.disarmed
                && f.grounded() && f.state == State::Attack && m.normal && m.name == "heavy")?;
            if f.mf <= (m.startup + 1.) * 0.15 || f.mf >= m.total - 1. { return None; }
            let other = &self.m.f[1-i];
            let model = self.seated_actor_pose(i, self.assets[i].as_ref()?)?.0;
            let chest = (|| {
                if (other.x-f.x).abs() >= m.reach[1] + 0.45 || (other.z-f.z).abs() >= 0.50 {
                    return None;
                }
                let a = self.assets[1-i].as_ref()?;
                let (transform, palette) = self.seated_actor_pose(1-i, a)?;
                let Socket(j, bind) = Socket::new(a, "Spine2")?;
                Some((transform * *palette.get(j)? * bind).w_axis.truncate())
            })();
            let target = chest.unwrap_or_else(|| Vec3::new((f.x+f.facing*1.2) as f32, (f.y+1.2) as f32, f.z as f32));
            Some(model.inverse().transform_point3(target))
        });
        for (i, target) in targets.into_iter().enumerate() {
            if let (Some(target), Some(c), Some(frame)) = (target, &mut self.ctrls[i], &mut self.poses[i]) {
                c.apply_sachiko_heavy_contact(&self.m.f[i], frame, target);
            }
        }
    }

    pub(super) fn sync_club_grips(&mut self) {
        for i in 0..2 {
            let f = &self.m.f[i];
            if f.disarmed || f.hidden || !matches!(self.held_props[i].as_ref().map(|p| &p.mount), Some(Mount::Club(_))) { continue; }
            if let (Some(c), Some(frame)) = (&mut self.ctrls[i], &mut self.poses[i]) {
                c.apply_sachiko_club_grip(frame);
            }
            let remembered = (|| {
                let prop = self.held_props[i].as_ref()?;
                let Mount::Club(club) = &prop.mount else { return None; };
                let (_, palette) = self.actor_pose(i, self.assets[i].as_ref()?)?;
                // Palm/wrist samples are in model space; final seating and
                // facing cannot influence a wrist-local cache.
                let body = FighterInstance { fighter: prop.art.handle, transform: Mat4::IDENTITY,
                    palette, tint: Vec3::ONE, flash: 0., wardrobe_offset: Vec3::ZERO };
                let (_, axis, wrist, valid) = club.axis(&body)?;
                valid.then(|| wrist.inverse().transform_vector3(axis).normalize_or(Vec3::Y))
            })();
            if let Some(local) = remembered
                && let Some(HeldProp { mount: Mount::Club(club), .. }) = &mut self.held_props[i]
            {
                club.wrist_axis = local;
            }
        }
    }

    pub(super) fn advance_drops(&mut self) {
        for i in 0..2 {
            self.drop_poses[i] =
                self.m
                    .drops
                    .iter()
                    .find(|d| d.owner == i)
                    .map(|d| match self.drop_poses[i] {
                        Some(old) if old.id == d.id => DropPose {
                            ticks: (old.ticks + 1).min(30),
                            ..old
                        },
                        _ => DropPose {
                            id: d.id,
                            x0: self.m.f[i].x as f32,
                            ticks: 1,
                        },
                    });
        }
    }
    pub(super) fn collect_props<'a>(
        &self,
        i: usize,
        body: &FighterInstance<'a>,
        out: &mut Vec<FighterInstance<'a>>,
    ) {
        let Some(prop) = self.held_props[i].as_ref() else {
            return;
        };
        let f = &self.m.f[i];
        if let Some(p) = self.drop_poses[i]
            && let Some(d) = self.m.drops.iter().find(|d| d.owner == i && d.id == p.id)
        {
            let t = f32::from(p.ticks) / 30.;
            let x = p.x0 + (d.x as f32 - p.x0) * t;
            let z = d.z as f32 + 0.2;
            let floor = self.floor.as_ref().and_then(|f| f.at(x, z)).unwrap_or(0.);
            let lift = if p.ticks == 30 {
                0.
            } else {
                (std::f32::consts::PI * t).sin() * 2.2
            };
            let pos = Vec3::new(x, floor + 0.11 + lift, z);
            let rot = if p.ticks == 30 { 0. } else { t * 12. };
            let transform = Mat4::from_rotation_translation(Quat::from_rotation_z(rot), pos)
                * Mat4::from_scale_rotation_translation(
                    Vec3::splat(prop.scale),
                    Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                    prop.art.drop_center * prop.scale - Vec3::Y * 0.11,
                )
                * prop.art.source;
            out.push(rigid(prop.art.handle, transform, body.tint));
        }
        if f.hidden {
            return;
        }
        if let Mount::Blade(s) = &prop.mount
            && let Some(m) = s.hip.at(body)
        {
            out.push(rigid(s.handle, body.transform * m, body.tint));
        }
        if let Some(quiver) = &prop.extra.quiver {
            quiver.draw(body, out);
        }
        if f.disarmed
            || (matches!(prop.mount, Mount::Yari { .. })
                && self
                    .m
                    .projectiles
                    .iter()
                    .any(|p| p.owner == i && p.kind == "spear" && !p.dead))
        {
            return;
        }
        if let Some(bow) = &prop.extra.bow
            && bow.draw(f, body, prop.scale, out).is_some()
        {
            return;
        }
        if let Some(m) = prop.carried(f, body) {
            out.push(rigid(prop.art.handle, m, body.tint));
        }
        if let Some(offhand) = &prop.extra.offhand {
            offhand.draw(body, out);
        }
    }

    pub(super) fn collect_stock_flights(&self, out: &mut Vec<FighterInstance<'_>>) {
        // Projectiles outlive the attack, the string hand, and even a hidden
        // owner. Their sim coordinates remain the only source of travel.
        for p in self.m.projectiles.iter().filter(|p| !p.dead) {
            if let Some(prop) = self.held_props.get(p.owner).and_then(Option::as_ref) {
                prop.extra.flight(p, prop.scale, out);
            }
        }
    }
}
// Walk overlays the authored carry; dash and #468 consume the displayed palms instead.
#[cfg(test)]
mod weapon_tests {
    use super::*;
    use crate::hooks::{Counts, HudState, TickHooks};
    use rokugan_sim::fighter::State;
    fn stage() -> MatchRuntime {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let mut rt = MatchRuntime::start(
            StartParams {
                root: &root,
                motion_root: &crate::motion_root(&root),
                fighters: ["natsuko".into(), "rensei".into()],
                arena: None,
                stage_mode: StageMode::Painted,
                seed: 7,
                difficulty: 0.,
                cpu: [false, false],
                training: Training::Off,
                renderer: None,
                aspect: 1.,
            },
            &mut TickHooks::<kira::DefaultBackend>::new(
                None,
                &mut HudState::default(),
                &mut Counts::default(),
                0,
            ),
        )
        .unwrap();
        rt.rid = [Some(FighterId(0)), Some(FighterId(1))];
        let a = rt.assets[0].as_ref().unwrap();
        rt.held_props[0] = Some(HeldProp::yari(
            a,
            FighterId(2),
            a.rig.bone_index("RightHand").unwrap(),
        ));
        rt.m.phase = "fight";
        rt
    }
    #[test]
    fn yari_walk_tips_with_distance_not_direction_or_wall_time() {
        for face in [-1., 1.] {
            for dir in [-1., 1.] {
                let mut rt = stage();
                rt.m.f[0].to_neutral();
                rt.m.f[0].facing = face;
                rt.update_anim();
                for t in 0..=80 {
                    let f = &mut rt.m.f[0];
                    f.state = State::Walk;
                    f.intent.x = dir;
                    f.sf += 1.;
                    rt.m.pf += 1.;
                    let travel = (t as f64 * 0.02125).min(0.85);
                    f.x = face * dir * travel;
                    rt.update_anim();
                    let (draws, n) = rt.render_instances();
                    let d = draws[n].transform.transform_vector3(Vec3::Y).normalize();
                    assert!(d.x * face as f32 > 0.60);
                    if t >= 14 {
                        let pitch = 0.82
                            - 0.865 * 0.5 * (1. - (travel * std::f64::consts::TAU / 0.85).cos());
                        assert!(
                            (f64::from(d.y.asin()) - pitch).abs() < 0.005,
                            "{face}/{dir}/{t} pitch {} != {pitch}",
                            d.y.asin()
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn yari_dash_and_backhop_seat_on_sampled_palms_in_both_facings() {
        for face in [-1., 1.] {
            for state in [State::Dash, State::Backstep] {
                let mut rt = stage();
                for tick in 0..=15 {
                    let f = &mut rt.m.f[0];
                    f.state = state;
                    f.sf = tick as f64;
                    f.facing = face;
                    f.x += face * 0.08;
                    f.y = if state == State::Backstep {
                        0.07 * (f.sf * std::f64::consts::PI / 15.).sin()
                    } else {
                        0.
                    };
                    rt.m.pf += 1.;
                    rt.update_anim();
                    let (ds, n) = rt.render_instances();
                    let a = rt.assets[0].as_ref().unwrap();
                    let at = |name| {
                        let j = a.rig.bone_index(name).unwrap();
                        (ds[0].transform * ds[0].palette[j] * a.rig.bones[j].inverse_bind.inverse())
                            .w_axis
                            .truncate()
                    };
                    let right = at("RightHand").lerp(at("RightHandMiddle1"), 0.76);
                    let left = at("LeftHand").lerp(at("LeftHandMiddle1"), 0.76);
                    let d = ds[n].transform;
                    assert!(
                        d.w_axis.truncate().distance(right) < 1e-4,
                        "{face}/{state:?}/{tick} right socket"
                    );
                    assert!(
                        d.transform_vector3(Vec3::Y)
                            .normalize()
                            .dot((left - right).normalize())
                            > 0.9999
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod blade_tests {
    use super::*;
    use crate::hooks::{Counts, HudState, TickHooks};
    use rokugan_sim::fighter::NoopHooks;
    fn setup(id: &str) -> MatchRuntime {
        fixture(id, "akuro", 0)
    }

    pub(super) fn fixture(id: &str, opponent: &str, side: usize) -> MatchRuntime {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let mut ids = [id.into(), opponent.into()];
        ids.swap(0, side);
        let mut rt = MatchRuntime::start(
            StartParams {
                root: &root,
                motion_root: &crate::motion_root(&root),
                fighters: ids,
                arena: None,
                stage_mode: StageMode::Painted,
                seed: 7,
                difficulty: 0.,
                cpu: [false, false],
                training: Training::Off,
                renderer: None,
                aspect: 1.,
            },
            &mut TickHooks::<kira::DefaultBackend>::new(
                None,
                &mut HudState::default(),
                &mut Counts::default(),
                0,
            ),
        )
        .unwrap();
        rt.rid = [Some(FighterId(0)), Some(FighterId(1))];
        let a = rt.assets[side].as_ref().unwrap();
        let f = &rt.m.f[side];
        assert!(HeldProp::supported(f));
        let mut n = 2;
        rt.held_props[side] = Some(
            HeldProp::load_with(&root, a, f, |path| {
                let model = RigidAsset::load(&root.join(path)).unwrap();
                let handle = FighterId(n);
                n += 1;
                Ok(Uploaded::new(path, handle, &model))
            })
            .unwrap(),
        );
        rt.m.phase = "fight";
        rt
    }
    #[test]
    fn fitted_blades_seat_draw_and_return_in_both_facings() {
        for id in [
            "rensei", "yasurugi", "sayo", "shizue", "shogen", "mitsue", "chihaya", "katsuo",
        ] {
            let mut rt = setup(id);
            for face in [-1., 1.] {
                rt.m.f[0].facing = face;
                for state in [State::Intro, State::Idle, State::Walk] {
                    rt.m.f[0].state = state;
                    rt.m.pf += 1.;
                    rt.update_anim();
                    let (ds, n) = rt.render_instances();
                    if id == "katsuo" {
                        assert_eq!(ds.len(), n + 1);
                        continue;
                    }
                    assert_eq!(ds.len(), n + 2);
                    assert!(
                        ds[n].transform.abs_diff_eq(ds[n + 1].transform, 1e-5),
                        "{id}/{face}/{state:?} seated"
                    );
                }
                if id == "katsuo" {
                    continue;
                }
                for name in ["heavy", "kick", "sweep"] {
                    let f = &mut rt.m.f[0];
                    f.to_neutral();
                    f.start_normal(name, 1., &mut NoopHooks);
                    let m = f.move_.clone().unwrap();
                    for mf in [0., m.startup + 1., m.total] {
                        rt.m.f[0].mf = mf;
                        rt.m.pf += 1.;
                        rt.update_anim();
                        let (ds, n) = rt.render_instances();
                        let delta = ds[n].transform.w_axis.distance(ds[n + 1].transform.w_axis);
                        if name == "heavy" && mf == m.startup + 1. {
                            assert!(delta > 0.05);
                        } else {
                            assert!(delta < 1e-4, "{id}/{name}/{mf}: {delta}");
                        }
                    }
                }
                let f = &mut rt.m.f[0];
                f.state = State::Win;
                f.sf = 10.;
                assert!(draw(f) > 0.99);
                f.sf = 70.;
                assert_eq!(draw(f), 0.);
            }
        }
    }
    #[test]
    fn mitsue_heavy_draw_keeps_one_authored_blade_on_the_reaching_hand() {
        let mut faults = Vec::new();
        for face in [1., -1.] {
            let mut rt = setup("mitsue");
            for (i, f) in rt.m.f.iter_mut().enumerate() {
                f.to_neutral();
                f.facing = if i == 0 { face } else { -face };
                f.x = -2.2 * f.facing;
            }
            let mut hud = HudState::default();
            let mut counts = Counts::default();
            let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
            for _ in 0..15 {
                rt.tick(&mut NullInput, &mut hooks);
            }
            let seated = |rt: &MatchRuntime| {
                let (ds, n) = rt.render_instances();
                assert_eq!(ds.len(), n + 2);
                assert_eq!(ds[n].fighter, FighterId(3)); // authored saya
                assert_eq!(ds[n + 1].fighter, FighterId(2)); // authored tanto
                assert!(ds[n].transform.abs_diff_eq(ds[n + 1].transform, 2e-5));
            };
            seated(&rt);
            rt.m.f[0].start_normal("heavy", 1., &mut NoopHooks);
            let mut samples = 0;
            for _ in 0..60 {
                let f = &rt.m.f[0];
                if f.state == State::Idle {
                    break;
                }
                if [5., 12., 20., 40.].contains(&f.mf) {
                    samples += 1;
                    let (ds, n) = rt.render_instances();
                    assert_eq!(ds.len(), n + 2);
                    let prop = rt.held_props[0].as_ref().unwrap();
                    let (blade, saya, amount) = prop.blade_capture(f).unwrap();
                    assert_eq!((blade, saya), (FighterId(2), FighterId(3)));
                    let actual = &ds[n + 1];
                    assert_eq!(actual.fighter, blade);
                    assert_eq!(actual.palette, RIGID_PALETTE);
                    assert_eq!(ds[n].fighter, saya);
                    if amount == 1. {
                        let expected = ds[0].transform * prop.grip.at(&ds[0]).unwrap();
                        assert!(actual.transform.abs_diff_eq(expected, 2e-5));
                    } else {
                        assert!((0. ..0.55).contains(&amount));
                        let Mount::Blade(s) = &prop.mount else { unreachable!() };
                        let expected = ds[n].transform * Mat4::from_translation(-Vec3::Y * (amount * s.withdrawal));
                        assert!(actual.transform.abs_diff_eq(expected, 2e-5));
                    }
                    if [12., 20.].contains(&f.mf) {
                        // Once clear of the saya, the reverse-grip edge reads
                        // down from the reaching hand, not up the frozen body
                        // or straight down the camera ray.
                        let tip = actual.transform.transform_point3(Vec3::new(0.008, 0.377, 0.));
                        let origin = actual.transform.w_axis.truncate();
                        let axis = (tip - origin).normalize();
                        let a = rt.assets[0].as_ref().unwrap();
                        let hips = (ds[0].transform * Socket::new(a, "Hips").unwrap().at(&ds[0]).unwrap()).w_axis.truncate();
                        let reach = (origin.x - hips.x) * face as f32;
                        let pitch_limit = if f.mf == 12. { -0.20 } else { -0.35 };
                        eprintln!("Mitsue {face:+} mf{}: handle {:?}, grip {origin:?}, tip {tip:?}, reach {reach:.4}", f.mf, actual.fighter);
                        if !(reach > 0.18 && axis.y < pitch_limit && axis.z > 0.20) {
                            faults.push(format!("{face:+}/mf{}: unreadable draw geometry: reach {reach:.4}, mounted +Y {axis:?}", f.mf));
                        }
                    }
                }
                rt.tick(&mut NullInput, &mut hooks);
            }
            assert_eq!(samples, 4);
            assert_eq!(rt.m.f[0].state, State::Idle);
            seated(&rt);
        }
        assert!(faults.is_empty(), "{faults:?}");
    }

    #[test]
    fn disarm_keeps_the_saya_and_draws_one_drop_until_pickup() {
        let mut rt = setup("rensei");
        let mut hud = HudState::default();
        let mut counts = Counts::default();
        let mut h = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        rt.m.f[0].to_neutral();
        rt.m.disarm(0, &mut h);
        rt.update_anim();
        for _ in 0..30 {
            rt.advance_drops();
        }
        let (ds, n) = rt.render_instances();
        assert_eq!(ds.len(), n + 2);
        assert_eq!(ds[n].fighter, FighterId(2));
        assert_eq!(ds[n + 1].fighter, FighterId(3));
        let landed = ds[n].transform;
        let d = &rt.m.drops[0];
        assert!((landed.w_axis.z - (d.z as f32 + 0.2)).abs() < 1e-5);
        assert_eq!(rt.render_instances().0[n].transform, landed);
        rt.m.f[0].x = d.x;
        rt.m.f[0].z = d.z;
        rt.tick(&mut NullInput, &mut h);
        assert!(!rt.m.f[0].disarmed && rt.m.drops.is_empty());
        let (ds, n) = rt.render_instances();
        assert_eq!(ds.len(), n + 2);
        assert!(ds[n].transform.abs_diff_eq(ds[n + 1].transform, 1e-5));
    }
}

#[cfg(test)]
mod contact_tests;
#[cfg(test)]
mod heavy_mount_packets;
#[cfg(test)]
mod idle_mount_tests;

#[cfg(test)]
mod stock_props_tests {
    use super::*;

    #[test]
    fn frozen_stock_props_load_and_bind_on_every_native_rig() {
        use crate::hooks::{Counts, HudState, TickHooks};
        use rokugan_sim::fighter::NoopHooks;

        // Independent oracle: (loaded GLB suffixes, visible draw order in idle).
        let cases: [(&str, &[&str], &[usize]); 15] = [
            ("tamotsu", &["scimitar", "yumi", "arrow", "quiver"], &[3, 0]),
            ("gendo", &["bo", "jitte"], &[0, 1]),
            ("haruki", &["bo"], &[0]),
            ("sachiko", &["tetsubo"], &[0]),
            ("natsuko", &["yari"], &[0]),
            ("rensei", &["katana", "saya"], &[1, 0]),
            ("shizue", &["katana", "saya"], &[1, 0]),
            ("mitsue", &["tanto", "saya", "shuriken"], &[1, 0]),
            ("sayo", &["katana", "saya"], &[1, 0]),
            ("yosai", &[], &[]),
            ("yasurugi", &["katana", "saya"], &[1, 0]),
            ("shogen", &["katana", "saya"], &[1, 0]),
            ("akuro", &[], &[]),
            ("chihaya", &["kodachi", "saya"], &[1, 0]),
            ("katsuo", &["nodachi"], &[0]),
        ];
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        for (id, files, idle) in cases {
            let mut hud = HudState::default();
            let mut counts = Counts::default();
            let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
            let mut rt = MatchRuntime::start(
                StartParams {
                    root: &root,
                    motion_root: &crate::motion_root(&root),
                    fighters: [id.into(), "yosai".into()],
                    arena: None,
                    stage_mode: StageMode::Painted,
                    seed: 7,
                    difficulty: 0.,
                    cpu: [false; 2],
                    training: Training::Off,
                    renderer: None,
                    aspect: 1.,
                },
                &mut hooks,
            )
            .unwrap();
            rt.rid = [Some(FighterId(0)), Some(FighterId(1))];
            let a = rt.assets[0].as_ref().unwrap();
            assert_eq!(a.outfit_id(), None);
            let f = &rt.m.f[0];
            let mut seen = Vec::new();
            let load = |path: &str| {
                let handle = FighterId(seen.len() + 2);
                let model = RigidAsset::load(&root.join(path)).unwrap();
                let (lo, hi) = model.bounds();
                assert!(
                    lo.is_finite() && hi.is_finite() && hi.cmpgt(lo).all(),
                    "{path}"
                );
                seen.push(path.to_owned());
                Ok(Uploaded::new(path, handle, &model))
            };
            assert_eq!(HeldProp::supported(f), !files.is_empty(), "{id}");
            if HeldProp::supported(f) {
                rt.held_props[0] = Some(HeldProp::load_with(&root, a, f, load).unwrap());
            }
            let want: Vec<_> = files
                .iter()
                .map(|s| format!("art/True3d/{id}/weapons/{id}_{s}.glb"))
                .collect();
            assert_eq!(seen, want, "{id}");
            rt.m.phase = "fight";
            let draws = |rt: &MatchRuntime, parts: &[usize]| {
                let (draws, bodies) = rt.render_instances();
                assert_eq!(bodies, 2, "{id}");
                assert_eq!(draws.len(), bodies + parts.len(), "{id}: {:?}", parts);
                for (inst, &n) in draws[bodies..].iter().zip(parts) {
                    assert_eq!(inst.fighter, FighterId(n + 2), "{id}");
                    assert!(
                        inst.transform.is_finite() && inst.transform.determinant().abs() > 1e-6,
                        "{id}"
                    );
                }
                draws[bodies..]
                    .iter()
                    .map(|d| d.transform)
                    .collect::<Vec<_>>()
            };
            for face in [-1., 1.] {
                rt.m.f[0].to_neutral();
                rt.m.f[0].facing = face;
                rt.m.pf += 1.; // Native playback caches the displayed pose for the current tick.
                rt.update_anim();
                let mounted = draws(&rt, idle);
                for matrix in &mounted {
                    assert_eq!(matrix.determinant().signum(), face as f32, "{id}");
                }
                let asset = rt.assets[0].as_ref().unwrap();
                let (scene, _) = rt.render_instances();
                let body = &scene[0];
                let socket = |name| {
                    let j = asset.rig.bone_index(name).unwrap();
                    body.transform * body.palette[j] * asset.rig.bones[j].inverse_bind.inverse()
                };
                let joint = |name| socket(name).w_axis.truncate();
                let right = |w| joint("RightHand").lerp(joint("RightHandMiddle1"), w);
                let close =
                    |a: Vec3, b: Vec3| assert!(a.abs_diff_eq(b, 2e-5), "{id}/{face}: {a} != {b}");
                match id {
                    "tamotsu" => {
                        close(
                            mounted[0].w_axis.truncate(),
                            socket("Spine2").transform_point3(
                                Vec3::new(0.09, -0.04, -0.155) * asset.bind_scale(),
                            ),
                        );
                        close(
                            mounted[1].transform_point3(Vec3::new(
                                0.580_110_9,
                                0.598_701_5,
                                0.022_705_49,
                            )),
                            right(0.83),
                        );
                    }
                    "gendo" => {
                        close(mounted[0].w_axis.truncate(), right(0.83));
                        close(
                            mounted[1].w_axis.truncate(),
                            joint("LeftHand").lerp(joint("LeftHandMiddle1"), 0.83),
                        );
                    }
                    "haruki" => close(
                        mounted[0].w_axis.truncate(),
                        socket("RightHand")
                            .transform_point3(Vec3::new(-0.027_117, -0.092_249, 0.022_275)),
                    ),
                    "sachiko" => close(mounted[0].transform_point3(Vec3::Y * 0.15), right(0.72)),
                    "natsuko" => close(
                        mounted[0].w_axis.truncate(),
                        socket("RightHand").transform_point3(YARI_GRIP * asset.bind_scale()),
                    ),
                    "katsuo" => close(mounted[0].w_axis.truncate(), right(0.83)),
                    "yosai" | "akuro" => assert!(mounted.is_empty()),
                    _ => {
                        close(mounted[0].w_axis.truncate(), mounted[1].w_axis.truncate());
                        assert!(
                            mounted[0].w_axis.truncate().distance(joint("Hips")) < 0.30,
                            "{id}"
                        );
                    }
                }
            }
            if id == "gendo" || id == "tamotsu" {
                rt.m.f[0].disarmed = true;
                draws(&rt, if id == "tamotsu" { &[3] } else { &[] });
                rt.m.f[0].disarmed = false;
            }
            if id == "gendo" {
                let primary = rt.held_props[0].as_ref().unwrap().art;
                rt.held_props[0] = Some(
                    HeldProp::load_with(&root, rt.assets[0].as_ref().unwrap(), &rt.m.f[0], |path| {
                        if path.ends_with("gendo_jitte.glb") {
                            Err("missing offhand fixture".into())
                        } else {
                            Ok(primary)
                        }
                    })
                    .unwrap(),
                );
                draws(&rt, &[0]);
            }
            if id == "tamotsu" {
                let shot = rt.m.f[0]
                    .def
                    .specials
                    .iter()
                    .find(|s| s.id == "horsearcher")
                    .unwrap();
                rt.m.f[0].start_special(shot, 1., false, &mut NoopHooks);
                rt.m.f[0].mf = shot.startup - 1.;
                rt.m.pf += 1.;
                rt.update_anim();
                let drawing = draws(&rt, &[3, 1, 2]);
                let (scene, _) = rt.render_instances();
                let a = rt.assets[0].as_ref().unwrap();
                let at = |name| {
                    let j = a.rig.bone_index(name).unwrap();
                    (scene[0].transform
                        * scene[0].palette[j]
                        * a.rig.bones[j].inverse_bind.inverse())
                    .w_axis
                    .truncate()
                };
                let l = at("LeftHand").lerp(at("LeftHandMiddle1"), 0.76);
                let r = at("RightHand").lerp(at("RightHandMiddle1"), 0.76);
                assert!(drawing[1].w_axis.truncate().abs_diff_eq(l, 2e-5));
                assert!(
                    drawing[2]
                        .transform_point3(Vec3::Y * -0.14)
                        .abs_diff_eq(r, 2e-5)
                );
                assert_eq!(
                    drawing,
                    draws(&rt, &[3, 1, 2]),
                    "duplicate render is stable"
                );
                rt.m.f[0].mf = shot.startup;
                draws(&rt, &[3, 1]);
                rt.m.spawn_projectile(0, &shot.proj.unwrap(), 1., false, false, &mut hooks);
                let shots = draws(&rt, &[3, 1, 2]);
                let projectile = &rt.m.projectiles[0];
                assert!((shots[2].w_axis.z - (projectile.z as f32 + 0.3)).abs() < 1e-5);
            } else if id == "mitsue" {
                let throw = rt.m.f[0]
                    .def
                    .specials
                    .iter()
                    .find(|s| s.id == "shuriken")
                    .unwrap();
                rt.m.spawn_projectile(0, &throw.proj.unwrap(), 1., false, false, &mut hooks);
                draws(&rt, &[1, 0, 2, 2, 2]);
            }
        }
    }
}
