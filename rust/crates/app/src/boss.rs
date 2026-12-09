//! Fixed-tick adapter for the story phase machine. The sim still owns combat.
use glam::Vec3;
use rokugan_render::{
    ArenaAsset, TextureImage,
    arenas::ArenaDef,
    assets::{ArenaSubmesh, StaticVertex},
};
use rokugan_sim::{
    fighter::State,
    input::{InputSource, RawPad},
    matchsim::Match,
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
}

impl BossBout {
    pub(crate) fn new(run: &BracketRun) -> Self {
        Self {
            machine: PhaseMachine::new(BossSetup::for_run(run)),
            frame: 0,
            tell_start: None,
            knockdowns: 0,
            player_down: false,
            taunt: Vec::new(),
            taunt_start: 0,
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
        runtime::{MatchRuntime, StartParams},
    };
    use rokugan_sim::matchsim::Training;
    use rokugan_story::iuchiban::{POST_MORPH_LOCKOUT_FRAMES, SHARED_HP_POOL, TELEGRAPH_FRAMES};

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

/// No Tomb GLB is shipped. Stage the authored still behind a grounded fight lane.
pub(crate) fn tomb_still(root: &Path) -> ArenaAsset {
    let image = image::open(root.join("assets/stages/tomb_of_iuchiban.webp"))
        .ok()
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
