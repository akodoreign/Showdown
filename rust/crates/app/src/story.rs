//! App-owned presentation sequence over story crate data.
use rokugan_story::bracket::{MatchSlot, RunStep};
use rokugan_story::model::{CameraCue, Speaker};
use rokugan_story::model::{FighterId, Pace, TalkVariant, f, line};
use rokugan_story::{
    Beat, Chapter, EndingKind, Line, Scene, bracket, content, iuchiban, roster, talks,
};
use rokugan_ui::{MatchSetup, Mode};
use std::rc::Rc;

/// Shared script for one contiguous scene (including interleaved Wan and title cards).
#[derive(Debug)]
pub struct StoryScene {
    pub stage: Option<&'static str>,
    pub actors: Box<[Speaker]>,
    pub match_talk: bool,
    pub beats: Box<[Beat]>,
}

/// An immutable sample of the playhead. No clock advances during rendering.
#[derive(Clone)]
pub(crate) struct SceneFrame {
    pub scene: Rc<StoryScene>,
    pub speaker: Option<usize>,
    pub gesture: Option<&'static str>,
    pub shot: CameraCue,
    pub tick: u32,
    pub line_tick: u32,
    /// Ticks left in the last line, for lowering tournament masks before the bout.
    pub closing_ticks: Option<u32>,
}

#[cfg(test)]
mod scene_tests;

pub fn travelers() -> impl Iterator<Item = &'static Chapter> {
    content::all()
        .iter()
        .filter(|c| roster::is_playable(c.fighter))
}

#[derive(Debug, Clone)]
pub enum Page {
    Scene {
        title: &'static str,
        scene: Rc<StoryScene>,
        id: Option<&'static str>,
        group: usize,
        ordinal: usize,
        start_tick: u32,
        ticks: u32,
    },
    Bracket(&'static bracket::BracketRun),
    Fight {
        slot: Option<MatchSlot>,
        opponent: FighterId,
    },
}

pub struct StoryRun {
    pub chapter: &'static Chapter,
    pub bracket: &'static bracket::BracketRun,
    pages: Vec<Page>,
    index: usize,
    elapsed: u32,
    pub cards_only: bool,
    pub retry: bool,
    pub won_bout: bool,
}

impl StoryRun {
    pub fn new(player: FighterId) -> Option<Self> {
        if !roster::is_playable(player) {
            return None;
        }
        let chapter = content::by_fighter(player)?;
        let bracket = bracket::run_for(player)?;
        let mut pages = Vec::new();
        scene(&mut pages, "Prologue", &chapter.prologue, 30);
        for step in bracket::run_sequence(bracket) {
            match step {
                RunStep::BracketScreen => pages.push(Page::Bracket(bracket)),
                RunStep::PlayerMatch(slot) => {
                    let i = match slot {
                        MatchSlot::Qf1 => 0,
                        MatchSlot::Sf1 => 1,
                        MatchSlot::Final => 2,
                    };
                    let (opponent, talk) = bracket.player_path()[i];
                    let title = ["Quarterfinal", "Semifinal", "Final"][i];
                    let talk = talk.and_then(talks::by_id)?;
                    let mut beats: Vec<_> = talk.lines.iter().copied().map(Beat::Line).collect();
                    if let Some(TalkVariant::RunExtraLine {
                        run,
                        after_line,
                        line,
                    }) = &talk.variant
                        && *run == player
                    {
                        beats.insert((*after_line).min(beats.len()), Beat::Line(*line));
                    }
                    sequence(
                        &mut pages,
                        title,
                        Some(content::MATCH_STAGE),
                        Some(talk.id),
                        &[f(player), f(opponent)],
                        beats,
                        18,
                    );
                    pages.push(Page::Fight {
                        slot: Some(slot),
                        opponent,
                    });
                    if let Some(text) = talk.win_line_for(player) {
                        sequence(
                            &mut pages,
                            title,
                            Some(content::MATCH_STAGE),
                            None,
                            &[f(player), f(opponent)],
                            vec![Beat::Line(line(f(player), text))],
                            4,
                        );
                    }
                }
                RunStep::Meanwhile(stage) => {
                    for bout in bracket.meanwhile(stage) {
                        let mut beats = Vec::new();
                        let written = bout.talk.and_then(talks::by_id);
                        if let Some(talk) = written {
                            // Short montage: use the authored subset, or the opening exchange.
                            beats.extend(
                                talk.cutaway_lines()
                                    .into_iter()
                                    .take(2)
                                    .copied()
                                    .map(Beat::Line),
                            );
                        }
                        let text = written
                            .and_then(|t| t.win_line_for(bout.winner))
                            .unwrap_or_else(|| talks::fallback_cutaway_line(bout.winner));
                        beats.push(Beat::Line(line(f(bout.winner), text)));
                        beats.push(Beat::Direction(
                            "The defeated fighter's mask falls into the patron's box.",
                        ));
                        sequence(
                            &mut pages,
                            "Meanwhile",
                            Some(content::MATCH_STAGE),
                            None,
                            &[f(bout.winner), f(bout.loser)],
                            beats,
                            8,
                        );
                    }
                }
                RunStep::Beat1 => scene(&mut pages, "Between rounds · I", &chapter.beat1, 15),
                RunStep::Beat2 => scene(&mut pages, "Between rounds · II", &chapter.beat2, 15),
                RunStep::Reveal => {
                    let mut beats = iuchiban::reveal_shared_beats();
                    beats.splice(3..3, chapter.reveal.beats.iter().cloned());
                    sequence(
                        &mut pages,
                        "The patron unmasks",
                        chapter.reveal.loc.stage,
                        Some(chapter.reveal.id),
                        &[f(player), f(roster::IUCHIBAN_ID)],
                        beats,
                        30,
                    );
                }
                RunStep::BossFight => pages.push(Page::Fight {
                    slot: None,
                    opponent: bracket.final_opponent(),
                }),
                RunStep::Ending => scene(
                    &mut pages,
                    "Ending",
                    &chapter.ending,
                    match chapter.ending_kind {
                        EndingKind::Personal => 48,
                        EndingKind::True => 90,
                        EndingKind::Bad => 60,
                    },
                ),
            }
        }
        Some(Self {
            chapter,
            bracket,
            pages,
            index: 0,
            elapsed: 0,
            cards_only: false,
            retry: false,
            won_bout: false,
        })
    }

    /// Read-only showcase excerpt: keep the authored dialogue and staging,
    /// then use the story player's own Wan fallback cards.
    pub(crate) fn showcase_steppe() -> Option<Self> {
        let mut run = Self::new("tamotsu")?;
        let mut beats: Vec<_> = run.chapter.prologue.beats.iter().take(3).cloned().collect();
        beats.extend([
            Beat::WanClip { clip: rokugan_story::wan::IRON_BOX },
            Beat::WanClip { clip: rokugan_story::wan::MASKS_SWIRL },
        ]);
        run.pages.clear();
        sequence(&mut run.pages, "Unicorn Steppe · Persimmon", run.chapter.prologue.loc.stage, None, &[], beats, 13);
        Some(run)
    }

    pub fn page(&self) -> Option<&Page> {
        self.pages.get(self.index)
    }

    pub fn beat(&self) -> Option<&Beat> {
        let Page::Scene { scene, ordinal, .. } = self.page()? else {
            return None;
        };
        scene.beats.get(*ordinal)
    }

    pub(crate) fn staged_frame(&self) -> Option<SceneFrame> {
        let Page::Scene {
            scene,
            ordinal,
            start_tick,
            ticks,
            ..
        } = self.page()?
        else {
            return None;
        };
        if self.cards_only {
            return None;
        }
        scene.stage?;
        let (speaker, gesture, cue) = match self.beat()? {
            Beat::Line(l) => (
                scene.actors.iter().position(|s| *s == l.speaker),
                l.anim,
                l.camera,
            ),
            Beat::Direction(_) => (None, None, None),
            Beat::WanClip { .. } | Beat::Card(_) | Beat::Sfx(_) => return None,
        };
        // Reserve bookends inside the existing duration — no extra input or save pages.
        let wide = speaker.is_none()
            || (*ordinal == 0 && self.elapsed < 24)
            || (*ordinal + 1 == scene.beats.len() && self.elapsed + 18 >= *ticks);
        Some(SceneFrame {
            scene: Rc::clone(scene),
            speaker,
            gesture,
            shot: if wide {
                CameraCue::TwoShot
            } else {
                cue.unwrap_or(CameraCue::Single)
            },
            tick: start_tick + self.elapsed,
            line_tick: self.elapsed,
            closing_ticks: (*ordinal + 1 == scene.beats.len())
                .then(|| ticks.saturating_sub(self.elapsed)),
        })
    }

    pub fn setup(&self) -> Option<MatchSetup> {
        let Page::Fight { slot, opponent } = self.page()? else {
            return None;
        };
        Some(MatchSetup {
            mode: Mode::Arcade,
            fighters: [self.chapter.fighter.into(), (*opponent).into()],
            outfits: [None, None],
            arena: if slot.is_none() {
                content::BOSS_STAGE
            } else {
                content::MATCH_STAGE
            }
            .into(),
        })
    }

    pub(crate) fn next_in_group(&self, group: usize) -> bool {
        matches!(self.pages.get(self.index + 1), Some(Page::Scene { group: next, .. }) if *next == group)
    }

    pub(crate) fn tick(&mut self) -> bool {
        self.elapsed += 1;
        matches!(self.page(), Some(Page::Scene { ticks, .. }) if self.elapsed >= *ticks)
    }

    pub(crate) fn rewind_talk(&mut self) {
        if matches!(self.page(), Some(Page::Fight { slot: Some(_), .. })) {
            if let Some(Page::Scene { id: Some(id), .. }) = self.pages.get(self.index - 1) {
                let id = *id;
                while self.index > 0
                    && matches!(self.pages[self.index - 1], Page::Scene { id: Some(prior), .. } if prior == id)
                {
                    self.index -= 1;
                }
            }
        }
        self.elapsed = 0;
        self.retry = false;
        self.won_bout = false;
    }

    pub(crate) fn advance(&mut self) -> Option<&'static str> {
        let watched = match (self.page(), self.pages.get(self.index + 1)) {
            (Some(Page::Scene { id: Some(id), .. }), Some(Page::Scene { id: Some(next), .. }))
                if id == next =>
            {
                None
            }
            (Some(Page::Scene { id, .. }), _) => *id,
            _ => None,
        };
        self.index += 1;
        self.elapsed = 0;
        self.retry = false;
        self.won_bout = false;
        watched
    }
}

fn scene(pages: &mut Vec<Page>, title: &'static str, scene: &Scene, seconds: u32) {
    sequence(
        pages,
        title,
        scene.loc.stage,
        Some(scene.id),
        &[],
        scene.beats.clone(),
        seconds,
    );
}

fn sequence(
    pages: &mut Vec<Page>,
    title: &'static str,
    stage: Option<&'static str>,
    id: Option<&'static str>,
    cast: &[Speaker],
    beats: Vec<Beat>,
    seconds: u32,
) {
    let weight = |beat: &Beat| match beat {
        Beat::Line(Line { text, pace, .. }) => {
            (22 + text.chars().count() as u32) * if *pace == Pace::Slow { 2 } else { 1 }
        }
        Beat::WanClip { .. } => 110,
        Beat::Sfx(_) => 0,
        _ => 75,
    };
    let sum: u32 = beats.iter().map(weight).sum::<u32>().max(1);
    let group = pages.len();
    let mut actors = cast.to_vec();
    for beat in &beats {
        if let Beat::Line(l) = beat
            && l.speaker != Speaker::Narrator
            && !actors.contains(&l.speaker)
        {
            actors.push(l.speaker);
        }
    }
    let scene = Rc::new(StoryScene {
        stage,
        actors: actors.into(),
        beats: beats.into(),
        match_talk: id.and_then(talks::by_id).is_some(),
    });
    let mut start_tick = 0;
    for (ordinal, beat) in scene.beats.iter().enumerate() {
        let ticks = (weight(beat) * seconds * 60 / sum).max(1)
            + match beat {
                Beat::Line(l) => l.wait_frames.unwrap_or(0),
                _ => 0,
            };
        pages.push(Page::Scene {
            title,
            scene: Rc::clone(&scene),
            id,
            group,
            ordinal,
            start_tick,
            ticks,
        });
        start_tick += ticks;
    }
}
