//! U1-P2 data-parity gate: the generated `data.rs` must equal js/roster.js,
//! js/fighter.js, js/evasion.js and js/body-scale.js value-for-value.
//!
//! Regenerate the data after any JS change: `node rust/tools/gen_roster.mjs`.
//! Floats are compared with `==` because both sides are the *same* Rust-parsed
//! literal (the generator emits JS `Number.toString()`, the shortest round-trip
//! form; `str::parse::<f64>()` is correctly rounded — ADR-007 / the parity skill).
//! The ultimate oracle is `rust-anything app replay` of the 13-case baseline (U1 gate);
//! these tests catch structural/mapping regressions early.

use rokugan_sim::data::*;

#[test]
fn weapons_match_js() {
    let yari = weapon("yari");
    assert_eq!(yari.len, 2.1);
    assert_eq!(yari.reach, 1.95);
    assert_eq!(yari.grip, 0.55);
    assert!(yari.two_hand);
    assert_eq!(yari.speed, 1.0);
    assert_eq!(yari.power, 0.95);
    assert!(!yari.sheath);
    assert_eq!(yari.hand, None);

    let yumi = weapon("yumi");
    assert_eq!(yumi.len, 2.0);
    assert_eq!(yumi.reach, 1.25);
    assert!(yumi.two_hand);
    assert_eq!(yumi.hand, Some("L")); // only weapon with a hand

    let fists = weapon("fists");
    assert_eq!(fists.len, 0.0);
    assert_eq!(fists.reach, 0.95);
    assert_eq!(fists.speed, -1.0);
    assert!(!fists.two_hand);
    assert_eq!(fists.power, 0.9);

    let katana = weapon("katana");
    assert!(katana.sheath);
    assert_eq!(katana.speed, 0.0);
    assert_eq!(WEAPONS.len(), 9);
}

#[test]
fn normals_match_js() {
    let light = normal("light");
    assert_eq!(light.frames, ["light", "light"]);
    assert_eq!(light.startup, 5.0);
    assert_eq!(light.active, 3.0);
    assert_eq!(light.recovery, 10.0);
    assert_eq!(light.dmg, 45.0);
    assert_eq!(light.reach, None);
    assert_eq!(light.reach_mul, Some(0.85));
    assert_eq!(light.y, [0.9, 1.7]);
    assert_eq!(light.guard, "mid");
    assert_eq!(light.hs, Some(14.0));
    assert_eq!(light.bs, Some(9.0));
    assert_eq!(light.push, Some(0.5));
    assert_eq!(light.stop, 5.0);
    assert!(!light.kick && !light.heavy && !light.crouch && !light.knock && !light.air);
    assert_eq!(light.depth_arc, None);

    // throw: the one normal with no hs/bs/push (sim defaults `?? 16/12/0.8`)
    let throw = normal("throw");
    assert_eq!(throw.frames, ["grab_w", "grab_s"]);
    assert_eq!(throw.startup, 5.0);
    assert_eq!(throw.active, 2.0);
    assert_eq!(throw.recovery, 26.0);
    assert_eq!(throw.dmg, 110.0);
    assert_eq!(throw.reach, Some(0.95));
    assert_eq!(throw.guard, "throw");
    assert_eq!(throw.hs, None);
    assert_eq!(throw.bs, None);
    assert_eq!(throw.push, None);
    assert_eq!(throw.stop, 8.0);
    assert!(throw.knock);

    // trackingStrike: absolute reach + depthArc + heavy
    let ts = normal("trackingStrike");
    assert_eq!(ts.reach, Some(1.04));
    assert_eq!(ts.reach_mul, None);
    assert_eq!(ts.depth_arc, Some(1.1));
    assert!(ts.heavy);
    assert_eq!(ts.dmg, 78.0);

    assert_eq!(NORMALS.len(), 16);
    // every normal except throw carries hs/bs/push
    for (name, n) in NORMALS.iter() {
        if *name == "throw" {
            assert_eq!((n.hs, n.bs, n.push), (None, None, None));
        } else {
            assert!(n.hs.is_some() && n.bs.is_some() && n.push.is_some(), "{name} missing hs/bs/push");
        }
    }
}

#[test]
fn evade_match_js() {
    let d = evade("dodge").unwrap();
    assert_eq!(d.frames, 18.0);
    assert_eq!(d.invuln_start, 1.0);
    assert_eq!(d.invuln_end, 7.0);
    assert_eq!(d.travel_frames, 10.0);
    assert_eq!(d.distance, 0.78);

    let r = evade("roll").unwrap();
    assert_eq!(r.frames, 28.0);
    assert_eq!(r.invuln_start, 3.0);
    assert_eq!(r.invuln_end, 11.0);
    assert_eq!(r.travel_frames, 17.0);
    assert_eq!(r.distance, 1.45);

    assert!(evade("idle").is_none());
    assert!(evade("attack").is_none());
}

#[test]
fn roster_natsuko_full() {
    let n = fighter_def("natsuko");
    assert_eq!(n.id, "natsuko");
    assert_eq!(n.name, "Hiruma Natsuko");
    assert_eq!(n.weapon, "yari");
    assert_eq!(n.stats.hp, 1000.0);
    assert_eq!(n.stats.walk, 2.6);
    assert_eq!(n.stats.power, 1.0);
    assert_eq!(n.stats.defense, 1.0);
    assert_eq!(n.specials.len(), 4);

    // spearthrow — projectile with returnWeapon
    let spear = &n.specials[0];
    assert_eq!(spear.id, "spearthrow");
    assert_eq!(spear.mv_type, "projectile");
    assert_eq!(spear.input, Some("236"));
    assert_eq!(spear.btn, Some("S"));
    assert_eq!(spear.startup, 14.0);
    assert_eq!(spear.recovery, 22.0);
    assert_eq!(spear.return_weapon, Some(true));
    let proj = spear.proj.unwrap();
    assert_eq!(proj.kind, "spear");
    assert_eq!(proj.speed, [11.0, 14.0, 17.0]);
    assert_eq!(proj.dmg, 95.0);
    assert_eq!(proj.hits, Some(1.0));
    assert_eq!(proj.life, 1.2);
    assert_eq!(proj.size, 0.35);
    assert_eq!(proj.color, 0xc0c8d0);
    assert!(!proj.ground && !proj.low && !proj.arc);

    // razor — counter with window + counterAnim
    let razor = &n.specials[1];
    assert_eq!(razor.id, "razor");
    assert_eq!(razor.mv_type, "counter");
    assert_eq!(razor.window, Some(26.0));
    assert_eq!(razor.counter_anim, Some("spin"));
    assert_eq!(razor.dmg, Some(110.0));

    // super veil — no input/btn, scalar dist normalized to [v,v,v]
    let sup = &n.super_move;
    assert_eq!(sup.id, "veil");
    assert_eq!(sup.mv_type, "rush");
    assert_eq!(sup.input, None);
    assert_eq!(sup.btn, None);
    assert_eq!(sup.dist, Some([4.5, 4.5, 4.5]));
    assert_eq!(sup.dmg, Some(330.0));
    assert_eq!(sup.hits, Some(6.0));
    assert_eq!(sup.invuln, Some(14.0));

    assert_eq!(n.quotes.len(), 3);
    assert_eq!(n.quotes[0], "The Wall stands. So do I.");
}

#[test]
fn mitsue_effects_and_shuriken() {
    let m = fighter_def("mitsue");
    let by = |id: &str| m.specials.iter().find(|s| s.id == id).expect(id);

    let poison = by("poisonededge");
    assert_eq!(poison.mv_type, "rush");
    assert_eq!(poison.dist, Some([2.0, 2.8, 3.6]));
    assert_eq!(poison.effect.unwrap().poison, Some(5.0));

    let met = by("metsubishi");
    let mp = met.proj.unwrap();
    assert_eq!(mp.kind, "powder");
    assert_eq!(mp.effect.unwrap().blind, Some(3.5));

    let shu = by("shuriken");
    let sp = shu.proj.unwrap();
    assert_eq!(sp.count, Some(3.0));
    assert_eq!(sp.spread, Some(0.32));

    let vanish = by("vanish");
    assert_eq!(vanish.mv_type, "teleport");
    assert_eq!(vanish.to, Some("behind"));
}

#[test]
fn katsuo_pillar_and_bloodink() {
    let k = fighter_def("katsuo");
    let by = |id: &str| k.specials.iter().find(|s| s.id == id).expect(id);

    let taint = by("taint");
    assert_eq!(taint.mv_type, "pillar");
    assert_eq!(taint.delay, Some(26.0));
    assert_eq!(taint.kind, Some("taint")); // top-level kind (pillar only)
    assert_eq!(taint.self_dmg, Some(0.03));
    assert_eq!(taint.dmg, Some(95.0));

    let blood = by("bloodink");
    assert_eq!(blood.self_dmg, Some(0.03)); // top-level selfDmg on a projectile
    assert_eq!(blood.proj.unwrap().effect.unwrap().poison, Some(3.0));

    let drain = by("drainblood");
    assert_eq!(drain.mv_type, "grab");
    assert_eq!(drain.drain, Some(0.6));
    assert_eq!(drain.range, Some(1.1));
}

#[test]
fn yosai_breath_super_dragon() {
    let y = fighter_def("yosai");
    let sup = &y.super_move;
    assert_eq!(sup.id, "tattoodragon");
    assert_eq!(sup.mv_type, "breath");
    assert_eq!(sup.dragon, Some(true));
    assert_eq!(sup.range, Some(6.5));
    assert_eq!(sup.hits, Some(10.0));
    assert_eq!(sup.active, Some(50.0));

    let breath = y.specials.iter().find(|s| s.id == "dragonbreath").unwrap();
    assert_eq!(breath.mv_type, "breath");
    assert_eq!(breath.self_dmg, Some(25.0));
    assert_eq!(breath.range, Some(2.8));
}

#[test]
fn rensei_iaistrike_and_focus() {
    let r = fighter_def("rensei");
    let by = |id: &str| r.specials.iter().find(|s| s.id == id).expect(id);

    let ia = by("iaistrike");
    assert_eq!(ia.mv_type, "rush");
    assert_eq!(ia.dist, Some([2.4, 3.2, 4.0]));
    assert_eq!(ia.uses_focus, Some(true));
    assert_eq!(ia.through, Some(true));

    let focus = by("focus");
    assert_eq!(focus.mv_type, "buff");
    let b = focus.buff.unwrap();
    assert_eq!(b.kind, "focus");
    assert_eq!(b.dur, 12.0);
    assert_eq!(b.stacks, Some(3.0));
    assert_eq!(b.mag, None);
}

#[test]
fn haruki_voidbolt_super_speed_normalized() {
    let h = fighter_def("haruki");
    let sup = &h.super_move;
    assert_eq!(sup.id, "voidbolt");
    assert_eq!(sup.mv_type, "projectile");
    let proj = sup.proj.unwrap();
    assert_eq!(proj.kind, "void");
    assert_eq!(proj.speed, [12.0, 12.0, 12.0]); // scalar 12 -> [v,v,v]
    assert_eq!(proj.hits, Some(5.0));
    assert_eq!(proj.dmg, 330.0);

    // innerpeace heal amount
    let heal = h.specials.iter().find(|s| s.id == "innerpeace").unwrap();
    assert_eq!(heal.mv_type, "heal");
    assert_eq!(heal.amount, Some(0.08));
}

#[test]
fn tamotsu_debuff_and_coin_effect() {
    let t = fighter_def("tamotsu");
    let by = |id: &str| t.specials.iter().find(|s| s.id == id).expect(id);

    let peace = by("wordspeace");
    assert_eq!(peace.mv_type, "shout");
    assert_eq!(peace.debuff.unwrap().atkdown, Some(6.0));
    assert_eq!(peace.text, Some("PEACE"));
    assert_eq!(peace.range, Some(3.0));

    let coin = by("bartercoin");
    let cp = coin.proj.unwrap();
    assert!(cp.arc);
    let ceff = cp.effect.unwrap();
    assert_eq!(ceff.stun, Some(45.0));
    assert_eq!(ceff.text, Some("BRIBED"));

    // kirin song super: heal + notes projectile
    let sup = &t.super_move;
    assert_eq!(sup.mv_type, "song");
    assert_eq!(sup.heal, Some(0.15));
    assert_eq!(sup.proj.unwrap().kind, "notes");
}

#[test]
fn chihaya_thrownet_pull() {
    let c = fighter_def("chihaya");
    let net = c.specials.iter().find(|s| s.id == "thrownet").unwrap();
    let eff = net.proj.unwrap().effect.unwrap();
    assert_eq!(eff.pull, Some(true));
    assert_eq!(eff.stun, Some(30.0));

    let charm = c.specials.iter().find(|s| s.id == "piratecharm").unwrap();
    let b = charm.buff.unwrap();
    assert_eq!(b.kind, "evade");
    assert_eq!(b.mag, Some(0.45));
}

#[test]
fn standing_height_and_combat_scale() {
    assert_eq!(standing_height("yosai"), 1.9558);
    assert_eq!(standing_height("natsuko"), 1.9050);
    assert_eq!(standing_height("sachiko"), 1.8542);
    assert_eq!(standing_height("tamotsu"), 1.8288);
    assert_eq!(standing_height("rensei"), 1.7272);
    assert_eq!(standing_height("sayo"), 1.6256);
    assert_eq!(standing_height("chihaya"), 1.7018);
    assert_eq!(standing_height("does_not_exist"), 1.78); // default

    assert_eq!(combat_scale("yosai"), 1.9558 / 1.78);
    assert_eq!(combat_scale("natsuko"), 1.9050 / 1.78);
    assert_eq!(combat_scale("sayo"), 1.6256 / 1.78);
    assert_eq!(combat_scale("nobody"), 1.78 / 1.78);
    assert_eq!(STANDING_HEIGHT.len(), 15);
}

#[test]
fn constants_match_js() {
    assert_eq!(GRAV, -30.0 / 3600.0);
    assert_eq!(STAGE_HALF, 6.2);
    assert_eq!(STAGE_DEPTH, 1.65);
    assert_eq!(MELEE_DEPTH, 0.50);
    assert_eq!(TAUNT_TICKS, 60.0);
    assert_eq!(GRASP_HOLD_TICKS, 45.0);
    assert_eq!(GRASP_BREAK_TICKS, 10.0);
    assert_eq!(DEFAULT_STANDING_HEIGHT, 1.78);
}

#[test]
fn roster_invariants() {
    assert_eq!(ROSTER.len(), 15);
    for f in ROSTER.iter() {
        assert_eq!(f.specials.len(), 4, "{} specials", f.id);
        assert_eq!(f.quotes.len(), 3, "{} quotes", f.id);
        // every super: present, named, and WITHOUT input/btn (C+D triggered)
        assert!(!f.super_move.id.is_empty(), "{} super id", f.id);
        assert!(!f.super_move.name.is_empty(), "{} super name", f.id);
        assert_eq!(f.super_move.input, None, "{} super input", f.id);
        assert_eq!(f.super_move.btn, None, "{} super btn", f.id);
        // every special: has input + btn
        for s in f.specials.iter() {
            assert!(s.input.is_some(), "{} {} input", f.id, s.id);
            assert!(s.btn.is_some(), "{} {} btn", f.id, s.id);
            assert!(!s.mv_type.is_empty(), "{} {} type", f.id, s.id);
        }
    }
}