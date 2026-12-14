//! Replay real match states and contacts, not labels imposed on arbitrary takes.
use super::*;
use rokugan_sim::{
    data::ROSTER,
    fighter::{Intent, NoopHooks, State},
    model::FighterDef,
};

pub(super) fn dummy(id: &str) -> &'static str {
    let i = ROSTER
        .iter()
        .position(|d| d.id == id)
        .expect("validated actor");
    ROSTER.get(i ^ 1).unwrap_or(&ROSTER[0]).id
}
struct Pad(RawPad);
impl InputSource for Pad {
    fn pressed(&mut self, _: i32, _: &str) -> bool {
        false
    }
    fn cur(&mut self, p: i32) -> RawPad {
        if p == 1 { self.0 } else { RawPad::default() }
    }
}
fn contact(m: &mut Match, n: &'static str, h: &mut impl MatchHooks) {
    m.f[1].start_normal(n, 1., &mut NoopHooks);
    let mv = m.f[1].move_.clone().unwrap();
    m.f[1].mf = mv.startup + 1.;
    m.hit(1, 0, &mv, None, h);
}

/// Call `visit(None)` during pre-roll and `visit(Some(tick))` within the action.
/// A cheap no-pose first pass determines the last active tick for uniform sampling.
pub(super) fn play(
    rt: &mut MatchRuntime,
    def: &'static FighterDef,
    face: Facing,
    cue: &Cue,
    idle_ticks: u32,
    mut visit: impl FnMut(&mut MatchRuntime, Option<u32>) -> Result<(), String>,
) -> Result<u32, String> {
    let mut hud = HudState::default();
    let mut counts = Counts::default();
    let mut h = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
    let mut tape = begin(rt, def, face, cue, idle_ticks, &mut h, |rt| visit(rt, None))?;
    while tape.active(rt)? {
        visit(rt, Some(tape.tick))?;
        tape.advance(rt, &mut h);
    }
    Ok(tape.tick)
}

/// Moving playhead shared by the PNG visitor and the live tour. Sampling is
/// separated from stepping so both draw the exact action state they sampled.
pub(super) struct Playback {
    cue: Cue,
    s: &'static str,
    pad: Pad,
    throwing: bool,
    att: usize,
    limit: u32,
    tick: u32,
    released: bool,
}

pub(super) fn begin(
    rt: &mut MatchRuntime,
    def: &'static FighterDef,
    face: Facing,
    cue: &Cue,
    idle_ticks: u32,
    h: &mut impl MatchHooks,
    mut visit: impl FnMut(&mut MatchRuntime) -> Result<(), String>,
) -> Result<Playback, String> {
    let s = if let Cue::State(s) = cue { *s } else { "" };
    let reaction = matches!(
        s,
        "block-high"
            | "block-low"
            | "hit-light"
            | "hit-heavy"
            | "hit-low"
            | "hit-air"
            | "knockdown"
            | "getup"
            | "ko"
    );
    let throwing = s.starts_with("throw");
    let att = usize::from(s.starts_with("throw-victim"));
    let close = matches!(cue, Cue::Counter(_))
        || matches!(cue,Cue::Special(sp,_) if matches!(sp.mv_type,"grab"|"shout"));
    // Optional close-range VFX review. Never alter the ordinary parity fixture or live combat.
    let dragon_contact = matches!(cue, Cue::Special(sp, _) if rokugan_render::dragon::DragonArt::for_move(sp.id).is_some())
        && std::env::var("ROKUGAN_DRAGON_PREVIEW_CONTACT").as_deref() == Ok("1");
    let gap = if dragon_contact { 1.25 } else if throwing {
        0.76
    } else if close || reaction {
        1.65
    } else {
        4.4
    };
    rt.dragon_fx.reset_contacts();
    rt.m = Match::new(
        h,
        MatchOpts {
            cpu1: false,
            cpu2: false,
            ..MatchOpts::new(def.id, dummy(def.id), 0x8765)
        },
    );
    rt.m.phase = "fight";
    for (i, f) in rt.m.f.iter_mut().enumerate() {
        f.facing = if i == 0 { face.sign() } else { -face.sign() };
        f.x = -f.facing * gap / 2.;
        f.to_neutral();
    }
    let mut pad = Pad(RawPad::default());
    for _ in 0..15 {
        rt.m.step(&mut pad, h);
        visit(rt)?;
    }
    let mut limit = 450;
    match cue {
        Cue::Take(_) => return Err("raw take sent to fight fixture".into()),
        Cue::Normal(n) => {
            if rokugan_sim::data::normal(n).air {
                pad.0.up = true;
                for _ in 0..8 {
                    rt.m.step(&mut pad, h);
                    pad.0.up = false;
                    visit(rt)?;
                }
            }
            rt.m.f[0].start_normal(n, 1., &mut NoopHooks);
        }
        Cue::Special(sp, sup) => {
            rt.m.f[0].start_special(sp, if *sup { 2. } else { 1. }, *sup, &mut NoopHooks)
        }
        Cue::Counter(sp) => {
            rt.m.f[0].start_special(sp, 1., false, &mut NoopHooks);
            for _ in 0..=(sp.startup as usize) {
                rt.m.step(&mut pad, h);
                visit(rt)?;
            }
            if !rt.m.f[0].countering {
                return Err("counter not armed".into());
            }
            contact(&mut rt.m, "light", h);
            if rt.m.f[0].mf != 3. {
                return Err("counter not triggered".into());
            }
        }
        Cue::State(_) if throwing => rt.m.f[att].start_normal("throw", 1., &mut NoopHooks),
        Cue::State(_) if reaction => {
            let n = match s {
                "hit-low" | "block-low" => "crLight",
                "hit-heavy" | "ko" => "heavy",
                "getup" | "knockdown" => "crHeavy",
                _ => "light",
            };
            let f = &mut rt.m.f[0];
            if s == "hit-air" {
                f.y = 0.96;
                f.vy = 0.095;
                f.state = State::Jump;
            }
            if s == "ko" {
                f.hp = 1.;
                limit = 110;
            }
            if s.starts_with("block-") {
                f.intent.x = -1.;
                f.intent.down = s == "block-low";
                if f.intent.down {
                    f.state = State::Crouch;
                }
            }
            contact(&mut rt.m, n, h);
            rt.m.hitstop = 0.;
            if s == "getup" {
                for _ in 0..240 {
                    if rt.m.f[0].state == State::Getup {
                        break;
                    }
                    rt.m.step(&mut pad, h);
                    visit(rt)?;
                }
            }
        }
        Cue::State("intro" | "intro-2") => {
            rt.m.phase = "intro";
            rt.m.pf = 0.;
            rt.m.fight_frame = 108.;
            rt.m.reply_frame = 0.;
            for f in &mut rt.m.f {
                f.state = State::Intro;
                f.sf = 0.;
            }
            limit = 108;
        }
        Cue::State("win" | "win-2" | "win-3" | "round-win") => {
            rt.m.phase = "ko";
            rt.m.ko_winner = Some(0);
            rt.m.ko_loser = Some(1);
            rt.m.f[0].state = State::Win;
            rt.m.f[1].state = State::Ko;
            rt.m.f[1].hp = 0.;
            rt.m.pf = if s == "round-win" { 110. } else { 140. };
            limit = if s == "round-win" { 100 } else { 133 };
        }
        Cue::State("idle") => limit = idle_ticks,
        Cue::State(_) => {
            let mut it = Intent::neutral();
            match s {
                "walk-forward" | "walk-back" => {
                    it.x = if s == "walk-forward" { 1. } else { -1. };
                    pad.0.left = it.x * face.sign() < 0.;
                    pad.0.right = !pad.0.left;
                }
                "walk-near" | "walk-far" => {
                    it.depth = Some(if s == "walk-near" { 1. } else { -1. });
                    pad.0.depth = it.depth;
                }
                "dash" => it.dash = 1.,
                "backstep" => it.dash = -1.,
                "jump" => it.up = true,
                "crouch" => {
                    it.down = true;
                    pad.0.down = true;
                    limit = 60;
                }
                "taunt" => it.taunt = true,
                "dodge-near" | "dodge-far" => {
                    it.evade = true;
                    it.depth = Some(if s == "dodge-near" { 1. } else { -1. });
                }
                "roll-forward" | "roll-back" => {
                    it.evade = true;
                    it.x = if s == "roll-forward" { 1. } else { -1. };
                }
                _ => return Err(format!("no fixture for {s}")),
            }
            let [f, d] = &mut rt.m.f;
            f.update(&it, d, &mut NoopHooks);
            rt.m.pf += 1.;
            if s.starts_with("walk-") {
                let stride =
                    2. * 1.02_f64.sin() * 0.72 * rokugan_sim::data::standing_height(def.id) / 1.78;
                limit = (stride / f.vx.hypot(f.vz)).round().clamp(12., 180.) as u32;
            }
        }
    }
    Ok(Playback { cue: cue.clone(), s, pad, throwing, att, limit, tick: 0, released: false })
}

impl Playback {
    pub(super) fn active(&self, rt: &MatchRuntime) -> Result<bool, String> {
        let Self { s, throwing, att, limit, tick, released, .. } = *self;
        let f = &rt.m.f[0];
        let active = match &self.cue {
            Cue::Normal(n) => {
                f.state == State::Attack && f.move_.as_ref().is_some_and(|m| m.name == *n)
            }
            Cue::Special(sp, _) | Cue::Counter(sp) => {
                f.state == State::Attack && f.move_.as_ref().is_some_and(|m| m.name == sp.id)
            }
            _ if throwing => {
                !released
                    || if att == 0 {
                        f.state == State::Attack
                    } else {
                        f.state == State::Knockdown || (f.state == State::Down && f.sf <= 4.)
                    }
            }
            _ => match s {
                "hit-light" | "hit-heavy" | "hit-low" => f.state == State::Hitstun,
                "hit-air" | "knockdown" => {
                    f.state == State::Knockdown || (f.state == State::Down && f.sf <= 4.)
                }
                "block-low" | "block-high" => f.state == State::Blockstun,
                "getup" => f.state == State::Getup,
                "ko" => rt.m.phase == "ko",
                "intro-2" => f.state == State::Intro,
                "win-2" | "win-3" | "round-win" => f.state == State::Win,
                _ => s.split('-').next() == Some(f.state.as_str()),
            },
        };
        if tick >= limit || tick >= 450 || !active {
            if tick == 0 || tick >= 450 || (throwing && !released) {
                return Err(format!(
                    "invalid {s} interval: ticks={tick}, state={:?}, released={released}",
                    f.state
                ));
            }
            return Ok(false);
        }
        Ok(true)
    }

    pub(super) fn advance(&mut self, rt: &mut MatchRuntime, h: &mut impl MatchHooks) {
        let Self { s, throwing, att, .. } = *self;
        if throwing
            && let Some(g) = &mut rt.m.grasp
            && rt.m.f[att].sf >= 6.
        {
            g.press = Some(Intent {
                btn: Some("C"),
                x: if s.ends_with("back") { -1. } else { 1. },
                ..Intent::neutral()
            });
        }
        if matches!(s, "win" | "win-2" | "win-3" | "round-win") {
            rt.m.pf += 1.;
            rt.m.f[0].sf += 1.;
        } else {
            if rt.dragon_fx.enabled && matches!(&self.cue, Cue::Special(sp, _) if rokugan_render::dragon::DragonArt::for_move(sp.id).is_some()) {
                // These strips need the actual named damage event, not a guessed contact.
                let mut observed = ObserveHooks::new(h,None);
                rt.dragon_fx.step(&mut rt.m, rt.floor.as_ref(), &mut observed, |m,h| m.step(&mut self.pad,h));
            } else {
                rt.m.step(&mut self.pad, h);
            }
        }
        self.released |= rt.m.f[att]
            .move_
            .as_ref()
            .is_some_and(|m| m.grasp_release.is_some());
        self.tick += 1;
    }
}
