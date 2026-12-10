//! Road of Blades is a session, not a Tournament chapter or a saved bracket.
use super::{Flow, FlowEffect};
use rokugan_sim::rng::{Rng, next_seed};
use rokugan_ui::{FrameAction, MatchSetup, Mode, Screen, data::FighterRow};

const REGULARS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoadPage {
    Fighting,
    Won,
    Lost,
    FinalIntro,
    Ending,
}

pub(crate) struct Road {
    bouts: Vec<MatchSetup>,
    stage: usize,
    pub page: RoadPage,
    pub seed: u32,
}

impl Road {
    pub fn draw<'a>(
        player: &str,
        seed: u32,
        installed: impl Iterator<Item = &'a FighterRow>,
    ) -> Option<Self> {
        let roster: Vec<_> = installed.collect();
        let boss = if player == "akuro" { "katsuo" } else { "akuro" };
        if !roster.iter().any(|f| f.id == player) {
            return None;
        }
        let final_opp = *roster.iter().find(|f| f.id == boss)?;
        let mut pool: Vec<_> = roster
            .into_iter()
            .filter(|f| f.id != player && f.id != "akuro")
            .collect();
        if pool.len() < REGULARS {
            return None;
        }
        // One bounded draw per regular, independent of the bout's combat stream.
        let mut rng = Rng::new(seed);
        let opponents = (0..REGULARS)
            .map(|_| {
                let pick = rng.int(pool.len() as u32) as usize;
                pool.swap_remove(pick)
            })
            .chain(std::iter::once(final_opp));
        let bouts = opponents
            .enumerate()
            .map(|(i, f)| {
                let arenas = rokugan_render::ARENAS;
                let arena = if i == REGULARS {
                    "plains_of_thunder"
                } else if arenas.iter().any(|a| a.id == f.home) {
                    f.home
                } else {
                    arenas[i % arenas.len()].id
                };
                MatchSetup {
                    mode: Mode::Arcade,
                    fighters: [player.into(), f.id.clone()],
                    arena: arena.into(),
                    outfits: [
                        None,
                        (f.id == "akuro").then(|| "02-showdown-default".into()),
                    ],
                }
            })
            .collect();
        Some(Self {
            bouts,
            stage: 0,
            page: RoadPage::Fighting,
            seed,
        })
    }

    pub fn setup(&self) -> &MatchSetup {
        &self.bouts[self.stage]
    }
    pub fn number(&self) -> usize {
        self.stage + 1
    }
    pub fn total(&self) -> usize {
        self.bouts.len()
    }
    pub fn difficulty(&self, base: f64) -> f64 {
        // Normalize the CLI/save value to the actual AI tier before applying the ramp.
        let base = base.trunc();
        let tier = if base == 0.0 || base.is_nan() {
            2.0
        } else {
            base.clamp(1.0, 4.0)
        };
        (tier + f64::from(self.stage >= 5)).min(4.0)
    }
}

impl Flow {
    pub(crate) fn start_road(&mut self, road: Road) -> FlowEffect {
        let setup = road.setup().clone();
        self.road = Some(road);
        self.apply(FrameAction::Start(setup))
    }

    pub(crate) fn road_match_over(&mut self, winner: Option<usize>) {
        if self.screen == Screen::Match
            && let Some(r) = &mut self.road
        {
            r.page = if winner == Some(0) {
                RoadPage::Won
            } else {
                RoadPage::Lost
            };
            self.screen = Screen::Results;
        }
    }

    pub(super) fn advance_road(&mut self) -> FlowEffect {
        let Some(r) = &mut self.road else {
            return FlowEffect::None;
        };
        match (self.screen, r.page) {
            (Screen::Results, RoadPage::Won) if r.number() == r.total() => {
                r.page = RoadPage::Ending;
                self.screen = Screen::Title;
                return FlowEffect::StopMatch;
            }
            (Screen::Results, RoadPage::Won) => {
                r.stage += 1;
                r.seed = next_seed(r.seed);
                if r.number() == r.total() {
                    r.page = RoadPage::FinalIntro;
                    self.screen = Screen::Title;
                    return FlowEffect::StopMatch;
                }
            }
            (Screen::Results, RoadPage::Lost) => r.seed = next_seed(r.seed),
            (Screen::Title, RoadPage::FinalIntro) => {}
            (Screen::Title, RoadPage::Ending) => return self.quit_story(),
            _ => return FlowEffect::None,
        }
        r.page = RoadPage::Fighting;
        let setup = r.setup().clone();
        self.apply(FrameAction::Start(setup))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rokugan_ui::data::RosterData;

    #[test]
    fn road_draw_requires_six_installed_opponents_and_the_boss() {
        let rows = RosterData::load(&crate::app_root().unwrap())
            .unwrap()
            .fighters;
        assert!(Road::draw("natsuko", 7, rows.iter().filter(|r| r.id != "akuro")).is_none());
        let mut minimal: Vec<_> = rows
            .iter()
            .filter(|r| r.id != "natsuko" && r.id != "akuro")
            .take(6)
            .collect();
        minimal.extend(rows.iter().filter(|r| r.id == "natsuko" || r.id == "akuro"));
        assert!(Road::draw("natsuko", 7, minimal.iter().copied()).is_some());
        assert!(Road::draw("natsuko", 7, minimal.into_iter().skip(1)).is_none());
        let make = |player, seed| Road::draw(player, seed, rows.iter()).unwrap();
        assert_ne!(make("natsuko", 7).bouts, make("natsuko", 8).bouts);
        // Frozen JS's alternate boss if an embedding supplies Akuro as P1.
        assert_eq!(make("akuro", 7).bouts.last().unwrap().fighters[1], "katsuo");
        let mut road = make("natsuko", 7);
        road.stage = REGULARS;
        assert_eq!(road.difficulty(4.0), 4.0);
        assert_eq!(road.difficulty(0.0), 3.0);
    }
}
