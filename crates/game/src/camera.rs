use glam::{Quat, Vec3, Vec4, Vec2};
use std::ops::{Add, Mul, Sub};

const MIN_FOCUS: f32 = 1.0e-3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Subject {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Default for Subject {
    fn default() -> Self {
        Subject {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
        }
    }
}

impl Subject {
    pub fn at(position: Vec3) -> Self {
        Subject {
            position,
            ..Self::default()
        }
    }

    pub fn heading(&self) -> Quat {
        let ahead = self.rotation * Vec3::NEG_Z;
        let flat = if ahead.x.hypot(ahead.z) > 1.0e-4 {
            ahead
        } else {
            self.rotation * Vec3::Y * -ahead.y.signum()
        };
        Quat::from_rotation_y((-flat.x).atan2(-flat.z))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Goal {
    pub pivot: Vec3,
    pub orientation: Quat,
    pub arm: Vec3,
    pub focus: f32,
    pub fov_y: f32,
}

pub trait Rig {
    fn goal(&self, subject: &Subject) -> Goal;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shot {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_y: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Smoothing {
    pub pivot: f32,
    pub turn: f32,
    pub arm: f32,
    pub release: f32,
}

impl Smoothing {
    pub const SNAP: Smoothing = Smoothing {
        pivot: f32::INFINITY,
        turn: f32::INFINITY,
        arm: f32::INFINITY,
        release: f32::INFINITY,
    };
}

impl Default for Smoothing {
    fn default() -> Self {
        Smoothing {
            pivot: 12.0,
            turn: 14.0,
            arm: 8.0,
            release: 4.0,
        }
    }
}

pub fn no_collision(_from: Vec3, _to: Vec3, _radius: f32) -> Option<f32> {
    None
}

#[derive(Clone, Copy)]
struct Damped<T> {
    value: T,
    goal: T,
}

impl<T> Damped<T>
where
    T: Copy + Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T>,
{
    fn at(goal: T) -> Self {
        Damped { value: goal, goal }
    }

    fn step(&mut self, goal: T, rate: f32, dt: f32) -> T {
        if rate == f32::INFINITY {
            self.value = goal;
        } else if rate > 0.0 {
            let lag = (goal - self.goal) * (rate * dt).recip();
            self.value = goal - lag + (self.value - self.goal + lag) * (-rate * dt).exp();
        }
        self.goal = goal;
        self.value
    }
}

#[derive(Clone, Copy)]
struct State {
    pivot: Damped<Vec3>,
    orientation: Damped<Vec4>,
    arm: Damped<Vec3>,
    focus: Damped<f32>,
    fov_y: Damped<f32>,
    pulled: f32,
}

impl State {
    fn at(goal: &Goal) -> Self {
        State {
            pivot: Damped::at(goal.pivot),
            orientation: Damped::at(Vec4::from(goal.orientation)),
            arm: Damped::at(goal.arm),
            focus: Damped::at(goal.focus),
            fov_y: Damped::at(goal.fov_y),
            pulled: 0.0,
        }
    }

    fn follow(&mut self, goal: &Goal, smoothing: &Smoothing, dt: f32) {
        self.pivot.step(goal.pivot, smoothing.pivot, dt);
        let mut turn = Vec4::from(goal.orientation);
        if turn.dot(self.orientation.goal) < 0.0 {
            turn = -turn;
        }
        self.orientation.step(turn, smoothing.turn, dt);
        self.arm.step(goal.arm, smoothing.arm, dt);
        self.focus.step(goal.focus, smoothing.arm, dt);
        self.fov_y.step(goal.fov_y, smoothing.arm, dt);
    }

    fn orientation(&self) -> Quat {
        Quat::from_vec4(self.orientation.value.normalize_or(self.orientation.goal))
    }
}

impl Shot {
    pub fn ray(&self, uv: Vec2, aspect: f32) -> (Vec3, Vec3) {
        let ahead = (self.target - self.eye).normalize_or(Vec3::NEG_Z);
        let right = ahead.cross(self.up).normalize_or(Vec3::X);
        let up = right.cross(ahead);
        let half = (self.fov_y * 0.5).tan();
        let across = (uv.x * 2.0 - 1.0) * half * aspect;
        let rise = (1.0 - uv.y * 2.0) * half;
        (
            self.eye,
            (ahead + right * across + up * rise).normalize(),
        )
    }
}

#[derive(Clone)]
pub struct Camera {
    pub smoothing: Smoothing,
    pub radius: f32,
    state: Option<State>,
}

impl Default for Camera {
    fn default() -> Self {
        Camera::new(Smoothing::default())
    }
}

impl Camera {
    pub fn new(smoothing: Smoothing) -> Self {
        Camera {
            smoothing,
            radius: 0.2,
            state: None,
        }
    }

    pub fn cut(&mut self) {
        self.state = None;
    }

    pub fn step(
        &mut self,
        rig: &(impl Rig + ?Sized),
        subject: &Subject,
        dt: f32,
        mut cast: impl FnMut(Vec3, Vec3, f32) -> Option<f32>,
    ) -> Shot {
        let goal = rig.goal(subject);
        let moving = dt > 0.0 && dt.is_finite();
        let first = self.state.is_none();
        let state = self.state.get_or_insert_with(|| State::at(&goal));
        if moving {
            state.follow(&goal, &self.smoothing, dt);
        }
        let orientation = state.orientation();
        let reach = orientation * state.arm.value;
        let length = reach.length();
        let blocked = if length > MIN_FOCUS {
            cast(state.pivot.value, state.pivot.value + reach, self.radius)
                .map_or(0.0, |free| length - free.clamp(0.0, length))
        } else {
            0.0
        };
        if first || blocked >= state.pulled {
            state.pulled = blocked;
        } else if moving {
            let kept = (-self.smoothing.release.max(0.0) * dt).exp();
            state.pulled = blocked + (state.pulled - blocked) * kept;
        }
        let kept = if length > MIN_FOCUS {
            1.0 - state.pulled.min(length) / length
        } else {
            1.0
        };
        let eye = state.pivot.value + reach * kept;
        let ahead = (state.arm.value.z + state.focus.value).max(MIN_FOCUS);
        Shot {
            eye,
            target: eye + orientation * Vec3::NEG_Z * ahead,
            up: orientation * Vec3::Y,
            fov_y: state.fov_y.value,
        }
    }
}
