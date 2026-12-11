//! Opt-in parity strips for equipment transitions, driven by real match ticks.
use super::{ASPECT, Facing, GalleryView, filename, path_for, publish};
use crate::hooks::{Counts, HudState, TickHooks};
use crate::runtime::{MatchRuntime, StageMode, StartParams, held_prop::HeldProp};
use rokugan_anim::pose::PoseFrame;
use rokugan_render::gpu::{FighterId, Renderer};
use rokugan_sim::{
    data::ROSTER,
    fighter::State,
    input::{InputSource, RawPad},
    matchsim::Training,
    model::FighterDef,
};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

const DUMMY: &str = "akuro";
const STAGE: &str = "kakita_garden";
const DRAW: &str = "weapon-draw-resheath";
const DROP: &str = "weapon-drop-pickup";

struct Request {
    fighter: &'static FighterDef,
    faces: &'static [Facing],
    seed: u32,
    output: PathBuf,
    png: bool,
}

impl Request {
    fn parse(args: &[String]) -> Result<Self, String> {
        let [flag, id, rest @ ..] = args else {
            return Err("--weapon-capture needs a fighter ID and an output directory".into());
        };
        if flag != "--weapon-capture" {
            return Err(
                "--weapon-capture ID must come first and cannot be combined with other modes"
                    .into(),
            );
        }
        let fighter = ROSTER
            .iter()
            .find(|f| f.id == id && matches!(f.weapon, "katana" | "tanto" | "kodachi"))
            .ok_or_else(|| format!("{id:?} is not a fighter with a mounted hip saya"))?;
        let mut faces: Option<&[Facing]> = None;
        let mut seed = None;
        let mut output = None;
        for pair in rest.chunks(2) {
            let [key, value] = pair else {
                return Err(format!("{} needs a value", pair[0]));
            };
            match key.as_str() {
                "--facing" if faces.is_none() => {
                    faces = Some(match value.as_str() {
                        "left" => &[Facing::Left],
                        "right" => &[Facing::Right],
                        "both" => &[Facing::Left, Facing::Right],
                        _ => return Err("--facing expects left, right, or both".into()),
                    })
                }
                "--seed" if seed.is_none() => {
                    seed = Some(value.parse().map_err(|_| "--seed expects a u32")?)
                }
                "--png-dir" | "--receipt-dir" if output.is_none() && !value.is_empty() => {
                    output = Some((PathBuf::from(value), key == "--png-dir"));
                }
                _ => {
                    return Err(format!(
                        "unexpected, duplicate or conflicting argument: {key} {value}"
                    ));
                }
            }
        }
        let (output, png) =
            output.ok_or("specify exactly one of --receipt-dir (CPU) or --png-dir (GPU)")?;
        Ok(Self {
            fighter,
            faces: faces.unwrap_or(&[Facing::Left, Facing::Right]),
            seed: seed.unwrap_or(7),
            output,
            png,
        })
    }
}

/// `None` leaves the established preview, smoke, and window entry points alone.
pub fn capture_from_args(args: &[String]) -> Option<Result<usize, String>> {
    args.iter()
        .any(|a| a == "--weapon-capture")
        .then(|| Request::parse(args).and_then(run))
}

#[derive(Clone, Copy, Default)]
struct Pads([RawPad; 2]);
impl InputSource for Pads {
    fn pressed(&mut self, player: i32, key: &str) -> bool {
        let p = self.cur(player);
        // C/D are only used as single-tick pulses, following a neutral tick.
        (key == "C" && p.c) || (key == "D" && p.d)
    }
    fn cur(&mut self, player: i32) -> RawPad {
        self.0[(player - 1) as usize]
    }
}
fn walk(dx: f64) -> RawPad {
    RawPad {
        left: dx < 0.,
        right: dx > 0.,
        ..RawPad::default()
    }
}

struct Replay {
    rt: MatchRuntime,
    view: GalleryView,
    tick: u64,
    hud: HudState,
    counts: Counts,
}
impl Replay {
    fn step(&mut self, mut pads: Pads) {
        self.tick += 1;
        self.rt.tick(
            &mut pads,
            &mut TickHooks::<kira::DefaultBackend>::new(
                None,
                &mut self.hud,
                &mut self.counts,
                self.tick,
            ),
        );
        self.view.tick(&self.rt.m);
    }

    fn seek(
        &mut self,
        beat: &str,
        pads: Pads,
        reached: impl Fn(&MatchRuntime) -> bool,
    ) -> Result<(), String> {
        // A multi-hit super can restart knockdown and spend many wall ticks in
        // hitstop. Give the sequence room to finish naturally, but never hang.
        for _ in 0..600 {
            if reached(&self.rt) {
                return Ok(());
            }
            self.step(pads);
        }
        if reached(&self.rt) {
            return Ok(());
        }
        let [f, dummy] = &self.rt.m.f;
        Err(format!(
            "{beat} not reached by tick {}: subject {} (mf {}, disarmed {}), opponent {}",
            self.tick,
            f.state.as_str(),
            f.mf,
            f.disarmed,
            dummy.state.as_str()
        ))
    }

    fn draw(
        &mut self,
        mut sample: impl FnMut(&Self, &str) -> Result<(), String>,
    ) -> Result<(), String> {
        for _ in 0..15 {
            self.step(Pads::default());
        }
        sample(self, "seated-before")?;
        self.step(Pads([
            RawPad {
                c: true,
                ..RawPad::default()
            },
            RawPad::default(),
        ]));
        // Use the mounting code's actual draw amount, not gallery slot ordinals.
        let amount = |rt: &MatchRuntime| {
            rt.held_props[0]
                .as_ref()
                .unwrap()
                .blade_capture(&rt.m.f[0])
                .unwrap()
                .2
        };
        self.seek("draw", Pads::default(), |rt| {
            (0.35..0.75).contains(&amount(rt))
        })?;
        sample(self, "draw")?;
        self.seek("drawn", Pads::default(), |rt| amount(rt) == 1.)?;
        sample(self, "drawn")?;
        self.seek("recovery", Pads::default(), |rt| {
            rt.m.f[0]
                .move_
                .as_ref()
                .is_some_and(|m| rt.m.f[0].mf > m.startup + m.active)
        })?;
        sample(self, "recovery")?;
        self.seek("resheath", Pads::default(), |rt| {
            (0.15..0.55).contains(&amount(rt))
        })?;
        sample(self, "resheath")?;
        self.seek("seated-after", Pads::default(), |rt| {
            rt.m.f[0].state == State::Idle
        })?;
        sample(self, "seated-after")
    }

    fn drop(
        &mut self,
        mut sample: impl FnMut(&Self, &str) -> Result<(), String>,
    ) -> Result<(), String> {
        let [f, dummy] = &self.rt.m.f;
        self.seek(
            "opponent in range",
            Pads([RawPad::default(), walk(f.x - dummy.x)]),
            |rt| (rt.m.f[0].x - rt.m.f[1].x).abs() <= 1.1,
        )?;
        self.step(Pads::default());
        sample(self, "armed-before")?;

        // Pinned JS and Rust disarm on a surviving unblocked super hit. Use
        // the real rage grant, C+D edge, hit resolution and pickup distance.
        self.rt.m.gain_rage(
            1,
            100.,
            &mut TickHooks::<kira::DefaultBackend>::new(
                None,
                &mut self.hud,
                &mut self.counts,
                self.tick,
            ),
        );
        self.step(Pads([
            RawPad::default(),
            RawPad {
                c: true,
                d: true,
                ..RawPad::default()
            },
        ]));
        self.seek("drop", Pads::default(), |rt| {
            rt.m.f[0].weapon_drop.is_some()
        })?;
        sample(self, "drop")?;
        let age = |rt: &MatchRuntime| rt.drop_poses[0].map(|p| p.ticks);
        self.seek("arc-apex", Pads::default(), |rt| age(rt) == Some(15))?;
        sample(self, "arc-apex")?;
        self.seek("landed", Pads::default(), |rt| age(rt) == Some(30))?;
        sample(self, "landed")?;
        self.seek("free to walk", Pads::default(), |rt| {
            rt.m.f.iter().all(|f| f.free() && f.grounded())
        })?;
        // Clear the pickup lane using ordinary depth input. Otherwise body
        // separation can push the subject back outside the pickup radius on
        // the very tick the in-update distance check already succeeded.
        self.seek(
            "clear pickup lane",
            Pads([
                RawPad::default(),
                RawPad {
                    depth: Some(-1.),
                    ..RawPad::default()
                },
            ]),
            |rt| (rt.m.f[0].z - rt.m.f[1].z).abs() >= 0.7,
        )?;
        let f = &self.rt.m.f[0];
        let d = self
            .rt
            .m
            .drops
            .iter()
            .find(|d| Some(d.id) == f.weapon_drop && d.owner == 0)
            .ok_or("weapon disappeared before the pickup approach")?;
        let pads = Pads([walk(d.x - f.x), RawPad::default()]);
        self.step(pads);
        if !self.rt.m.f[0].disarmed || self.rt.m.f[0].state != State::Walk {
            return Err("pickup approach did not start in disarmed walk".into());
        }
        sample(self, "approach")?;
        self.seek("pickup", pads, |rt| {
            !rt.m.f[0].disarmed
                && rt.m.f[0].weapon_drop.is_none()
                && rt.m.drops.iter().all(|d| d.owner != 0)
        })?;
        sample(self, "pickup")
    }
}

fn run(req: Request) -> Result<usize, String> {
    let root = crate::app_root().ok_or("set ROKUGAN_ROOT to an asset tree")?;
    let mut frames = 0;
    for &face in req.faces {
        for clip in [DRAW, DROP] {
            let dir = path_for(&req.output, req.fighter.id, face, clip);
            if dir.exists() {
                return Err(format!(
                    "strip already exists: {} (choose a fresh output root)",
                    dir.display()
                ));
            }
        }
    }
    for &face in req.faces {
        let mut renderer = if req.png {
            let mut r =
                Renderer::headless(1280, 720).map_err(|e| format!("headless renderer: {e}"))?;
            r.shadows = std::env::var_os("ROKUGAN_NO_SHADOWS").is_none();
            Some(r)
        } else {
            None
        };
        let mut hud = HudState::default();
        let mut counts = Counts::default();
        let mut rt = MatchRuntime::start(
            StartParams {
                root: &root,
                motion_root: &crate::motion_root(&root),
                fighters: [req.fighter.id.into(), DUMMY.into()],
                arena: Some(STAGE),
                stage_mode: StageMode::Painted,
                seed: req.seed,
                difficulty: 0.,
                cpu: [false, false],
                training: Training::Off,
                renderer: renderer.as_mut(),
                aspect: ASPECT,
            },
            &mut TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0),
        )?;
        if renderer.is_none() {
            rt.rid = [Some(FighterId(0)), Some(FighterId(1))];
            let a = rt.assets[0].as_ref().ok_or("subject body missing")?;
            // Fixed dummy Akuro is unarmed; only the subject has a held mount.
            rt.held_props[0] = Some(HeldProp::load_cpu(&root, a, &rt.m.f[0], &mut 2)?);
        } else if rt.arena_id.is_none() {
            return Err("stage upload failed".into());
        }
        if rt.rid.iter().any(Option::is_none)
            || rt.ctrls.iter().any(Option::is_none)
            || rt.held_props[0]
                .as_ref()
                .and_then(|p| p.blade_capture(&rt.m.f[0]))
                .is_none()
        {
            return Err("missing bound actor or hip blade".into());
        }
        // Install only the initial fight fixture, like preview's contact driver.
        // From this point on, MatchRuntime owns all movement, clocks and events.
        rt.m.phase = "fight";
        for (f, facing) in rt.m.f.iter_mut().zip([face.sign(), -face.sign()]) {
            f.x = -2.2 * facing;
            f.facing = facing;
            f.to_neutral();
        }
        let mut replay = Replay {
            rt,
            view: GalleryView::new(),
            tick: 0,
            hud,
            counts,
        };
        for clip in [DRAW, DROP] {
            let dir = path_for(&req.output, req.fighter.id, face, clip);
            publish(&dir, |temp| {
                let mut packets = Vec::new();
                let mut sample = |r: &Replay, beat: &str| {
                    let (instances, bodies) = r.rt.render_instances();
                    let camera = r.view.fight(&r.rt.m);
                    let file = filename(packets.len() as u32);
                    let packet = packet(r, beat, face, &instances[bodies..], camera,
                        renderer.as_ref().map(|_| file.as_str()))?;
                    if let Some(raster) = renderer.as_mut() {
                        let scene = r.rt.scene(camera, &instances, r.tick as f32 / 60.);
                        raster.render_to_png(&scene, &temp.join(file)).map_err(|e| e.to_string())?;
                    }
                    packets.push(packet);
                    Ok(())
                };
                if clip == DRAW { replay.draw(&mut sample)?; } else { replay.drop(&mut sample)?; }
                let receipt = json!({"fighter":req.fighter.id, "dummy":DUMMY, "stage":STAGE, "clip":clip,
                    "seed":req.seed, "size":[1280,720], "initial_facing":face.label(), "frames":packets});
                fs::write(temp.join("strip.json"), serde_json::to_vec_pretty(&receipt).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
                frames += packets.len();
                Ok(())
            }).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }
    Ok(frames)
}

fn packet(
    r: &Replay,
    beat: &str,
    face: Facing,
    props: &[rokugan_render::gpu::FighterInstance<'_>],
    camera: rokugan_render::camera::Camera,
    file: Option<&str>,
) -> Result<Value, String> {
    let rt = &r.rt;
    let [f, opponent] = &rt.m.f;
    if f.facing != face.sign()
        || !rt
            .poses
            .iter()
            .all(|p| p.as_ref().is_some_and(PoseFrame::is_finite))
    {
        return Err(format!(
            "{beat} at tick {}: wrong facing or missing/non-finite actor pose",
            r.tick
        ));
    }
    let (blade_id, saya_id, amount) = rt.held_props[0].as_ref().unwrap().blade_capture(f).unwrap();
    let unique = |id| {
        let mut matching = props.iter().filter(|i| i.fighter == id);
        matching
            .next()
            .filter(|i| i.transform.is_finite() && matching.next().is_none())
            .map(|i| i.transform)
    };
    let blade = unique(blade_id).ok_or("missing, non-finite, or duplicate blade packet")?;
    let saya = unique(saya_id).ok_or("missing, non-finite, or duplicate saya packet")?;
    let drop = rt.m.drops.iter().find(|d| d.owner == 0);
    let visual_tick = rt.drop_poses[0].map(|p| p.ticks);
    if f.disarmed != drop.is_some()
        || f.weapon_drop != drop.map(|d| d.id)
        || drop.is_some() != visual_tick.is_some()
    {
        return Err("blade packet is not synchronized with the sim drop record".into());
    }
    let source = if drop.is_some() {
        "sim-drop"
    } else if amount == 0. {
        "hip-saya"
    } else if amount >= 0.999 {
        "right-hand"
    } else {
        "draw-blend"
    };
    let pose = rt.poses[0].as_ref().unwrap();
    let selection = rt.ctrls[0].as_ref().unwrap().selection();
    Ok(
        json!({"file": file, "beat":beat, "tick":r.tick, "seconds":r.tick as f32 / 60.,
            "world":[f.x,f.y,f.z], "facing":f.facing, "state":f.state.as_str(), "state_frame":f.sf, "hp":f.hp,
            "move":f.move_.as_ref().map(|m| m.name), "move_frame":f.move_.as_ref().map(|_| f.mf),
            "opponent_move":opponent.move_.as_ref().map(|m| m.name), "opponent_super":opponent.move_.as_ref().is_some_and(|m| m.super_move),
            "source":pose.clip, "clip_seconds":selection.clip_time, "gap":selection.gap, "note":selection.note,
            "disarmed":f.disarmed, "weapon_drop":f.weapon_drop,
            "drop":drop.map(|d| json!({"id":d.id, "owner":d.owner, "x":d.x, "z":d.z, "sim_t":d.t})),
            "drop_visual_tick":visual_tick, "draw_amount":amount, "blade_source":source,
            "blade_transform":blade.to_cols_array(), "saya_transform":saya.to_cols_array(),
            "blade_screen":camera.project(blade.w_axis.truncate(), ASPECT).map(|uv| uv.to_array()),
            "camera_eye":camera.eye.to_array(), "camera_target":camera.target.to_array(),
        }),
    )
}
