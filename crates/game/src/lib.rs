pub mod camera;
#[cfg(feature = "physics")]
pub mod physics;
pub mod rigs;

pub use camera::{Camera, Goal, Rig, Shot, Smoothing, Subject, no_collision};
pub use glam;
pub use rigs::{FirstPerson, Follow, Orbit, Side, ThirdPerson, TopDown};
