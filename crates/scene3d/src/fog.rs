use super::post::scene_colour;
use super::{V3, rgb};
use glasswork_core::geom::Color;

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
}

impl Fog {
    pub(super) fn packed(fog: Option<Fog>) -> Packed {
        let sane = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
        let Some(fog) = fog.filter(|fog| sane(fog.density) > 0.0) else {
            return Packed::default();
        };
        let colour: V3 = scene_colour(rgb(fog.colour));
        Packed {
            colour: [colour[0], colour[1], colour[2], 0.0],
            shape: [sane(fog.density), sane(fog.start), sane(fog.falloff), 0.0],
        }
    }
}

impl Packed {
    pub(super) fn thick(&self) -> bool {
        self.shape[0] > 0.0
    }
}
