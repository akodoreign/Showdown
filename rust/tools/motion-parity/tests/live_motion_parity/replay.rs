//! Replays the physical pad tape through Match and the native controller. The
//! audition path is separate: only folders that the native gallery can bind
//! are compared; a JS-only legacy ID is missing coverage, never a passing clip.
use super::{
    native::{NoIo, bind_nodes, pack},
    *,
};
use rokugan_anim::{
    controller::{AnimationController, MatchContext},
    library::MotionLibrary,
    pose::PoseFrame,
};
use rokugan_scene::rig::Rig as NativeRig;
use rokugan_sim::{
    data,
    fighter::State,
    input::{InputSource, RawPad},
    matchsim::{Match, MatchOpts},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path},
};

struct Tape {
    prev: [RawPad; 2],
    cur: [RawPad; 2],
}
impl Tape {
    fn new() -> Self {
        Self {
            prev: [RawPad::default(); 2],
            cur: [RawPad::default(); 2],
        }
    }
    fn advance(&mut self, p: &Value) {
        self.prev = self.cur;
        let p = p.as_array().expect("recorded physical pads");
        assert_eq!(p.len(), 2);
        for (dst, v) in self.cur.iter_mut().zip(p) {
            let b = |key| match &v[key] {
                Value::Null => false,
                x => x.as_bool().expect("boolean pad field"),
            };
            assert!(
                v.as_object().unwrap().keys().all(|k| [
                    "up",
                    "down",
                    "left",
                    "right",
                    "A",
                    "B",
                    "C",
                    "D",
                    "hk",
                    "hkPressed",
                    "evade",
                    "depth"
                ]
                .contains(&k.as_str())),
                "unknown pad field: {v}"
            );
            *dst = RawPad {
                up: b("up"),
                down: b("down"),
                left: b("left"),
                right: b("right"),
                a: b("A"),
                b: b("B"),
                c: b("C"),
                d: b("D"),
                hk: b("hk"),
                hk_pressed: b("hkPressed"),
                evade: b("evade"),
                depth: v["depth"].as_f64(),
                ..RawPad::default()
            };
        }
    }
}
impl InputSource for Tape {
    fn cur(&mut self, p: i32) -> RawPad {
        self.cur[(p - 1) as usize]
    }
    fn pressed(&mut self, p: i32, btn: &str) -> bool {
        let button = |pad: RawPad| match btn {
            "A" => pad.a,
            "B" => pad.b,
            "C" => pad.c,
            "D" => pad.d,
            "evade" => pad.evade,
            "start" => pad.start,
            "back" => pad.back,
            _ => panic!("unknown press: {btn}"),
        };
        let i = (p - 1) as usize;
        button(self.cur[i]) && !button(self.prev[i])
    }
}

// An allowlist is not another tolerance. Only the documented wave-12
// *procedural* active attack, matching the witnessed strength and facing,
// may accept joint rotational deltas. It can't waive a clock/join/FK error,
// another provider, entry before attack, return to idle, or a different attack.
fn wave12_rows() -> impl Iterator<Item = Vec<&'static str>> {
    include_str!("../../../../crates/anim/tests/controller/special_witness.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split_whitespace().collect())
        .filter(|x: &Vec<_>| x[7] == "-")
}
fn wave12(
    scene: &str,
    facing: i64,
    state: &str,
    mv: &str,
    source: &str,
    provider: &str,
    gap: bool,
    mf: f64,
    seconds: f64,
) -> bool {
    let mut parts = scene.split('/');
    let (Some(actor), Some(route), Some(slot), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    if !["p1", "p2"].contains(&slot)
        || state != "attack"
        || provider != "-"
        || gap
        || !mf.is_finite()
        || mf < 0.
        || !seconds.is_finite()
        || (seconds - mf / 60.).abs() > 0.000_002
    {
        return false;
    }
    let face = match facing {
        1 => "right",
        -1 => "left",
        _ => return false,
    };
    wave12_rows().any(|x| {
        let cue = x[2];
        x[0] == actor
            && x[1] == face
            && source.strip_prefix("attack:") == Some(cue)
            && match x[3] {
                "special" => {
                    mv == cue
                        && route
                            .strip_prefix("special-")
                            .and_then(|r| r.rsplit_once('-'))
                            .is_some_and(|(k, b)| k == cue && matches!(b, "B" | "D"))
                }
                "super" => mv == cue && route.strip_prefix("super-") == Some(cue),
                // The §2 raw tapes exercise counter stance, not a same-name riposte.
                // Keep the documented counter entries in the ledger, but no waiver
                // unless the scenario explicitly exercises that different tape.
                "counter" => {
                    cue.strip_suffix("-counter") == Some(mv) && route == format!("riposte-{mv}")
                }
                _ => false,
            }
    })
}

#[test]
fn wave12_only_accepts_documented_rotations() {
    let ok = |scene, face, state, mv, source, provider, gap, sec| {
        wave12(scene, face, state, mv, source, provider, gap, 6., sec)
    };
    assert!(ok(
        "natsuko/super-veil/p1",
        1,
        "attack",
        "veil",
        "attack:veil",
        "-",
        false,
        0.1
    ));
    assert!(ok(
        "natsuko/special-razor-B/p1",
        1,
        "attack",
        "razor",
        "attack:razor",
        "-",
        false,
        0.1
    ));
    assert!(ok(
        "natsuko/riposte-razor/p2",
        -1,
        "attack",
        "razor",
        "attack:razor-counter",
        "-",
        false,
        0.1
    ));
    assert!(!ok(
        "natsuko/special-razor-A/p1",
        1,
        "attack",
        "razor",
        "attack:razor",
        "-",
        false,
        0.1
    ));
    assert!(!ok(
        "natsuko/special-razor-B/p1",
        1,
        "attack",
        "razor",
        "attack:razor-counter",
        "-",
        false,
        0.1
    ));
    assert!(!ok(
        "natsuko/super-veil/p1",
        1,
        "attack",
        "veil",
        "attack:veil",
        "2hand-idle",
        false,
        0.1
    ));
    assert!(!ok(
        "natsuko/super-veil/p1",
        1,
        "idle",
        "veil",
        "attack:veil",
        "-",
        false,
        0.1
    ));
    assert!(!ok(
        "natsuko/super-veil/p1",
        1,
        "attack",
        "veil",
        "attack:veil",
        "-",
        true,
        0.1
    ));
    assert!(!ok(
        "natsuko/super-veil/p1",
        1,
        "attack",
        "veil",
        "attack:veil",
        "-",
        false,
        0.2
    ));
    assert!(!ok(
        "natsuko/intro-idle/p1",
        1,
        "intro",
        "",
        "round:intro-idle",
        "2hand-idle",
        false,
        1. / 60.
    ));
    let rows: BTreeSet<_> = wave12_rows().map(|x| (x[0], x[1], x[2], x[3])).collect();
    assert_eq!(rows.len(), 146);
}

struct Bound {
    id: String,
    js: Rig,
    rig: NativeRig,
    native: Rig,
    slots: Vec<Option<usize>>,
    archive: PathBuf,
}
impl Bound {
    fn open(index: &Value, gallery: bool) -> Self {
        let bind = read_json("MOTION_JS_BIND");
        let id = bind["fighter"].as_str().unwrap().to_owned();
        let status = index["status"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["fighter"] == id && s["status"] == "mounted")
            .expect("actor did not mount in the oracle");
        let mut format = index["format"].clone();
        assert_eq!(
            format["plane"],
            if gallery {
                "js-training-motion-browser-cpu"
            } else {
                "js-match-final-cpu"
            }
        );
        if gallery {
            assert_eq!(
                format["rotationEncoding"],
                "local node xyzw, decimal quantized to 1e-6; sign retained"
            );
            // The rest table still uses the same metre coordinate system. No
            // gallery row supplies a world matrix or claims an FK measurement.
            format["worldMatrix"] = json!("column-major");
            format["worldUnit"] = json!("metre");
        }
        assert_eq!(status["bindSha"], bind["bindSha"]);
        assert_eq!(status["bodySha"], bind["bodySha"]);
        let source = bind["source"].as_str().unwrap();
        assert!(
            source.starts_with("art/True3d/")
                && Path::new(source)
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)))
        );
        assert_eq!(
            index["pins"][source], bind["bodySha"],
            "body was not pinned by the JS loader"
        );
        let archive = env_path("MOTION_BODY_ARCHIVE");
        let receipt: Value = serde_json::from_reader(
            File::open(archive.join("art/True3d/roster-receipt.json")).unwrap(),
        )
        .unwrap();
        let fighter = receipt["fighters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap();
        assert_eq!(
            format!("art/True3d/{}", fighter["file"].as_str().unwrap()),
            source
        );
        assert_eq!(
            fighter["glb_sha256"], bind["bodySha"],
            "wrong body archive (run verifier for byte hashes)"
        );
        let js = Rig::parse(&bind, &format).unwrap();
        let mut rig = NativeRig::load(&archive.join(source)).unwrap();
        rig.size_to_height(data::standing_height(&id) as f32);
        rig.update_world();
        let (nodes, slots) = bind_nodes(&rig);
        let native = Rig {
            nodes,
            bind: String::new(),
            plane: "native-controller-poseframe".into(),
            basis: DQuat::IDENTITY,
            metres: 1.,
            row_major: false,
        };
        Self {
            id,
            js,
            rig,
            native,
            slots,
            archive,
        }
    }
    fn controller(&self) -> AnimationController {
        let lib = MotionLibrary::open(self.archive.join("js/anim/local-motions-pack")).unwrap();
        let mut c = AnimationController::new(&self.id, lib).unwrap();
        c.bind(&self.rig).unwrap();
        c
    }
    fn packet(&self, frame: &mut Frame, packet: &PoseFrame, rotations_only: bool) {
        let place = pose(
            packet.root.position.as_dvec3().to_array(),
            DQuat::IDENTITY,
            [packet.root.facing as f64, 1., 1.],
        );
        let yaw = pose(
            [0.; 3],
            DQuat::from_rotation_y(packet.root.yaw as f64),
            [1.; 3],
        );
        frame.local = vec![place, yaw];
        for (i, index) in self.slots.iter().enumerate().skip(1) {
            frame
                .local
                .push(index.map_or(self.native.nodes[i].rest, |j| pack(packet.bones[j])));
        }
        if !rotations_only {
            let model = matrix(place) * matrix(yaw);
            frame.world = self.native.fk(&frame.local).unwrap();
            for (i, index) in self.slots.iter().enumerate() {
                if let Some(j) = *index {
                    frame.world[i + 1] = model
                        * (packet.skinning[j] * self.rig.bones[j].inverse_bind.inverse())
                            .as_dmat4();
                }
            }
        }
    }
}
fn packet(c: &mut AnimationController, m: &Match, i: usize) -> PoseFrame {
    let f = &m.f[i];
    let ctx = MatchContext {
        phase: m.phase,
        pf: m.pf,
        fight_frame: m.fight_frame,
        ko_winner: m.ko_winner,
        ko_loser: m.ko_loser,
        hit_role: f.visual_hit_role,
    };
    let low = m.f[1 - i]
        .move_
        .as_ref()
        .is_some_and(|m| m.crouch || m.guard == "low");
    c.update_with_hit_height(f, &ctx, low).unwrap()
}
fn admitted(m: &Match) -> u64 {
    u64::from(m.freeze <= 0. && m.hitstop <= 0. && (m.slow <= 0. || (m.slow - 1.) % 3. == 0.))
}

#[derive(Default)]
struct Segments(Vec<Segment>);
struct Segment {
    state: String,
    cue: Option<String>,
    start: u64,
    first_error: Option<String>,
}

impl Segments {
    fn advance(&mut self, state: &str, cue: Option<&str>, wall: u64) {
        if self
            .0
            .last()
            .is_none_or(|p| p.state != state || p.cue.as_deref() != cue)
        {
            self.0.push(Segment {
                state: state.into(),
                cue: cue.map(str::to_owned),
                start: wall,
                first_error: None,
            });
        }
    }

    fn observe(&mut self, error: String) {
        self.0.last_mut().unwrap().first_error.get_or_insert(error);
    }

    fn errors(&self) -> impl Iterator<Item = (&str, Option<&str>, u64, &str)> {
        self.0.iter().filter_map(|p| {
            Some((
                p.state.as_str(),
                p.cue.as_deref(),
                p.start,
                p.first_error.as_deref()?,
            ))
        })
    }
}

#[test]
fn transition_segments_only_record_first_error() {
    let mut segments = Segments::default();
    segments.advance("idle", None, 1);
    segments.observe("first".into());
    segments.advance("idle", None, 2);
    segments.observe("ignored".into());
    segments.advance("attack", Some("light"), 3);
    segments.observe("startup".into());
    segments.advance("idle", None, 4);
    segments.observe("return".into());
    assert_eq!(
        segments.errors().collect::<Vec<_>>(),
        vec![
            ("idle", None, 1, "first"),
            ("attack", Some("light"), 3, "startup"),
            ("idle", None, 4, "return")
        ],
    );
}

fn run(gallery: bool) {
    let report = !gallery && env::var("MOTION_REPORT_TRANSITIONS").as_deref() == Ok("1");
    let index = read_json("MOTION_JS_FORMAT");
    let b = Bound::open(&index, gallery);
    let prefix = env::var("MOTION_CASE_PREFIX").unwrap_or_else(|_| format!("{}/", b.id));
    assert!(prefix.starts_with(&format!("{}/", b.id)));
    let expected: BTreeMap<_, _> = index["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| {
            c["scenario_id"]
                .as_str()
                .filter(|id| id.starts_with(&prefix))
                .map(|id| (id, c))
        })
        .collect();
    assert!(!expected.is_empty(), "catalog filter matched nothing");
    let gate = Compare::new(&b.js, &b.native, Mode::RestAxis).unwrap();
    let mut lines = BufReader::new(File::open(env_path("MOTION_JS_JSONL")).unwrap())
        .lines()
        .map(|l| serde_json::from_str::<Value>(&l.unwrap()).unwrap())
        .peekable();
    let (
        mut attempted,
        mut supported,
        mut rows,
        mut checked,
        mut accepted,
        mut failures,
        mut missing,
    ) = (0, 0, 0, 0, 0, 0, 0);
    let mut seen = BTreeSet::new();
    let mut c = b.controller();
    while let Some(row) = lines.peek() {
        let id = row["scenario_id"].as_str().unwrap().to_owned();
        let case = expected
            .get(id.as_str())
            .unwrap_or_else(|| panic!("unexpected case {id}"));
        assert_eq!(
            case["status"], "observed",
            "required JS coverage missing: {case}"
        );
        assert!(seen.insert(id.clone()), "repeated case {id}");
        attempted += 1;
        let mut first = None;
        let mut one_accepted = None;
        let mut count = 0u64;
        let mut segments = report.then(Segments::default);
        let mut hooks = NoIo;
        let i = (case["actor_slot"].as_u64().unwrap() - 1) as usize;
        let warmup = case["warmup"].as_u64().unwrap_or(0);
        let mut sim = 0;
        let mut tape = Tape::new();
        c.reset_playback();
        let mut m = if !gallery {
            let mut opts = MatchOpts::new(
                &b.id,
                &b.id,
                case["seed"].as_u64().unwrap().try_into().unwrap(),
            );
            opts.timer = 0.;
            opts.rounds = 1.;
            let mut m = Match::new(&mut hooks, opts);
            let s = &case["setup"];
            if let Some(gap) = s["gap"].as_f64() {
                let face = m.f[i].facing;
                m.f[i].x = -face * gap / 2.;
                m.f[1 - i].x = -m.f[i].x;
            }
            if let Some(hp) = s["hp"].as_f64() {
                m.f[i].hp = hp;
            }
            if let Some(hp) = s["opponentHp"].as_f64() {
                m.f[1 - i].hp = hp;
            }
            if s["rage"].as_bool() == Some(true) {
                m.f[i].rage = 100.;
                m.f[i].rage_t = 600.;
            }
            for _ in 0..warmup {
                sim += admitted(&m);
                m.step(&mut tape, &mut hooks);
                packet(&mut c, &m, i);
            }
            Some(m)
        } else {
            None
        };
        let mut folder = None;
        let mut clip = None;
        if gallery {
            folder = case["entry"]["folder"].as_str();
            match folder {
                Some(f) => match c.library_mut().clip(f, &b.id) {
                    Ok(take) => {
                        clip = Some(take);
                    }
                    Err(e) => {
                        missing += 1;
                        eprintln!("missing native catalog case {id}: {e}");
                    }
                },
                None => {
                    missing += 1;
                    eprintln!(
                        "missing native catalog case {id}: controller audition accepts local folders, not JS legacy-bank IDs"
                    );
                }
            }
        }
        supported += usize::from(!gallery || clip.is_some());
        while lines.peek().is_some_and(|v| v["scenario_id"] == id) {
            let row = lines.next().unwrap();
            let want = if gallery {
                Frame::rotation_row(&row, &b.js)
            } else {
                Frame::parse(&row, &b.js)
            }
            .unwrap();
            assert_eq!(want.slot, (i + 1) as u64);
            if let Some(s) = &mut segments {
                s.advance(&want.state, want.mv.as_deref(), want.wall);
            }
            let mut step_case = |result: Res<usize>| match result {
                Ok(n) => checked += n,
                Err(err) => {
                    if let Some(s) = &mut segments {
                        s.observe(err.clone());
                    }
                    first.get_or_insert(err);
                }
            };
            let mut got = want.clone();
            let mut accept = false;
            let p = if let Some(m) = m.as_mut() {
                assert_eq!(want.wall, warmup + count + 1);
                sim += admitted(m);
                tape.advance(&row["input"]);
                m.step(&mut tape, &mut hooks);
                let p = packet(&mut c, m, i);
                let s = c.selection();
                let f = &m.f[i];
                got.sim = sim;
                got.sf = f.sf;
                got.mf = f.mf;
                got.facing = f.facing as i64;
                got.state = f.state.as_str().into();
                got.mv = f.move_.as_ref().map(|p| p.name.into());
                got.source = json!([{"source":s.source,"provider":s.folder,"seconds":s.clip_time,"gap":s.gap,"note":s.note}]);
                if row["phase"] != m.phase || row["pf"].as_f64() != Some(m.pf) {
                    step_case(Err(format!(
                        "phase/pf join divergence: {} JS {}/{} native {}/{}",
                        want.label(),
                        row["phase"],
                        row["pf"],
                        m.phase,
                        m.pf
                    )));
                } else if s.gap {
                    step_case(Err(format!(
                        "native controller gap: {} JS source={} native source={}",
                        want.label(),
                        want.source,
                        got.source
                    )));
                }
                accept = f.state == State::Attack
                    && wave12(
                        &got.scenario,
                        got.facing,
                        &got.state,
                        got.mv.as_deref().unwrap_or(""),
                        &s.source,
                        &s.folder,
                        s.gap,
                        f.mf,
                        f64::from(s.clip_time),
                    );
                Some(p)
            } else {
                assert_eq!(want.wall, count);
                assert_eq!(want.sim, 0);
                assert_eq!(i, 0);
                assert_eq!(case["facings"], json!([want.facing]));
                let seconds = row["source"][0]["seconds"].as_f64().unwrap();
                assert!((seconds - count as f64 / 60.).abs() < 1e-7);
                clip.as_ref().map(|clip| {
                    let f = folder.unwrap();
                    assert_eq!(row["source"][0]["provider"], "local-motion-pack");
                    assert_eq!(
                        row["source"][0]["source"],
                        format!("js/anim/local-motions-pack/{f}/{}.json", b.id)
                    );
                    got.source = json!([{"source":f,"provider":"clip_pose_at","seconds":seconds}]);
                    c.clip_pose_at(
                        clip,
                        seconds as f32,
                        glam::Vec3::X * (-2.2 * want.facing as f32),
                        want.facing as f32,
                    )
                    .unwrap()
                })
            };
            if let Some(p) = p {
                b.packet(&mut got, &p, gallery);
                let critical = !gallery
                    && (row["phase"] != m.as_ref().unwrap().phase
                        || row["pf"].as_f64() != Some(m.as_ref().unwrap().pf)
                        || c.selection().gap);
                if !critical {
                    step_case(gate.frame_with_policy(&want, &got, gallery, |err| {
                        if accept {
                            accepted += 1;
                            one_accepted.get_or_insert_with(|| err.to_owned());
                        }
                        accept
                    }));
                }
            }
            count += 1;
        }
        assert_eq!(case["frames"].as_u64(), Some(count), "truncated case {id}");
        rows += count;
        if let Some(err) = first {
            failures += 1;
            eprintln!("first divergence: {err}");
        }
        if let Some(s) = &segments {
            for (state, cue, start, error) in s.errors() {
                eprintln!(
                    "segment divergence: {id} state={state} cue={cue:?} start={start}: {error}"
                );
            }
        }
        if let Some(err) = one_accepted {
            eprintln!("accepted wave-12 procedural rotation (first this case): {err}");
        }
    }
    for (id, case) in &expected {
        if !seen.contains(*id) {
            missing += 1;
            eprintln!("missing JS case {id}: {}", case["status"]);
        }
    }
    assert!(attempted > 0 && rows > 0, "empty replay");
    println!(
        "{}: {attempted}/{} cases supplied, {supported} native supported, {rows} JS rows, {checked} joint slots in clean or accepted frames, {accepted} accepted rotation deltas, {failures} divergent cases, {missing} missing cases ({} vs {})",
        b.id,
        expected.len(),
        b.js.plane,
        b.native.plane
    );
    assert_eq!(
        (failures, missing),
        (0, 0),
        "native replay did not clear parity"
    );
}

// The pinned wave-12 route table exhausts Windows' default test-thread
// stack in debug builds. Size the replay thread explicitly, not the game.
fn run_on_controller_stack(gallery: bool) {
    let result = std::thread::Builder::new()
        .name("live-motion-parity".to_owned())
        .stack_size(16 * 1024 * 1024)
        .spawn(move || run(gallery))
        .expect("start controller replay")
        .join();
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

#[test]
#[ignore = "requires validated Match vectors and archived body/motion data; see handoff"]
fn native_match_replays_frozen_tapes() {
    run_on_controller_stack(false);
}

#[test]
#[ignore = "requires validated gallery vectors; legacy IDs unsupported by native are explicit misses"]
fn native_gallery_replays_frozen_clips() {
    run_on_controller_stack(true);
}
