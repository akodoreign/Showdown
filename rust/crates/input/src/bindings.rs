//! Key bindings and per-player keymaps — the port of js/input.js's
//! `DEFAULT_KEYS` (:6-11), the keymap merge with saved binds (:40-43) and
//! `canBindHeavyKick` (:96).
//!
//! Fidelity notes:
//!   - Saved maps are PARTIAL (a player may rebind one action); missing
//!     actions fall back to the defaults at resolve time — the same spread
//!     semantics as `{...DEFAULT_KEYS[p], ...keys[p]}`.
//!   - HK is special in js (:40, :43): a saved HK wins as-is (even empty);
//!     an ABSENT HK re-adopts the default only if that code is not taken by
//!     another action (`canBindHeavyKick` with skipHK).
//!   - `KeyQ`/`BracketRight` are the hardcoded costume keys (:129) and can
//!     never be bound (:96).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use winit::keyboard::KeyCode;

/// Every bindable keyboard action — the JS keymap keys (js/input.js:7-10).
/// Serde names keep the JS strings so old tooling/docs line up 1:1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum KeyAction {
    #[serde(rename = "depthAway")]
    DepthAway,
    #[serde(rename = "depthNear")]
    DepthNear,
    #[serde(rename = "up")]
    Up,
    #[serde(rename = "down")]
    Down,
    #[serde(rename = "left")]
    Left,
    #[serde(rename = "right")]
    Right,
    #[serde(rename = "evade")]
    Evade,
    #[serde(rename = "HK")]
    Hk,
    #[serde(rename = "A")]
    A,
    #[serde(rename = "B")]
    B,
    #[serde(rename = "C")]
    C,
    #[serde(rename = "D")]
    D,
    #[serde(rename = "start")]
    Start,
}

/// All bindable actions, fixed order (the merge/validate loops iterate this).
pub const ALL_ACTIONS: [KeyAction; 13] = [
    KeyAction::DepthAway,
    KeyAction::DepthNear,
    KeyAction::Up,
    KeyAction::Down,
    KeyAction::Left,
    KeyAction::Right,
    KeyAction::Evade,
    KeyAction::Hk,
    KeyAction::A,
    KeyAction::B,
    KeyAction::C,
    KeyAction::D,
    KeyAction::Start,
];

/// Hardcoded costume keys (js/input.js:129) — never bindable (:96).
pub const RESERVED_KEYS: [KeyCode; 2] = [KeyCode::KeyQ, KeyCode::BracketRight];

/// The hardcoded costume key for a player (js/input.js:129).
#[must_use]
pub fn costume_key(player: i32) -> KeyCode {
    if player == 1 {
        KeyCode::KeyQ
    } else {
        KeyCode::BracketRight
    }
}

/// The default keymap for a player — the exact js/input.js DEFAULT_KEYS table.
#[must_use]
pub fn default_keys(player: i32) -> BTreeMap<KeyAction, Vec<KeyCode>> {
    let mut m: BTreeMap<KeyAction, Vec<KeyCode>> = ALL_ACTIONS.into_iter().map(|a| (a, Vec::new())).collect();
    if player == 1 {
        m.insert(KeyAction::DepthAway, vec![KeyCode::KeyR]);
        m.insert(KeyAction::DepthNear, vec![KeyCode::KeyF]);
        m.insert(KeyAction::Up, vec![KeyCode::KeyW]);
        m.insert(KeyAction::Down, vec![KeyCode::KeyS]);
        m.insert(KeyAction::Left, vec![KeyCode::KeyA]);
        m.insert(KeyAction::Right, vec![KeyCode::KeyD]);
        m.insert(KeyAction::Evade, vec![KeyCode::KeyI]);
        m.insert(KeyAction::Hk, vec![KeyCode::KeyH]);
        m.insert(KeyAction::A, vec![KeyCode::KeyJ]);
        m.insert(KeyAction::B, vec![KeyCode::KeyK]);
        m.insert(KeyAction::C, vec![KeyCode::KeyL]);
        m.insert(KeyAction::D, vec![KeyCode::Semicolon, KeyCode::KeyU]);
        m.insert(KeyAction::Start, vec![KeyCode::Escape, KeyCode::Enter]);
    } else {
        m.insert(KeyAction::DepthAway, vec![KeyCode::Numpad8, KeyCode::KeyO]);
        m.insert(KeyAction::DepthNear, vec![KeyCode::Numpad5, KeyCode::KeyP]);
        m.insert(KeyAction::Up, vec![KeyCode::ArrowUp]);
        m.insert(KeyAction::Down, vec![KeyCode::ArrowDown]);
        m.insert(KeyAction::Left, vec![KeyCode::ArrowLeft]);
        m.insert(KeyAction::Right, vec![KeyCode::ArrowRight]);
        m.insert(KeyAction::Evade, vec![KeyCode::Numpad4]);
        m.insert(KeyAction::Hk, vec![KeyCode::Numpad6]);
        m.insert(KeyAction::A, vec![KeyCode::Numpad1, KeyCode::Comma]);
        m.insert(KeyAction::B, vec![KeyCode::Numpad2, KeyCode::Period]);
        m.insert(KeyAction::C, vec![KeyCode::Numpad3, KeyCode::Slash]);
        m.insert(KeyAction::D, vec![KeyCode::Numpad0, KeyCode::ShiftRight]);
        m.insert(
            KeyAction::Start,
            vec![KeyCode::NumpadEnter, KeyCode::Backspace],
        );
    }
    m
}

/// A saved (possibly partial) keymap for one player — `rs_keys` replacement.
pub type KeymapSave = BTreeMap<KeyAction, Vec<KeyCode>>;

/// A fully-resolved per-player map: every action present, defaults filled.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedKeys {
    map: BTreeMap<KeyAction, Vec<KeyCode>>,
}

impl ResolvedKeys {
    /// Codes bound to an action (possibly empty — an explicit empty HK stays).
    #[must_use]
    pub fn codes(&self, action: KeyAction) -> &[KeyCode] {
        self.map.get(&action).map_or(&[], Vec::as_slice)
    }

    /// Iterate all (action, codes) pairs in fixed order.
    pub fn actions(&self) -> impl Iterator<Item = (KeyAction, &[KeyCode])> {
        ALL_ACTIONS
            .into_iter()
            .map(move |a| (a, self.codes(a)))
    }

    /// True if any code bound to `action` is in `held`.
    #[must_use]
    pub fn holds_any(&self, action: KeyAction, held: &dyn Fn(KeyCode) -> bool) -> bool {
        self.codes(action).iter().copied().any(|c| held(c))
    }
}

/// Merge a saved map onto the defaults with the js HK rules (:40-43):
///   - saved actions override; missing ones keep their default;
///   - HK present in the save wins as-is (even if empty);
///   - HK absent re-adopts the default only when its first code is not taken
///     by another action of this player (`canBindHeavyKick` skipHK parity).
#[must_use]
pub fn resolve_keys(player: i32, saved: &KeymapSave) -> ResolvedKeys {
    let mut map = default_keys(player);
    for (a, codes) in saved {
        map.insert(*a, codes.clone());
    }
    if !saved.contains_key(&KeyAction::Hk) {
        let defaults = default_keys(player);
        let hk_default = &defaults[&KeyAction::Hk];
        let taken = ALL_ACTIONS.iter().any(|a| {
            *a != KeyAction::Hk && hk_default.first().is_some_and(|c| map[a].contains(c))
        });
        if taken {
            map.insert(KeyAction::Hk, Vec::new());
        }
    }
    ResolvedKeys { map }
}

/// js/input.js:96 `canBindHeavyKick(slot, code)` for keyboard slots — a code
/// is bindable when it is not a hardcoded costume key and not already used by
/// another action of either player (the slot's OWN HK binding is skipped so a
/// rebind never collides with itself).
#[must_use]
pub fn can_bind_hk(code: KeyCode, resolved: [&ResolvedKeys; 2], slot: i32) -> bool {
    if RESERVED_KEYS.contains(&code) {
        return false;
    }
    for (i, rk) in resolved.iter().enumerate() {
        let skip_hk = (i as i32 + 1) == slot;
        for (a, codes) in rk.actions() {
            if skip_hk && a == KeyAction::Hk {
                continue;
            }
            if codes.contains(&code) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_js_table() {
        // js/input.js:7-8 — every P1 default, verbatim.
        let p1 = default_keys(1);
        assert_eq!(p1[&KeyAction::DepthAway], vec![KeyCode::KeyR]);
        assert_eq!(p1[&KeyAction::DepthNear], vec![KeyCode::KeyF]);
        assert_eq!(p1[&KeyAction::Up], vec![KeyCode::KeyW]);
        assert_eq!(p1[&KeyAction::Down], vec![KeyCode::KeyS]);
        assert_eq!(p1[&KeyAction::Left], vec![KeyCode::KeyA]);
        assert_eq!(p1[&KeyAction::Right], vec![KeyCode::KeyD]);
        assert_eq!(p1[&KeyAction::Evade], vec![KeyCode::KeyI]);
        assert_eq!(p1[&KeyAction::Hk], vec![KeyCode::KeyH]);
        assert_eq!(p1[&KeyAction::A], vec![KeyCode::KeyJ]);
        assert_eq!(p1[&KeyAction::B], vec![KeyCode::KeyK]);
        assert_eq!(p1[&KeyAction::C], vec![KeyCode::KeyL]);
        assert_eq!(p1[&KeyAction::D], vec![KeyCode::Semicolon, KeyCode::KeyU]);
        assert_eq!(p1[&KeyAction::Start], vec![KeyCode::Escape, KeyCode::Enter]);
        // js/input.js:9-10 — every P2 default, verbatim.
        let p2 = default_keys(2);
        assert_eq!(p2[&KeyAction::DepthAway], vec![KeyCode::Numpad8, KeyCode::KeyO]);
        assert_eq!(p2[&KeyAction::DepthNear], vec![KeyCode::Numpad5, KeyCode::KeyP]);
        assert_eq!(p2[&KeyAction::Up], vec![KeyCode::ArrowUp]);
        assert_eq!(p2[&KeyAction::Down], vec![KeyCode::ArrowDown]);
        assert_eq!(p2[&KeyAction::Left], vec![KeyCode::ArrowLeft]);
        assert_eq!(p2[&KeyAction::Right], vec![KeyCode::ArrowRight]);
        assert_eq!(p2[&KeyAction::Evade], vec![KeyCode::Numpad4]);
        assert_eq!(p2[&KeyAction::Hk], vec![KeyCode::Numpad6]);
        assert_eq!(p2[&KeyAction::A], vec![KeyCode::Numpad1, KeyCode::Comma]);
        assert_eq!(p2[&KeyAction::B], vec![KeyCode::Numpad2, KeyCode::Period]);
        assert_eq!(p2[&KeyAction::C], vec![KeyCode::Numpad3, KeyCode::Slash]);
        assert_eq!(p2[&KeyAction::D], vec![KeyCode::Numpad0, KeyCode::ShiftRight]);
        assert_eq!(
            p2[&KeyAction::Start],
            vec![KeyCode::NumpadEnter, KeyCode::Backspace]
        );
    }

    #[test]
    fn resolve_fills_missing_from_defaults() {
        let saved: KeymapSave = [(KeyAction::A, vec![KeyCode::KeyZ])].into_iter().collect();
        let r = resolve_keys(1, &saved);
        assert_eq!(r.codes(KeyAction::A), [KeyCode::KeyZ]);
        // Untouched actions keep defaults; HK re-adopts (KeyH free).
        assert_eq!(r.codes(KeyAction::Up), vec![KeyCode::KeyW]);
        assert_eq!(r.codes(KeyAction::Hk), vec![KeyCode::KeyH]);
    }

    #[test]
    fn hk_empty_save_stays_empty_no_adopt() {
        // JS `HK: keys[p]?.HK ?? []` — an explicit empty HK save wins; the
        // adoption loop only fires when the key is ABSENT (`== null`).
        let saved: KeymapSave = [(KeyAction::Hk, Vec::new())].into_iter().collect();
        let r = resolve_keys(1, &saved);
        assert!(r.codes(KeyAction::Hk).is_empty());
    }

    #[test]
    fn hk_absent_not_adopted_when_taken() {
        // Save binds KeyH to C and has no HK entry → adoption is blocked.
        let saved: KeymapSave = [(KeyAction::C, vec![KeyCode::KeyH])].into_iter().collect();
        let r = resolve_keys(1, &saved);
        assert!(r.codes(KeyAction::Hk).is_empty());
        assert_eq!(r.codes(KeyAction::C), vec![KeyCode::KeyH]);
    }

    #[test]
    fn can_bind_hk_rules() {
        let r1 = resolve_keys(1, &KeymapSave::new());
        let r2 = resolve_keys(2, &KeymapSave::new());
        let both = [&r1, &r2];
        // Costume keys are never bindable.
        assert!(!can_bind_hk(KeyCode::KeyQ, both, 1));
        assert!(!can_bind_hk(KeyCode::BracketRight, both, 1));
        // Free codes pass; a code used by ANY action of either player fails.
        assert!(can_bind_hk(KeyCode::KeyZ, both, 1));
        assert!(!can_bind_hk(KeyCode::KeyJ, both, 1)); // P1 A
        assert!(!can_bind_hk(KeyCode::Comma, both, 2)); // P2 secondary A
        // Rebinding HK on the slot that owns it never collides with itself.
        assert!(can_bind_hk(KeyCode::KeyH, both, 1));
        // But it IS taken for the other player's rebind (P1 owns KeyH).
        assert!(!can_bind_hk(KeyCode::KeyH, both, 2));
    }
}
