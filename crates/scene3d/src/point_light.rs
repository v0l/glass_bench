use crate::area::AreaLight;
use crate::{Up, V3, add, cross, dot, norm, rgb, scale, sub, to_linear};
use glasswork_core::Color;
use std::f32::consts::PI;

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

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Point,
    Spot,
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
        let outer = outer.max(0.0).clamp(0.0, PI);
        let inner = inner.clamp(0.0, outer);
        self.spot = Some(Spot {
            target,
            inner,
            outer,
        });
        self
    }

    pub fn kind(&self) -> Kind {
        self.spot.map_or(Kind::Point, |_| Kind::Spot)
    }

    pub fn axes(&self) -> [V3; 3] {
        self.axes_in(Up::default())
    }

    pub fn axes_in(&self, up: Up) -> [V3; 3] {
        let toward = match self.spot {
            Some(spot) => norm(sub(spot.target, self.position)),
            None => norm(cross([0.0, 1.0, 0.0], up.axis())),
        };
        let helper = if dot(toward, up.axis()).abs() < 0.999 {
            up.axis()
        } else {
            up.turned_from_z_up([0.0, 1.0, 0.0])
        };
        let across = norm(cross(toward, helper));
        [across, cross(across, toward), toward]
    }

    pub fn radiance(&self) -> V3 {
        rgb(self.colour).map(|c| to_linear(c) * self.power.max(0.0))
    }

    pub fn shines(&self) -> bool {
        let radiance = self.radiance();
        radiance.iter().all(|v| v.is_finite())
            && radiance.iter().any(|v| *v > 0.0)
            && self.range.is_finite()
            && self.range > 0.0
            && match self.spot {
                None => true,
                Some(spot) => {
                    spot.outer.is_finite()
                        && spot.inner.is_finite()
                        && dot(
                            sub(spot.target, self.position),
                            sub(spot.target, self.position),
                        ) > 0.0
                }
            }
    }

    pub fn to_area(&self) -> AreaLight {
        let size = [self.range, self.range];
        let target = match self.spot {
            Some(spot) => spot.target,
            None => add(self.position, scale(self.axes()[2], self.range)),
        };
        AreaLight {
            position: self.position,
            target,
            size,
            power: self.power * self.range * self.range,
            colour: self.colour,
        }
    }

    pub fn falloff(&self, at: V3) -> f32 {
        let to = sub(at, self.position);
        let away = dot(to, to);
        let range = self.range.max(0.0);
        if !away.is_finite() || away >= range * range {
            return 0.0;
        }
        let ratio = away.sqrt() / range;
        let softness = self.softness.clamp(0.0, 1.0);
        ((1.0 - ratio).max(0.0)).powf(2.0 - softness)
    }

    pub fn cone(&self, at: V3) -> f32 {
        match self.spot {
            None => 1.0,
            Some(spot) => {
                let to = norm(sub(at, self.position));
                let along = dot(to, norm(sub(spot.target, self.position)));
                if along <= 0.0 {
                    return 0.0;
                }
                let outer = spot.outer.cos();
                let inner = spot.inner.cos();
                if along >= inner {
                    return 1.0;
                }
                if along <= outer {
                    return 0.0;
                }
                let span = inner - outer;
                if span <= 0.0 {
                    return 0.0;
                }
                ((along - outer) / span).clamp(0.0, 1.0)
            }
        }
    }
}
