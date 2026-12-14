//! Read-only adapter from the live combat clock and named hit events to brush packets.
use super::*;
use rokugan_render::dragon::{DragonArt, DragonBreath};
use rokugan_sim::fighter::State;

#[derive(Clone, Copy)]
struct Impact {
    round: f64,
    serial: u64,
    mf: u16,
    at: Vec3,
    lethal: bool,
}
#[derive(Default)]
pub(super) struct DragonGraphics {
    pub(super) enabled: bool,
    impact: [Option<Impact>; 2],
}
impl DragonGraphics {
    pub(super) fn reset_contacts(&mut self) {
        self.impact = [None; 2];
    }
    pub(super) fn from_env() -> Self {
        Self {
            enabled: std::env::var("ROKUGAN_DRAGON_VFX").as_deref() == Ok("1"),
            ..Self::default()
        }
    }
    pub(super) fn step<H: MatchHooks>(
        &mut self,
        m: &mut Match,
        floor: Option<&LaneSupport>,
        observed: &mut ObserveHooks<'_, H>,
        step: impl FnOnce(&mut Match, &mut ObserveHooks<'_, H>),
    ) {
        if !self.enabled || m.phase != "fight" {
            step(m, observed);
            return;
        }
        // A lethal hit returns before the named Hit event. Keep the slot's pre-step
        // ledger: a timeout, an interrupted cast or an old hit is not a new contact.
        let before = [0, 1].map(|i| {
            let f = &m.f[i];
            let mv = f.move_.as_ref()?;
            DragonArt::for_move(mv.name)?;
            // A lingering projectile/pillar can write the very same fighter ledger.
            // Never attribute an ambiguous unnamed finish to the current breath.
            let ambiguous = m
                .projectiles
                .iter()
                .any(|p| p.owner == i && p.cd <= 1. && p.super_move == mv.super_move)
                || (!mv.super_move && m.pillars.iter().any(|p| p.owner == i && p.t == 1.));
            Some((f.move_serial, f.hit_count, ambiguous))
        });
        observed.dragon_hits = Some(Vec::new());
        step(m, observed);
        for (i, prior) in before.into_iter().enumerate() {
            let Some((serial, count, ambiguous)) = prior else {
                continue;
            };
            let f = &m.f[i];
            let Some(mv) = &f.move_ else { continue };
            let Some(art) = DragonArt::for_move(mv.name) else {
                continue;
            };
            if f.move_serial != serial
                || f.state != State::Attack
                || f.hit_count <= count
                || f.last_hit_f != f.mf
                || f.mf <= mv.startup
                || f.mf > mv.startup + mv.active
            {
                continue;
            }
            let d = &m.f[1 - i];
            let lethal = m.phase == "ko"
                && m.ko_winner == Some(i)
                && m.ko_loser == Some(1 - i)
                && d.hp == 0.
                && m.super_finish == mv.super_move
                && !ambiguous;
            let named = observed
                .dragon_hits
                .iter()
                .flatten()
                .any(|(id, a)| id == f.def.id && *a == art);
            if !named && !lethal {
                continue;
            }
            let (x, z) = (d.x as f32, d.z as f32);
            self.impact[i] = Some(Impact {
                round: m.round,
                serial,
                mf: f.mf as u16,
                lethal,
                at: Vec3::new(
                    x - f.facing as f32 * 0.12,
                    d.y as f32
                        + 1.25 * d.scale() as f32
                        + floor.and_then(|g| g.at(x, z)).unwrap_or(0.),
                    z + 0.1,
                ),
            });
        }
    }
}
impl MatchRuntime {
    pub(super) fn dragon_frames(
        &self,
        bodies: &[FighterInstance<'_>],
    ) -> [Option<DragonBreath>; 2] {
        if !self.dragon_fx.enabled {
            return [None; 2];
        }
        std::array::from_fn(|i| {
            let f = &self.m.f[i];
            let mv = f.move_.as_ref()?;
            if f.state != State::Attack {
                return None;
            }
            let mf = f.mf as u16;
            let stamp = self.dragon_fx.impact[i]
                .filter(|s| s.round == self.m.round && s.serial == f.move_serial && mf >= s.mf);
            if self.m.phase != "fight" && !(self.m.phase == "ko" && stamp.is_some_and(|s| s.lethal))
            {
                return None;
            }
            let breath = mv.breath?;
            let art = DragonArt::for_move(mv.name)?;
            let face = f.facing as f32;
            let x = f.x as f32;
            let z = f.z as f32;
            // Look up the actual seated draw, not a second full-body seating pass.
            // True Form can borrow Yosai's normal breath with its own taller body.
            let rig = if i == 1 && self.show_true_form {
                self.true_form
                    .as_ref()
                    .and_then(|b| Some((b.handle?, &b.asset.rig, b.skinning.as_slice())))
            } else {
                self.assets[i].as_ref().and_then(|a| {
                    let (_, base) = self.actor_pose(i, a)?;
                    let palette = if a.ponytail_rig().is_some() {
                        self.ponytails[i].draw_palette(base)
                    } else {
                        base
                    };
                    Some((self.rid[i]?, &a.rig, palette))
                })
            };
            let head = rig.and_then(|(id, rig, palette)| {
                let j = rig.bone_index("Head")?;
                // Cached outfits share the mesh handle. The submitted palette belongs
                // to exactly one slot even when both fighters occupy the same position.
                let draw = bodies
                    .iter()
                    .find(|b| b.fighter == id && std::ptr::eq(b.palette, palette))?;
                Some(
                    (draw.transform * *draw.palette.get(j)? * rig.bones[j].inverse_bind.inverse())
                        .w_axis
                        .truncate(),
                )
            });
            let mouth = head
                .map(|p| p + Vec3::new(0.12 * face, 0.035, 0.035))
                .unwrap_or_else(|| {
                    let floor = self.floor.as_ref().and_then(|g| g.at(x, z)).unwrap_or(0.);
                    Vec3::new(
                        x + face * 0.35,
                        f.y as f32 + floor + 1.45 * f.scale() as f32,
                        z + 0.3,
                    )
                });
            let impact = stamp
                .filter(|hit| mf - hit.mf < 6)
                .map(|h| (h.at, mf - h.mf));
            Some(DragonBreath {
                art,
                mouth,
                facing: face,
                reach: (breath.range as f32 - (mouth.x - x) * face).max(0.1),
                frame: mf,
                startup: mv.startup as u16,
                active: mv.active as u16,
                recovery: mv.recovery as u16,
                impact,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::{Counts, HudState, TickHooks};
    use rokugan_sim::{data::fighter_def, fighter::NoopHooks};
    fn bare(slot: usize, hooks: &mut impl MatchHooks) -> MatchRuntime {
        let missing = Path::new("__no_assets_dragon_vfx_test__");
        let mut rt = MatchRuntime::start(
            StartParams {
                root: missing,
                motion_root: missing,
                fighters: if slot == 0 {
                    ["yosai".into(), "gendo".into()]
                } else {
                    ["gendo".into(), "yosai".into()]
                },
                arena: None,
                stage_mode: StageMode::default(),
                seed: 83,
                difficulty: 0.,
                cpu: [false; 2],
                training: Training::Off,
                renderer: None,
                aspect: 16. / 9.,
            },
            hooks,
        )
        .unwrap();
        rt.m.phase = "fight";
        rt
    }
    #[test]
    fn dragon_vfx_mirror_reads_each_slots_submitted_head_at_identical_x() {
        let (mut hud, mut counts) = (HudState::default(), Counts::default());
        let mut h = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        let mut rt = bare(0, &mut h);
        let yosai = fighter_def("yosai");
        rt.m.f[1].def = yosai;
        let asset = FighterAsset::load_id(&crate::app_root().unwrap(), "yosai").unwrap();
        let joint = asset.rig.bone_index("Head").unwrap();
        let bind = asset.rig.bones[joint].inverse_bind.inverse();
        rt.assets = [Some(asset.clone()), Some(asset)];
        rt.rid = [Some(FighterId(0)); 2]; // same cached outfit
        rt.dragon_fx.enabled = true;
        for face in [-1., 1.] {
            for (i, f) in rt.m.f.iter_mut().enumerate() {
                f.to_neutral();
                f.x = 0.;
                f.z = if i == 0 { -1. } else { 1. };
                f.facing = if i == 0 { face } else { -face };
                let sp = if i == 0 {
                    &yosai.specials[0]
                } else {
                    &yosai.super_move
                };
                f.start_special(sp, 1., i == 1, &mut NoopHooks);
            }
            rt.update_anim();
            let draws = rt.instances();
            assert_eq!(draws.len(), 2);
            assert_eq!(draws[0].transform.w_axis.x, draws[1].transform.w_axis.x);
            for (i, packet) in rt.dragon_frames(&draws).into_iter().enumerate() {
                let draw = &draws[i];
                let head = (draw.transform * draw.palette[joint] * bind)
                    .w_axis
                    .truncate();
                let expected = head + Vec3::new(rt.m.f[i].facing as f32 * 0.12, 0.035, 0.035);
                assert!(
                    packet.unwrap().mouth.abs_diff_eq(expected, 1e-5),
                    "slot {i}, facing {face}"
                );
            }
            // Omitting a slot must use its fallback, not the other copy of its outfit.
            for i in 0..2 {
                let other = std::slice::from_ref(&draws[1 - i]);
                assert_eq!(rt.dragon_frames(other)[i], rt.dragon_frames(&[])[i]);
            }
        }
    }

    #[test]
    fn dragon_vfx_first_active_ko_keeps_release_and_ages_one_impact_on_move_clock() {
        let (mut hud, mut counts) = (HudState::default(), Counts::default());
        let mut h = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        let yosai = fighter_def("yosai");
        for (sp, is_super) in [(&yosai.specials[0], false), (&yosai.super_move, true)] {
            for slot in 0..2 {
                for face in [-1., 1.] {
                    let mut rt = bare(slot, &mut h);
                    rt.dragon_fx.enabled = true;
                    for (i, f) in rt.m.f.iter_mut().enumerate() {
                        f.to_neutral();
                        f.facing = if i == slot { face } else { -face };
                        f.x = -f.facing * 0.625;
                    }
                    rt.m.f[1 - slot].hp = 1.;
                    rt.m.f[slot].start_special(sp, 1., is_super, &mut NoopHooks);
                    for _ in 0..100 {
                        rt.tick(&mut NullInput, &mut h);
                        if rt.m.phase == "ko" {
                            break;
                        }
                    }
                    let first = sp.startup as u16 + 1;
                    assert_eq!(
                        (rt.m.ko_winner, rt.m.f[slot].mf as u16),
                        (Some(slot), first)
                    );
                    let release =
                        rt.dragon_frames(&[])[slot].expect("first-active KO lost the release");
                    let target = &rt.m.f[1 - slot];
                    let at = Vec3::new(
                        target.x as f32 - face as f32 * 0.12,
                        target.y as f32 + 1.25 * target.scale() as f32,
                        target.z as f32 + 0.1,
                    );
                    assert_eq!(release.impact, Some((at, 0)));
                    let mut held = false;
                    let mut expired = false;
                    for _ in 0..180 {
                        rt.tick(&mut NullInput, &mut h);
                        let age = rt.m.f[slot].mf as u16 - first;
                        if age == 0 {
                            held = true;
                        }
                        if age >= 6 {
                            assert!(rt.dragon_frames(&[])[slot].is_none_or(|p| p.impact.is_none()));
                            expired = true;
                            break;
                        }
                        let packet = rt.dragon_frames(&[])[slot].unwrap();
                        assert_eq!(
                            (packet.frame, packet.impact),
                            (first + age, Some((at, age)))
                        );
                        assert!(rt.dragon_frames(&[])[1 - slot].is_none());
                    }
                    assert!(held && expired);
                }
            }
        }
    }

    #[test]
    fn dragon_vfx_unrelated_first_active_ko_must_not_release() {
        let (mut hud, mut counts) = (HudState::default(), Counts::default());
        let mut h = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        let yosai = fighter_def("yosai");
        let taint = fighter_def("katsuo")
            .specials
            .iter()
            .find(|s| s.id == "taint")
            .unwrap();
        for (sp, is_super) in [(&yosai.specials[0], false), (&yosai.super_move, true)] {
            for slot in 0..2 {
                let mut rt = bare(slot, &mut h);
                rt.dragon_fx.enabled = true;
                for (i, f) in rt.m.f.iter_mut().enumerate() {
                    f.to_neutral();
                    f.facing = if i == 0 { 1. } else { -1. };
                    f.x = -f.facing * 5.; // the breath whiffs; the old pillar lands
                }
                rt.m.f[1 - slot].hp = 1.;
                rt.m.f[slot].start_special(sp, 1., is_super, &mut NoopHooks);
                rt.m.f[slot].mf = sp.startup;
                rt.m.spawn_pillar(slot, taint);
                rt.m.pillars[0].t = 1.;
                rt.tick(&mut NullInput, &mut h);
                assert_eq!(rt.m.ko_winner, Some(slot));
                assert_eq!(rt.m.f[slot].last_hit_f, sp.startup + 1.);
                assert_eq!(rt.dragon_frames(&[]), [None; 2]);
            }
        }
    }

    #[test]
    fn dragon_vfx_borrowed_breath_uses_boss_slot_not_donor_identity() {
        use rokugan_sim::iuchiban::{Cast, TRUE_FORM};
        let (mut hud, mut counts) = (HudState::default(), Counts::default());
        let mut h = TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
        for face in [-1., 1.] {
            let mut rt = bare(0, &mut h);
            rt.m.f[1].def = &TRUE_FORM;
            for (i, f) in rt.m.f.iter_mut().enumerate() {
                f.to_neutral();
                f.x = if i == 1 { -face * 2.2 } else { face * 2.2 };
                f.facing = if i == 1 { face } else { -face };
            }
            rt.dragon_fx.enabled = true;
            let donor = fighter_def("yosai");
            rt.step_sim(&mut h, |m, h| {
                assert!(m.step_with_iuchiban(
                    &mut NullInput,
                    h,
                    Some(Cast::Stolen {
                        source: donor,
                        special: &donor.specials[0]
                    })
                ))
            });
            for mf in 0..62 {
                let [None, Some(p)] = rt.dragon_frames(&[]) else {
                    panic!("stolen breath missing on mf {mf}")
                };
                assert_eq!(
                    (p.frame, p.facing, p.art),
                    (mf, face as f32, DragonArt::Cinder)
                );
                rt.tick(&mut NullInput, &mut h);
            }
            assert_eq!(rt.dragon_frames(&[]), [None; 2]);
        }
    }
    #[test]
    fn dragon_vfx_live_clock_hit_whiff_hold_interrupt_and_default_gate() {
        for (id, super_move) in [("dragonbreath", false), ("tattoodragon", true)] {
            for slot in 0..2 {
                for close in [false, true] {
                    let (mut hud, mut counts) = (HudState::default(), Counts::default());
                    let mut hooks =
                        TickHooks::<kira::DefaultBackend>::new(None, &mut hud, &mut counts, 0);
                    let mut rt = bare(slot, &mut hooks);
                    let gap = if close { 1.25 } else { 9.0 };
                    for (i, f) in rt.m.f.iter_mut().enumerate() {
                        f.to_neutral();
                        f.facing = if i == 0 { 1. } else { -1. };
                        f.x = -f.facing * gap / 2.;
                        f.z = 0.;
                    }
                    let d = fighter_def("yosai");
                    let sp = if super_move {
                        &d.super_move
                    } else {
                        &d.specials[0]
                    };
                    assert_eq!(sp.id, id);
                    rt.m.f[slot].start_special(sp, 1., super_move, &mut NoopHooks);
                    rt.dragon_fx.enabled = false;
                    assert_eq!(rt.scene(Camera::default(), &[], 0.).dragons, [None; 2]);
                    rt.dragon_fx.enabled = true;
                    let mut seen = Vec::new();
                    let mut held = 0;
                    let mut confirmed = 0;
                    for tick in 0..360 {
                        let sample = rt.scene(Camera::default(), &[], 0.).dragons;
                        assert_eq!(sample, rt.scene(Camera::default(), &[], 92.).dragons);
                        assert!(sample[1 - slot].is_none());
                        let Some(p) = sample[slot] else { break };
                        assert_eq!(p.frame, rt.m.f[slot].mf as u16);
                        assert_eq!(p.art, DragonArt::for_move(id).unwrap());
                        assert_eq!(p.facing, if slot == 0 { 1. } else { -1. });
                        if seen.last() != Some(&p.frame) {
                            seen.push(p.frame);
                            confirmed += usize::from(p.impact.is_some_and(|(_, age)| age == 0));
                        }
                        let hold = rt.m.hitstop > 0. || rt.m.freeze > 0.;
                        rt.tick(&mut NullInput, &mut hooks);
                        if hold {
                            assert_eq!(
                                sample,
                                rt.scene(Camera::default(), &[], tick as f32).dragons
                            );
                            held += 1;
                        }
                    }
                    assert_eq!(
                        seen,
                        (0..(sp.startup + sp.active.unwrap() + sp.recovery) as u16)
                            .collect::<Vec<_>>()
                    );
                    assert_eq!(close, confirmed > 0);
                    if close {
                        assert!(held > 0);
                    }
                    assert_eq!(rt.dragon_frames(&[]), [None; 2]);
                    rt.m.f[slot].start_special(sp, 1., super_move, &mut NoopHooks);
                    assert!(rt.dragon_frames(&[])[slot].unwrap().impact.is_none());
                    // A real opposing normal interrupts the caster after its invulnerability
                    // window, before a second release can leave a stale impact stamp.
                    let other = 1 - slot;
                    rt.m.f[slot].mf = sp.startup + sp.active.unwrap() + 1.;
                    rt.m.f[other].to_neutral();
                    rt.m.f[other].start_normal("light", 1., &mut NoopHooks);
                    let normal = rt.m.f[other].move_.clone().unwrap();
                    rt.m.f[other].mf = normal.startup + 1.;
                    rt.m.hit(other, slot, &normal, None, &mut hooks);
                    assert_ne!(rt.m.f[slot].state, State::Attack);
                    assert_eq!(rt.dragon_frames(&[]), [None; 2]);
                }
            }
        }
    }
}
