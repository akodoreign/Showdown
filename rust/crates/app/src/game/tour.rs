//! Fixed-tick attract scheduling. No display time, match RNG, or save state.
use rokugan_render::ARENAS;
use rokugan_ui::Screen;

pub(super) mod showcase;

const IDLE_TICKS: u32 = 15 * 60;
// Match-end is the normal transition. Cap a stalled bout at JS tour's 200 s.
const BOUT_TICKS: u32 = 200 * 60;

// Frozen JS v0.91.2 tour pairings cover the entire stock roster.
const PAIRS: [[&str; 2]; 10] = [
    ["sachiko", "mitsue"],
    ["rensei", "yasurugi"],
    ["gendo", "haruki"],
    ["mitsue", "tamotsu"],
    ["shizue", "shogen"],
    ["sayo", "chihaya"],
    ["yosai", "akuro"],
    ["katsuo", "rensei"],
    ["natsuko", "sachiko"],
    ["tamotsu", "katsuo"],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Demo {
    pub fighters: [&'static str; 2],
    pub arena: &'static str,
    pub seed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tick {
    Stay,
    Launch(Demo),
    Exit,
}

#[derive(Default)]
pub(super) struct Tour {
    idle_ticks: u32,
    bout_ticks: u32,
    next_bout: u64,
}

impl Tour {
    /// Zero-based index of the live bout for the presentation label.
    pub fn index(&self) -> usize {
        self.next_bout.saturating_sub(1) as usize
    }

    /// Called once, before combat, per fixed tick. A Launch counts as the
    /// first tick of the new bout; player activity takes precedence over it.
    pub fn tick(&mut self, screen: Screen, main_menu: bool, activity: bool, over: bool) -> Tick {
        if screen == Screen::Tour {
            self.idle_ticks = 0;
            if activity {
                self.bout_ticks = 0;
                return Tick::Exit;
            }
            if self.bout_ticks == 0 || self.bout_ticks >= BOUT_TICKS || over {
                return self.launch();
            }
            self.bout_ticks += 1;
        } else {
            self.bout_ticks = 0;
            if screen == Screen::Title && main_menu && !activity {
                self.idle_ticks += 1;
                if self.idle_ticks == IDLE_TICKS {
                    self.idle_ticks = 0;
                    return self.launch();
                }
            } else {
                self.idle_ticks = 0;
            }
        }
        Tick::Stay
    }

    fn launch(&mut self) -> Tick {
        let i = self.next_bout;
        let n = PAIRS.len() as u64;
        let stage_count = ARENAS.len() as u64;
        self.next_bout = i.wrapping_add(1);
        self.bout_ticks = 1;
        // Advance the stage rotation every deck pass so a given pair does not
        // always appear in the same arena when the deck lengths coincide.
        let stage = (i % stage_count + (i / n) % stage_count) % stage_count;
        Tick::Launch(Demo {
            fighters: PAIRS[(i % n) as usize],
            arena: ARENAS[stage as usize].id,
            seed: 5000u32.wrapping_add(i as u32),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn launched(tick: Tick) -> Demo {
        let Tick::Launch(demo) = tick else {
            panic!("expected a demo, got {tick:?}")
        };
        demo
    }

    #[test]
    fn only_quiet_main_menu_ticks_count_toward_idle() {
        let mut tour = Tour::default();
        for _ in 0..IDLE_TICKS * 2 {
            assert_eq!(tour.tick(Screen::Title, false, false, false), Tick::Stay);
        }
        for _ in 0..IDLE_TICKS - 1 {
            assert_eq!(tour.tick(Screen::Title, true, false, false), Tick::Stay);
        }
        assert_eq!(tour.tick(Screen::Title, true, true, false), Tick::Stay);
        for _ in 0..IDLE_TICKS - 1 {
            assert_eq!(tour.tick(Screen::Title, true, false, false), Tick::Stay);
        }
        launched(tour.tick(Screen::Title, true, false, false));
    }

    #[test]
    fn advances_on_match_end_or_at_the_exact_tick_limit() {
        let mut tour = Tour::default();
        let a = launched(tour.tick(Screen::Tour, false, false, false));
        for _ in 1..BOUT_TICKS {
            assert_eq!(tour.tick(Screen::Tour, false, false, false), Tick::Stay);
        }
        let b = launched(tour.tick(Screen::Tour, false, false, false));
        let c = launched(tour.tick(Screen::Tour, false, false, true));
        assert_ne!(a.fighters, b.fighters);
        assert_ne!(b.fighters, c.fighters);
        assert_ne!(a.arena, b.arena);
        assert_ne!(b.seed, c.seed);
    }

    #[test]
    fn input_wins_over_match_end_and_return_rearms_the_idle_clock() {
        let mut tour = Tour::default();
        let a = launched(tour.tick(Screen::Tour, false, false, false));
        assert_eq!(tour.tick(Screen::Tour, false, true, true), Tick::Exit);
        for _ in 0..IDLE_TICKS - 1 {
            assert_eq!(tour.tick(Screen::Title, true, false, false), Tick::Stay);
        }
        let b = launched(tour.tick(Screen::Title, true, false, false));
        assert_ne!(a.seed, b.seed);
        assert_ne!(a.fighters, b.fighters);
    }

    #[test]
    fn windowless_host_runs_a_real_demo_to_completion_and_consumes_exit() {
        use crate::{Cli, SaveFile, game::GameApp, runtime::MatchRuntime};
        use rokugan_input::InputHub;

        let cli = Cli {
            no_audio: true,
            ..Cli::default()
        };
        let save = SaveFile {
            seed: 123,
            difficulty: 1.0,
            ..SaveFile::default()
        };
        let hub = InputHub::headless(save.settings.input.clone());
        let mut app =
            GameApp::from_session(&cli, crate::app_root().unwrap(), None, save, hub).unwrap();
        for _ in 0..IDLE_TICKS - 1 {
            app.sim_tick();
        }
        assert_eq!(app.flow.screen, Screen::Title);
        assert!(app.runtime.is_none());
        app.sim_tick();
        assert_eq!(app.flow.screen, Screen::Tour);
        let rt = app.runtime.as_ref().unwrap();
        assert!(rt.m.opts.cpu1 && rt.m.opts.cpu2);
        assert_eq!(rt.m.opts.difficulty, 4.0);
        assert_eq!(rt.m.opts.seed, 5000);
        assert_eq!(rt.arena_name.as_deref(), Some(rokugan_render::ARENAS[0].id));
        for _ in 1..BOUT_TICKS {
            if app.runtime.as_ref().is_some_and(MatchRuntime::over) {
                break;
            }
            app.sim_tick();
        }
        assert!(
            app.runtime.as_ref().unwrap().over(),
            "the real CPU bout did not finish before timeout"
        );
        app.sim_tick();
        assert_eq!(app.flow.screen, Screen::Tour);
        assert_eq!(app.runtime.as_ref().unwrap().m.opts.seed, 5001);
        app.window_activity = true;
        app.sim_tick();
        assert_eq!(app.flow.screen, Screen::Title);
        assert!(app.runtime.is_none() && app.flow.setup.is_none());
        assert!(app.pending_nav.is_idle() && app.key_edge.is_none());
        assert_eq!(
            (app.save.seed, app.current_seed, app.save.difficulty),
            (123, 123, 1.0)
        );

        // An egui-only redraw may consume the title confirmation before the
        // next fixed tick. The same press must not also dismiss the demo.
        app.window_activity = true;
        app.apply_ui_action(rokugan_ui::FrameAction::Navigate(Screen::Tour));
        app.sim_tick();
        assert_eq!(app.flow.screen, Screen::Tour);
        assert_eq!(app.runtime.as_ref().unwrap().m.opts.seed, 5002);
    }

    #[test]
    fn seeded_schedule_replays_and_covers_the_stage_catalog() {
        let run = || {
            let mut tour = Tour::default();
            (0..100)
                .map(|i| launched(tour.tick(Screen::Tour, false, false, i != 0)))
                .collect::<Vec<_>>()
        };
        let runs = run();
        assert_eq!(runs, run());
        let stages = runs.iter().map(|d| d.arena).collect::<HashSet<_>>();
        assert_eq!(
            stages,
            rokugan_render::ARENAS.iter().map(|a| a.id).collect()
        );
        assert_eq!(
            runs.iter().map(|d| d.seed).collect::<HashSet<_>>().len(),
            runs.len()
        );
        let roster = rokugan_sim::data::ROSTER
            .iter()
            .map(|f| f.id)
            .collect::<HashSet<_>>();
        assert!(runs.iter().all(|d| d.fighters[0] != d.fighters[1]));
        assert_eq!(
            runs.iter().flat_map(|d| d.fighters).collect::<HashSet<_>>(),
            roster
        );
        assert!(
            runs.iter()
                .filter(|d| d.fighters == runs[0].fighters)
                .map(|d| d.arena)
                .collect::<HashSet<_>>()
                .len()
                > 1
        );
    }
}
