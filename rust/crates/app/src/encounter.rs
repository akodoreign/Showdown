//! Costume-specific pre-bout films. Keep the speaker order independent of player side.
use rokugan_ui::{MatchSetup, Mode};

pub const WINTER_COURT: &str = "assets/cinematics/encounters/winter-court-courtesy.mp4";

pub fn winter_court_video(setup: &MatchSetup) -> Option<&'static str> {
    if setup.mode == Mode::Training {
        return None;
    }
    let slot = |i: usize| (setup.fighters[i].as_str(), setup.outfits[i].as_deref());
    let natsuko = ("natsuko", Some("03-miko"));
    let rensei = ("rensei", Some("kabuki"));
    let pair = [slot(0), slot(1)];
    (pair == [natsuko, rensei] || pair == [rensei, natsuko]).then_some(WINTER_COURT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winter_court_requires_both_costumes_in_the_correct_slots() {
        for mode in [Mode::Arcade, Mode::Versus, Mode::VersusCpu, Mode::Training] {
            for reverse in [false, true] {
                for a in [
                    None,
                    Some("03-breakwater-watch"),
                    Some("03-miko"),
                    Some("kabuki"),
                ] {
                    for b in [
                        None,
                        Some("01-snow-diamond-kimono"),
                        Some("kabuki"),
                        Some("03-miko"),
                    ] {
                        let mut setup = MatchSetup {
                            mode,
                            fighters: ["natsuko".into(), "rensei".into()],
                            outfits: [a.map(String::from), b.map(String::from)],
                            arena: String::new(),
                        };
                        if reverse {
                            setup.fighters.reverse();
                            setup.outfits.reverse();
                        }
                        let play =
                            mode != Mode::Training && a == Some("03-miko") && b == Some("kabuki");
                        assert_eq!(winter_court_video(&setup), play.then_some(WINTER_COURT));
                        setup.fighters[0] = "mitsue".into();
                        assert_eq!(winter_court_video(&setup), None);
                    }
                }
            }
        }
    }
}
