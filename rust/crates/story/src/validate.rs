//! Whole-crate content validation — the cross-checks the tests also run, exposed as one call
//! the app can make at startup (or in CI): every fighter id legal for the sim, every talk/scene
//! reference resolvable, every line inside the dialogue-box limit, every stage/portrait/Wan clip
//! name real. Pure logic checks always run; asset checks (stages.json, bust files) run when an
//! [`AssetPaths`] is supplied (tests use [`AssetPaths::repo_relative`]; the app passes its own
//! runtime asset root).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::bracket::{self, BracketRun};
use crate::content::{self, Chapter};
use crate::iuchiban::{BOSS_MOVES, SIGNATURE_SPECIALS, mirror_taunt, reveal_shared_beats};
use crate::model::{Beat, Line, MAX_LINE_CHARS, PORTRAITS, Scene, Speaker};
use crate::roster::{self, PLAYABLE};
use crate::talks::{self, TALK_GESTURES};
use crate::wan;

/// Where the asset files live. `stages_json` is parsed for its top-level keys (stage ids);
/// `busts_root` should contain `<fighter>/<expression>.png` dirs.
#[derive(Debug, Clone)]
pub struct AssetPaths {
    pub stages_json: PathBuf,
    pub busts_root: PathBuf,
}

impl AssetPaths {
    /// Dev-repo locations relative to this crate: `rust/crates/story` -> repo root `assets/`.
    #[must_use]
    pub fn repo_relative() -> Self {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets");
        Self {
            stages_json: base.join("stages/stages.json"),
            busts_root: base.join("busts"),
        }
    }
}

/// Load stage ids from a stages.json (top-level object keys).
pub fn load_stage_ids(stages_json: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(stages_json)
        .map_err(|e| format!("read {}: {e}", stages_json.display()))?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", stages_json.display()))?;
    let obj = v.as_object().ok_or("stages.json is not an object")?;
    Ok(obj.keys().cloned().collect())
}

/// Every animation cue the content may use: roster special/super anims + the spec's talk
/// gestures (bow, shrug, laugh, facepalm, drink, nod, idle_talk).
pub fn known_anim_vocab() -> BTreeSet<&'static str> {
    let mut s: BTreeSet<&'static str> = TALK_GESTURES.into_iter().collect();
    for def in rokugan_sim::data::ROSTER.iter() {
        for sp in def.specials.iter() {
            s.insert(sp.anim);
        }
        s.insert(def.super_move.anim);
    }
    s
}

/// Run every check. Returns all problems found (empty vec => content is consistent).
pub fn validate_all(paths: Option<&AssetPaths>) -> Result<(), Vec<String>> {
    let mut errs: Vec<String> = Vec::new();

    // --- 1. roster integrity -------------------------------------------------
    let roster_ids: Vec<&str> = rokugan_sim::data::ROSTER.iter().map(|d| d.id).collect();
    for id in PLAYABLE.iter().chain(roster::BOSS_ONLY_ROSTER.iter()) {
        if !roster_ids.contains(id) {
            errs.push(format!("roster: {id} not in sim ROSTER"));
        }
    }
    if roster::is_iuchiban(crate::roster::IUCHIBAN_ID) && roster_ids.contains(&crate::roster::IUCHIBAN_ID) {
        errs.push("roster: iuchiban must NOT be in the sim roster".into());
    }

    // --- 2. talks -------------------------------------------------------------
    let anims = known_anim_vocab();
    let all_talks = talks::all();
    if all_talks.len() != 20 {
        errs.push(format!("talks: expected 20, found {}", all_talks.len()));
    }
    for t in all_talks {
        for &p in &t.pair {
            if !roster::is_playable(p) {
                errs.push(format!("talk {}: pair member {p} not playable", t.id));
            }
        }
        let mut wl: Vec<&str> = t.win_lines.iter().map(|(i, _)| *i).collect();
        wl.sort_unstable();
        let mut pair = t.pair;
        pair.sort_unstable();
        if wl != pair {
            errs.push(format!("talk {}: win lines do not cover the pair", t.id));
        }
        let mut lines: Vec<Line> = t.lines.clone();
        if let Some(crate::model::TalkVariant::RunExtraLine { run, after_line, line }) = &t.variant {
            if !roster::is_playable(run) {
                errs.push(format!("talk {}: variant run {run} not playable", t.id));
            }
            if *after_line > t.lines.len() {
                errs.push(format!("talk {}: after_line {} out of range", t.id, after_line));
            }
            lines.push(*line);
        }
        for l in &lines {
            check_line(t.id, l, &anims, &mut errs);
        }
    }

    // --- 3. brackets ----------------------------------------------------------
    for r in bracket::all() {
        check_bracket(r, &mut errs);
    }

    // --- 4. chapters / scenes ---------------------------------------------------
    // Stage ids: only when asset paths were given and the file parsed. A missing/invalid
    // stages.json is reported as an error rather than silently skipping stage checks.
    let stages: Vec<String> = match paths {
        Some(p) => match load_stage_ids(&p.stages_json) {
            Ok(ids) => ids,
            Err(e) => {
                errs.push(e);
                Vec::new()
            }
        },
        None => Vec::new(),
    };
    let mut scene_ids: BTreeSet<&str> = BTreeSet::new();
    let mut all_scenes: Vec<&Scene> = Vec::new();
    for c in content::all() {
        check_chapter(c, &stages, paths, &anims, &mut errs);
        for s in [&c.prologue, &c.beat1, &c.beat2, &c.reveal, &c.ending] {
            if !scene_ids.insert(s.id) {
                errs.push(format!("scenes: duplicate id {}", s.id));
            }
            all_scenes.push(s);
        }
    }
    // Shared reveal staging + mirror taunts are content too.
    let shared = Scene {
        id: "iuchiban.reveal_shared",
        kind: crate::model::SceneKind::Reveal,
        loc: crate::model::SceneLoc::new(Some(content::MATCH_STAGE), None),
        beats: reveal_shared_beats(),
    };
    all_scenes.push(&shared);
    check_scene(&shared, &stages, paths, &anims, &mut errs);
    for p in PLAYABLE {
        let taunt = Scene {
            id: "iuchiban.mirror_taunt",
            kind: crate::model::SceneKind::BossIntro,
            loc: crate::model::SceneLoc::new(Some(content::BOSS_STAGE), None),
            beats: mirror_taunt(p).into_iter().map(Beat::Line).collect(),
        };
        check_scene(&taunt, &stages, paths, &anims, &mut errs);
    }

    // --- 5. iuchiban data --------------------------------------------------------
    let mut sig_ids: BTreeSet<&str> = BTreeSet::new();
    for (f, sid) in SIGNATURE_SPECIALS.iter() {
        if !sig_ids.insert(f) {
            errs.push(format!("iuchiban: duplicate signature entry for {f}"));
        }
        if !roster::is_playable(f) {
            errs.push(format!("iuchiban: signature source {f} not playable"));
        }
        let def = rokugan_sim::data::fighter_def(f);
        if !def.specials.iter().any(|sp| sp.id == *sid) {
            errs.push(format!("iuchiban: {f} has no special {sid} in sim data"));
        }
    }
    for f in PLAYABLE {
        if !sig_ids.contains(f) {
            errs.push(format!("iuchiban: no curated signature special for {f}"));
        }
    }
    let mut move_ids: BTreeSet<&str> = BTreeSet::new();
    for m in BOSS_MOVES.iter() {
        if !move_ids.insert(m.id) {
            errs.push(format!("iuchiban: duplicate boss move id {}", m.id));
        }
        if !matches!(m.kind, "command_grab" | "projectile" | "super") {
            errs.push(format!("iuchiban: move {} has non-sim kind {}", m.id, m.kind));
        }
    }

    // --- 6. wan clips referenced by content must exist ---------------------------
    if let Ok(list) = wan::try_shots() {
        let names: BTreeSet<&str> = list.shots.iter().map(|s| s.name.as_str()).collect();
        for s in &all_scenes {
            for b in &s.beats {
                if let Beat::WanClip { clip } = b {
                    if !names.contains(clip) {
                        errs.push(format!("wan: scene {} references unknown clip {clip}", s.id));
                    }
                }
            }
        }
    } else {
        errs.push("wan: embedded shot list failed to parse".into());
    }

    // --- 7. save model sanity -----------------------------------------------------
    let fresh = crate::progress::StorySave::fresh();
    if crate::progress::StorySave::from_json(&fresh.to_json()).is_err() {
        errs.push("save: fresh StorySave does not round-trip".into());
    }

    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs)
    }
}

fn check_line(where_: &str, l: &Line, anims: &BTreeSet<&'static str>, errs: &mut Vec<String>) {
    let len = l.text.chars().count();
    if len > MAX_LINE_CHARS {
        errs.push(format!("{where_}: line {} chars (> {MAX_LINE_CHARS}): {}", len, l.text));
    }
    if let Some(a) = l.anim {
        if !anims.contains(a) {
            errs.push(format!("{where_}: anim cue '{a}' not in vocabulary"));
        }
    }
    if let Some(p) = l.portrait {
        if !PORTRAITS.contains(&p) {
            errs.push(format!("{where_}: portrait '{p}' not one of {PORTRAITS:?}"));
        }
    }
    if let Some(Speaker::Fighter(fid)) = Some(l.speaker) {
        if !roster::is_scriptable_fighter(fid) {
            errs.push(format!("{where_}: speaker fighter '{fid}' is not scriptable"));
        }
    }
}

fn walk_scene_lines<'a>(s: &'a Scene, out: &mut Vec<&'a Line>) {
    for b in &s.beats {
        if let Beat::Line(l) = b {
            out.push(l);
        }
    }
}

fn check_scene(
    s: &Scene,
    stages: &[String],
    paths: Option<&AssetPaths>,
    anims: &BTreeSet<&'static str>,
    errs: &mut Vec<String>,
) {
    if let Some(stage) = s.loc.stage {
        if !stages.is_empty() && !stages.iter().any(|id| id == stage) {
            errs.push(format!("scene {}: unknown stage '{stage}'", s.id));
        }
    }
    let mut lines: Vec<&Line> = Vec::new();
    walk_scene_lines(s, &mut lines);
    for l in lines {
        check_line(s.id, l, anims, errs);
        // Bust expression file existence when we know the asset root.
        if let (Some(paths), Speaker::Fighter(fid), Some(port)) = (paths, l.speaker, l.portrait) {
            let expr_path = paths.busts_root.join(fid).join(format!("{port}.png"));
            if !expr_path.exists() {
                errs.push(format!("scene {}: missing bust file {}", s.id, expr_path.display()));
            }
        }
    }
    for b in &s.beats {
        if let Beat::WanClip { clip } = b {
            if wan::by_name(clip).is_none() {
                errs.push(format!("scene {}: unknown wan clip '{clip}'", s.id));
            }
        }
    }
}

fn check_chapter(c: &Chapter, stages: &[String], paths: Option<&AssetPaths>, anims: &BTreeSet<&'static str>, errs: &mut Vec<String>) {
    if !roster::is_playable(c.fighter) {
        errs.push(format!("chapter {}: fighter not playable", c.title));
    }
    for s in [&c.prologue, &c.beat1, &c.beat2, &c.reveal, &c.ending] {
        check_scene(s, stages, paths, anims, errs);
    }
    // bust directory existence for the chapter's own fighter
    if let Some(paths) = paths {
        let dir = paths.busts_root.join(c.fighter);
        if !dir.is_dir() {
            errs.push(format!("chapter {}: no bust dir at {}", c.fighter, dir.display()));
        }
    }
}

fn check_bracket(r: &BracketRun, errs: &mut Vec<String>) {
    let entrants = r.entrants();
    if entrants.len() != 8 {
        errs.push(format!("bracket {}: {} entrants", r.player, entrants.len()));
    }
    for e in entrants.iter().chain(r.qualifiers_out.iter()) {
        if !roster::is_playable(*e) {
            errs.push(format!("bracket {}: non-playable id {e}", r.player));
        }
    }
    let mut all10: Vec<&str> = entrants.iter().chain(r.qualifiers_out.iter()).copied().collect();
    all10.sort_unstable();
    let mut want = PLAYABLE.to_vec();
    want.sort_unstable();
    if all10 != want {
        errs.push(format!("bracket {}: run does not cover the 10 fighters", r.player));
    }
    let check_ai = |m: &bracket::AiMatch, where_: &str, errs: &mut Vec<String>| {
        for f in [m.winner, m.loser] {
            if !roster::is_playable(f) {
                errs.push(format!("bracket {} {where_}: non-playable {f}", r.player));
            }
        }
        if m.winner == m.loser {
            errs.push(format!("bracket {} {where_}: winner == loser", r.player));
        }
        match m.talk {
            Some(id) => match talks::by_id(id) {
                Some(t) if t.matches(m.winner, m.loser) => {}
                Some(_) => errs.push(format!("bracket {} {where_}: talk {id} is not this pair", r.player)),
                None => errs.push(format!("bracket {} {where_}: unknown talk {id}", r.player)),
            },
            // `—` in the table: no written talk may exist for this pair.
            None => {
                if let Some(t) = talks::for_pair(m.winner, m.loser) {
                    errs.push(format!(
                        "bracket {} {where_}: marked '—' but talk {} exists",
                        r.player, t.id
                    ));
                }
            }
        }
    };
    for (i, m) in r.qf234.iter().enumerate() {
        check_ai(m, &format!("QF{}", i + 2), errs);
    }
    check_ai(&r.sf2, "SF2", errs);
    // QF1 / SF1 / Final talk ids resolve through the player path.
    for (opp, talk) in r.player_path() {
        if !roster::is_playable(opp) {
            errs.push(format!("bracket {}: path opponent {opp} not playable", r.player));
        }
        if let Some(id) = talk {
            match talks::by_id(id) {
                Some(t) if t.matches(r.player, opp) => {}
                _ => errs.push(format!("bracket {}: path talk {id} mismatch for {opp}", r.player)),
            }
        } else if talks::for_pair(r.player, opp).is_some() {
            errs.push(format!("bracket {}: path vs {opp} unexpectedly has no talk", r.player));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_validation_passes_with_repo_assets() {
        let paths = AssetPaths::repo_relative();
        match validate_all(Some(&paths)) {
            Ok(()) => {}
            Err(errs) => panic!("validation failed:\n{}", errs.join("\n")),
        }
    }

    #[test]
    fn pure_logic_validation_passes_without_asset_paths() {
        assert!(validate_all(None).is_ok());
    }
}