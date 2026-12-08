//! U6 integration tests: the real hub (keyboard path) feeding the REAL sim
//! `CommandReader` — pins facing-relative directions, motion recognition,
//! super chords and HK normals end-to-end, plus [`ScriptedInput`] parity.

use rokugan_input::{InputConfig, InputHub};
use rokugan_sim::input::{CommandReader, InputSource, PressedButtons, RawPad};
use winit::keyboard::KeyCode;

fn hub() -> InputHub {
    InputHub::headless(InputConfig::default())
}

/// game.js:183-204 builds the reader inputs from the hub each frame.
fn reader_frame(
    hub: &mut InputHub,
    reader: &mut CommandReader,
    player: i32,
    facing: f64,
) -> rokugan_sim::input::ReaderIntent {
    hub.poll(); // the 60 Hz contract: poll once per tick, before the sim reads
    let raw = InputSource::cur(hub, player);
    let pressed = PressedButtons {
        a: InputSource::pressed(hub, player, "A"),
        b: InputSource::pressed(hub, player, "B"),
        c: InputSource::pressed(hub, player, "C"),
        d: InputSource::pressed(hub, player, "D"),
        evade: InputSource::pressed(hub, player, "evade"),
    };
    reader.read(&raw, &pressed, facing)
}

#[test]
fn facing_relative_directions_flip_with_facing() {
    // P1 holds KeyD (screen-right). Facing right → forward (+x, numpad 6);
    // facing left → BACKWARD (-x, numpad 4). The hub emits screen space;
    // CommandReader applies `x = fx * facing` (sim/src/input.rs:152-155).
    let mut h = hub();
    let mut r = CommandReader::new();
    h.on_key_code(KeyCode::KeyD, true, false);
    let it = reader_frame(&mut h, &mut r, 1, 1.0);
    assert_eq!(it.intent.x, 1.0);
    assert_eq!(it.dir, 6.0 + 0.0, "neutral up/down → numpad 6");

    let mut r2 = CommandReader::new();
    let it = reader_frame(&mut h, &mut r2, 1, -1.0);
    assert_eq!(it.intent.x, -1.0, "same physical input flips with facing");
    assert_eq!(it.dir, 4.0, "numpad 4 = back relative to facing");

    // Vertical + diagonal follow the same flip (S held now, D still held).
    h.on_key_code(KeyCode::KeyS, true, false);
    let it = reader_frame(&mut h, &mut r2, 1, -1.0);
    assert!(it.intent.down);
    assert_eq!(it.intent.x, -1.0, "diagonal flips too");
    assert_eq!(it.dir, 1.0, "numpad 1 = back-down relative to facing");
}

#[test]
fn depth_passes_through_untouched() {
    // F = depthNear (+1), R = depthAway (-1) for P1 (js :125).
    let mut h = hub();
    let mut r = CommandReader::new();
    h.on_key_code(KeyCode::KeyF, true, false);
    let it = reader_frame(&mut h, &mut r, 1, 1.0);
    assert_eq!(it.intent.depth, Some(1.0));
    h.on_key_code(KeyCode::KeyR, true, false); // opposed → 0
    let it = reader_frame(&mut h, &mut r, 1, 1.0);
    assert_eq!(it.intent.depth, Some(0.0));
}

#[test]
fn quarter_circle_motion_end_to_end() {
    // 236 (hadoken) on P1 keys: S → S+D → D, then A. Facing right so the
    // numpad dirs are literal (2, 3, 6). The motion must survive the full
    // device→reader pipeline.
    let mut h = hub();
    let mut r = CommandReader::new();
    h.on_key_code(KeyCode::KeyS, true, false);
    reader_frame(&mut h, &mut r, 1, 1.0); // dir 2
    h.on_key_code(KeyCode::KeyD, true, false);
    reader_frame(&mut h, &mut r, 1, 1.0); // dir 3 (S+D)
    h.on_key_code(KeyCode::KeyS, false, false);
    reader_frame(&mut h, &mut r, 1, 1.0); // dir 6 (D only)
    h.on_key_code(KeyCode::KeyJ, true, false); // A
    let it = reader_frame(&mut h, &mut r, 1, 1.0);
    assert_eq!(it.intent.btn, Some("A"));
    assert_eq!(it.intent.strength, 0.0);
    assert_eq!(it.intent.motion, Some("236"), "motion lost in the pipeline");
}

#[test]
fn super_chord_c_plus_d() {
    // game.js:213 — (pressed.C && raw.D) || (pressed.D && raw.C). Hold D,
    // then press C this frame.
    let mut h = hub();
    let mut r = CommandReader::new();
    h.on_key_code(KeyCode::Semicolon, true, false); // P1 D primary
    reader_frame(&mut h, &mut r, 1, 1.0);
    h.on_key_code(KeyCode::KeyL, true, false); // P1 C
    let it = reader_frame(&mut h, &mut r, 1, 1.0);
    assert!(it.intent.super_req, "C pressed over held D must request super");
    assert_eq!(it.intent.btn, Some("C"));
    assert_eq!(it.intent.strength, 2.0);
}

#[test]
fn hk_normal_uses_the_rise_edge() {
    // No attack button in the pressed map → CommandReader falls back to
    // raw.hkPressed (the hub's HK edge), producing the "HK" normal only.
    let mut h = hub();
    let mut r = CommandReader::new();
    h.on_key_code(KeyCode::KeyH, true, false);
    let it = reader_frame(&mut h, &mut r, 1, 1.0);
    assert_eq!(it.intent.btn, Some("HK"));
    // Holding HK must NOT re-fire it as an edge-driven normal every frame…
    let it = reader_frame(&mut h, &mut r, 1, 1.0);
    assert_eq!(it.intent.btn, None, "held HK is not a fresh press");
}

#[test]
fn taunt_via_device_layer() {
    // A+B fresh edges on a neutral stick (game.js:206-210).
    let mut h = hub();
    let mut r = CommandReader::new();
    reader_frame(&mut h, &mut r, 1, 1.0); // baseline frame
    h.on_key_code(KeyCode::KeyJ, true, false); // A
    h.on_key_code(KeyCode::KeyK, true, false); // B
    let it = reader_frame(&mut h, &mut r, 1, 1.0);
    assert!(it.intent.taunt, "fresh A+B on neutral must taunt");
}

#[test]
fn scripted_input_parity_with_hub() {
    // The same 236 driven through ScriptedInput must produce byte-identical
    // reader intents — proofs the double is faithful for tests/replays.
    use rokugan_input::ScriptedInput;
    let mut h = hub();
    let mut s = ScriptedInput::new();
    let mut r_script = CommandReader::new();

    let frames: Vec<(KeyCode, bool)> = vec![
        (KeyCode::KeyS, true),  // 2
        (KeyCode::KeyD, true),  // 3
        (KeyCode::KeyS, false), // 6
        (KeyCode::KeyJ, true),  // A over 6 → motion
        (KeyCode::KeyJ, false),
    ];
    let mut hub_raw = Vec::new();
    for (code, down) in &frames {
        h.on_key_code(*code, *down, false);
        h.poll();
        hub_raw.push(InputSource::cur(&mut h, 1));
    }
    let mut script_intents = Vec::new();
    let mut hub_intents = Vec::new();
    // Replay the recorded held states through both readers.
    for raw in &hub_raw {
        s.set_frame(1, *raw);
        s.commit();
        let pressed = PressedButtons {
            a: InputSource::pressed(&mut s, 1, "A"),
            ..PressedButtons::default()
        };
        script_intents.push(r_script.read(raw, &pressed, 1.0));
    }
    // And the hub-driven intents (re-run for the reader side).
    let mut h2 = hub();
    let mut r2 = CommandReader::new();
    for (code, down) in &frames {
        h2.on_key_code(*code, *down, false);
        h2.poll();
        let raw = InputSource::cur(&mut h2, 1);
        let pressed = PressedButtons {
            a: InputSource::pressed(&mut h2, 1, "A"),
            ..PressedButtons::default()
        };
        hub_intents.push(r2.read(&raw, &pressed, 1.0));
    }
    assert_eq!(script_intents.len(), hub_intents.len());
    for (i, (a, b)) in script_intents.iter().zip(&hub_intents).enumerate() {
        assert_eq!(a.intent.btn, b.intent.btn, "frame {i} btn");
        assert_eq!(a.intent.motion, b.intent.motion, "frame {i} motion");
        assert_eq!(a.intent.x, b.intent.x, "frame {i} x");
    }
    // The motion actually fired somewhere (the parity above is vacuous otherwise).
    assert!(hub_intents.iter().any(|it| it.intent.motion == Some("236")));
}

#[test]
fn hub_is_usable_as_dyn_input_source() {
    // The trait object path match/game code will use.
    fn drive(src: &mut dyn InputSource) -> (RawPad, bool) {
        (src.cur(1), src.pressed(1, "A"))
    }
    let mut h = hub();
    h.on_key_code(KeyCode::KeyJ, true, false);
    let (pad, pressed_a) = drive(&mut h);
    // No poll yet → blank snapshots; the point is the wiring compiles+runs.
    assert!(!pad.a && !pad.b && !pad.up);
    // JS parity: depth is always a number (0 when centered), never absent —
    // the keyboard path computes Number(near) - Number(away) exactly like js.
    assert_eq!(pad.depth, Some(0.0));
    assert!(!pressed_a);
}
