//! Gamepad mapping — W3C "standard" layout indices (js/input.js:13-16),
//! family detection (:23-27), button labels (:18-21) and the stick math
//! (:133-143), plus the pad rebinding rules (`canBindHeavyKick('pad', …)` :91-94,
//! `heavyKickSwap` :101-107, `bindHeavyKick` :108-117).
//!
//! W3C index → gilrs [`Button`] is 1:1 for the standard mapping (both follow
//! the same Xbox-layout convention); index 16 (the system/Mode button) and
//! anything beyond stay unmapped, exactly like the JS `pr(i)` guard.

use serde::{Deserialize, Serialize};

/// A pad action → W3C standard-mapping button indices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PadMap {
    pub a: Vec<u8>,
    pub b: Vec<u8>,
    pub c: Vec<u8>,
    pub d: Vec<u8>,
    /// Chord that presses C AND D together (RT — the super gesture helper).
    #[serde(default)]
    pub cd: Vec<u8>,
    pub hk: Vec<u8>,
    pub evade: Vec<u8>,
    pub start: Vec<u8>,
    #[serde(default)]
    pub back: Vec<u8>,
}

impl PadMap {
    /// js/input.js:15 CLASSIC_PAD — Xbox face buttons split across X/Y/B/A,
    /// C on RB+A, D on A+LB, super chord on RT, HK on L3 (click).
    #[must_use]
    pub fn classic() -> Self {
        Self {
            a: vec![2],
            b: vec![3],
            c: vec![1, 5],
            d: vec![0, 4],
            cd: vec![7],
            hk: vec![10],
            evade: vec![6],
            start: vec![9],
            back: vec![8],
        }
    }

    /// js/input.js:16 DEFAULT_PAD ("modern") — Classic with C on RB and HK on
    /// B (○/square-side face button), the two-button scheme console players
    /// expect. Spread order `{...CLASSIC_PAD, C:[5], HK:[1]}`.
    #[must_use]
    pub fn modern() -> Self {
        Self {
            a: vec![2],
            b: vec![3],
            c: vec![5],
            d: vec![0, 4],
            cd: vec![7],
            hk: vec![1],
            evade: vec![6],
            start: vec![9],
            back: vec![8],
        }
    }

    /// Every action's index list in fixed order (merge/validate loops).
    #[must_use]
    pub fn entries(&self) -> [(&'static str, &Vec<u8>); 9] {
        [
            ("A", &self.a),
            ("B", &self.b),
            ("C", &self.c),
            ("D", &self.d),
            ("CD", &self.cd),
            ("HK", &self.hk),
            ("evade", &self.evade),
            ("start", &self.start),
            ("back", &self.back),
        ]
    }

    fn taken(&self, skip_hk: bool, code: u8) -> bool {
        self.entries().iter().any(|(name, list)| {
            !(skip_hk && *name == "HK") && list.contains(&code)
        })
    }

    /// js/input.js:91-94 pad slot of `canBindHeavyKick` — 0..=16, never the
    /// D-pad (12-15), R3 (11 — costume) or the system button (16), and not
    /// already bound to another action.
    #[must_use]
    pub fn can_bind_hk(&self, code: u8) -> bool {
        code <= 16 && !(code >= 11 && code <= 16) && !self.taken(true, code)
    }

    /// js/input.js:101-107 `heavyKickSwap` — when the requested HK code is
    /// occupied, an explicit swap is offered ONLY if it is currently a
    /// SECONDARY binding of C or D (never a primary face button, menu,
    /// direction or trigger action). Returns the action to swap out of.
    #[must_use]
    pub fn heavy_kick_swap(&self, code: u8) -> Option<&'static str> {
        let old = self.hk.first().copied();
        if old.is_some_and(|o| !self.can_bind_hk(o)) || code >= 11 && code <= 16 {
            return None;
        }
        let owners: Vec<&'static str> = self
            .entries()
            .iter()
            .filter(|(_, list)| list.contains(&code))
            .map(|(name, _)| *name)
            .collect();
        match owners.as_slice() {
            [k] if (*k == "C" || *k == "D") => {
                let list = if *k == "C" { &self.c } else { &self.d };
                if list.iter().position(|i| *i == code)? > 0 {
                    Some(k)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// js/input.js:108-117 `bindHeavyKick('pad', code)` — on failure try the
    /// swap; apply it by removing `code` from the swapped action and putting
    /// the OLD HK there (the alias exchange), then set HK = [code].
    pub fn bind_heavy_kick(&mut self, code: u8) -> bool {
        if !self.can_bind_hk(code) {
            let Some(swap) = self.heavy_kick_swap(code) else {
                return false;
            };
            let old_hk = self.hk.first().copied();
            let list = if swap == "C" { &mut self.c } else { &mut self.d };
            // flatMap(i => i === code ? HK.slice(0,1) : [i])
            let mut out = Vec::with_capacity(list.len());
            for i in list.iter() {
                if *i == code {
                    if let Some(o) = old_hk {
                        out.push(o);
                    }
                } else {
                    out.push(*i);
                }
            }
            *list = out;
        }
        self.hk = vec![code];
        true
    }
}

/// A SAVED custom padmap — every action optional so pre-Modern partial saves
/// deserialize (js :74-76 fills omitted actions from Classic).
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct PadMapSave {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cd: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hk: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evade: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<Vec<u8>>,
}

impl PadMapSave {
    /// js/input.js:75-76 — `{...CLASSIC_PAD, ...customPad}` with the HK
    /// adoption rule (`HK ?? []`, adopt [10] when bindable).
    #[must_use]
    pub fn into_map(self) -> PadMap {
        let mut m = PadMap::classic();
        macro_rules! fill {
            ($field:ident) => {
                if let Some(v) = self.$field {
                    m.$field = v;
                }
            };
        }
        fill!(a);
        fill!(b);
        fill!(c);
        fill!(d);
        fill!(cd);
        fill!(evade);
        fill!(start);
        fill!(back);
        match self.hk {
            Some(v) => m.hk = v,
            None if m.can_bind_hk(10) => m.hk = vec![10],
            None => m.hk = Vec::new(),
        }
        m
    }
}

/// Which preset the padmap comes from (js `rs_pad_preset`, :39/:70-83).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PadPreset {
    #[default]
    Modern,
    Classic,
    Custom,
}

/// W3C standard index → gilrs button. `None` past the mappable set (16+).
#[must_use]
pub const fn w3c_to_gilrs(idx: u8) -> Option<gilrs::Button> {
    use gilrs::Button;
    Some(match idx {
        0 => Button::South,
        1 => Button::East,
        2 => Button::West,
        3 => Button::North,
        4 => Button::LeftTrigger,
        5 => Button::RightTrigger,
        6 => Button::LeftTrigger2,
        7 => Button::RightTrigger2,
        8 => Button::Select,
        9 => Button::Start,
        10 => Button::LeftThumb,
        11 => Button::RightThumb,
        12 => Button::DPadUp,
        13 => Button::DPadDown,
        14 => Button::DPadLeft,
        15 => Button::DPadRight,
        _ => return None,
    })
}

/// gilrs button → W3C standard index (round-trip of [`w3c_to_gilrs`]).
#[must_use]
pub const fn gilrs_to_w3c(b: gilrs::Button) -> Option<u8> {
    use gilrs::Button;
    Some(match b {
        Button::South => 0,
        Button::East => 1,
        Button::West => 2,
        Button::North => 3,
        Button::LeftTrigger => 4,
        Button::RightTrigger => 5,
        Button::LeftTrigger2 => 6,
        Button::RightTrigger2 => 7,
        Button::Select => 8,
        Button::Start => 9,
        Button::LeftThumb => 10,
        Button::RightThumb => 11,
        Button::DPadUp => 12,
        Button::DPadDown => 13,
        Button::DPadLeft => 14,
        Button::DPadRight => 15,
        _ => return None,
    })
}

/// Console family from the pad name/id — js/input.js:23-27 `padFamily`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadFamily {
    Xbox,
    Ps,
}

#[must_use]
pub fn pad_family(id: &str) -> PadFamily {
    let s = id.to_lowercase();
    if s.contains("054c")
        || s.contains("dualsense")
        || s.contains("dualshock")
        || s.contains("playstation")
        || s.contains("wireless controller")
    {
        PadFamily::Ps
    } else {
        PadFamily::Xbox
    }
}

/// Button label for an options screen — js/input.js:18-21 PAD_LABELS.
#[must_use]
pub fn pad_label(family: PadFamily, idx: u8) -> String {
    let xbox = [
        "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "View", "Menu", "LS click",
    ];
    let ps = ["✕", "○", "□", "△", "L1", "R1", "L2", "R2", "Create", "Options", "L3"];
    let table = match family {
        PadFamily::Xbox => &xbox,
        PadFamily::Ps => &ps,
    };
    table.get(idx as usize).map_or_else(|| format!("#{}", idx), |s| (*s).to_string())
}

/// Right-stick deadzone before depth engages (js :133 — `> .22`).
pub const STICK_DEADZONE: f32 = 0.22;
/// Rescale divisor so full deflection maps to 1.0 (js :133 — `/.78`).
pub const STICK_RESIZE: f32 = 0.78;
/// Left-stick direction gate (js :135-136 — `< -0.5` / `> 0.5`).
pub const AXIS_THRESHOLD: f32 = 0.5;

/// js/input.js:133 — right-stick Y past the deadzone, rescaled to 0..±1 with
/// the sign kept. `None` inside the deadzone (no depth input).
///
/// SIGN ASSUMPTION: gilrs/SDL report stick axes with the same orientation as
/// the W3C Gamepad API the JS used (+Y = stick down/toward the player), so
/// `raw_y > 0` means "near". If hardware ever disagrees, flip
/// [`crate::config::InputTuning::invert_stick_y`] — no code change needed.
#[must_use]
pub fn stick_depth(raw_y: f32, invert: bool) -> Option<f64> {
    let v = if invert { -raw_y } else { raw_y };
    if v.abs() > STICK_DEADZONE {
        let scaled = (v.abs().min(1.0) - STICK_DEADZONE) / STICK_RESIZE;
        Some(f64::from(v.signum() * scaled))
    } else {
        None
    }
}

/// js :135-136 — analog stick direction gates (left Y up is negative, X left
/// is negative).
#[must_use]
pub const fn axis_neg(v: f32) -> bool {
    v < -AXIS_THRESHOLD
}

#[must_use]
pub const fn axis_pos(v: f32) -> bool {
    v > AXIS_THRESHOLD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_and_modern_match_js() {
        // CLASSIC_PAD = { A:[2], B:[3], C:[1,5], D:[0,4], CD:[7], HK:[10], evade:[6], start:[9], back:[8] }
        let c = PadMap::classic();
        assert_eq!(c.a, [2]);
        assert_eq!(c.b, [3]);
        assert_eq!(c.c, [1, 5]);
        assert_eq!(c.d, [0, 4]);
        assert_eq!(c.cd, [7]);
        assert_eq!(c.hk, [10]);
        assert_eq!(c.evade, [6]);
        assert_eq!(c.start, [9]);
        assert_eq!(c.back, [8]);
        // DEFAULT_PAD = {...CLASSIC_PAD, C:[5], HK:[1]}
        let m = PadMap::modern();
        assert_eq!(m.c, [5]);
        assert_eq!(m.hk, [1]);
        assert_eq!(m.a, c.a);
        assert_eq!(m.d, c.d);
        assert_eq!(m.cd, c.cd);
    }

    #[test]
    fn w3c_gilrs_roundtrip() {
        for i in 0..=15u8 {
            let b = w3c_to_gilrs(i).expect("mapped");
            assert_eq!(gilrs_to_w3c(b), Some(i));
        }
        assert_eq!(w3c_to_gilrs(16), None);
        assert_eq!(w3c_to_gilrs(99), None);
    }

    #[test]
    fn family_detection_matches_js() {
        // js :23-27 — the exact substring list.
        assert_eq!(pad_family("Wireless Controller (STANDARD GAMEPAD)"), PadFamily::Ps);
        assert_eq!(pad_family("DualSense Wireless Controller"), PadFamily::Ps);
        assert_eq!(pad_family("054c:0ce6 DualSense"), PadFamily::Ps);
        assert_eq!(pad_family("Xbox 360 Controller (XInput STANDARD GAMEPAD)"), PadFamily::Xbox);
        assert_eq!(pad_family(""), PadFamily::Xbox);
    }

    #[test]
    fn labels_xbox_and_ps() {
        assert_eq!(pad_label(PadFamily::Xbox, 0), "A");
        assert_eq!(pad_label(PadFamily::Xbox, 10), "LS click");
        assert_eq!(pad_label(PadFamily::Ps, 0), "✕");
        assert_eq!(pad_label(PadFamily::Ps, 9), "Options");
        assert_eq!(pad_label(PadFamily::Xbox, 42), "#42");
    }

    #[test]
    fn stick_depth_math() {
        // js :133 — deadzone at .22, rescale (min(1,|v|)-.22)/.78, sign kept.
        assert_eq!(stick_depth(0.22, false), None);
        assert_eq!(stick_depth(-0.22, false), None);
        assert_eq!(stick_depth(0.0, false), None);
        let d = stick_depth(1.0, false).unwrap();
        assert!((d - 1.0).abs() < 1e-6, "full deflection -> 1.0, got {d}");
        let d = stick_depth(-1.0, false).unwrap();
        assert!((d + 1.0).abs() < 1e-6);
        // Mid-point: (0.61-0.22)/0.78 = 0.5
        let d = stick_depth(0.61, false).unwrap();
        assert!((d - 0.5).abs() < 1e-3, "got {d}");
        // Overshoot clamps at 1.
        let d = stick_depth(2.0, false).unwrap();
        assert!((d - 1.0).abs() < 1e-6);
        // Inversion knob flips the sign only.
        assert_eq!(stick_depth(1.0, true), Some(-1.0));
    }

    #[test]
    fn axis_gates() {
        assert!(axis_neg(-0.51));
        assert!(!axis_neg(-0.5));
        assert!(axis_pos(0.51));
        assert!(!axis_pos(0.5));
    }

    #[test]
    fn pad_can_bind_hk_rules() {
        let m = PadMap::classic();
        // D-pad 12-15, R3 11 and system 16 are reserved; >16 invalid.
        assert!(!m.can_bind_hk(11));
        assert!(!m.can_bind_hk(12));
        assert!(!m.can_bind_hk(16));
        assert!(!m.can_bind_hk(17));
        // Free button passes; a bound one fails (skipHK so old HK doesn't block).
        assert!(m.can_bind_hk(0) == false); // South is D primary
        assert!(m.can_bind_hk(9) == false); // Start
        assert!(m.can_bind_hk(10)); // the classic HK itself
    }

    #[test]
    fn heavy_kick_swap_secondary_only() {
        let mut m = PadMap::classic();
        // C has a secondary [5]; swapping code 5 out of C is allowed (index > 0).
        assert_eq!(m.heavy_kick_swap(5), Some("C"));
        // D's primary [0] and CD/menu/direction indices never swap.
        assert_eq!(m.heavy_kick_swap(0), None);
        assert_eq!(m.heavy_kick_swap(7), None);
        assert_eq!(m.heavy_kick_swap(9), None);
        assert_eq!(m.heavy_kick_swap(12), None); // D-pad reserved
        // A swap that lands: C becomes [1, oldHK], HK becomes [5].
        let old_hk = m.hk[0];
        assert!(m.bind_heavy_kick(5));
        assert_eq!(m.c, vec![1, old_hk]);
        assert_eq!(m.hk, vec![5]);
    }

    #[test]
    fn custom_merge_fills_from_classic() {
        // Partial pre-Modern save: only C and HK given (js :74-76).
        let saved = PadMapSave {
            c: Some(vec![5]),
            hk: None,
            ..Default::default()
        };
        let m = saved.into_map();
        assert_eq!(m.c, vec![5]);
        assert_eq!(m.a, vec![2]); // classic fill
        assert_eq!(m.hk, vec![10]); // HK adoption (L3 bindable)
        // An explicit empty HK stays empty.
        let saved = PadMapSave {
            hk: Some(vec![]),
            ..Default::default()
        };
        assert!(saved.into_map().hk.is_empty());
    }
}
