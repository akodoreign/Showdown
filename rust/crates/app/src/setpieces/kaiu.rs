//! Rare match-local encounter. Only the caller knows whether this is a live,
//! unheld fight tick. No per-draw mutation, simulation writes or RNG draws.
use super::SetPieces;
use rokugan_render::kaiu::{HandFrame, LENGTH};

const STREAM: u64 = 0x4f4e_4900;
fn interval(bus: &SetPieces, n: u64) -> u32 {
    2400 + (bus.schedule_sample(STREAM, n) % 1801) as u32
}
pub(crate) struct Kaiu {
    wait: u32,
    n: u64,
    right: bool,
    age: Option<u16>,
}
impl Kaiu {
    pub(crate) fn new(bus: &SetPieces) -> Self {
        Self {
            wait: interval(bus, 0),
            n: 0,
            right: bus.schedule_sample(STREAM + 1, 0) & 1 != 0,
            age: None,
        }
    }
    /// Called on eligible fight ticks only. A blocked launch remains due.
    pub(crate) fn tick(&mut self, bus: &SetPieces, can_start: bool) -> bool {
        self.wait = self.wait.saturating_sub(1);
        if self.wait == 0 && can_start {
            self.age = Some(0);
            self.right = !self.right;
            self.n += 1;
            self.wait = interval(bus, self.n);
        } else {
            self.age = self.age.map(|a| a + 1).filter(|a| *a < LENGTH);
        }
        self.age == Some(54)
    }
    pub(crate) fn end_round(&mut self) {
        self.age = None;
    }
    pub(crate) fn frame(&self) -> Option<HandFrame> {
        self.age.map(|age| HandFrame {
            age,
            right: self.right,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rare_alternating_intervals_replay_exactly() {
        let run = |seed| {
            let bus = SetPieces::new(seed);
            let mut k = Kaiu::new(&bus);
            let mut out = vec![];
            for t in 1..30000 {
                k.tick(&bus, true);
                if let Some(f) = k.frame().filter(|f| f.age == 0) {
                    out.push((t, f.right));
                }
            }
            assert!(out.len() >= 7 && (2400..=4200).contains(&out[0].0));
            assert!(
                out.windows(2)
                    .all(|p| (2400..=4200).contains(&(p[1].0 - p[0].0)) && p[0].1 != p[1].1)
            );
            out
        };
        assert_eq!(run(31), run(31));
        assert_ne!(run(32), run(31));
    }
    #[test]
    fn suppressed_start_and_single_contact_edge() {
        use crate::{
            MatchRuntime, StartParams,
            hooks::{Counts, HudState, TickHooks},
        };
        use rokugan_sim::matchsim::{EmitPayload, MatchHooks, Training};
        let root = crate::app_root().unwrap();
        let (mut hud, mut counts) = (HudState::default(), Counts::default());
        let mut hooks = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        let mut rt = MatchRuntime::start(
            StartParams {
                root: &root,
                motion_root: &root.join("no-motion"),
                fighters: ["natsuko".into(), "sayo".into()],
                arena: Some("kaiu_wall"),
                stage_mode: Default::default(),
                seed: 14,
                difficulty: 2.0,
                cpu: [false; 2],
                training: Training::Off,
                renderer: None,
                aspect: 16.0 / 9.0,
            },
            &mut hooks,
        )
        .unwrap();
        rt.m.phase = "fight";
        rt.m.clock = 8.0;
        for f in &mut rt.m.f {
            f.wins = rt.m.opts.rounds - 1.0;
        }
        let sample = |rt: &MatchRuntime| rt.scene(Default::default(), &[], 0.).far_effects.hand;
        for _ in 0..4201 {
            rt.step_sim(&mut hooks, |_, _| {});
            assert!(sample(&rt).is_none());
        }
        rt.m.clock = 30.0;
        rt.step_sim(&mut hooks, |_, h| {
            h.emit(EmitPayload::Super {
                fighter: "sayo".into(),
                move_name: "fixture".into(),
            })
        });
        assert!(sample(&rt).is_none());
        rt.step_sim(&mut hooks, |_, _| {});
        assert_eq!(sample(&rt).unwrap().age, 0);
        for age in 1..LENGTH {
            // Include the last held tick (1 -> 0) and the contact edge itself.
            rt.m.freeze = 1.;
            rt.step_sim(&mut hooks, |m, _| m.freeze = 0.);
            rt.m.slow = 1.;
            rt.step_sim(&mut hooks, |m, _| m.slow = 0.);
            assert_eq!(sample(&rt).unwrap().age, age - 1);
            rt.step_sim(&mut hooks, |_, _| {});
            assert_eq!(sample(&rt).unwrap().age, age);
        }
        rt.step_sim(&mut hooks, |_, _| {});
        assert!(sample(&rt).is_none());
        assert_eq!(counts.sfx, 2, "one opening taiko and one contact cue");
    }
}
