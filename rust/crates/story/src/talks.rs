//! The 20 pre-fight match talks (docs/story-mode/01-bracket-and-match-talks.md), transcribed
//! verbatim with `[anim]` markers mapped to gesture cues.
//!
//! Conventions from the spec, encoded here:
//! - Both fighters wear the tournament mask and lift it to talk; masks go back down before
//!   ROUND 1 (camera plan note per talk).
//! - Each talk carries a win line for EACH side; only the winner sees theirs.
//! - `Pn` ids are stable — brackets reference them.
//! - Spec staging notes ("Play the line slower", "1-frame shadow lead") ride on `pace`,
//!   `camera` and `staging` fields of the affected Line.

use std::sync::OnceLock;

use crate::model::{
    CameraCue, FighterId, MatchTalk, TalkVariant, f, line,
};

/// Talk gestures the spec adds when missing from the roster anim vocabulary
/// (00-overview.md): bow, shrug, laugh, facepalm, drink, nod, idle_talk.
/// `validate` accepts these plus every roster special/super anim id. DECISION: the anim crate
/// does not implement them yet; the app falls back to `idle_talk`-style neutral staging until
/// they land (open issue in the report — anim is another agent's crate).
pub const TALK_GESTURES: [&str; 7] = ["bow", "shrug", "laugh", "facepalm", "drink", "nod", "idle_talk"];

static TALKS: OnceLock<Vec<MatchTalk>> = OnceLock::new();

fn build() -> Vec<MatchTalk> {
    vec![
        // P1 · Natsuko × Sachiko (Crab scout and her old Wall veteran)
        MatchTalk {
            id: "P1",
            pair: ["natsuko", "sachiko"],
            title: "Crab scout and her old Wall veteran",
            lines: vec![
                line(f("sachiko"), "NATSUKO! They let you out of the trees!").with_anim("laugh"),
                line(f("natsuko"), "Sachiko-sama. I scouted this whole city. It has three hundred exits and no walls.").with_anim("bow"),
                line(f("sachiko"), "Then we'll be the wall. Right after I flatten you.").with_anim("command"),
                line(f("natsuko"), "Understood. I'll report your defeat to the Wall with full honors."),
            ],
            win_lines: [
                ("natsuko", "Report: veteran down. Cause: overconfidence and sake."),
                ("sachiko", "Good scout. Bad wall. Drink with me."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P2 · Rensei × Shizue (Crane duelist, Lion tactician: the old rivalry, played polite)
        MatchTalk {
            id: "P2",
            pair: ["rensei", "shizue"],
            title: "Crane duelist, Lion tactician: the old rivalry, played polite",
            lines: vec![
                line(f("shizue"), "Kakita Rensei. I've studied every duel you've fought.").with_anim("nod"),
                line(f("rensei"), "Then you'll know I win them in one cut.").with_anim("sheathe"),
                line(f("shizue"), "I know you win them in one cut after a very long pause. I've planned for the pause."),
                line(f("rensei"), "...Now I'm thinking about the pause."),
                line(f("shizue"), "Excellent. Phase one complete.").with_anim("command"),
            ],
            win_lines: [
                ("rensei", "Your plan had nine steps. My cut had one."),
                ("shizue", "You paused. I'm sorry. It was in the plan."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P3 · Gendo × Mitsue (the magistrate and the woman he's sure is lying)
        MatchTalk {
            id: "P3",
            pair: ["gendo", "mitsue"],
            title: "The magistrate and the woman he's sure is lying",
            lines: vec![
                line(f("gendo"), "Shosuro Mitsue. Entered as a \"travelling actress\". You've changed your sandals three times today.").with_anim("study"),
                line(f("mitsue"), "Fashion is a crime now, Magistrate?").with_anim("shrug"),
                line(f("gendo"), "Your left sleeve is heavier than your right.").with_anim("point"),
                line(f("mitsue"), "Then you've already found more than most men do.").with_anim("laugh"),
                line(f("gendo"), "I'll note that in the report. Under \"evasive\"."),
            ],
            win_lines: [
                ("gendo", "Case closed. The sleeve held three knives and a sense of humor."),
                ("mitsue", "Note this in your report, Magistrate: you lost."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            // In Mitsue's run (her Final), add after line 5.
            variant: Some(TalkVariant::RunExtraLine {
                run: "mitsue",
                after_line: 5,
                line: line(f("mitsue"), "Gendo. Whatever you deduce about the patron, don't say it aloud.")
                    .with_staging("quietly"),
            }),
        },
        // P4 · Haruki × Yosai (Phoenix shugenja vs the tattooed monk: earnest vs absurd)
        MatchTalk {
            id: "P4",
            pair: ["haruki", "yosai"],
            title: "Phoenix shugenja vs the tattooed monk: earnest vs absurd",
            lines: vec![
                line(f("haruki"), "Togashi-san. I've read that your tattoos channel the elements. I'd love to compare notes.").with_anim("pray"),
                line(f("yosai"), "My notes are on my back. You'd have to read them while I punch you.").with_anim("laugh"),
                line(f("haruki"), "That's... actually a reasonable research method."),
                line(f("yosai"), "Finally, a scholar who understands me."),
            ],
            win_lines: [
                ("haruki", "Fascinating! May I sketch the dragon? Hold still. Please stop breathing fire."),
                ("yosai", "Tally: Fortunes 0, Yosai 42. Phoenix, you are now a footnote."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P5 · Tamotsu × Sayo (the Unicorn trader and the ronin who borrows everything)
        MatchTalk {
            id: "P5",
            pair: ["tamotsu", "sayo"],
            title: "The Unicorn trader and the ronin who borrows everything",
            lines: vec![
                line(f("tamotsu"), "Sayo! Wonderful! Did you bring back the knife you borrowed at the river?").with_anim("openarms"),
                line(f("sayo"), "I'm still borrowing it.").with_anim("shrug"),
                line(f("tamotsu"), "It's been two years."),
                line(f("sayo"), "It's a long borrow."),
                line(f("tamotsu"), "Then I'll take interest. In bruises.").with_anim("throw"),
            ],
            win_lines: [
                ("tamotsu", "Debt cleared. Persimmon will be very pleased."),
                ("sayo", "I'll borrow this victory too. Bring it back one day."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P6 · Natsuko × Gendo (two investigators; one counts footprints, one counts everything)
        MatchTalk {
            id: "P6",
            pair: ["natsuko", "gendo"],
            title: "Two investigators; one counts footprints, one counts everything",
            lines: vec![
                line(f("gendo"), "Hiruma Natsuko. You've walked this courtyard four times.").with_anim("study"),
                line(f("natsuko"), "Five. You missed the time I was on the roof."),
                line(f("gendo"), "...I'll correct the report.").with_anim("point"),
                // The first time anyone says the box is wrong aloud: play slower, crowd quiet.
                line(f("natsuko"), "While you write, count the masks in the patron's box. There are more masks than losers.")
                    .with_pace(crate::model::Pace::Slow)
                    .with_staging("crowd_goes_quiet"),
                line(f("gendo"), "That's... not in my report at all.").with_anim("nod"),
            ],
            win_lines: [
                ("natsuko", "More masks than losers, Magistrate. Count them again tonight."),
                ("gendo", "I accept your evidence. And your surrender."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            // In a meanwhile cutaway, use only the masks line and the winner's line.
            variant: Some(TalkVariant::CutawaySubset { lines: vec![3] }),
        },
        // P7 · Sachiko × Rensei (Crab who smashes hats, Crane with a very nice hat)
        MatchTalk {
            id: "P7",
            pair: ["sachiko", "rensei"],
            title: "Crab who smashes hats, Crane with a very nice hat",
            lines: vec![
                line(f("sachiko"), "Crane! Nice hat.").with_anim("laugh"),
                line(f("rensei"), "Thank you. My mother chose it.").with_anim("bow"),
                line(f("sachiko"), "I'm going to smash it."),
                line(f("rensei"), "Then I'll have to tell my mother. And she will come here. And you will regret it.").with_anim("sheathe"),
                line(f("sachiko"), "...I'll smash it gently.").with_anim("drink").with_staging("beat"),
            ],
            win_lines: [
                ("sachiko", "Hat's fine! Mostly. Tell your mother it was the wind."),
                ("rensei", "The hat survives. My mother thanks you for your restraint."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P8 · Shizue × Mitsue (the strategist who plans for everything vs the person who is not who she says)
        MatchTalk {
            id: "P8",
            pair: ["shizue", "mitsue"],
            title: "The strategist who plans for everything vs the person who is not who she says",
            lines: vec![
                line(f("shizue"), "I've prepared a plan for every opponent. Yours took the longest.").with_anim("command"),
                line(f("mitsue"), "Flattering. Which version of me did you plan for?"),
                line(f("shizue"), "All four."),
                line(f("mitsue"), "There are seven.").with_anim("laugh"),
                line(f("shizue"), "...I'll adapt.").with_staging("beat"),
            ],
            win_lines: [
                ("shizue", "Seven faces. One defeat. I'll update the plan."),
                ("mitsue", "Plan for eight next time."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P9 · Haruki × Sayo (the formal healer and the herbalist who learned in the mud)
        MatchTalk {
            id: "P9",
            pair: ["haruki", "sayo"],
            title: "The formal healer and the herbalist who learned in the mud",
            lines: vec![
                line(f("haruki"), "Sayo-san! I hear you treat wounds without a single invocation.").with_anim("pray"),
                line(f("sayo"), "I chew a root and slap it on. Works every time."),
                line(f("haruki"), "That... can't be hygienic."),
                line(f("sayo"), "Neither is losing. Let's find out which one you catch.").with_anim("throw"),
            ],
            win_lines: [
                ("haruki", "Sit, please. I'll heal you. Spiritually AND hygienically."),
                // Spec marks this one "(roster quote; keep it)" — verbatim from sayo's roster quotes.
                ("sayo", "Chew this. It tastes awful. That means it works."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P10 · Tamotsu × Yosai (the two clowns of the roster try to out-charm each other)
        MatchTalk {
            id: "P10",
            pair: ["tamotsu", "yosai"],
            title: "The two clowns of the roster try to out-charm each other",
            lines: vec![
                line(f("tamotsu"), "Yosai! I'll trade you: one story about my horse for one about your tattoos.").with_anim("openarms"),
                line(f("yosai"), "My tattoos ARE stories. One of them is about your horse.").with_anim("laugh"),
                line(f("tamotsu"), "...Which one?"),
                line(f("yosai"), "You'll see it when I turn around. Which is after you lose.")
                    .with_anim("point")
                    .with_staging("point_at_own_back"),
            ],
            win_lines: [
                ("tamotsu", "Persimmon wants that tattoo. The horse has taste."),
                ("yosai", "Tell Persimmon I drew him handsomer. It's a kindness."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P11 · Natsuko × Haruki (the quiet scout and the chatty shugenja)
        MatchTalk {
            id: "P11",
            pair: ["natsuko", "haruki"],
            title: "The quiet scout and the chatty shugenja",
            lines: vec![
                line(f("haruki"), "I asked the spirits about you. The air kami say you've been watching me for an hour.").with_anim("pray"),
                line(f("natsuko"), "Two hours."),
                line(f("haruki"), "The kami said one!"),
                line(f("natsuko"), "The kami weren't watching for the first hour."),
            ],
            win_lines: [
                ("natsuko", "The spirits are good scouts. I'm better."),
                ("haruki", "The kami apologize for the miscount. I don't."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P12 · Sachiko × Yosai (two loud people discover they agree about sake)
        MatchTalk {
            id: "P12",
            pair: ["sachiko", "yosai"],
            title: "Two loud people discover they agree about sake",
            lines: vec![
                line(f("sachiko"), "Monk! You drink?").with_anim("drink"),
                line(f("yosai"), "Monks don't drink. Monks... reflect. Into cups.").with_anim("laugh"),
                line(f("sachiko"), "Winner buys."),
                line(f("yosai"), "Winner ALWAYS buys, that's how winning works."),
                line(f("sachiko"), "I LIKE him.").with_anim("roar"),
            ],
            win_lines: [
                ("sachiko", "Winner buys! ...Wait. That's me. Monk, you planned this."),
                ("yosai", "Winner buys. I'll take a tetsubo-sized cup."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P13 · Rensei × Mitsue (Crane and Scorpion: court manners over knives)
        MatchTalk {
            id: "P13",
            pair: ["rensei", "mitsue"],
            title: "Crane and Scorpion: court manners over knives",
            lines: vec![
                line(f("rensei"), "Shosuro-san. Your reputation precedes you.").with_anim("bow"),
                line(f("mitsue"), "Which reputation?"),
                line(f("rensei"), "The one where you're standing behind me."),
                line(f("mitsue"), "That one's well earned.")
                    .with_anim("vanish")
                    .with_staging("she_is_now_standing_behind_him"),
                line(f("rensei"), "I practised nine hundred cuts for exactly this.")
                    .with_anim("sheathe")
                    .with_staging("not_turning"),
            ],
            win_lines: [
                ("rensei", "Nine hundred cuts. One for you. Eight hundred ninety-nine to spare."),
                ("mitsue", "You practised nine hundred. I only needed you to turn around once."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P14 · Gendo × Tamotsu (the magistrate audits the trader)
        MatchTalk {
            id: "P14",
            pair: ["gendo", "tamotsu"],
            title: "The magistrate audits the trader",
            lines: vec![
                line(f("gendo"), "Ide Tamotsu. Your caravan declared twelve crates at the gate. I counted thirteen.").with_anim("study"),
                line(f("tamotsu"), "The thirteenth is a gift for you, Magistrate!").with_anim("openarms"),
                line(f("gendo"), "That's a bribe."),
                line(f("tamotsu"), "It's persimmons."),
                line(f("gendo"), "...It's a bribe of persimmons.").with_staging("beat"),
            ],
            win_lines: [
                ("gendo", "The persimmons are confiscated. As evidence. I'll be eating the evidence."),
                ("tamotsu", "Keep the persimmons, Magistrate. Consider it a fine I paid in advance."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P15 · Shizue × Sayo (the Lion tactician meets a ronin who never read the books)
        MatchTalk {
            id: "P15",
            pair: ["shizue", "sayo"],
            title: "The Lion tactician meets a ronin who never read the books",
            lines: vec![
                line(f("shizue"), "Sayo. I can't find a single record of your training.").with_anim("command"),
                line(f("sayo"), "Wave-women don't keep records. We keep scars."),
                line(f("shizue"), "Then I'll fight you with no plan at all."),
                line(f("sayo"), "You say that like it's hard.").with_anim("shrug"),
            ],
            win_lines: [
                ("shizue", "No plan. I'll admit it was terrifying. Thank you for the lesson."),
                // Spec marks this one "(roster quote)" — verbatim from sayo's roster quotes.
                ("sayo", "Samurai always forget to watch the ground."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P16 · Natsuko × Mitsue (the scout spots the shinobi, and neither will admit it)
        MatchTalk {
            id: "P16",
            pair: ["natsuko", "mitsue"],
            title: "The scout spots the shinobi, and neither will admit it",
            lines: vec![
                line(f("natsuko"), "You were on the roof last night."),
                line(f("mitsue"), "So were you."),
                line(f("natsuko"), "I was scouting."),
                line(f("mitsue"), "I was being scouted. It's harder than it looks.").with_anim("shrug"),
                line(f("natsuko"), "You were watching the patron's box.").with_staging("quiet"),
                line(f("mitsue"), "Fight.").with_staging("masks_down_very_fast"),
            ],
            win_lines: [
                ("natsuko", "You're good. Next time, don't stand downwind."),
                ("mitsue", "Forget the roof, Hiruma. It's safer for you."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P17 · Sachiko × Shizue (Crab bluntness meets Lion strategy)
        MatchTalk {
            id: "P17",
            pair: ["sachiko", "shizue"],
            title: "Crab bluntness meets Lion strategy",
            lines: vec![
                line(f("shizue"), "Hida Sachiko. My plan for you is simple: avoid the tetsubo.").with_anim("command"),
                line(f("sachiko"), "Everyone's plan is to avoid the tetsubo!").with_anim("laugh"),
                line(f("shizue"), "And?"),
                line(f("sachiko"), "And the tetsubo has a plan too!").with_anim("roar"),
            ],
            win_lines: [
                ("sachiko", "The tetsubo's plan worked. It usually does."),
                ("shizue", "Avoiding the tetsubo: harder than predicted. Plan revised."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P18 · Rensei × Sayo (the formal duelist and the ronin with a borrowed sword)
        MatchTalk {
            id: "P18",
            pair: ["rensei", "sayo"],
            title: "The formal duelist and the ronin with a borrowed sword",
            lines: vec![
                line(f("rensei"), "Sayo-san, that blade is a Kakita blade.").with_anim("bow"),
                line(f("sayo"), "I borrowed it."),
                line(f("rensei"), "From whom?"),
                line(f("sayo"), "A Kakita.").with_anim("shrug"),
                line(f("rensei"), "I have so many questions, and I'll ask them after I win it back.").with_staging("beat"),
                line(f("rensei"), "You strike before the duel begins. That isn't iaijutsu.").with_anim("sheathe"),
                line(f("sayo"), "That's why it works.").with_anim("shrug"),
                line(f("sayo"), "He didn't need it anymore.").with_staging("masks_down_light"),
            ],
            win_lines: [
                ("rensei", "The blade comes home. And the owner's name, please. My family is curious."),
                // Spec marks this one "(roster quote)" — verbatim from sayo's roster quotes.
                ("sayo", "I borrowed this sword. I'll borrow your dignity too."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P19 · Gendo × Yosai (two Dragon: the deducer who can't deduce the monk)
        MatchTalk {
            id: "P19",
            pair: ["gendo", "yosai"],
            title: "Two Dragon: the deducer who can't deduce the monk",
            lines: vec![
                line(f("gendo"), "Togashi Yosai. I have deduced everyone in this tournament. Except you.").with_anim("study"),
                line(f("yosai"), "I'm a simple monk. Tattoos, fire, jokes. What is there to deduce?").with_anim("laugh"),
                // Foreshadowing for Yosai's bad ending: play the shadow line with a 1-frame
                // shadow lead in the staging (spec note).
                line(f("gendo"), "Your shadow arrived a moment before you did.")
                    .with_camera(CameraCue::ShadowLeadOneFrame)
                    .with_staging("shadow_lead_1f"),
                line(f("yosai"), "...Good shadow. Keen.").with_staging("smile_fixed_beat"),
                line(f("gendo"), "I'll put it in the report.").with_anim("point"),
                line(f("yosai"), "Please spell my name right. It's the only one I'm using."),
            ],
            win_lines: [
                ("gendo", "Report: subject laughed at everything. Shadow did not."),
                ("yosai", "Report: magistrate lost. Spell it right."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
        // P20 · Haruki × Tamotsu (the polite shugenja and the Unicorn who brought a horse indoors)
        MatchTalk {
            id: "P20",
            pair: ["haruki", "tamotsu"],
            title: "The polite shugenja and the Unicorn who brought a horse indoors",
            lines: vec![
                line(f("haruki"), "Ide-san, is that your horse in the arena?").with_anim("pray"),
                line(f("tamotsu"), "Persimmon! He wanted to see me fight.").with_anim("openarms"),
                line(f("haruki"), "The fire kami are uncomfortable with him."),
                line(f("tamotsu"), "Persimmon is uncomfortable with the fire kami. It's mutual."),
            ],
            win_lines: [
                ("haruki", "Please apologise to Persimmon. The fire kami have."),
                ("tamotsu", "Persimmon says good match. He says it with his ears."),
            ],
            camera_plan: crate::model::TALK_CAMERA_PLAN,
            variant: None,
        },
    ]
}

/// All 20 talks (stable order P1..P20).
pub fn all() -> &'static [MatchTalk] {
    TALKS.get_or_init(build).as_slice()
}

/// A talk by its `Pn` id.
pub fn by_id(id: &str) -> Option<&'static MatchTalk> {
    all().iter().find(|t| t.id == id)
}

/// The talk written for a specific pair (order-insensitive), if any.
pub fn for_pair(a: FighterId, b: FighterId) -> Option<&'static MatchTalk> {
    all().iter().find(|t| t.matches(a, b))
}

/// Win line to show in a meanwhile cutaway when the pair has no written talk (`—` in the
/// bracket table): the winner's first roster quote (spec: "show the winner's roster quote only").
pub fn fallback_cutaway_line(winner: FighterId) -> &'static str {
    rokugan_sim::data::fighter_def(winner).quotes[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_talks_with_unique_pair_ids() {
        let talks = all();
        assert_eq!(talks.len(), 20);
        let mut seen: Vec<&str> = Vec::new();
        for t in talks {
            assert!(!seen.contains(&t.id), "duplicate talk id {}", t.id);
            seen.push(t.id);
            // pair order as written in the spec table (P1 = natsuko × sachiko, ...)
            assert_eq!(t.pair.len(), 2);
            assert_ne!(t.pair[0], t.pair[1]);
        }
    }

    #[test]
    fn win_lines_cover_both_sides_and_respect_pair() {
        for t in all() {
            let mut ids: Vec<&str> = t.win_lines.iter().map(|(id, _)| *id).collect();
            ids.sort_unstable();
            let mut pair = t.pair;
            pair.sort_unstable();
            assert_eq!(ids, pair, "{} win lines must be one per side", t.id);
        }
    }

    #[test]
    fn lookup_by_pair_is_order_insensitive() {
        let t = for_pair("sachiko", "natsuko").expect("P1");
        assert_eq!(t.id, "P1");
        assert_eq!(for_pair("natsuko", "sachiko").unwrap().id, "P1");
        assert!(for_pair("yosai", "haruki").is_some()); // P4 written both ways in runs
        assert!(for_pair("natsuko", "yosai").is_none()); // no written talk anywhere
    }

    #[test]
    fn p6_cutaway_subset_is_the_masks_line() {
        let t = by_id("P6").unwrap();
        let lines = t.cutaway_lines();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].text.contains("more masks than losers"));
        assert!(matches!(lines[0].pace, crate::model::Pace::Slow));
    }

    #[test]
    fn p3_extra_line_targets_mitsue_run_after_line_five() {
        let t = by_id("P3").unwrap();
        match &t.variant {
            Some(TalkVariant::RunExtraLine { run, after_line, .. }) => {
                assert_eq!(*run, "mitsue");
                assert_eq!(*after_line, 5);
                assert_eq!(t.lines.len(), 5); // extra line appends at the end
            }
            other => panic!("unexpected variant {other:?}"),
        }
    }
}