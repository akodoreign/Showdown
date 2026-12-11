//! Gallery keys and raw pack records share one explicit, actor-scoped resolver.
use rokugan_anim::library::Manifest;
use rokugan_sim::{
    data,
    model::{FighterDef, Special},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Facing {
    Left,
    Right,
}
impl Facing {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
    pub(super) fn sign(self) -> f64 {
        match self {
            Self::Left => -1.,
            Self::Right => 1.,
        }
    }
}
#[derive(Debug)]
pub struct Request {
    pub(super) one: Option<(String, String)>,
    pub(super) facing: Vec<Facing>,
    pub(super) frames: u32,
    pub png_dir: PathBuf,
}
impl Request {
    pub fn parse(args: &[String]) -> Option<Result<Self, String>> {
        args.iter()
            .any(|s| matches!(s.as_str(), "--preview" | "--preview-all"))
            .then(|| Self::parse_mode(args))
    }
    fn parse_mode(args: &[String]) -> Result<Self, String> {
        let mut it = args.iter().map(String::as_str);
        let (mut one, mut facing, mut frames, mut dir) = (None, None, 6, PathBuf::from("out-rust"));
        let mut seen = BTreeSet::new();
        while let Some(flag) = it.next() {
            if !seen.insert(flag) {
                return Err(format!("duplicate {flag}"));
            }
            let mut arg = || {
                it.next()
                    .filter(|v| !v.is_empty() && !v.starts_with("--"))
                    .ok_or_else(|| format!("{flag} needs a value"))
            };
            match flag {
                "--preview" => {
                    let id = arg()?;
                    let clip = arg()?;
                    if !data::ROSTER.iter().any(|d| d.id == id) {
                        return Err(format!(
                            "unknown fighter {id:?}; valid: {}",
                            data::ROSTER
                                .iter()
                                .map(|d| d.id)
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                    one = Some((id.to_owned(), clip.to_owned()));
                }
                "--preview-all" => (),
                "--frames" => {
                    frames = arg()?
                        .parse()
                        .ok()
                        .filter(|n| (1..=10000).contains(n))
                        .ok_or("--frames expects 1..10000")?;
                }
                "--png-dir" => dir = arg()?.into(),
                "--facing" => {
                    facing = Some(match arg()? {
                        "left" => Facing::Left,
                        "right" => Facing::Right,
                        other => {
                            return Err(format!("--facing expects left or right, got {other:?}"));
                        }
                    })
                }
                _ => return Err(format!("unexpected preview argument {flag:?}")),
            }
        }
        if one.is_some() && seen.contains("--preview-all") {
            return Err("choose --preview OR --preview-all".into());
        }
        let facing = facing.map(|f| vec![f]).unwrap_or_else(|| {
            if one.is_some() {
                vec![Facing::Right]
            } else {
                vec![Facing::Right, Facing::Left]
            }
        });
        Ok(Self {
            one,
            facing,
            frames,
            png_dir: dir,
        })
    }
}

#[derive(Clone, Debug)]
pub(super) enum Cue {
    State(&'static str),
    Normal(&'static str),
    Special(&'static Special, bool),
    Counter(&'static Special),
    Take(String),
}
pub(super) struct Catalog {
    pub grid: BTreeMap<String, Cue>,
    aliases: BTreeMap<String, String>,
}
impl Catalog {
    pub fn new(d: &'static FighterDef, manifest: &Manifest) -> Self {
        let mut grid = BTreeMap::new();
        let mut aliases = BTreeMap::new();
        for name in [
            "idle",
            "walk-forward",
            "walk-back",
            "walk-near",
            "walk-far",
            "dash",
            "backstep",
            "crouch",
            "jump",
            "roll-forward",
            "roll-back",
            "dodge-near",
            "dodge-far",
            "block-high",
            "block-low",
            "hit-light",
            "hit-heavy",
            "hit-low",
            "hit-air",
            "knockdown",
            "getup",
            "intro",
            "win",
            "win-2",
            "win-3",
            "round-win",
            "taunt",
            "ko",
            "throw",
            "throw-back",
            "throw-victim",
            "throw-victim-back",
        ] {
            grid.insert(name.into(), Cue::State(name));
        }
        if d.id != "yasurugi" {
            grid.insert("intro-2".into(), Cue::State("intro-2"));
        }
        for (name, _) in &data::NORMALS {
            if *name != "throw" {
                grid.insert((*name).into(), Cue::Normal(name));
            }
        }
        for sp in &d.specials {
            grid.insert(sp.id.into(), Cue::Special(sp, false));
            if sp.mv_type == "counter" {
                grid.insert(format!("{}-counter", sp.id), Cue::Counter(sp));
            }
        }
        grid.insert(d.super_move.id.into(), Cue::Special(&d.super_move, true));
        aliases.insert("super".into(), d.super_move.id.into());
        // Standing-heavy shorthand used by the tour spotlight example.
        aliases.insert("stHeavy".into(), "heavy".into());
        for e in &manifest.entries {
            if manifest.available(&e.folder, d.id) {
                let key = if grid.contains_key(&e.folder) {
                    format!("native-{}", e.folder)
                } else {
                    e.folder.clone()
                };
                aliases.insert(e.id.to_string(), key.clone());
                grid.insert(key, Cue::Take(e.folder.clone()));
            }
        }
        Self { grid, aliases }
    }
    pub fn resolve(&self, key: &str) -> Result<(&String, &Cue), String> {
        let k = self.aliases.get(key).map_or(key, String::as_str);
        self.grid.get_key_value(k).ok_or_else(|| {
            format!(
                "unknown clip {key:?}; valid names: {}",
                self.grid
                    .keys()
                    .chain(self.aliases.keys())
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
    }
}
