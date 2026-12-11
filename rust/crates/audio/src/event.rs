//! The typed sound vocabulary: [`Sfx`] (every effect asset name), the
//! semantic [`SoundEvent`] the game raises, and [`SoundEvent::cue`], the pure
//! mapping from an event to the concrete asset / gain / bus / pan intent.
//!
//! The sim (`rokugan_sim::matchsim::MatchHooks::sfx`) reports sounds by their
//! js/audio.js asset NAME with the per-site gain dropped; [`SoundEvent::from_sim_sfx`]
//! classifies those names back into semantic events (hit by material and
//! weight, block, whiff, KO, super, announcer call, menu) so presentation
//! (weight-dependent gain/pitch, stingers, panning) is decided here, in one
//! table, instead of at forty call sites.

use std::fmt;

use rokugan_sim::matchsim::EmitPayload;

macro_rules! sfx_table {
    ($($variant:ident = $name:literal),* $(,)?) => {
        /// One sound-effect asset family (`assets/sfx/<name>_<k>.ogg`).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Sfx { $($variant),* }

        impl Sfx {
            /// Every effect the engine knows, manifest names first then the
            /// adopted extras.
            pub const ALL: &'static [Sfx] = &[$(Sfx::$variant),*];

            /// The js/audio.js asset name.
            pub const fn name(self) -> &'static str {
                match self { $(Sfx::$variant => $name),* }
            }

            /// Parse a js/audio.js asset name.
            pub fn from_name(name: &str) -> Option<Sfx> {
                match name { $($name => Some(Sfx::$variant),)* _ => None }
            }
        }
    };
}

sfx_table! {
    Whoosh = "whoosh",
    WhooshHeavy = "whooshHeavy",
    Hit = "hit",
    HitHeavy = "hitHeavy",
    Punch = "punch",
    Block = "block",
    BlockSoft = "blockSoft",
    Clang = "clang",
    Counter = "counter",
    Break = "break",
    Taiko = "taiko",
    Ko = "ko",
    SuperFlash = "superFlash",
    Rage = "rage",
    Fireball = "fireball",
    Throw = "throw",
    Pillar = "pillar",
    Slam = "slam",
    Vanish = "vanish",
    Pickup = "pickup",
    Select = "select",
    Land = "land",
    Step = "step",
    Hyoshigi = "hyoshigi",
    FighterSelect = "fighterSelect",
    BladeSwing = "bladeSwing",
    BladeHeavy = "bladeHeavy",
    SpearSwing = "spearSwing",
    StaffSwing = "staffSwing",
    ClubSwing = "clubSwing",
    UnarmedSwing = "unarmedSwing",
    DrawSteel = "drawSteel",
    SpearHit = "spearHit",
    WoodHit = "woodHit",
    ClubHit = "clubHit",
    BodyHeavy = "bodyHeavy",
    WoodGuard = "woodGuard",
    ArmorHit = "armorHit",
    BowRelease = "bowRelease",
    ArrowHit = "arrowHit",
    ShurikenThrow = "shurikenThrow",
    LooseThrow = "looseThrow",
    WaterRush = "waterRush",
    DragonBreath = "dragonBreath",
    ImpactDust = "impactDust",
    SongCast = "songCast",
    WingRush = "wingRush",
    VoidRush = "voidRush",
    CoinFlip = "coinFlip",
    Fight = "fight",
    WeaponDrop = "weaponDrop",
    // ---- adopted extras: on disk since the initial commit, never in sfx.json
    Menu = "menu",
    Gong = "gong",
    Victory = "victory",
    SuperStinger = "super",
}

impl Sfx {
    /// Files shipped outside `sfx.json` that the Rust port uses, with their
    /// take counts (verified against `assets/sfx/` by the asset test).
    pub const EXTRA: &'static [(Sfx, u32)] = &[
        (Sfx::Menu, 4),
        (Sfx::Gong, 1),
        (Sfx::Victory, 1),
        (Sfx::SuperStinger, 1),
    ];

    /// js/audio.js FALLBACKS: the stand-in when a family has no loaded takes.
    pub const fn fallback(self) -> Option<Sfx> {
        use Sfx::*;
        Some(match self {
            BladeSwing | SpearSwing | StaffSwing | UnarmedSwing | DrawSteel => Whoosh,
            BladeHeavy | ClubSwing | VoidRush => WhooshHeavy,
            SpearHit | ArrowHit => Hit,
            WoodHit | BodyHeavy => Punch,
            ClubHit | ImpactDust => Slam,
            WoodGuard | Land => BlockSoft,
            ArmorHit => Block,
            BowRelease | ShurikenThrow | LooseThrow | WaterRush | WingRush => Throw,
            DragonBreath => Fireball,
            CoinFlip => Pickup,
            WeaponDrop => WoodHit,
            Menu => Select,
            _ => return None,
        })
    }

    /// js/audio.js FIXED_PITCH (+ the adopted UI/stinger extras): never
    /// pitch-jittered.
    pub const fn fixed_pitch(self) -> bool {
        use Sfx::*;
        matches!(
            self,
            Fight | Ko | Taiko | Select | FighterSelect | SuperFlash | SongCast | Menu | Gong
                | Victory | SuperStinger | Hyoshigi
        )
    }

    /// The gain JS passed at the (single) call site of sounds whose gain the
    /// sim's `sfx(name)` hook drops (fighter.js:253 land .37, :375 drawSteel
    /// .52, :129 slam .65 vs game.js:631 slam 1 → 0.85 split).
    pub const fn default_gain(self) -> f32 {
        match self {
            Sfx::Land => 0.37,
            Sfx::DrawSteel => 0.52,
            Sfx::Slam => 0.85,
            _ => 1.0,
        }
    }
}

impl fmt::Display for Sfx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// js/audio.js `attackMaterial` result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    Edge,
    Spear,
    Wood,
    Club,
    Body,
    Arrow,
    Element,
}

impl Material {
    pub const ALL: [Material; 7] = [
        Material::Edge,
        Material::Spear,
        Material::Wood,
        Material::Club,
        Material::Body,
        Material::Arrow,
        Material::Element,
    ];
    /// Parse the sim's material strings (`rokugan_sim::sound::attack_material*`).
    pub fn from_sim(s: &str) -> Option<Material> {
        Some(match s {
            "edge" => Material::Edge,
            "spear" => Material::Spear,
            "wood" => Material::Wood,
            "club" => Material::Club,
            "body" => Material::Body,
            "arrow" => Material::Arrow,
            "element" => Material::Element,
            _ => return None,
        })
    }
    pub const fn as_sim(self) -> &'static str {
        match self {
            Material::Edge => "edge",
            Material::Spear => "spear",
            Material::Wood => "wood",
            Material::Club => "club",
            Material::Body => "body",
            Material::Arrow => "arrow",
            Material::Element => "element",
        }
    }
}

/// How hard a hit lands. JS only had light/heavy assets; the weight now also
/// shapes gain and pitch so mediums sit between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HitWeight {
    Light,
    Medium,
    Heavy,
}

impl HitWeight {
    pub const ALL: [HitWeight; 3] = [HitWeight::Light, HitWeight::Medium, HitWeight::Heavy];
    /// Map the sim's move strength (`Intent::strength`: A=0, B/D=1, C=2).
    pub fn from_strength(strength: f64) -> HitWeight {
        if strength >= 2.0 {
            HitWeight::Heavy
        } else if strength >= 1.0 {
            HitWeight::Medium
        } else {
            HitWeight::Light
        }
    }
}

/// js/audio.js `guardSound` outcomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GuardKind {
    /// 'block' — steel on steel.
    Steel,
    /// 'blockSoft' — bare hands / body / disarmed.
    Soft,
    /// 'woodGuard' — staff/bow parry.
    Wood,
    /// 'impactDust' — an elemental attack spent on the guard.
    Element,
}

impl GuardKind {
    pub const ALL: [GuardKind; 4] = [GuardKind::Steel, GuardKind::Soft, GuardKind::Wood, GuardKind::Element];
}

/// Round flow calls. The game ships no announcer voice, so calls are
/// percussion/stingers (taiko, fight, ko, gong, hyoshigi, victory).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Announcer {
    /// Round hanko stamp (game.js:64 taiko). The round number scales the
    /// strike: the final round lands lower and louder.
    RoundStart { round: u8, final_round: bool },
    /// '参る！ Fight!' (game.js:104).
    Fight,
    /// 'Ippon!' KO call (game.js:495).
    Ko,
    /// 'Time!' — round timer expiry (adopted gong).
    TimeUp,
    /// Perfect round — hyoshigi clappers.
    Perfect,
    /// Match winner — victory stinger.
    Victory,
}

/// Menu / UI sounds (ui bus).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuSound {
    /// Cursor move (adopted `menu` ticks).
    Move,
    /// Confirm (js/ui.js:39 'select').
    Confirm,
    /// Back / cancel — the cursor tick pitched down.
    Back,
    /// Fighter lock-in (js/ui.js:117 'fighterSelect').
    LockIn,
    /// Pause menu open — hyoshigi clap.
    Pause,
    /// Not allowed (e.g. a locked slot).
    Denied,
}

impl MenuSound {
    pub const ALL: [MenuSound; 6] = [
        MenuSound::Move,
        MenuSound::Confirm,
        MenuSound::Back,
        MenuSound::LockIn,
        MenuSound::Pause,
        MenuSound::Denied,
    ];
}

/// Musical stingers played on the music bus over the (ducked) BGM.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stinger {
    Victory,
    TimeUp,
    Super,
}

impl Stinger {
    pub const ALL: [Stinger; 3] = [Stinger::Victory, Stinger::TimeUp, Stinger::Super];
    pub const fn sfx(self) -> Sfx {
        match self {
            Stinger::Victory => Sfx::Victory,
            Stinger::TimeUp => Sfx::Gong,
            Stinger::Super => Sfx::SuperStinger,
        }
    }
}

/// A fighter voice line (`assets/voice/<lang>/<id>/voice.json` keys).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoiceLine {
    Attack,
    Heavy,
    Hurt,
    Ko,
    Intro,
    Rage,
    /// `special0`..`special3`.
    Special(u8),
    Super,
    Win,
}

impl VoiceLine {
    pub const ALL: [VoiceLine; 12] = [
        VoiceLine::Attack,
        VoiceLine::Heavy,
        VoiceLine::Hurt,
        VoiceLine::Ko,
        VoiceLine::Intro,
        VoiceLine::Rage,
        VoiceLine::Special(0),
        VoiceLine::Special(1),
        VoiceLine::Special(2),
        VoiceLine::Special(3),
        VoiceLine::Super,
        VoiceLine::Win,
    ];
    pub fn from_name(s: &str) -> Option<VoiceLine> {
        Some(match s {
            "attack" => VoiceLine::Attack,
            "heavy" => VoiceLine::Heavy,
            "hurt" => VoiceLine::Hurt,
            "ko" => VoiceLine::Ko,
            "intro" => VoiceLine::Intro,
            "rage" => VoiceLine::Rage,
            "super" => VoiceLine::Super,
            "win" => VoiceLine::Win,
            _ => {
                let n: u8 = s.strip_prefix("special")?.parse().ok()?;
                if n > 3 {
                    return None;
                }
                VoiceLine::Special(n)
            }
        })
    }
    pub fn name(self) -> String {
        match self {
            VoiceLine::Attack => "attack".into(),
            VoiceLine::Heavy => "heavy".into(),
            VoiceLine::Hurt => "hurt".into(),
            VoiceLine::Ko => "ko".into(),
            VoiceLine::Intro => "intro".into(),
            VoiceLine::Rage => "rage".into(),
            VoiceLine::Special(n) => format!("special{n}"),
            VoiceLine::Super => "super".into(),
            VoiceLine::Win => "win".into(),
        }
    }
    /// ko / super cut off the fighter's current line (js/audio.js:145-146).
    pub const fn interrupts(self) -> bool {
        matches!(self, VoiceLine::Ko | VoiceLine::Super)
    }
}

/// Which fighter a sound belongs to — drives stereo placement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Side {
    /// Player 1 (sim side 1).
    P1,
    /// Player 2 (sim side 2).
    P2,
    /// Narration / UI / no owner (sim side 0).
    #[default]
    Center,
}

impl Side {
    pub fn from_sim(side: i32) -> Side {
        match side {
            1 => Side::P1,
            2 => Side::P2,
            _ => Side::Center,
        }
    }
}

/// Mixer bus. All four sit under the main track's soft-knee compressor
/// (ADR-010: music joins the compressor bus).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bus {
    Music,
    Sfx,
    Voice,
    Ui,
}

/// Where a cue sits in the stereo field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PanSource {
    /// Dead centre (UI, announcer, stingers).
    Center,
    /// The action point between the fighters (sim sfx carry no owner).
    Action,
    /// A fighter's current x.
    Fighter(Side),
    /// An explicit world x.
    WorldX(f32),
}

/// What an event resolves to.
#[derive(Clone, Debug, PartialEq)]
pub enum Cue {
    Sfx(SfxCue),
    /// Layered cues (e.g. a counter-hit = impact + counter sting).
    Layered(Vec<SfxCue>),
    Voice(VoiceCue),
    Stinger(Stinger),
}

/// A concrete one-shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SfxCue {
    pub sfx: Sfx,
    /// Linear gain multiplier (on top of the bus volume).
    pub gain: f32,
    /// Start delay in 60 Hz frames — scheduled at exactly frames/60 s
    /// (ADR-010 drops JS's 0.6 factor).
    pub delay_frames: u32,
    /// Playback-rate bias (pitch) applied before jitter; 1.0 = as recorded.
    pub rate: f32,
    pub bus: Bus,
    pub pan: PanSource,
    /// Pick take zero with no pitch jitter; do not perturb voice/impact RNG.
    pub fixed_take: bool,
}

impl SfxCue {
    pub const fn new(sfx: Sfx) -> SfxCue {
        SfxCue { sfx, gain: sfx.default_gain(), delay_frames: 0, rate: 1.0, bus: Bus::Sfx, pan: PanSource::Action, fixed_take: false }
    }
    pub const fn gain(mut self, g: f32) -> SfxCue {
        self.gain = g;
        self
    }
    pub const fn rate(mut self, r: f32) -> SfxCue {
        self.rate = r;
        self
    }
    pub const fn delay(mut self, frames: u32) -> SfxCue {
        self.delay_frames = frames;
        self
    }
    pub const fn bus(mut self, b: Bus) -> SfxCue {
        self.bus = b;
        self
    }
    pub const fn pan(mut self, p: PanSource) -> SfxCue {
        self.pan = p;
        self
    }
}

/// A voice request (js/audio.js `voice(id, line, side, chance, index)`).
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceCue {
    pub fighter: String,
    pub line: VoiceLine,
    pub side: Side,
    /// Probability the line plays at all (cosmetic rng).
    pub chance: f32,
    /// Scripted take (intro gesture / win quote index).
    pub index: Option<usize>,
}

/// The semantic sound vocabulary of the game.
#[derive(Clone, Debug, PartialEq)]
pub enum SoundEvent {
    /// An attack's swing whoosh — also the whiff sound.
    Swing { material: Material, heavy: bool },
    /// A landed hit (game.js:391). `armored` = defender in armor (super
    /// armor / plates absorb): clank instead of flesh.
    Hit { material: Material, weight: HitWeight, armored: bool, projectile: bool, counter: bool },
    /// The quiet plate clank layered on an unarmored plated defender
    /// (game.js:392 armorHit .32).
    PlateClank,
    /// Guard crush (game.js:357); `delayed` = the plate-shatter echo
    /// 3 frames later at .57 (game.js:401).
    GuardBreak { delayed: bool },
    /// A guarded hit (game.js:365); `projectile_clash` = two projectiles
    /// cancelling (game.js:591, .66).
    Block { guard: GuardKind, projectile_clash: bool },
    /// Blades meet (game.js:330).
    Clash { wood: bool },
    /// Counter-strike sting (game.js:458).
    Counter,
    /// KO strike (game.js:495).
    Ko,
    /// Super activation flash (game.js:546).
    SuperFlash,
    /// Rage burst (game.js:446).
    Rage,
    /// Any other one-shot effect (pillar, vanish, slam, pickup, land,
    /// releases, breath, weapon drops...).
    Effect(Sfx),
    /// Stone grind and distant growl at the contact edge; independent of combat audio RNG.
    KaiuGrip { right: bool },
    /// A fighter voice bark.
    Voice(VoiceCue),
    /// Round flow call.
    Announcer(Announcer),
    /// UI sound.
    Menu(MenuSound),
    /// Music stinger.
    Stinger(Stinger),
}

#[cfg(test)]
#[test]
fn kaiu_grip_fixed_quiet_layers() {
    for (name,right) in [("kaiuGripLeft",false),("kaiuGripRight",true)] {
        let Cue::Layered(layers)=SoundEvent::from_sim_sfx(name).unwrap().cue() else { panic!("missing grip") };
        assert_eq!(layers.iter().map(|c|c.sfx).collect::<Vec<_>>(),[Sfx::ImpactDust,Sfx::DragonBreath]);
        assert!(layers.iter().all(|c| c.fixed_take && c.gain <= 0.16 && c.pan == PanSource::WorldX(if right {5.0} else {-5.0})));
    }
}

impl SoundEvent {
    /// Pure mapping: event → concrete cue(s).
    pub fn cue(&self) -> Cue {
        match self {
            SoundEvent::Swing { material, heavy } => {
                let sfx = match material {
                    Material::Edge if *heavy => Sfx::BladeHeavy,
                    Material::Edge => Sfx::BladeSwing,
                    Material::Spear => Sfx::SpearSwing,
                    Material::Wood => Sfx::StaffSwing,
                    Material::Club => Sfx::ClubSwing,
                    Material::Body => Sfx::UnarmedSwing,
                    Material::Arrow => Sfx::BowRelease,
                    Material::Element => Sfx::Fireball,
                };
                // fighter.js:378 — .81 heavy/super, .56 otherwise.
                Cue::Sfx(SfxCue::new(sfx).gain(if *heavy { 0.81 } else { 0.56 }))
            }
            SoundEvent::Hit { material, weight, armored, projectile, counter } => {
                let heavy = *weight == HitWeight::Heavy;
                let sfx = impact_sfx(*material, heavy, *armored);
                // game.js:391 — elemental projectiles land at .42.
                let base = if *projectile && *material == Material::Element { 0.42 } else { 1.0 };
                let (gain, rate) = match weight {
                    HitWeight::Light => (0.8, 1.05),
                    HitWeight::Medium => (1.0, 1.0),
                    HitWeight::Heavy => (1.0, 0.95),
                };
                let hit = SfxCue::new(sfx).gain(base * gain).rate(rate);
                if *counter {
                    Cue::Layered(vec![hit, SfxCue::new(Sfx::Counter)])
                } else {
                    Cue::Sfx(hit)
                }
            }
            SoundEvent::PlateClank => Cue::Sfx(SfxCue::new(Sfx::ArmorHit).gain(0.32)),
            SoundEvent::GuardBreak { delayed: false } => Cue::Sfx(SfxCue::new(Sfx::Break)),
            SoundEvent::GuardBreak { delayed: true } => Cue::Sfx(SfxCue::new(Sfx::Break).gain(0.57).delay(3)),
            SoundEvent::Block { guard, projectile_clash } => {
                let sfx = match guard {
                    GuardKind::Steel => Sfx::Block,
                    GuardKind::Soft => Sfx::BlockSoft,
                    GuardKind::Wood => Sfx::WoodGuard,
                    GuardKind::Element => Sfx::ImpactDust,
                };
                Cue::Sfx(SfxCue::new(sfx).gain(if *projectile_clash { 0.66 } else { 1.0 }))
            }
            SoundEvent::Clash { wood } => Cue::Sfx(SfxCue::new(if *wood { Sfx::WoodGuard } else { Sfx::Clang })),
            SoundEvent::Counter => Cue::Sfx(SfxCue::new(Sfx::Counter)),
            SoundEvent::Ko => Cue::Sfx(SfxCue::new(Sfx::Ko).pan(PanSource::Center)),
            SoundEvent::SuperFlash => Cue::Sfx(SfxCue::new(Sfx::SuperFlash).pan(PanSource::Center)),
            SoundEvent::Rage => Cue::Sfx(SfxCue::new(Sfx::Rage)),
            SoundEvent::KaiuGrip { right } => {
                let pan = PanSource::WorldX(if *right { 5.0 } else { -5.0 });
                let stage = |sfx, gain, rate| SfxCue { fixed_take: true, ..SfxCue::new(sfx).gain(gain).rate(rate).pan(pan) };
                Cue::Layered(vec![stage(Sfx::ImpactDust, 0.16, 0.56), stage(Sfx::DragonBreath, 0.10, 0.53)])
            }
            SoundEvent::Effect(sfx) => Cue::Sfx(SfxCue::new(*sfx)),
            SoundEvent::Voice(v) => Cue::Voice(v.clone()),
            SoundEvent::Announcer(a) => {
                let c = |s: Sfx| SfxCue::new(s).pan(PanSource::Center);
                match a {
                    Announcer::RoundStart { final_round: true, .. } => Cue::Sfx(c(Sfx::Taiko).rate(0.9)),
                    Announcer::RoundStart { .. } => Cue::Sfx(c(Sfx::Taiko)),
                    Announcer::Fight => Cue::Sfx(c(Sfx::Fight)),
                    Announcer::Ko => Cue::Sfx(c(Sfx::Ko)),
                    Announcer::TimeUp => Cue::Stinger(Stinger::TimeUp),
                    Announcer::Perfect => Cue::Sfx(c(Sfx::Hyoshigi)),
                    Announcer::Victory => Cue::Stinger(Stinger::Victory),
                }
            }
            SoundEvent::Menu(m) => {
                let ui = |s: Sfx| SfxCue::new(s).bus(Bus::Ui).pan(PanSource::Center);
                Cue::Sfx(match m {
                    MenuSound::Move => ui(Sfx::Menu).gain(0.7),
                    MenuSound::Confirm => ui(Sfx::Select),
                    MenuSound::Back => ui(Sfx::Menu).gain(0.7).rate(0.8),
                    MenuSound::LockIn => ui(Sfx::FighterSelect),
                    MenuSound::Pause => ui(Sfx::Hyoshigi).gain(0.6),
                    MenuSound::Denied => ui(Sfx::BlockSoft).gain(0.5).rate(0.85),
                })
            }
            SoundEvent::Stinger(s) => Cue::Stinger(*s),
        }
    }

    /// Classify a sim `sfx(name)` hook call. `None` for an unknown name.
    pub fn from_sim_sfx(name: &str) -> Option<SoundEvent> {
        match name {
            "kaiuGripLeft" | "kaiuGripRight" => return Some(Self::KaiuGrip { right: name == "kaiuGripRight" }),
            _ => (),
        }
        let sfx = Sfx::from_name(name)?;
        let hit = |material, weight| SoundEvent::Hit { material, weight, armored: false, projectile: false, counter: false };
        let block = |guard| SoundEvent::Block { guard, projectile_clash: false };
        Some(match sfx {
            Sfx::BladeSwing => SoundEvent::Swing { material: Material::Edge, heavy: false },
            Sfx::BladeHeavy => SoundEvent::Swing { material: Material::Edge, heavy: true },
            Sfx::SpearSwing => SoundEvent::Swing { material: Material::Spear, heavy: false },
            Sfx::StaffSwing => SoundEvent::Swing { material: Material::Wood, heavy: false },
            Sfx::ClubSwing => SoundEvent::Swing { material: Material::Club, heavy: false },
            Sfx::UnarmedSwing => SoundEvent::Swing { material: Material::Body, heavy: false },
            Sfx::Hit => hit(Material::Edge, HitWeight::Medium),
            Sfx::HitHeavy => hit(Material::Edge, HitWeight::Heavy),
            Sfx::Punch => hit(Material::Body, HitWeight::Medium),
            Sfx::BodyHeavy => hit(Material::Body, HitWeight::Heavy),
            Sfx::SpearHit => hit(Material::Spear, HitWeight::Medium),
            Sfx::ClubHit => hit(Material::Club, HitWeight::Medium),
            Sfx::ArrowHit => hit(Material::Arrow, HitWeight::Medium),
            Sfx::ArmorHit => SoundEvent::Hit {
                material: Material::Edge,
                weight: HitWeight::Medium,
                armored: true,
                projectile: false,
                counter: false,
            },
            Sfx::Block => block(GuardKind::Steel),
            Sfx::BlockSoft => block(GuardKind::Soft),
            Sfx::WoodGuard => block(GuardKind::Wood),
            Sfx::Clang => SoundEvent::Clash { wood: false },
            Sfx::Break => SoundEvent::GuardBreak { delayed: false },
            Sfx::Counter => SoundEvent::Counter,
            Sfx::Ko => SoundEvent::Ko,
            Sfx::SuperFlash => SoundEvent::SuperFlash,
            Sfx::Rage => SoundEvent::Rage,
            Sfx::Taiko => SoundEvent::Announcer(Announcer::RoundStart { round: 0, final_round: false }),
            Sfx::Fight => SoundEvent::Announcer(Announcer::Fight),
            Sfx::Select => SoundEvent::Menu(MenuSound::Confirm),
            Sfx::FighterSelect => SoundEvent::Menu(MenuSound::LockIn),
            Sfx::Menu => SoundEvent::Menu(MenuSound::Move),
            Sfx::Gong => SoundEvent::Stinger(Stinger::TimeUp),
            Sfx::Victory => SoundEvent::Stinger(Stinger::Victory),
            Sfx::SuperStinger => SoundEvent::Stinger(Stinger::Super),
            // woodHit doubles as the bo/yumi drop thud (game.js:679) and
            // impactDust as element guard/release; both stay plain effects.
            other => SoundEvent::Effect(other),
        })
    }

    /// Extra sounds raised by a sim `emit(...)` payload. The sim's own
    /// `sfx`/`voice`/`duck` hooks already cover every JS sound, so this only
    /// adds the upgrades (stingers, perfect call) — never a duplicate.
    pub fn from_emit(payload: &EmitPayload) -> Vec<SoundEvent> {
        match payload {
            // 一閃 ISSEN — a super finish gets the long super stinger.
            EmitPayload::Ko { is_super: true, .. } => vec![SoundEvent::Stinger(Stinger::Super)],
            _ => Vec::new(),
        }
    }

    /// The sim's `victory(fighter, quote, perfect)` hook (game.js:524):
    /// victory stinger, plus the hyoshigi call on a perfect.
    pub fn from_victory(perfect: bool) -> Vec<SoundEvent> {
        let mut v = vec![SoundEvent::Announcer(Announcer::Victory)];
        if perfect {
            v.push(SoundEvent::Announcer(Announcer::Perfect));
        }
        v
    }

    /// Every distinct semantic event shape (voice excluded — voices are
    /// per-fighter data) — used by the asset coverage test.
    pub fn catalog() -> Vec<SoundEvent> {
        let mut v = Vec::new();
        for m in Material::ALL {
            v.push(SoundEvent::Swing { material: m, heavy: false });
            v.push(SoundEvent::Swing { material: m, heavy: true });
            for w in HitWeight::ALL {
                for armored in [false, true] {
                    for projectile in [false, true] {
                        for counter in [false, true] {
                            v.push(SoundEvent::Hit { material: m, weight: w, armored, projectile, counter });
                        }
                    }
                }
            }
        }
        v.push(SoundEvent::PlateClank);
        v.push(SoundEvent::GuardBreak { delayed: false });
        v.push(SoundEvent::GuardBreak { delayed: true });
        for g in GuardKind::ALL {
            v.push(SoundEvent::Block { guard: g, projectile_clash: false });
            v.push(SoundEvent::Block { guard: g, projectile_clash: true });
        }
        v.push(SoundEvent::Clash { wood: false });
        v.push(SoundEvent::Clash { wood: true });
        v.push(SoundEvent::Counter);
        v.push(SoundEvent::Ko);
        v.push(SoundEvent::SuperFlash);
        v.push(SoundEvent::Rage);
        for s in Sfx::ALL {
            v.push(SoundEvent::Effect(*s));
        }
        for a in [
            Announcer::RoundStart { round: 1, final_round: false },
            Announcer::RoundStart { round: 3, final_round: true },
            Announcer::Fight,
            Announcer::Ko,
            Announcer::TimeUp,
            Announcer::Perfect,
            Announcer::Victory,
        ] {
            v.push(SoundEvent::Announcer(a));
        }
        for m in MenuSound::ALL {
            v.push(SoundEvent::Menu(m));
        }
        for s in Stinger::ALL {
            v.push(SoundEvent::Stinger(s));
        }
        v
    }

    /// The effect assets a cue can need (empty for voices).
    pub fn sfx_needed(&self) -> Vec<Sfx> {
        match self.cue() {
            Cue::Sfx(c) => vec![c.sfx],
            Cue::Layered(cs) => cs.iter().map(|c| c.sfx).collect(),
            Cue::Stinger(s) => vec![s.sfx()],
            Cue::Voice(_) => Vec::new(),
        }
    }
}

/// js/audio.js `impactSound(material, heavy, armored)` on typed values.
pub fn impact_sfx(material: Material, heavy: bool, armored: bool) -> Sfx {
    if armored && material != Material::Element {
        return Sfx::ArmorHit;
    }
    match material {
        Material::Edge if heavy => Sfx::HitHeavy,
        Material::Edge => Sfx::Hit,
        Material::Body if heavy => Sfx::BodyHeavy,
        Material::Body => Sfx::Punch,
        Material::Spear => Sfx::SpearHit,
        Material::Wood => Sfx::WoodHit,
        Material::Club => Sfx::ClubHit,
        Material::Arrow => Sfx::ArrowHit,
        Material::Element => Sfx::ImpactDust,
    }
}
