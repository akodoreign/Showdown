//! InputHub — the live device layer: winit key events + gilrs gamepad polling
//! → per-player [`PadState`] snapshots feeding `CommandReader` and the sim's
//! [`InputSource`](rokugan_sim::input::InputSource). Port of js/input.js's
//! `Input` class (:33-175).
//!
//! The hub emits SCREEN-space pads exactly like js; facing-relative directions
//! are the CommandReader's job (`x = fx * facing`). Two local players only —
//! player slots outside 1..=2 read as blank/neutral (js `blank()`, :176).

use std::collections::{HashMap, HashSet};

use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use rokugan_sim::input::{InputSource, RawPad};
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use crate::bindings::{costume_key, KeyAction};
use crate::buffer::TapBuffer;
use crate::config::InputConfig;
use crate::menu::{MenuNav, MenuRepeater};
use crate::padmap::{
    axis_neg, axis_pos, pad_family, stick_depth, w3c_to_gilrs, PadFamily, PadMap,
};
use crate::socd::{clean, Directions, SocdMode};

const ACTIVITY_DEADZONE: f32 = 0.35;
const CENTERED_AXES: [Axis; 6] = [
    Axis::LeftStickX, Axis::LeftStickY, Axis::RightStickX, Axis::RightStickY,
    Axis::DPadX, Axis::DPadY,
];

fn slot(player: i32) -> Option<usize> {
    match player {
        1 => Some(0),
        2 => Some(1),
        _ => None,
    }
}

/// One frame of a player's raw held state (screen space — the js `cur[p]`
/// shape plus depth/costume/hkPressed, js :119-148).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadState {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub d: bool,
    pub hk: bool,
    pub evade: bool,
    pub start: bool,
    pub back: bool,
    pub costume: bool,
    /// Sidestep lane: `Number(depthNear) - Number(depthAway)` from keys, else
    /// the rescaled right-stick Y (js :125, :133). 0.0 when nothing feeds it.
    pub depth: f64,
    /// HK press edge (js :146) — CommandReader reads this as its `?? raw.hkPressed` fallback.
    pub hk_pressed: bool,
    /// Family of the pad that contributed last (UI labels only, js :144).
    pub pad_family: Option<PadFamily>,
}

impl PadState {
    /// The sim-facing snapshot (`depth` is always `Some` here — js's poll
    /// always assigned a number, and CommandReader's `?? 0` then never fires).
    #[must_use]
    pub fn to_raw_pad(&self) -> RawPad {
        RawPad {
            up: self.up,
            down: self.down,
            left: self.left,
            right: self.right,
            a: self.a,
            b: self.b,
            c: self.c,
            d: self.d,
            hk: self.hk,
            evade: self.evade,
            start: self.start,
            costume: self.costume,
            back: self.back,
            hk_pressed: self.hk_pressed,
            depth: Some(self.depth),
        }
    }
}

/// Hotplug notification — drained inside [`InputHub::poll`], delivered to
/// registered callbacks (js fired `onPad` on gamepadconnected, :61).
#[derive(Clone, Debug, PartialEq)]
pub enum Hotplug {
    /// `assigned` is 0 when both players already own a pad (options UI decides).
    Connected { identity: String, name: String, assigned: i32 },
    Disconnected { identity: String, name: String },
}

/// One connected pad, for options screens (js `pads()` + family/owner UI).
#[derive(Clone, Debug, PartialEq)]
pub struct PadInfo {
    pub identity: String,
    pub name: String,
    pub family: PadFamily,
    /// 0 = unassigned.
    pub owner: i32,
}

/// USB-style `"vendor:product"` identity (hex). gilrs `GamepadId`s are only
/// valid for one Gilrs context; the string survives restarts like the JS
/// save did — with the known limitation that two identical pads share a key.
fn pad_identity(g: &gilrs::Gamepad<'_>) -> String {
    format!(
        "{:04x}:{:04x}",
        g.vendor_id().unwrap_or(0),
        g.product_id().unwrap_or(0)
    )
}

/// One pad's contribution to a player state — PURE, so tests drive it without
/// hardware. The port of js/input.js:130-145 (the per-pad merge block).
pub fn apply_pad(
    map: &PadMap,
    invert_depth: bool,
    left_x: f32,
    left_y: f32,
    right_y: f32,
    pressed: &dyn Fn(Button) -> bool,
    family: PadFamily,
    state: &mut PadState,
) {
    // js :133 — depth only when keys gave nothing (`!s.depth`).
    if state.depth == 0.0 {
        if let Some(d) = stick_depth(right_y, invert_depth) {
            state.depth = d;
        }
    }
    // js :135-136 — left stick gates + D-pad (W3C 12-15 == gilrs DPad*).
    state.up |= axis_neg(left_y) || pressed(Button::DPadUp);
    state.down |= axis_pos(left_y) || pressed(Button::DPadDown);
    state.left |= axis_neg(left_x) || pressed(Button::DPadLeft);
    state.right |= axis_pos(left_x) || pressed(Button::DPadRight);
    // js :137-142 — the padmap actions (unmapped W3C indices read false, like
    // `bt[i]?.pressed` on undefined).
    let any = |list: &Vec<u8>| {
        list.iter()
            .any(|i| w3c_to_gilrs(*i).is_some_and(|b| pressed(b)))
    };
    state.a |= any(&map.a);
    state.b |= any(&map.b);
    state.c |= any(&map.c);
    state.d |= any(&map.d);
    if any(&map.cd) {
        // js :138 — the RT chord presses C and D together (super gesture).
        state.c = true;
        state.d = true;
    }
    state.hk |= any(&map.hk);
    state.evade |= any(&map.evade);
    state.start |= any(&map.start);
    state.back |= any(&map.back);
    // js :143-144 — R3 changes costume; family rides along for UI labels.
    state.costume |= pressed(Button::RightThumb);
    state.pad_family = Some(family);
}

/// The live hub. See the crate docs for the poll contract and graceful
/// degradation (no `Gilrs` → keyboard-only, never a panic).
pub struct InputHub {
    cfg: InputConfig,
    resolved: crate::config::ResolvedInput,
    keys_held: HashSet<KeyCode>,
    latches: [TapBuffer; 2],
    frame: u64,
    prev: [PadState; 2],
    cur: [PadState; 2],
    /// Per-player press-edge ticks for SOCD LastInputWins: [left, right, up, down].
    dir_ticks: [[u64; 4]; 2],
    gilrs: Option<Gilrs>,
    pad_activity: bool,
    /// Cache rebuilt each poll (identity/name/family/owner per connected pad).
    pads: Vec<PadInfo>,
    pad_ids: HashMap<String, GamepadId>,
    hotplug_cbs: Vec<Box<dyn FnMut(Hotplug)>>,
    rumbles: [Option<gilrs::ff::Effect>; 2],
    /// One hold-to-repeat timer set PER PLAYER (a single shared repeater would
    /// let P1's idle tick reset P2's held-since every frame — caught in tests).
    repeaters: [MenuRepeater; 2],
    /// Repeat events from the last poll, per player (OR-ed into menu nav).
    repeat_nav: [MenuNav; 2],
}

impl InputHub {
    /// Device-backed hub. `Gilrs` init failure (headless CI, no backend)
    /// degrades to keyboard-only — never an error the game sees.
    #[must_use]
    pub fn new(cfg: InputConfig) -> Self {
        let gilrs = Gilrs::new().ok();
        Self::build(cfg, gilrs)
    }

    /// Keyboard-only hub (tests, replays, devices-disabled mode).
    #[must_use]
    pub fn headless(cfg: InputConfig) -> Self {
        Self::build(cfg, None)
    }

    fn build(cfg: InputConfig, gilrs: Option<Gilrs>) -> Self {
        let resolved = cfg.resolve();
        let window = resolved.tuning.tap_window_frames;
        let repeater = MenuRepeater::new(
            resolved.tuning.menu_repeat_delay_frames,
            resolved.tuning.menu_repeat_interval_frames,
        );
        Self {
            cfg,
            resolved,
            keys_held: HashSet::new(),
            latches: [TapBuffer::new(window), TapBuffer::new(window)],
            frame: 0,
            prev: Default::default(),
            cur: Default::default(),
            dir_ticks: [[0; 4]; 2],
            gilrs,
            pad_activity: false,
            pads: Vec::new(),
            pad_ids: HashMap::new(),
            hotplug_cbs: Vec::new(),
            rumbles: [None, None],
            repeaters: [repeater.clone(), repeater],
            repeat_nav: Default::default(),
        }
    }

    #[must_use]
    pub fn config(&self) -> &InputConfig {
        &self.cfg
    }

    /// Live config swap (options screen): re-resolves keymaps/padmap and
    /// rebuilds latch windows + repeater timing. Held keys and frame state
    /// carry over, so edges stay continuous across a rebind.
    pub fn set_config(&mut self, cfg: InputConfig) {
        let window = cfg.tuning.tap_window_frames;
        let repeater = MenuRepeater::new(
            cfg.tuning.menu_repeat_delay_frames,
            cfg.tuning.menu_repeat_interval_frames,
        );
        self.repeaters = [repeater.clone(), repeater];
        self.latches = [TapBuffer::new(window), TapBuffer::new(window)];
        self.resolved = cfg.resolve();
        self.cfg = cfg;
    }

    /// Polls since construction (also the frame counter used for edges/ticks).
    #[must_use]
    pub fn frame(&self) -> u64 {
        self.frame
    }

    // ------------------------------------------------------------- winit glue

    /// Code-level key event. `on_key_event` is a thin wrapper; tests and
    /// non-winit harnesses call this directly.
    pub fn on_key_code(&mut self, code: KeyCode, down: bool, repeat: bool) {
        if down {
            if repeat {
                return; // js :50 — e.repeat guard (also keeps latches honest)
            }
            self.keys_held.insert(code);
            // Stamp BOTH players' latches — each only ever queries its own
            // bound codes, so cross-stamping is invisible but simpler.
            for buf in &mut self.latches {
                buf.note_press(code, self.frame);
            }
        } else {
            self.keys_held.remove(&code);
        }
    }

    /// winit key event → hub state (physical codes only; layout-independent).
    pub fn on_key_event(&mut self, ev: &KeyEvent) {
        if let PhysicalKey::Code(code) = ev.physical_key {
            match ev.state {
                ElementState::Pressed => self.on_key_code(code, true, ev.repeat),
                ElementState::Released => self.on_key_code(code, false, false),
            }
        }
    }

    /// js :52 — arrows and Space must not scroll/paginate the page (the Rust
    /// host decides what to do with this; menus eat them regardless).
    #[must_use]
    pub fn wants_prevent_default(code: KeyCode) -> bool {
        matches!(
            code,
            KeyCode::ArrowUp
                | KeyCode::ArrowDown
                | KeyCode::ArrowLeft
                | KeyCode::ArrowRight
                | KeyCode::Space
        )
    }

    /// js :55 blur handler — window lost focus: drop everything held.
    pub fn on_blur(&mut self) {
        self.keys_held.clear();
    }

    // -------------------------------------------------------------- hotplug

    /// Register a hotplug listener (drained during [`poll`](Self::poll)).
    pub fn on_hotplug(&mut self, cb: Box<dyn FnMut(Hotplug)>) {
        self.hotplug_cbs.push(cb);
    }

    /// Connected pads as of the last poll (options-screen list).
    #[must_use]
    pub fn connected_pads(&self) -> &[PadInfo] {
        &self.pads
    }

    // ------------------------------------------------------------------ poll

    /// Advance one 60 Hz frame: drain device events, sample keyboard+latches
    /// and owned gamepads into fresh [`PadState`]s, commit prev/cur. Call
    /// exactly once per tick BEFORE the sim reads (crate docs).
    pub fn poll(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        self.pad_activity = false;

        // 1. Device events → hotplug callbacks + ownership assignment.
        if let Some(gilrs) = self.gilrs.as_mut() {
            while let Some(ev) = gilrs.next_event() {
                self.pad_activity |= match ev.event {
                    EventType::ButtonPressed(..) => true,
                    EventType::AxisChanged(axis, value, _) => {
                        CENTERED_AXES.contains(&axis) && value.abs() > ACTIVITY_DEADZONE
                    }
                    _ => false,
                };
                // gilrs 0.11: the pad rides on `ev.id`; Connected/Disconnected
                // are unit variants.
                match ev.event {
                    EventType::Connected => {
                        let (identity, name) = gilrs
                            .connected_gamepad(ev.id)
                            .map(|g| (pad_identity(&g), g.name().to_string()))
                            .unwrap_or_default();
                        let assigned = self.cfg.assign_pad(&identity);
                        for cb in &mut self.hotplug_cbs {
                            cb(Hotplug::Connected {
                                identity: identity.clone(),
                                name: name.clone(),
                                assigned,
                            });
                        }
                    }
                    EventType::Disconnected => {
                        let (identity, name) = gilrs
                            .connected_gamepad(ev.id)
                            .map(|g| (pad_identity(&g), g.name().to_string()))
                            .unwrap_or_default();
                        // js kept the rs_padowner entry on disconnect so a
                        // reconnect reclaims the same player — parity.
                        for cb in &mut self.hotplug_cbs {
                            cb(Hotplug::Disconnected {
                                identity: identity.clone(),
                                name: name.clone(),
                            });
                        }
                    }
                    _ => {}
                }
            }
        }

        // 2. Refresh the pad cache (identity → owner/name/family).
        self.pads.clear();
        self.pad_ids.clear();
        if let Some(gilrs) = self.gilrs.as_ref() {
            for (pad_id, g) in gilrs.gamepads() {
                let identity = pad_identity(&g);
                let name = g.name().to_string();
                // Family detection over "vid:pid Name" — js matched the
                // navigator id string (which carried 054c), we have both halves.
                let family = pad_family(&format!("{identity} {name}"));
                let owner = self.cfg.pad_owner.get(&identity).copied().unwrap_or(0);
                self.pad_ids.insert(identity.clone(), pad_id);
                self.pads.push(PadInfo { identity, name, family, owner });
            }
        }

        // 3. Sample both players.
        let mode: SocdMode = self.resolved.tuning.socd;
        let invert_depth = self.resolved.tuning.invert_stick_y;
        for pi in 0..2usize {
            let player = pi as i32 + 1;
            // Edges compare against the LAST COMMITTED sample — that is `cur`
            // right now (`prev` lags one frame further and would double-fire).
            let prev_state = self.cur[pi]; // Copy
            let rk = &self.resolved.keys[pi];

            // --- keyboard (+ sub-frame tap latch) ---
            let mut s = PadState::default();
            let key_held = |code: KeyCode| self.keys_held.contains(&code);
            let action_held = |action: KeyAction| {
                let codes = rk.codes(action);
                codes.iter().copied().any(|c| key_held(c))
                    || self.latches[pi].latched_any(codes, self.frame)
            };
            // js :125 — Number(depthNear) - Number(depthAway).
            s.depth = action_held(KeyAction::DepthNear) as i32 as f64
                - action_held(KeyAction::DepthAway) as i32 as f64;
            s.up = action_held(KeyAction::Up);
            s.down = action_held(KeyAction::Down);
            s.left = action_held(KeyAction::Left);
            s.right = action_held(KeyAction::Right);
            s.a = action_held(KeyAction::A);
            s.b = action_held(KeyAction::B);
            s.c = action_held(KeyAction::C);
            s.d = action_held(KeyAction::D);
            s.hk = action_held(KeyAction::Hk);
            s.evade = action_held(KeyAction::Evade);
            s.start = action_held(KeyAction::Start);
            // js :129 — costume is the hardcoded key (no rebind, no latch).
            s.costume = key_held(costume_key(player));

            // --- owned gamepads merge in (js :130-145) ---
            if let Some(gilrs) = self.gilrs.as_ref() {
                let owned: Vec<(GamepadId, PadFamily)> = self
                    .pads
                    .iter()
                    .filter(|p| p.owner == player)
                    .filter_map(|p| {
                        self.pad_ids
                            .get(&p.identity)
                            .copied()
                            .map(|id| (id, p.family))
                    })
                    .collect();
                for (id, family) in owned {
                    if let Some(g) = gilrs.connected_gamepad(id) {
                        apply_pad(
                            &self.resolved.padmap,
                            invert_depth,
                            g.value(Axis::LeftStickX),
                            g.value(Axis::LeftStickY),
                            g.value(Axis::RightStickY),
                            &|b| g.is_pressed(b),
                            family,
                            &mut s,
                        );
                    }
                }
            }

            // --- SOCD: press-edge ticks then cleaning ---
            let raw = [s.left, s.right, s.up, s.down];
            let prev_dirs = [
                prev_state.left,
                prev_state.right,
                prev_state.up,
                prev_state.down,
            ];
            for i in 0..4 {
                if raw[i] && !prev_dirs[i] {
                    self.dir_ticks[pi][i] = self.frame;
                }
            }
            let cleaned = clean(
                Directions {
                    up: s.up,
                    down: s.down,
                    left: s.left,
                    right: s.right,
                    up_at: self.dir_ticks[pi][2],
                    down_at: self.dir_ticks[pi][3],
                    left_at: self.dir_ticks[pi][0],
                    right_at: self.dir_ticks[pi][1],
                },
                mode,
            );
            s.up = cleaned.up;
            s.down = cleaned.down;
            s.left = cleaned.left;
            s.right = cleaned.right;

            // --- menu hold-to-repeat for this player (cleaned held dirs) ---
            self.repeat_nav[pi] =
                self.repeaters[pi].tick(s.up, s.down, s.left, s.right, self.frame);

            // --- HK press edge + commit prev/cur: prev becomes the sample we
            // just compared against, cur becomes this frame's. ---
            s.hk_pressed = s.hk && !prev_state.hk;
            self.prev[pi] = prev_state;
            self.cur[pi] = s;
        }

        // 4. Keep the latch maps bounded (cheap; every 64 frames).
        if self.frame % 64 == 0 {
            for buf in &mut self.latches {
                buf.prune(self.frame);
            }
        }
    }

    /// Fresh pad activity in the last poll, even on an unbound button or an
    /// unassigned controller. A held Start/confirm is not a second press.
    pub fn pad_activity(&self) -> bool {
        self.pad_activity
    }

    /// Held input independent of bindings; menu idleness should not accrue
    /// while a key or controller control is deliberately held down.
    pub fn has_held_input(&self) -> bool {
        !self.keys_held.is_empty() || self.gilrs.as_ref().is_some_and(|gilrs| {
            gilrs.gamepads().any(|(_, pad)| {
                pad.state().buttons().any(|(_, data)| data.is_pressed())
                    || CENTERED_AXES.iter().any(|axis| pad.value(*axis).abs() > ACTIVITY_DEADZONE)
            })
        })
    }

    // ------------------------------------------------------------- readers

    /// The committed held state for `player` (blank for out-of-range slots).
    #[must_use]
    pub fn cur_state(&self, player: i32) -> PadState {
        slot(player).map_or(PadState::default(), |pi| self.cur[pi])
    }

    /// The previous frame's state (for UI edge highlighting/tests).
    #[must_use]
    pub fn prev_state(&self, player: i32) -> PadState {
        slot(player).map_or(PadState::default(), |pi| self.prev[pi])
    }

    /// Fresh-press edge for a field name ("up"/"down"/"left"/"right"/"a"/"b"/
    /// "c"/"d"/"hk"/"evade"/"start"/"back"/"costume"), cur && !prev — the js
    /// `pressed(p, name)` (:150) generalized to every field.
    ///
    /// Named `edge` (not `pressed`) on purpose: an inherent method sharing the
    /// [`InputSource::pressed`] name makes `self.pressed(..)` inside the trait
    /// impl resolve to the TRAIT method (infinite recursion — rustc even warns
    /// "function cannot return without recursing"; verified with a minimal
    /// repro on this toolchain). Keep the names distinct.
    #[must_use]
    pub fn edge(&self, player: i32, name: &str) -> bool {
        let Some(pi) = slot(player) else { return false };
        let (c, p) = (self.cur[pi], self.prev[pi]);
        let on = |v: bool, was: bool| v && !was;
        match name {
            "up" => on(c.up, p.up),
            "down" => on(c.down, p.down),
            "left" => on(c.left, p.left),
            "right" => on(c.right, p.right),
            "a" | "A" => on(c.a, p.a),
            "b" | "B" => on(c.b, p.b),
            "c" | "C" => on(c.c, p.c),
            "d" | "D" => on(c.d, p.d),
            "hk" | "HK" => on(c.hk, p.hk),
            "evade" => on(c.evade, p.evade),
            "start" => on(c.start, p.start),
            "back" => on(c.back, p.back),
            "costume" => on(c.costume, p.costume),
            _ => false,
        }
    }

    fn nav_edges(&self, pi: usize) -> MenuNav {
        let (c, p) = (self.cur[pi], self.prev[pi]);
        let edge = |now: bool, was: bool| now && !was;
        MenuNav {
            up: edge(c.up, p.up),
            down: edge(c.down, p.down),
            left: edge(c.left, p.left),
            right: edge(c.right, p.right),
            // js menu() :158-160 — confirm A|C, back B|Back, pause Start.
            confirm: edge(c.a, p.a) || edge(c.c, p.c),
            back: edge(c.b, p.b) || edge(c.back, p.back),
            pause: edge(c.start, p.start),
        }
    }

    fn nav_merged(&self, pi: usize) -> MenuNav {
        let mut n = self.nav_edges(pi);
        let r = &self.repeat_nav[pi];
        n.up |= r.up;
        n.down |= r.down;
        n.left |= r.left;
        n.right |= r.right;
        n
    }

    /// js `menu()` (:153-164) — navigation from EITHER player, including
    /// hold-to-repeat steps (the upgrade). Costume is deliberately not in
    /// [`MenuNav`]; read it via [`edge`](Self::edge)(p, "costume").
    #[must_use]
    pub fn menu_nav(&self) -> MenuNav {
        let mut acc = MenuNav::default();
        for pi in 0..2 {
            let n = self.nav_merged(pi);
            acc.up |= n.up;
            acc.down |= n.down;
            acc.left |= n.left;
            acc.right |= n.right;
            acc.confirm |= n.confirm;
            acc.back |= n.back;
            acc.pause |= n.pause;
        }
        acc
    }

    /// js `menuFor(p)` (:165-170) minus the palette index (A/C/D/start edges
    /// are available via [`edge`](Self::edge) for palettes that need
    /// them). Repeat steps included.
    #[must_use]
    pub fn menu_nav_for(&self, player: i32) -> MenuNav {
        slot(player).map_or(MenuNav::default(), |pi| self.nav_merged(pi))
    }

    // --------------------------------------------------------------- rumble

    /// js `rumble(p, strength, ms)` (:171-174) — dual-rumble via gilrs force
    /// feedback: strong = strength, weak = strength × 0.6 (the JS ratio),
    /// auto-stopping after `ms` (`Repeat::For`). Unsupported hardware or no
    /// pad → silent no-op (js try/catch parity).
    pub fn rumble(&mut self, player: i32, strength: f32, ms: u32) {
        let Some(pi) = slot(player) else { return };
        let Some(gilrs) = self.gilrs.as_mut() else { return };
        let ids: Vec<GamepadId> = self
            .pads
            .iter()
            .filter(|p| p.owner == player)
            .filter_map(|p| self.pad_ids.get(&p.identity).copied())
            .collect();
        if ids.is_empty() || ms == 0 {
            return;
        }
        // Replace any in-flight effect for this player (stop = js playEffect override).
        if let Some(old) = self.rumbles[pi].take() {
            let _ = old.stop();
        }
        use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Repeat, Ticks};
        let scale = u16::MAX as f32;
        let strong = (strength.clamp(0.0, 1.0) * scale) as u16;
        let weak = ((strength * 0.6).clamp(0.0, 1.0) * scale) as u16;
        let sched = Replay {
            after: Ticks::from_ms(0),
            play_for: Ticks::from_ms(ms),
            with_delay: Ticks::from_ms(0),
        };
        let mut builder = EffectBuilder::new();
        builder.add_effect(BaseEffect {
            kind: BaseEffectType::Strong { magnitude: strong },
            scheduling: sched,
            ..BaseEffect::default()
        });
        builder.add_effect(BaseEffect {
            kind: BaseEffectType::Weak { magnitude: weak },
            scheduling: sched,
            ..BaseEffect::default()
        });
        builder.gamepads(&ids).repeat(Repeat::For(Ticks::from_ms(ms)));
        match builder.finish(gilrs) {
            Ok(effect) => {
                let _ = effect.play();
                self.rumbles[pi] = Some(effect);
            }
            Err(_) => {} // unsupported device — degrade like js's catch
        }
    }
}

impl InputSource for InputHub {
    /// The sim asks per button name; game.js:187 builds exactly
    /// `{A, B, C, D, evade}`. Edges come from the last committed poll —
    /// stable for the whole tick (the hub is NOT re-polled inside `step`).
    fn pressed(&mut self, player: i32, btn: &str) -> bool {
        match btn {
            "A" | "B" | "C" | "D" | "evade" => self.edge(player, btn),
            _ => false,
        }
    }

    fn cur(&mut self, player: i32) -> RawPad {
        self.cur_state(player).to_raw_pad()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::KeyAction;

    fn headless_hub() -> InputHub {
        let mut cfg = InputConfig::default();
        cfg.tuning.tap_window_frames = 2;
        InputHub::headless(cfg)
    }

    #[test]
    fn keyboard_hold_release_edges() {
        let mut hub = headless_hub();
        hub.poll(); // frame 1: nothing held
        assert!(!hub.cur_state(1).right);
        hub.on_key_code(KeyCode::KeyD, true, false);
        hub.poll(); // frame 2: right held → edge
        assert!(hub.cur_state(1).right);
        assert!(hub.edge(1, "right"), "first held frame is the edge");
        // The sim-facing trait only knows buttons — a direction key must NOT
        // light up "D" (and this call doubles as the recursion guard for the
        // InputSource impl: it used to self-recurse via `self.pressed`).
        assert!(!InputSource::pressed(&mut hub, 1, "D"));
        hub.poll(); // frame 3: still held → NO edge
        assert!(hub.cur_state(1).right);
        assert!(!hub.edge(1, "right"));
        hub.on_key_code(KeyCode::KeyD, false, false);
        hub.poll(); // frame 4: released
        assert!(!hub.cur_state(1).right);
    }

    #[test]
    fn repeat_keydowns_ignored() {
        let mut hub = headless_hub();
        hub.on_key_code(KeyCode::KeyD, true, true); // OS auto-repeat
        hub.poll();
        assert!(!hub.cur_state(1).right);
    }

    #[test]
    fn blur_clears_held_keys() {
        let mut hub = headless_hub();
        hub.on_key_code(KeyCode::KeyD, true, false);
        hub.poll();
        assert!(hub.cur_state(1).right);
        hub.on_blur();
        hub.poll();
        assert!(!hub.cur_state(1).right);
    }

    #[test]
    fn prevent_default_list_matches_js() {
        // js :52 — arrows + Space only.
        for code in [
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
            KeyCode::Space,
        ] {
            assert!(InputHub::wants_prevent_default(code), "{code:?}");
        }
        assert!(!InputHub::wants_prevent_default(KeyCode::KeyJ));
    }

    #[test]
    fn subframe_tap_survives_one_poll() {
        // keydown+keyup inside one inter-poll gap — the js miss. Default
        // window (2) makes it visible for exactly the next poll, which is
        // enough to fire the press edge.
        let mut hub = headless_hub();
        hub.poll(); // frame 1 baseline
        hub.on_key_code(KeyCode::KeyJ, true, false); // P1 A
        hub.on_key_code(KeyCode::KeyJ, false, false); // released before any poll
        hub.poll(); // frame 2: latch still active
        assert!(hub.cur_state(1).a, "sub-frame tap was dropped");
        hub.poll(); // frame 3: window expired, key not held
        assert!(!hub.cur_state(1).a);
    }

    #[test]
    fn socd_parity_via_keys() {
        let mut hub = headless_hub();
        hub.poll();
        // A+D held together → horizontal cancels (js subtraction).
        hub.on_key_code(KeyCode::KeyA, true, false);
        hub.on_key_code(KeyCode::KeyD, true, false);
        hub.poll();
        let s = hub.cur_state(1);
        assert!(!s.left && !s.right, "JS parity cancels horizontal");
        // W+S → up priority.
        hub.on_key_code(KeyCode::KeyW, true, false);
        hub.on_key_code(KeyCode::KeyS, true, false);
        hub.poll();
        let s = hub.cur_state(1);
        assert!(s.up && !s.down, "JS parity keeps up");
    }

    #[test]
    fn depth_keys_and_costume() {
        let mut hub = headless_hub();
        hub.poll();
        // js :125 — near(+1) - away(-1); F=near, R=away for P1.
        hub.on_key_code(KeyCode::KeyF, true, false);
        hub.poll();
        assert_eq!(hub.cur_state(1).depth, 1.0);
        hub.on_key_code(KeyCode::KeyR, true, false);
        hub.poll();
        assert_eq!(hub.cur_state(1).depth, 0.0, "opposed depth keys cancel");
        // Hardcoded costume keys.
        hub.on_key_code(KeyCode::KeyQ, true, false);
        hub.poll();
        assert!(hub.cur_state(1).costume);
        assert!(!hub.cur_state(2).costume);
    }

    #[test]
    fn hk_pressed_edge_only_on_rise() {
        let mut hub = headless_hub();
        hub.poll();
        hub.on_key_code(KeyCode::KeyH, true, false); // P1 HK
        hub.poll();
        assert!(hub.cur_state(1).hk_pressed);
        hub.poll();
        assert!(!hub.cur_state(1).hk_pressed, "held HK has no repeated edge");
    }

    #[test]
    fn menu_nav_edges_from_keys() {
        let mut hub = headless_hub();
        hub.poll();
        // P1: J = A (confirm), K = B (back), Escape = start (pause).
        hub.on_key_code(KeyCode::KeyJ, true, false);
        hub.poll();
        assert!(hub.menu_nav().confirm);
        assert!(hub.menu_nav_for(2).is_idle());
        hub.on_key_code(KeyCode::KeyK, true, false);
        hub.poll();
        assert!(hub.menu_nav().back);
        hub.on_key_code(KeyCode::Escape, true, false);
        hub.poll();
        assert!(hub.menu_nav().pause);
    }

    #[test]
    fn menu_hold_repeats_after_delay() {
        let mut cfg = InputConfig::default();
        cfg.tuning.menu_repeat_delay_frames = 3;
        cfg.tuning.menu_repeat_interval_frames = 2;
        let mut hub = InputHub::headless(cfg);
        hub.poll(); // frame 1
        hub.on_key_code(KeyCode::ArrowDown, true, false); // P2 down
        let mut repeats = 0;
        for _ in 0..12 {
            hub.poll();
            if hub.menu_nav_for(2).down {
                repeats += 1;
            }
        }
        // Frames: initial edge (1) + repeats from frame 4 on ≈ 9 more polls,
        // interval 2 → about half of them repeat. Definitely more than the
        // single js-style edge.
        assert!(repeats >= 4, "hold-to-repeat produced {repeats} steps");
    }

    #[test]
    fn two_players_are_independent() {
        let mut hub = headless_hub();
        hub.poll();
        hub.on_key_code(KeyCode::KeyJ, true, false); // P1 A only
        hub.on_key_code(KeyCode::Numpad1, true, false); // P2 A only
        hub.poll();
        assert!(hub.cur_state(1).a && !hub.cur_state(1).d);
        assert!(hub.cur_state(2).a && !hub.cur_state(2).d);
        assert_eq!(hub.cur_state(3), PadState::default(), "out-of-range slot is blank");
    }

    #[test]
    fn apply_pad_merges_like_js() {
        // Synthetic pad: modern map, South (D primary) + RT chord + R3.
        let map = PadMap::modern();
        let mut state = PadState::default();
        let pressed = |b: Button| matches!(b, Button::South | Button::RightTrigger2);
        apply_pad(
            &map,
            false,
            -0.8, // left stick X → left
            -0.8, // left stick Y → up
            0.9,  // right stick Y → depth near-ish
            &pressed,
            PadFamily::Xbox,
            &mut state,
        );
        assert!(state.d && !state.a); // South = D primary in modern
        assert!(state.c && state.d, "RT chord presses C+D");
        assert!(state.left && state.up);
        assert!((state.depth - 0.871_794_9).abs() < 1e-5, "got {}", state.depth); // (0.9-.22)/.78
        assert_eq!(state.pad_family, Some(PadFamily::Xbox));

        // Keys already set depth → stick must NOT override (js `!s.depth`).
        let mut state = PadState { depth: 1.0, ..PadState::default() };
        apply_pad(&map, false, 0.0, 0.0, 0.9, &|_| false, PadFamily::Ps, &mut state);
        assert_eq!(state.depth, 1.0);

        // D-pad buttons are directions too.
        let mut state = PadState::default();
        apply_pad(
            &map, false, 0.0, 0.0, 0.0,
            &|b| b == Button::DPadRight || b == Button::DPadDown,
            PadFamily::Ps,
            &mut state,
        );
        assert!(state.right && state.down);
    }

    #[test]
    fn depth_inversion_knob() {
        let map = PadMap::modern();
        let mut state = PadState::default();
        apply_pad(&map, true, 0.0, 0.0, 1.0, &|_| false, PadFamily::Xbox, &mut state);
        assert!(state.depth < 0.0, "inverted stick maps +Y to far lane");
    }

    #[test]
    fn headless_device_backend_degrades() {
        // Real Gilrs init must not panic even with zero pads / odd hosts;
        // the hub simply has no pad contributions here.
        let mut hub = InputHub::new(InputConfig::default());
        hub.poll();
        assert_eq!(hub.connected_pads().len(), hub.connected_pads().len()); // trivially consistent
        hub.rumble(1, 0.6, 120); // no pad → no-op, no panic
    }

    #[test]
    fn set_config_rebinds_live() {
        let mut hub = headless_hub();
        hub.poll();
        // Old binding alive before the swap.
        hub.on_key_code(KeyCode::KeyJ, true, false);
        hub.poll();
        assert!(hub.cur_state(1).a);
        hub.on_key_code(KeyCode::KeyJ, false, false);
        hub.poll();
        // Rebind P1 A to KeyZ; the swap takes effect on the next poll and the
        // latch buffers are rebuilt (no stale stamps from the old binding).
        let mut cfg = InputConfig::default();
        cfg.keys_p1.insert(KeyAction::A, vec![KeyCode::KeyZ]);
        hub.set_config(cfg);
        hub.on_key_code(KeyCode::KeyJ, true, false); // dead bind — ignored now
        hub.poll();
        assert!(!hub.cur_state(1).a, "old bind must be dead after rebind");
        hub.on_key_code(KeyCode::KeyZ, true, false);
        hub.poll();
        assert!(hub.cur_state(1).a, "new bind works immediately");
    }
}
