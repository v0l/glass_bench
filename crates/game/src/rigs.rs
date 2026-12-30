use crate::camera::{Goal, Rig, Subject};
use glam::{Mat3, Quat, Vec2, Vec3};
use std::f32::consts::FRAC_PI_2;

const FOV_Y: f32 = 1.0;

fn aim(yaw: f32, pitch: f32) -> Quat {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch)
}

fn boom(pivot: Vec3, orientation: Quat, distance: f32, fov_y: f32) -> Goal {
    Goal {
        pivot,
        orientation,
        arm: Vec3::Z * distance,
        focus: 0.0,
        fov_y,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub offset: Vec3,
    pub fov_y: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        Orbit {
            yaw: 0.0,
            pitch: 0.4,
            distance: 6.0,
            offset: Vec3::ZERO,
            fov_y: FOV_Y,
        }
    }
}

impl Rig for Orbit {
    fn goal(&self, subject: &Subject) -> Goal {
        boom(
            subject.position + self.offset,
            aim(self.yaw, self.pitch),
            self.distance,
            self.fov_y,
        )
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Follow {
    pub eye: Vec3,
    pub look: Vec3,
    pub fov_y: f32,
}

impl Default for Follow {
    fn default() -> Self {
        Follow {
            eye: Vec3::new(0.0, 2.5, 6.0),
            look: Vec3::new(0.0, 1.0, 0.0),
            fov_y: FOV_Y,
        }
    }
}

impl Rig for Follow {
    fn goal(&self, subject: &Subject) -> Goal {
        let heading = subject.heading();
        let back = self.eye - self.look;
        let right = Vec3::Y.cross(back).try_normalize().unwrap_or(Vec3::X);
        let back_unit = back.try_normalize().unwrap_or(Vec3::Z);
        let up = back_unit.cross(right);
        let local = Quat::from_mat3(&Mat3::from_cols(right, up, back_unit));
        boom(
            subject.position + heading * self.look,
            heading * local,
            back.length(),
            self.fov_y,
        )
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FirstPerson {
    pub eye_height: f32,
    pub fov_y: f32,
}

impl Default for FirstPerson {
    fn default() -> Self {
        FirstPerson {
            eye_height: 1.6,
            fov_y: 1.2,
        }
    }
}

impl Rig for FirstPerson {
    fn goal(&self, subject: &Subject) -> Goal {
        Goal {
            pivot: subject.position + subject.rotation * Vec3::Y * self.eye_height,
            orientation: subject.rotation,
            arm: Vec3::ZERO,
            focus: 1.0,
            fov_y: self.fov_y,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ThirdPerson {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub height: f32,
    pub shoulder: Vec2,
    pub fov_y: f32,
}

impl Default for ThirdPerson {
    fn default() -> Self {
        ThirdPerson {
            yaw: 0.0,
            pitch: 0.25,
            distance: 4.0,
            height: 1.5,
            shoulder: Vec2::new(0.6, 0.2),
            fov_y: FOV_Y,
        }
    }
}

impl Rig for ThirdPerson {
    fn goal(&self, subject: &Subject) -> Goal {
        Goal {
            pivot: subject.position + Vec3::Y * self.height,
            orientation: aim(self.yaw, self.pitch),
            arm: self.shoulder.extend(self.distance),
            focus: 0.0,
            fov_y: self.fov_y,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Side {
    pub yaw: f32,
    pub distance: f32,
    pub offset: Vec3,
    pub height: Option<f32>,
    pub fov_y: f32,
}

impl Default for Side {
    fn default() -> Self {
        Side {
            yaw: 0.0,
            distance: 10.0,
            offset: Vec3::new(0.0, 1.0, 0.0),
            height: None,
            fov_y: 0.7,
        }
    }
}

impl Rig for Side {
    fn goal(&self, subject: &Subject) -> Goal {
        let mut pivot = subject.position + self.offset;
        if let Some(height) = self.height {
            pivot.y = height;
        }
        boom(pivot, aim(self.yaw, 0.0), self.distance, self.fov_y)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TopDown {
    pub yaw: f32,
    pub tilt: f32,
    pub distance: f32,
    pub turn_with_subject: bool,
    pub fov_y: f32,
}

impl Default for TopDown {
    fn default() -> Self {
        TopDown {
            yaw: 0.0,
            tilt: 0.0,
            distance: 12.0,
            turn_with_subject: false,
            fov_y: 0.8,
        }
    }
}

impl Rig for TopDown {
    fn goal(&self, subject: &Subject) -> Goal {
        let heading = if self.turn_with_subject {
            subject.heading()
        } else {
            Quat::IDENTITY
        };
        boom(
            subject.position,
            heading * aim(self.yaw, FRAC_PI_2 - self.tilt),
            self.distance,
            self.fov_y,
        )
    }
}
