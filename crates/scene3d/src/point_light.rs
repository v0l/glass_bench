use crate::area::AreaLight;
use crate::{Up, V3, add, cross, dot, norm, rgb, scale, sub, to_linear};
use glasswork_core::Color;
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointLight {
    pub position: V3,
    pub colour: Color,
    pub power: f32,
    pub range: f32,
    pub softness: f32,
    pub spot: Option<Spot>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub target: V3,
    pub inner: f32,
    pub outer: f32,
}

impl PointLight {
    pub fn new(position: V3, colour: Color, power: f32) -> PointLight {
        PointLight {
            position,
            colour,
            power,
            range: 1.0,
            softness: 1.0,
            spot: None,
        }
    }

    pub fn range(mut self, range: f32) -> PointLight {
        self.range = range;
        self
    }

    pub fn softness(mut self, softness: f32) -> PointLight {
        self.softness = softness;
        self
    }

    pub fn spot(mut self, target: V3, inner: f32, outer: f32) -> PointLight {
        let outer = outer.clamp(0.0, FRAC_PI_2);
        let inner = inner.clamp(0.0, outer);
        self.spot = Some(Spot {
            target,
            inner,
            outer,
        });
        self
    }

    pub fn radiance(&self) -> V3 {
        rgb(self.colour).map(|c| to_linear(c) * self.power.max(0.0))
    }

    pub fn shines(&self) -> bool {
        let radiance = self.radiance();
        radiance.iter().all(|v| v.is_finite())
            && radiance.iter().any(|v| *v > 0.0)
            && self.position.iter().all(|v| v.is_finite())
            && self.range.is_finite()
            && self.range > 0.0
            && self.spot.is_none_or(|spot| {
                let aimed = sub(spot.target, self.position);
                spot.outer.is_finite() && spot.inner.is_finite() && dot(aimed, aimed) > 0.0
            })
    }

    pub(super) fn caster(&self, up: Up) -> AreaLight {
        let target = self.spot.map_or_else(
            || {
                add(
                    self.position,
                    scale(norm(cross([0.0, 1.0, 0.0], up.axis())), self.range),
                )
            },
            |spot| spot.target,
        );
        AreaLight {
            position: self.position,
            target,
            size: [self.range, self.range],
            power: self.power,
            colour: self.colour,
        }
    }
}
