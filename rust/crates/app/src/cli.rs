//! Command-line surface for `rokugan-app`.
//!
//! Default windowed run: `cargo run -p rokugan-app --release`.
//! Headless smoke: `--smoke-frames 600 --png smoke.png` runs fixed sim ticks
//! with no window and writes one PNG of the final frame.
//!
//! Parsing is hand-rolled (no clap dep) and pure over an iterator of args so
//! tests never touch `std::env`.

use std::path::PathBuf;

/// Everything the executable accepts. Defaults are playable: two roster
/// fighters on a neutral stage at 1280x720, difficulty 2 (the sim default).
#[derive(Clone, Debug, PartialEq)]
pub struct Cli {
    /// Run N fixed sim ticks headlessly (no window) and exit.
    pub smoke_frames: Option<u64>,
    /// Use basic Training rules in smoke, or launch directly into a windowed dojo.
    pub training: bool,
    /// PNG output for the final smoke frame (skipped when absent or no GPU).
    pub png: Option<PathBuf>,
    /// Deterministic match seed.
    pub seed: u32,
    /// Fighter ids for the smoke/demo match (sim roster ids).
    pub fighters: [String; 2],
    /// Arena id override (render `arenas` ids); None = neutral stage.
    pub arena: Option<String>,
    /// Backdrop style override: painted 2.5D stages (default) or the Hunyuan3D
    /// dioramas — the CLI equivalent of the JS game's `?stage=` switch. None =
    /// use the saved setting.
    pub stage_mode: Option<crate::runtime::StageMode>,
    /// CPU difficulty handed to `MatchOpts::difficulty`.
    pub difficulty: f64,
    /// Headless render size (windowed mode uses the saved video resolution).
    pub width: u32,
    pub height: u32,
    /// Windowed: auto-close after this many real seconds and print fps.
    pub window_secs: Option<f64>,
    /// Use the silent headless audio engine instead of opening a device.
    pub no_audio: bool,
    pub tour: bool,
    pub tour_audio: bool,
    pub tour_status: Option<PathBuf>,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            smoke_frames: None,
            training: false,
            png: None,
            seed: 7,
            fighters: ["natsuko".to_string(), "haruki".to_string()],
            arena: None,
            stage_mode: None,
            difficulty: 2.0,
            width: 1280,
            height: 720,
            window_secs: None,
            no_audio: false,
            tour: false,
            tour_audio: false,
            tour_status: None,
        }
    }
}

impl Cli {
    /// Parse argv (without the program name). Unknown flags and malformed
    /// values are `Err` with a message naming the offending argument.
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, String> {
        let mut c = Cli::default();
        let mut it = args.into_iter();
        while let Some(a) = it.next() {
            // One value-taking helper per flag so errors name the flag.
            macro_rules! val {
                () => {
                    it.next().ok_or_else(|| format!("{a} needs a value"))?
                };
            }
            match a.as_str() {
                "--smoke-frames" => {
                    c.smoke_frames = Some(val!().parse().map_err(|e| format!("--smoke-frames: {e}"))?)
                }
                "--training" => {
                    let v = val!();
                    c.training = match v.trim().to_ascii_lowercase().as_str() {
                        "on" => true,
                        "off" => false,
                        _ => return Err(format!("--training: expected on or off, got {v:?}")),
                    };
                }
                "--png" => c.png = Some(PathBuf::from(val!())),
                "--seed" => c.seed = val!().parse().map_err(|e| format!("--seed: {e}"))?,
                "--fighters" => {
                    let v = val!();
                    let (p1, p2) = v.split_once(',').ok_or_else(|| "--fighters wants A,B".to_string())?;
                    if p1.trim().is_empty() || p2.trim().is_empty() {
                        return Err("--fighters wants two non-empty ids A,B".to_string());
                    }
                    c.fighters = [p1.trim().to_string(), p2.trim().to_string()];
                }
                "--arena" => c.arena = Some(val!()),
                "--stage-mode" => {
                    let v = val!();
                    c.stage_mode = Some(crate::runtime::StageMode::parse(&v).map_err(|e| format!("--stage-mode: {e}"))?)
                }
                "--difficulty" => c.difficulty = val!().parse().map_err(|e| format!("--difficulty: {e}"))?,
                "--size" => {
                    let v = val!();
                    let (w, h) = v.split_once('x').ok_or_else(|| "--size wants WxH".to_string())?;
                    c.width = w.parse().map_err(|e| format!("--size width: {e}"))?;
                    c.height = h.parse().map_err(|e| format!("--size height: {e}"))?;
                }
                "--window-secs" => {
                    c.window_secs = Some(val!().parse().map_err(|e| format!("--window-secs: {e}"))?)
                }
                "--no-audio" => c.no_audio = true,
                "--tour" => c.tour = true,
                "--tour-audio" => c.tour_audio = true,
                "--tour-status" => {
                    let path = val!();
                    if path.is_empty() || path.starts_with("--") {
                        return Err("--tour-status needs a path".into());
                    }
                    c.tour_status = Some(path.into());
                }
                other => return Err(format!("unknown argument {other:?} (see --help)")),
            }
        }
        if c.tour && (c.smoke_frames.is_some() || c.png.is_some() || c.training) {
            return Err("--tour is a window mode; do not combine with smoke or Training".into());
        }
        if !c.tour && (c.tour_audio || c.tour_status.is_some()) {
            return Err("--tour-audio and --tour-status require --tour".into());
        }
        Ok(c)
    }

    pub(crate) fn silent(&self) -> bool {
        self.no_audio || (self.tour && !self.tour_audio)
    }
}

/// `--help` text: flags plus the default keyboard map (input bindings.rs).
pub const HELP: &str = "\
Rokugan Showdown (native port, U8)

Usage: rokugan-app [flags]

Flags:
  --weapon-capture ID [--facing left|right|both] [--seed N]
                     run seeded sheathed-blade scenarios (default both facings, seed 7)
                     use --receipt-dir DIR for CPU only OR --png-dir DIR for GPU strips
  --preview ID CLIP   capture a gallery move, native folder, or numeric manifest id
  --preview-all       capture the roster gallery (both facings by default)
  --facing left|right  preview orientation (single default right); restrict grid to one side
  --frames N          preview samples per strip, including endpoints (default 6, 1..10000)
  --png-dir DIR       preview output root (default out-rust): ID/FACING/CLIP/frame_0000.png
  --smoke-frames N   run N fixed 60 Hz sim ticks headlessly (no window), then exit
  --training on|off  enable Training for CPU smoke or start a playable dojo window (default off)
  --png PATH         write the final smoke frame to PATH as PNG
  --seed N           deterministic match seed (default 7)
  --fighters A,B     fighter ids for the smoke/demo match (default natsuko,haruki)
  --arena ID         arena id for the smoke/demo match (default: neutral stage)
  --stage-mode MODE  stage backdrop style: paint(ed) 2.5D stages (default) or
                     3d Hunyuan3D dioramas; a painted stage whose art fails to
                     load always falls back to its diorama (?stage= equivalent)
  --difficulty F     CPU difficulty (default 2.0, the sim default)
  --size WxH         headless render size (default 1280x720)
  --window-secs F    windowed mode: auto-close after F seconds, print fps
  --no-audio         silent headless audio engine (no device open)
  --tour             start the looping showcase immediately (Space / Right skips)
  --tour-audio       enable showcase sound (unless --no-audio is also set)
  --tour-status PATH watch a JSON status file for failed builds
  -h, --help         this text

Default keys (rebindable in Options; see rust/crates/input/src/bindings.rs):
  P1  move W A S D   depth R/F   evade I   heavy kick H
      light J  medium K  heavy L  kick ; or U   start/pause Escape or Enter
  P2  move arrows (or numpad 8/4/5/6 for depth-aware pads)  depth O/P
      evade numpad4 (or Numpad4)  heavy kick numpad6
      light , or numpad1   medium . or numpad2   heavy / or numpad3
      kick RShift or numpad0   start/pause NumpadEnter or Backspace

Gamepad: first pad drives P1, second P2 (gilrs; keyboard-only when absent).";

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn defaults_are_playable() {
        let c = Cli::parse(args(&[])).unwrap();
        assert_eq!(c, Cli::default());
        assert_eq!(c.fighters, ["natsuko".to_string(), "haruki".to_string()]);
        assert_eq!((c.width, c.height), (1280, 720));
        assert!((c.difficulty - 2.0).abs() < f64::EPSILON);
    }

    #[test]
    fn smoke_flags_parse() {
        let c = Cli::parse(args(&["--smoke-frames", "600", "--png", "out.png", "--seed", "42"])).unwrap();
        assert_eq!(c.smoke_frames, Some(600));
        assert_eq!(c.png, Some(PathBuf::from("out.png")));
        assert_eq!(c.seed, 42);
    }

    #[test]
    fn training_accepts_on_and_off_and_defaults_to_off() {
        let on = Cli::parse(args(&["--training", "ON"])).unwrap();
        let off = Cli::parse(args(&["--training", "off"])).unwrap();
        assert!(on.training);
        assert!(!off.training);
        assert_eq!(off, Cli::default());
    }

    #[test]
    fn training_rejects_bad_or_missing_values() {
        let err = Cli::parse(args(&["--training", "maybe"])).unwrap_err();
        assert!(err.contains("--training") && err.contains("maybe"), "{err}");
        assert_eq!(Cli::parse(args(&["--training"])).unwrap_err(), "--training needs a value");
    }

    #[test]
    fn fighters_and_size_parse() {
        let c = Cli::parse(args(&["--fighters", " gendo , shizue ", "--size", "800x600"])).unwrap();
        assert_eq!(c.fighters, ["gendo".to_string(), "shizue".to_string()]);
        assert_eq!((c.width, c.height), (800, 600));
    }

    #[test]
    fn unknown_flag_is_an_error() {
        let e = Cli::parse(args(&["--nope"])).unwrap_err();
        assert!(e.contains("--nope"), "{e}");
    }

    #[test]
    fn missing_value_is_an_error() {
        assert!(Cli::parse(args(&["--smoke-frames"])).is_err());
        assert!(Cli::parse(args(&["--fighters", "onlyone"])).is_err());
        assert!(Cli::parse(args(&["--size", "800"])).is_err());
    }

    #[test]
    fn tour_cli_is_window_only_and_silent_unless_enabled() {
        assert!(!Cli::default().tour);
        let tour = Cli::parse(args(&["--tour", "--seed", "42", "--tour-status", "status.json"])).unwrap();
        assert!(tour.tour && tour.silent());
        assert_eq!(tour.seed, 42);
        assert_eq!(tour.tour_status, Some(PathBuf::from("status.json")));
        assert!(!Cli::parse(args(&["--tour", "--tour-audio"])).unwrap().silent());
        assert!(Cli::parse(args(&["--tour", "--tour-audio", "--no-audio"])).unwrap().silent());
        for bad in [&["--tour-audio"][..], &["--tour-status", "status.json"], &["--tour", "--smoke-frames", "1"], &["--tour", "--training", "on"]] {
            assert!(Cli::parse(args(bad)).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn window_and_audio_flags() {
        let c = Cli::parse(args(&["--window-secs", "3.5", "--no-audio"])).unwrap();
        assert!((c.window_secs.unwrap() - 3.5).abs() < f64::EPSILON);
        assert!(c.no_audio);
    }

    #[test]
    fn stage_mode_flag_parses_paint_and_3d() {
        use crate::runtime::StageMode;
        let c = Cli::parse(args(&["--stage-mode", "3d"])).unwrap();
        assert_eq!(c.stage_mode, Some(StageMode::Diorama));
        let c = Cli::parse(args(&["--stage-mode", "paint"])).unwrap();
        assert_eq!(c.stage_mode, Some(StageMode::Painted));
        let c = Cli::parse(args(&["--stage-mode", "PAINTED"])).unwrap();
        assert_eq!(c.stage_mode, Some(StageMode::Painted));
        assert!(Cli::parse(args(&["--stage-mode", "hd"])).unwrap_err().contains("--stage-mode"));
    }
}
