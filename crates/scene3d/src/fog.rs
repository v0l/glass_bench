use super::post::scene_colour;
use super::{V3, rgb};
use glasswork_core::geom::Color;

const BRIGHTEST_SHOWN: f32 = 0.95;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Fog {
    pub colour: Color,
    pub density: f32,
    pub start: f32,
    pub falloff: f32,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Packed {
    pub colour: [f32; 4],
    pub shape: [f32; 4],
    pub shown: V3,
}

impl Fog {
    pub(super) fn packed(fog: Option<Fog>) -> Packed {
        let sane = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
        let Some(fog) = fog.filter(|fog| sane(fog.density) > 0.0) else {
            return Packed::default();
        };
        let shown = rgb(fog.colour).map(|v| v.min(BRIGHTEST_SHOWN));
        let colour = scene_colour(shown);
        Packed {
            shown,
            colour: [colour[0], colour[1], colour[2], 0.0],
            shape: [sane(fog.density), sane(fog.start), sane(fog.falloff), 0.0],
        }
    }
}

impl Packed {
    pub(super) fn thick(&self) -> bool {
        self.shape[0] > 0.0
    }

    pub(super) fn brightest_unlit(&self, background: V3) -> V3 {
        let peak = |c: V3| c.into_iter().fold(0.0, f32::max);
        if self.thick() && peak(self.shown) > peak(background) {
            self.shown
        } else {
            background
        }
    }
}
