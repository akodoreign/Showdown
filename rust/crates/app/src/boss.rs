//! Fixed-tick adapter for the story phase machine. The sim still owns combat.
use crate::runtime::MatchRuntime;
use glam::Vec3;
use rokugan_render::{
    ArenaAsset, TextureImage,
    arenas::ArenaDef,
    assets::{ArenaSubmesh, StaticVertex},
};
use rokugan_sim::{
    fighter::State,
    input::{InputSource, RawPad},
    iuchiban::{self, Cast},
    matchsim::{Match, MatchHooks},
};
use rokugan_story::{
    Line,
    bracket::BracketRun,
    content::BOSS_STAGE,
    iuchiban::{ActiveForm, BossEvent, BossFrame, BossSetup, PhaseMachine},
};
use std::path::Path;

pub(crate) struct BossBout {
    machine: PhaseMachine,
    frame: u64,
    tell_start: Option<u64>,
    knockdowns: u32,
    player_down: bool,
    taunt: Vec<Line>,
    taunt_start: u64,
    stolen_calls: u64,
    named_next: bool,
    grasp_next: bool,
    next_cast_at: f64,
    box_masks: [&'static str; 3],
}

impl BossBout {
    pub(crate) fn new(run: &BracketRun) -> Self {
        let setup = BossSetup::for_run(run);
        let box_masks = iuchiban::box_mask_sources(&setup.eliminated);
        Self {
            machine: PhaseMachine::new(setup),
            frame: 0,
            tell_start: None,
            knockdowns: 0,
            player_down: false,
            taunt: Vec::new(),
            taunt_start: 0,
            stolen_calls: 0,
            named_next: false,
            grasp_next: true,
            next_cast_at: 0.0,
            box_masks,
        }
    }

    pub(crate) fn begin_tick(&mut self, m: &Match) -> Vec<BossEvent> {
        if m.phase != "fight" || m.over {
            return Vec::new();
        }
        self.frame += 1;
        let down = matches!(m.f[0].state, State::Knockdown | State::Down);
        if down && !self.player_down {
            self.knockdowns += 1;
        }
        self.player_down = down;
        let boss = &m.f[1];
        let boss_busy =
            !boss.grounded() || !matches!(boss.state, State::Idle | State::Walk | State::Crouch);
        // Start the tell at a clean boundary: threshold changes by themselves
        // must not put an already-active attack inside an invulnerable window.
        if !self.telegraphing() && (boss_busy || m.combo[0] > 0.0) {
            return Vec::new();
        }
        let events = self.machine.tick(&BossFrame {
            hp: boss.hp,
            max_hp: boss.max_hp,
            frame: self.frame,
            knockdowns_scored_by_boss: self.knockdowns,
            combo_on_boss: m.combo[0],
            boss_busy,
        });
        for e in &events {
            match e {
                BossEvent::TelegraphStart { .. } => self.tell_start = Some(self.frame),
                BossEvent::MorphComplete { .. } => self.tell_start = None,
                BossEvent::MirrorTaunt(lines) => {
                    self.taunt.clone_from(lines);
                    self.taunt_start = self.frame;
                }
                _ => {}
            }
        }
        events
    }

    pub(crate) fn tick(
        &mut self,
        rt: &mut MatchRuntime,
        input: &mut impl InputSource,
        hooks: &mut impl MatchHooks,
    ) {
        for event in self.begin_tick(&rt.m) {
            match event {
                BossEvent::TelegraphStart { .. } => hooks.sfx("gong"),
                BossEvent::MorphComplete { to, .. } => {
                    match to {
                        ActiveForm::Stolen { fighter } => rt.swap_boss_body(fighter),
                        ActiveForm::Mirror => rt.swap_boss_body(rt.m.f[0].def.id),
                        ActiveForm::TrueForm => {
                            enter_true_form(&mut rt.m);
                            rt.show_true_form();
                        }
                    }
                    hooks.sfx("taiko");
                }
                _ => {}
            }
        }
        rt.tick_far_effects(match self.form() {
            ActiveForm::Stolen { .. } => 0.0,
            ActiveForm::Mirror => 0.4,
            ActiveForm::TrueForm => 1.0,
        });
        rt.step_sim(hooks, |m, hooks| self.step_combat(m, input, hooks));
        rt.update_anim();
    }

    fn step_combat(
        &mut self,
        m: &mut Match,
        input: &mut impl InputSource,
        hooks: &mut impl MatchHooks,
    ) {
        if self.telegraphing() {
            m.f[1].set_invuln(m.f[1].general_invuln.max(2.0));
        }
        let ai = if self.lock_action() {
            m.f[1].buffer = None;
            m.ai[1].take()
        } else {
            None
        };
        let cast = self.next_cast(m);
        let started = m.step_with_iuchiban(&mut PlayerOnly(input), hooks, cast);
        if let Some(ai) = ai {
            m.ai[1] = Some(ai);
        }
        if started {
            // Count starts, not requests or hits, and never use the shared RNG
            // to pick a mask. Ordinary CPU inputs still use the match seed.
            self.next_cast_at = m.pf + 85.0;
            match cast.expect("started cast implies request") {
                Cast::Stolen { .. } => {
                    self.stolen_calls += 1;
                    self.named_next = true;
                }
                Cast::HeartlessGrasp => {
                    self.named_next = false;
                    self.grasp_next = false;
                }
                Cast::BloodScript => {
                    self.named_next = false;
                    self.grasp_next = true;
                }
                Cast::BoxOfFaces(_) => {} // Spending rage does not skip a donor.
            }
        }
    }

    fn next_cast(&self, m: &Match) -> Option<Cast> {
        if self.form() != ActiveForm::TrueForm || self.lock_action() {
            return None;
        }
        let [player, boss] = &m.f;
        let dx = (player.x - boss.x).abs();
        let dz = (player.z - boss.z).abs();
        if boss.rage >= 100.0
            && boss.rage_t > 1.0
            && dx < iuchiban::BOX_RANGE
            && dz < rokugan_sim::data::MELEE_DEPTH
        {
            return Some(Cast::BoxOfFaces(self.box_masks));
        }
        if m.pf < self.next_cast_at || dx > 4.5 || dz > 0.65 {
            return None;
        }
        if !self.named_next {
            let stolen = self.machine.next_stolen_special(self.stolen_calls)?;
            let source = rokugan_sim::data::fighter_def(stolen.source);
            let special = source.specials.iter().find(|s| s.id == stolen.id)?;
            Some(Cast::Stolen { source, special })
        } else if self.grasp_next
            && player.grounded()
            && dx <= iuchiban::GRASP_RANGE
            && dz < rokugan_sim::data::MELEE_DEPTH
        {
            Some(Cast::HeartlessGrasp)
        } else {
            Some(Cast::BloodScript)
        }
    }

    pub(crate) fn lock_action(&self) -> bool {
        !self.machine.can_act(self.frame)
    }
    pub(crate) fn telegraphing(&self) -> bool {
        self.machine.is_telegraphing()
    }
    pub(crate) fn kick(&self) -> f32 {
        self.tell_start.map_or(0.0, |start| {
            (1.0 - (self.frame - start) as f32 / 30.0).max(0.0)
        })
    }
    pub(crate) fn form(&self) -> ActiveForm {
        self.machine.active_form()
    }
    pub(crate) fn taunt(&self) -> Option<&Line> {
        self.taunt
            .get(((self.frame - self.taunt_start) / 150) as usize)
    }
    pub(crate) fn label(&self) -> String {
        match self.form() {
            ActiveForm::Stolen { fighter } => {
                format!("Mask of {}", rokugan_sim::data::fighter_def(fighter).name)
            }
            ActiveForm::Mirror => "The Mirror".into(),
            ActiveForm::TrueForm => "The Heartless".into(),
        }
    }
}

fn enter_true_form(m: &mut Match) {
    let boss = &mut m.f[1];
    boss.def = &iuchiban::TRUE_FORM;
    boss.move_ = None;
    boss.buffer = None;
}

/// Suppress local P2 controls when the boss AI is temporarily detached.
pub(crate) struct PlayerOnly<'a, T>(pub &'a mut T);
impl<T: InputSource> InputSource for PlayerOnly<'_, T> {
    fn pressed(&mut self, player: i32, btn: &str) -> bool {
        player == 1 && self.0.pressed(player, btn)
    }
    fn cur(&mut self, player: i32) -> RawPad {
        if player == 1 {
            self.0.cur(player)
        } else {
            RawPad::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app_root,
        hooks::{Counts, HudState, TickHooks},
        motion_root,
        runtime::StartParams,
    };
    use rokugan_sim::matchsim::Training;
    use rokugan_story::iuchiban::{POST_MORPH_LOCKOUT_FRAMES, SHARED_HP_POOL, TELEGRAPH_FRAMES};

    struct Neutral;
    impl InputSource for Neutral {
        fn pressed(&mut self, _: i32, _: &str) -> bool {
            false
        }
        fn cur(&mut self, _: i32) -> RawPad {
            RawPad::default()
        }
    }

    #[test]
    fn missing_tomb_paint_data_keeps_the_grounded_diorama() {
        let missing = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/no-stage-assets");
        let (diorama, paint) = tomb_stage(&missing);
        assert!(paint.is_err());
        assert_eq!(diorama.id, BOSS_STAGE);
        assert_eq!(diorama.floor, Some(0.0));
        assert_eq!(diorama.submeshes.len(), 2);
        assert!(diorama.submeshes[1].vertices.iter().all(|v| v.position[1] == 0.0));
        assert_eq!(diorama.submeshes[0].base_color.rgba, [49, 28, 44, 255]);
    }

    #[test]
    fn missing_or_corrupt_tomb_depth_keeps_the_authored_still_and_floor() {
        let temp = std::env::temp_dir().join(format!("showdown-tomb-fallback-{}", std::process::id()));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
        }
        std::fs::create_dir(&temp).unwrap();
        let _cleanup = Cleanup(temp.clone());
        let dst = temp.join("assets/stages");
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stages");
        std::fs::create_dir_all(&dst).unwrap();
        for file in ["stages.json", "tomb_of_iuchiban.webp"] {
            std::fs::copy(src.join(file), dst.join(file)).unwrap();
        }
        for corrupt in [false, true] {
            if corrupt {
                std::fs::write(dst.join("tomb_of_iuchiban_depth.png"), b"not a PNG").unwrap();
            }
            let (diorama, paint) = tomb_stage(&temp);
            assert!(paint.err().unwrap().0.contains("tomb_of_iuchiban_depth.png"));
            assert_eq!(diorama.floor, Some(0.0));
            let still = &diorama.submeshes[0].base_color;
            assert_eq!([still.width, still.height], [2688, 1088]);
        }
    }

    #[test]
    fn true_form_executes_a_seeded_full_bracket_rotation() {
        let run = rokugan_story::bracket::run_for("natsuko").unwrap();
        let pool = rokugan_story::iuchiban::stolen_pool(&run.eliminated());
        let replay = || {
            let mut hud = HudState::default();
            let mut counts = Counts::default();
            let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
            let mut opts =
                rokugan_sim::matchsim::MatchOpts::new(run.player, run.final_opponent(), 7);
            opts.cpu2 = true;
            opts.timer = 0.0;
            let mut m = Match::new(&mut hooks, opts);
            let mut bout = BossBout::new(run);
            m.phase = "fight";
            m.f[0].to_neutral();
            m.f[1].to_neutral();
            m.f[1].max_hp = SHARED_HP_POOL;
            m.f[1].hp = 480.0;
            m.f[1].rage = 36.0;
            let mut moves = Vec::new();
            let mut stolen_count = 0;
            for step in 0..2400 {
                // Keep the probe alive and in the arena contact band, but run
                // real AI, movement, casts and hit resolution on every tick.
                m.f[0].hp = 2000.0;
                if m.f[1].state == State::Idle && m.f[0].state == State::Idle {
                    m.f[0].x = 0.0;
                    m.f[1].x = 0.95;
                    m.f[0].z = 0.0;
                    m.f[1].z = 0.0;
                }
                for event in bout.begin_tick(&m) {
                    if matches!(
                        event,
                        BossEvent::MorphComplete {
                            to: ActiveForm::TrueForm,
                            ..
                        }
                    ) {
                        let f = &m.f[1];
                        let before = (f.hp, f.max_hp, f.rage, f.x, f.z);
                        enter_true_form(&mut m);
                        let f = &m.f[1];
                        assert_eq!(before, (f.hp, f.max_hp, f.rage, f.x, f.z));
                        assert_eq!(f.def.id, "iuchiban");
                    }
                }
                let before = m.f[1].move_serial;
                bout.step_combat(&mut m, &mut Neutral, &mut hooks);
                if m.f[1].move_serial != before {
                    assert!(!bout.lock_action());
                    let name = m.f[1].move_.as_ref().unwrap().name;
                    moves.push((step, name, m.f[0].hp));
                    if pool.iter().any(|s| s.id == name) {
                        stolen_count += 1;
                        if stolen_count > pool.len() {
                            break;
                        }
                    }
                }
            }
            moves
        };
        let trace = replay();
        assert_eq!(trace, replay());
        assert_eq!(
            trace
                .iter()
                .map(|&(_, id, _)| id)
                .filter(|&id| pool.iter().any(|s| s.id == id))
                .collect::<Vec<_>>(),
            pool.iter()
                .cycle()
                .take(pool.len() + 1)
                .map(|s| s.id)
                .collect::<Vec<_>>()
        );
        assert!(trace.iter().any(|&(_, id, _)| id == "heartless_grasp"));
        assert!(trace.iter().any(|&(_, id, _)| id == "blood_script"));
        assert!(rokugan_sim::data::ROSTER.iter().all(|f| f.id != "iuchiban"));
        for run in &rokugan_story::bracket::BRACKETS {
            let pool = run.eliminated();
            assert!(
                iuchiban::box_mask_sources(&pool)
                    .iter()
                    .all(|id| pool.contains(id))
            );
        }
    }

    #[test]
    fn boss_morph_waits_for_a_clean_boundary_and_keeps_shared_vitals() {
        let run = rokugan_story::bracket::run_for("natsuko").unwrap();
        let setup = BossSetup::for_run(run);
        let root = app_root().unwrap();
        let motion = motion_root(&root);
        let mut hud = HudState::default();
        let mut counts = Counts::default();
        let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        let mut rt = MatchRuntime::start_inner(
            StartParams {
                root: &root,
                motion_root: &motion,
                fighters: [run.player.into(), run.final_opponent().into()],
                arena: Some(BOSS_STAGE),
                stage_mode: crate::runtime::StageMode::default(),
                seed: 7,
                difficulty: 2.0,
                cpu: [false, true],
                training: Training::Off,
                renderer: None,
                aspect: 16. / 9.,
            },
            &mut hooks,
            Some(&setup),
            None,
        )
        .unwrap();
        let mut bout = BossBout::new(run);
        assert_eq!(rt.m.f[1].hp, SHARED_HP_POOL);
        assert_eq!(rt.m.opts.rounds, 1.0);
        assert_eq!(rt.m.f[1].def.id, run.final_opponent());
        rt.m.phase = "fight";
        rt.m.f[1].hp = 900.0;
        rt.m.f[1].rage = 42.0;
        rt.m.f[1].x = 1.2;
        rt.m.f[1].state = State::Attack;
        assert!(bout.begin_tick(&rt.m).is_empty());
        rt.m.f[1].state = State::Idle;
        rt.m.combo[0] = 1.0;
        assert!(bout.begin_tick(&rt.m).is_empty());
        rt.m.combo[0] = 0.0;
        assert!(matches!(
            bout.begin_tick(&rt.m).as_slice(),
            [BossEvent::TelegraphStart {
                frames: TELEGRAPH_FRAMES,
                ..
            }]
        ));
        for _ in 1..TELEGRAPH_FRAMES {
            assert!(bout.begin_tick(&rt.m).is_empty());
            assert!(bout.telegraphing() && bout.lock_action());
        }
        let events = bout.begin_tick(&rt.m);
        assert!(matches!(
            events.first(),
            Some(BossEvent::MorphComplete {
                to: ActiveForm::Mirror,
                ..
            })
        ));
        assert!(bout.taunt().is_some());
        rt.swap_boss_body(run.player);
        assert_eq!(rt.m.f[1].def.id, run.player);
        assert_eq!(rt.fighters[1], run.player);
        assert_eq!(
            (rt.m.f[1].hp, rt.m.f[1].max_hp, rt.m.f[1].rage, rt.m.f[1].x),
            (900.0, SHARED_HP_POOL, 42.0, 1.2)
        );
        rt.update_anim();
        assert!(rt.poses[1].as_ref().is_none_or(|p| p.is_finite()));
        assert!(!bout.telegraphing() && bout.lock_action());
        for _ in 1..POST_MORPH_LOCKOUT_FRAMES {
            bout.begin_tick(&rt.m);
            assert!(bout.lock_action());
        }
        bout.begin_tick(&rt.m);
        assert!(!bout.lock_action());

        let mirror_height = rt.fighter_frames()[1].height;
        let wake = |rt: &MatchRuntime| rt.scene(Default::default(), &[], 0.0).far_effects.tomb_wake;
        rt.m.freeze = 1.0;
        bout.tick(&mut rt, &mut Neutral, &mut hooks);
        assert_eq!(wake(&rt), 0.0, "defer wake changes during a freeze");
        rt.m.f[1].hp = 480.0;
        rt.m.f[1].rage_t = 527.0;
        rt.m.f[1].rage = 100.0;
        rt.m.f[0].x = 0.0;
        rt.m.f[0].to_neutral();
        let serial = rt.m.f[1].move_serial;
        for tick in 0..TELEGRAPH_FRAMES + POST_MORPH_LOCKOUT_FRAMES {
            bout.tick(&mut rt, &mut Neutral, &mut hooks);
            if tick == 0 {
                assert_eq!(wake(&rt), 0.4);
            }
            assert_eq!(rt.m.f[1].move_serial, serial);
        }
        assert_eq!(bout.form(), ActiveForm::TrueForm);
        assert_eq!(wake(&rt), 1.0);
        assert!(rt.fighter_frames()[1].height > mirror_height + 0.15, "true form uses a dedicated tall body");
        assert_eq!(
            rt.fighters[1], run.player,
            "previous body is the visual fallback"
        );
        assert_eq!(
            (rt.m.f[1].hp, rt.m.f[1].max_hp, rt.m.f[1].rage, rt.m.f[1].x),
            (480.0, SHARED_HP_POOL, 100.0, 1.2)
        );
        bout.tick(&mut rt, &mut Neutral, &mut hooks);
        assert_eq!(rt.m.f[1].move_serial, serial + 1);
        assert_eq!(rt.m.f[1].move_.as_ref().unwrap().name, "box_of_faces");
        assert_eq!(rt.m.f[1].rage, 0.0);
    }
}

pub(crate) const TOMB: ArenaDef = ArenaDef {
    id: BOSS_STAGE,
    name: "Tomb of Iuchiban",
    yaw_deg: 0.0,
    sky: [0x170e20, 0x42242d],
    fog: 0x382431,
    light: 0xffae9a,
    dark: true,
    night: true,
};

/// Load painting and its fallback as one stage choice. No Tomb GLB is shipped.
pub(crate) fn tomb_stage(root: &Path) -> (ArenaAsset, Result<rokugan_render::backdrop::StageBackdrop, rokugan_render::RenderError>) {
    (
        tomb_still(root),
        rokugan_render::backdrop::StageBackdrop::load(&root.join("assets/stages"), BOSS_STAGE),
    )
}

/// Stage the authored still behind a grounded fight lane when depth is unavailable.
pub(crate) fn tomb_still(root: &Path) -> ArenaAsset {
    let path = root.join("assets/stages/tomb_of_iuchiban.webp");
    let image = image::ImageReader::open(path)
        .ok()
        .and_then(|mut reader| {
            reader.set_format(image::ImageFormat::WebP);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(4096);
            limits.max_image_height = Some(4096);
            reader.limits(limits);
            reader.decode().ok()
        })
        .map(|img| {
            let img = img.into_rgba8();
            TextureImage {
                width: img.width(),
                height: img.height(),
                rgba: img.into_raw(),
            }
        })
        .unwrap_or_else(|| TextureImage::solid([49, 28, 44, 255]));
    let quad = |positions: [[f32; 3]; 4], normal, base_color| ArenaSubmesh {
        vertices: positions
            .into_iter()
            .zip([[0., 1.], [1., 1.], [1., 0.], [0., 0.]])
            .map(|(position, uv)| StaticVertex {
                position,
                normal,
                uv,
            })
            .collect(),
        indices: vec![0, 1, 2, 0, 2, 3],
        base_color,
    };
    ArenaAsset {
        id: BOSS_STAGE.into(),
        min: Vec3::new(-14., 0., -7.),
        max: Vec3::new(14., 12., 8.),
        floor: Some(0.),
        submeshes: vec![
            quad(
                [
                    [-14., 0., -7.],
                    [14., 0., -7.],
                    [14., 12., -7.],
                    [-14., 12., -7.],
                ],
                [0., 0., 1.],
                image,
            ),
            quad(
                [
                    [-14., 0., 8.],
                    [14., 0., 8.],
                    [14., 0., -7.],
                    [-14., 0., -7.],
                ],
                [0., 1., 0.],
                TextureImage::solid([66, 50, 57, 255]),
            ),
        ],
    }
}
