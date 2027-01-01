use super::{Up, V3, View, cross, dot, norm, sub};
use glasswork_core::input::Point;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Vantage {
    pub eye: V3,
    pub target: V3,
    pub up: V3,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

impl Vantage {
    pub(crate) fn invalid(&self) -> Option<&'static str> {
        let ahead = sub(self.target, self.eye);
        let valid = dot(ahead, ahead) > 0.0
            && self.fov_y > 0.0
            && self.fov_y < std::f32::consts::PI
            && self.near > 0.0
            && self.far > self.near
            && self.far.is_finite();
        (!valid).then_some(
            "a placement needs distinct eye and target, a field of view between 0 and pi and 0 < near < far",
        )
    }

    pub fn view(&self, size: Point) -> View {
        self.view_in(size, Up::default())
    }

    pub fn view_in(&self, size: Point, world: Up) -> View {
        let ahead = sub(self.target, self.eye);
        let forward = norm(ahead);
        let right = [
            self.up,
            world.axis(),
            world.turned_from_z_up([0.0, 1.0, 0.0]),
        ]
        .into_iter()
        .map(|up| cross(forward, norm(up)))
        .find(|side| dot(*side, *side) > 1.0e-8)
        .map_or([1.0, 0.0, 0.0], norm);
        View {
            dist: dot(ahead, ahead).sqrt(),
            focal: size.y * 0.5 / (self.fov_y * 0.5).tan(),
            eye: self.eye,
            target: self.target,
            right,
            up: cross(right, forward),
            forward,
            fov_y: self.fov_y,
            near: self.near,
            far: self.far,
        }
    }
}
