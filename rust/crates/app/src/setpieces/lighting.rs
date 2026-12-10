use super::RoundIndex;
use glam::Vec3;

/// Blend over the first second of the new round's pause-aware ticks.
pub const LIGHT_BLEND_TICKS: u32 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Daylight {
    Afternoon,
    LateAfternoon,
    Dusk,
}

impl Daylight {
    pub fn for_round(round: RoundIndex) -> Self {
        match round.get() {
            1 => Self::Afternoon,
            2 => Self::LateAfternoon,
            _ => Self::Dusk,
        }
    }

    pub fn lighting(self) -> StageLighting {
        match self {
            Self::Afternoon => StageLighting {
                key_rgb: Vec3::ONE,
                fog_rgb: Vec3::ONE,
                backdrop_rgb: Vec3::ONE,
            },
            Self::LateAfternoon => StageLighting {
                key_rgb: Vec3::new(1.0, 0.96, 0.90),
                fog_rgb: Vec3::new(0.99, 0.96, 0.92),
                backdrop_rgb: Vec3::new(0.99, 0.96, 0.93),
            },
            Self::Dusk => StageLighting {
                key_rgb: Vec3::new(0.94, 0.88, 0.84),
                fog_rgb: Vec3::new(0.92, 0.89, 0.95),
                backdrop_rgb: Vec3::new(0.94, 0.90, 0.95),
            },
        }
    }
}

/// Linear RGB multipliers for the arena's authored key and fog colours and
/// its painted backdrop. No channel brightens the authored value. Phase 1
/// exposes them only; no renderer or environment values are changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageLighting {
    pub key_rgb: Vec3,
    pub fog_rgb: Vec3,
    pub backdrop_rgb: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeOfDay {
    from: StageLighting,
    target: Daylight,
    blend_ticks: u32,
}

impl Default for TimeOfDay {
    fn default() -> Self {
        Self {
            from: Daylight::Afternoon.lighting(),
            target: Daylight::Afternoon,
            blend_ticks: LIGHT_BLEND_TICKS,
        }
    }
}

impl TimeOfDay {
    pub fn target(self) -> Daylight {
        self.target
    }

    pub fn lighting(self) -> StageLighting {
        let to = self.target.lighting();
        if self.blend_ticks == LIGHT_BLEND_TICKS {
            return to;
        }
        let t = self.blend_ticks as f32 / LIGHT_BLEND_TICKS as f32;
        let smooth = t * t * (3.0 - 2.0 * t);
        StageLighting {
            key_rgb: self.from.key_rgb.lerp(to.key_rgb, smooth),
            fog_rgb: self.from.fog_rgb.lerp(to.fog_rgb, smooth),
            backdrop_rgb: self.from.backdrop_rgb.lerp(to.backdrop_rgb, smooth),
        }
    }

    pub(super) fn start_round(&mut self, round: RoundIndex) {
        let target = Daylight::for_round(round);
        if self.target != target {
            self.from = self.lighting();
            self.target = target;
            self.blend_ticks = 0;
        }
    }

    pub(super) fn advance(&mut self) {
        self.blend_ticks = (self.blend_ticks + 1).min(LIGHT_BLEND_TICKS);
    }
}
