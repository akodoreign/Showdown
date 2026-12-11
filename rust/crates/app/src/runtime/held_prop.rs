use super::*;
use glam::Quat;
use rokugan_render::assets::RigidAsset;
use rokugan_sim::fighter::{Fighter, State};

const YARI: &str = "art/True3d/natsuko/weapons/natsuko_yari.glb";
const YARI_GRIP: Vec3 = Vec3::new(-0.02332, -0.11555, 0.03289);
const YARI_BARREL: Vec3 = Vec3::new(0.8234, -0.5281, 0.2075);
const RIGID_PALETTE: &[Mat4] = &[Mat4::IDENTITY];

#[derive(Clone, Copy)]
pub(super) struct Uploaded {
    handle: FighterId,
    drop_center: Vec3,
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
struct Saya {
    handle: FighterId,
    hip: Socket,
    withdrawal: f32,
}
enum Mount {
    Yari { palms: Option<[Socket; 4]> },
    Blade(Option<Saya>),
}
pub(super) struct HeldProp {
    art: Uploaded,
    grip: Socket,
    mount: Mount,
    scale: f32,
}
fn smooth(u: f64) -> f64 {
    let u = u.clamp(0., 1.);
    u * u * (3. - 2. * u)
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
    let (lo, hi) = model.bounds(); // Bounds after quarter-turn about Z: X=-Y, Y=X.
    let art = Uploaded {
        handle: r.add_rigid_accessory(path, &model),
        drop_center: Vec3::new((lo.y + hi.y) * 0.5, -lo.x, 0.),
    };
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
        )
    }
    pub(super) fn load(
        root: &Path,
        a: &FighterAsset,
        f: &Fighter,
        r: &mut Renderer,
        mut cache: Option<&mut RenderCache>,
    ) -> Result<Self, String> {
        let id = f.def.id;
        let weapon = f.def.weapon;
        if weapon == "yari" {
            let art = upload(YARI, root, r, cache)?;
            let socket = a.rig.bone_index("RightHand").ok_or("missing RightHand")?;
            let mut p = Self::yari(a, art.handle, socket);
            p.art = art;
            return Ok(p);
        }
        let path = |part| format!("art/True3d/{id}/weapons/{id}_{part}.glb");
        let art = upload(&path(weapon), root, r, cache.as_deref_mut())?;
        let saya = if weapon == "nodachi" {
            None
        } else {
            Some(upload(&path("saya"), root, r, cache)?.handle)
        };
        Self::blade(a, id, art, saya)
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
            },
            grip,
            mount: Mount::Yari { palms },
            scale,
        }
    }
    fn blade(
        a: &FighterAsset,
        id: &str,
        art: Uploaded,
        saya: Option<FighterId>,
    ) -> Result<Self, String> {
        let scale = a.bind_scale();
        let mut grip = Socket::new(a, "RightHand").ok_or("missing RightHand")?;
        let digit = |n| {
            Socket::new(a, n)
                .map(|s| grip.1.inverse().transform_point3(s.1.w_axis.truncate()))
                .ok_or("missing blade grip digit")
        };
        let pos = digit("RightHandMiddle1")? * 0.83;
        let dir = (digit("RightHandThumb1")? - digit("RightHandPinky1")?).normalize();
        grip.1 *= Mat4::from_scale_rotation_translation(
            Vec3::splat(scale),
            Quat::from_rotation_arc(Vec3::Y, dir),
            pos,
        );
        let saya = if let Some(handle) = saya {
            let (pos, withdrawal) = match id {
                "mitsue" => (Vec3::new(0.225, 0.035, 0.074), 0.326),
                "chihaya" => (Vec3::new(0.193, 0.045, 0.077), 0.495),
                "sayo" => (Vec3::new(0.181, 0.045, 0.100), 0.849),
                _ => (Vec3::new(0.205, 0.018, 0.027), 0.849),
            };
            let mut hip = Socket::new(a, "Hips").ok_or("missing hip for saya")?;
            hip.1 *= Mat4::from_scale_rotation_translation(
                Vec3::splat(scale),
                Quat::from_rotation_x(-2.10),
                pos * scale,
            );
            Some(Saya {
                handle,
                hip,
                withdrawal,
            })
        } else {
            None
        };
        Ok(Self {
            art,
            grip,
            mount: Mount::Blade(saya),
            scale,
        })
    }
    fn carried(&self, f: &Fighter, body: &FighterInstance<'_>) -> Option<Mat4> {
        let held = self.grip.at(body)?;
        let local = match &self.mount {
            Mount::Yari { palms: Some(palms) }
                if matches!(f.state, State::Dash | State::Backstep) =>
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
            Mount::Blade(Some(s)) => {
                let d = draw(f);
                if d >= 0.999 {
                    held
                } else {
                    let seated =
                        s.hip.at(body)? * Mat4::from_translation(-Vec3::Y * (d * s.withdrawal));
                    let w = smooth(f64::from((d - 0.55) / 0.45)) as f32;
                    let (_, a, p) = seated.to_scale_rotation_translation();
                    let (_, b, q) = held.to_scale_rotation_translation();
                    Mat4::from_scale_rotation_translation(
                        Vec3::splat(self.scale),
                        a.slerp(b, w),
                        p.lerp(q, w),
                    )
                }
            }
            _ => held,
        };
        Some(body.transform * local)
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
    ticks: u8,
}
impl MatchRuntime {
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
                );
            out.push(rigid(prop.art.handle, transform, body.tint));
        }
        if f.hidden {
            return;
        }
        if let Mount::Blade(Some(s)) = &prop.mount
            && let Some(m) = s.hip.at(body)
        {
            out.push(rigid(s.handle, body.transform * m, body.tint));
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
        if let Some(m) = prop.carried(f, body) {
            out.push(rigid(prop.art.handle, m, body.tint));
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
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let mut rt = MatchRuntime::start(
            StartParams {
                root: &root,
                motion_root: &crate::motion_root(&root),
                fighters: [id.into(), "akuro".into()],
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
        let f = &rt.m.f[0];
        assert!(HeldProp::supported(f));
        let path = root.join(format!("art/True3d/{id}/weapons/{id}_{}.glb", f.def.weapon));
        let (lo, hi) = RigidAsset::load(&path).unwrap().bounds();
        let art = Uploaded {
            handle: FighterId(2),
            drop_center: Vec3::new((lo.y + hi.y) / 2., -lo.x, 0.),
        };
        let saya = (id != "katsuo").then_some(FighterId(3));
        if saya.is_some() {
            assert!(
                root.join(format!("art/True3d/{id}/weapons/{id}_saya.glb"))
                    .is_file()
            );
        }
        rt.held_props[0] = Some(HeldProp::blade(a, id, art, saya).unwrap());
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
