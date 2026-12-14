//! Original fixed-tick brushwork for Yosai's two breath specials.
use glam::Vec3;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragonArt {
    Cinder,
    Ink,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragonBreath {
    pub art: DragonArt,
    pub mouth: Vec3,
    pub facing: f32,
    pub reach: f32,
    pub frame: u16,
    pub startup: u16,
    pub active: u16,
    pub recovery: u16,
    /// Confirmed named damage event only. Never an overlap estimate.
    pub impact: Option<(Vec3, u16)>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Brush {
    pub a: Vec3,
    pub b: Vec3,
    pub width: f32,
    pub rgb: u32,
    pub alpha: f32,
}
const PALETTE: [u32; 8] = [
    0x672b30, 0xfa5830, 0xff9e28, 0xffdb73, 0x244b85, 0x41cbb8, 0x9cebf5, 0xfff1bc,
];
impl DragonBreath {
    pub(crate) fn valid_frame(self) -> bool {
        let timing = match self.art {
            DragonArt::Cinder => (12, 30, 20),
            DragonArt::Ink => (20, 50, 26),
        };
        (self.startup, self.active, self.recovery) == timing
            && self.frame < timing.0 + timing.1 + timing.2
    }

    pub(crate) fn paint(self, mut emit: impl FnMut(Brush)) {
        if !self.valid_frame() {
            return;
        }
        let blob: &[u8] = match self.art {
            DragonArt::Cinder => include_bytes!("dragon_cinder.bin"),
            DragonArt::Ink => include_bytes!("dragon_ink.bin"),
        };
        let offset =
            |i: usize| u32::from_le_bytes(blob[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
        let i = usize::from(self.frame);

        for m in blob[offset(i)..offset(i + 1)].chunks_exact(11) {
            let s = |k| f32::from(i16::from_le_bytes([m[k], m[k + 1]])) / 4096.;
            let point = |k| self.mouth + Vec3::new(s(k) * self.reach * self.facing, s(k + 2), 0.);
            emit(Brush {
                a: point(0),
                b: point(4),
                width: f32::from(m[8]) * 0.004,
                rgb: PALETTE[m[9] as usize],
                alpha: f32::from(m[10]) / 255.,
            });
        }
        self.paint_impact(emit);
    }

    // Both body paths validate the same packet before reaching this event-only fan.
    pub(crate) fn paint_impact(self, mut emit: impl FnMut(Brush)) {
        // Punctuate an actual named damage event with a short fan on the opponent's
        // near shoulder. Whiffs, blocks and ambiguous projectile contacts never emit it.
        if let Some((p, age)) = self.impact.filter(|(_, age)| *age < 6) {
            let t = f32::from(age) / 6.;
            for (j, (x, y)) in [
                (0.7, 0.72),
                (0.18, 1.),
                (-0.65, 0.75),
                (-0.97, 0.2),
                (-0.66, -0.74),
                (0.44, -0.84),
            ]
            .into_iter()
            .enumerate()
            {
                let dir = Vec3::new(x * self.facing, y, 0.);
                emit(Brush {
                    a: p + dir * (0.06 + 0.25 * t),
                    b: p + dir * (0.27 + 0.16 * t),
                    width: 0.037 * (1. - 0.57 * t),
                    rgb: if j % 2 == 0 || self.art == DragonArt::Cinder {
                        PALETTE[3]
                    } else {
                        PALETTE[6]
                    },
                    alpha: 0.88 * (1. - t),
                });
            }
        }
    }
}
impl DragonArt {
    pub fn for_move(name: &str) -> Option<Self> {
        match name {
            "dragonbreath" => Some(Self::Cinder),
            "tattoodragon" => Some(Self::Ink),
            _ => None,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn breath(art: DragonArt, frame: u16) -> DragonBreath {
        let (startup, active, recovery, reach) = match art {
            DragonArt::Cinder => (12, 30, 20, 2.45),
            DragonArt::Ink => (20, 50, 26, 6.15),
        };
        DragonBreath {
            art,
            mouth: Vec3::new(0.0, 1.45, 0.3),
            facing: 1.0,
            reach,
            frame,
            startup,
            active,
            recovery,
            impact: None,
        }
    }
    fn marks(c: DragonBreath) -> Vec<Brush> {
        let mut v = vec![];
        c.paint(|b| v.push(b));
        v
    }
    #[test]
    fn dragon_both_facings_every_tick_and_explicit_contact() {
        for art in [DragonArt::Cinder, DragonArt::Ink] {
            let mut c = breath(art, 0);
            for f in 0..c.startup + c.active + c.recovery {
                c.frame = f;
                let a = marks(c);
                assert_eq!(a, marks(c));
                let b = marks(DragonBreath { facing: -1., ..c });
                assert_eq!(a.len(), b.len());
                for (p, q) in a.iter().zip(b) {
                    assert_eq!(p.a * Vec3::new(-1., 1., 1.), q.a);
                    assert_eq!(p.b * Vec3::new(-1., 1., 1.), q.b);
                    assert!(
                        p.width > 0.
                            && p.alpha > 0.
                            && p.alpha < 1.
                            && p.a.is_finite()
                            && p.b.is_finite()
                    );
                }
            }
            assert!(marks(c).is_empty());
            c.frame = c.startup + 1;
            let whiff = marks(c);
            c.impact = Some((Vec3::X, 0));
            let hit = marks(c);
            assert_eq!(&hit[..whiff.len()], whiff);
            assert_eq!(hit.len() - whiff.len(), 6);
            c.impact = Some((Vec3::X, 6));
            assert_eq!(marks(c), whiff);
        }
    }
    #[test]
    fn dragon_release_reaches_the_lane_only_on_first_active_tick() {
        for art in [DragonArt::Cinder, DragonArt::Ink] {
            let mut c = breath(art, 0);
            c.frame = c.startup;
            let load = marks(c);
            assert!(!load.is_empty(), "missing breath buildup");
            let extent = |v: &[Brush]| v.iter().map(|b| b.a.x.max(b.b.x)).fold(0.0, f32::max);
            assert!(extent(&load) < 0.8);
            c.frame += 1;
            assert!(
                extent(&marks(c)) >= c.reach * 0.94,
                "release must read at first active"
            );
        }
    }
}
