use std::collections::BTreeMap;

use glam::{Quat, Vec3};
pub use rapier3d;
use rapier3d::control::KinematicCharacterController;
pub use rapier3d::math::Pose;
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::{
    Ball, ColliderBuilder, PhysicsWorld, QueryFilter, RigidBodyBuilder, RigidBodyHandle,
};

const STEPS_PER_SECOND: f32 = 60.0;
const LONGEST_FRAME: f32 = 0.25;
const EARLY: f64 = 1e-4;
const GRAVITY: f32 = 9.80665;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body(RigidBodyHandle);

impl Body {
    pub fn handle(self) -> RigidBodyHandle {
        self.0
    }

    fn key(self) -> (u32, u32) {
        self.0.into_raw_parts()
    }
}

struct Entry {
    body: Body,
    previous: Pose,
    walk: Option<Walk>,
}

#[derive(Clone, Copy, Default)]
struct Walk {
    velocity: Vec3,
    grounded: bool,
}

pub struct Physics {
    pub longest_frame: f32,
    pub controller: KinematicCharacterController,
    world: PhysicsWorld,
    entries: BTreeMap<(u32, u32), Entry>,
    owed: f64,
    steps: u64,
}

impl Default for Physics {
    fn default() -> Self {
        Physics::new(1.0 / STEPS_PER_SECOND)
    }
}

impl Physics {
    pub fn new(step: f32) -> Self {
        let mut world = PhysicsWorld::new();
        world.integration_parameters.dt = step;
        world.gravity = Vec3::NEG_Y * GRAVITY;
        Physics {
            longest_frame: LONGEST_FRAME,
            controller: KinematicCharacterController::default(),
            world,
            entries: BTreeMap::new(),
            owed: 0.0,
            steps: 0,
        }
    }

    pub fn step(&self) -> f32 {
        self.world.integration_parameters.dt
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    pub fn set_gravity(&mut self, gravity: Vec3) {
        self.world.gravity = gravity;
        self.world.wake_up_all(true);
    }

    pub fn world(&self) -> &PhysicsWorld {
        &self.world
    }

    pub fn add(
        &mut self,
        body: impl Into<rapier3d::dynamics::RigidBody>,
        collider: impl Into<rapier3d::geometry::Collider>,
    ) -> Body {
        let (body, collider) = self.world.insert(body, collider);
        let aabb = self.world.colliders[collider].compute_aabb();
        self.world
            .broad_phase
            .set_aabb(&self.world.integration_parameters, collider, aabb);
        let body = Body(body);
        let previous = *self.world.bodies[body.0].position();
        let walk = None;
        self.entries.insert(
            body.key(),
            Entry {
                body,
                previous,
                walk,
            },
        );
        body
    }

    pub fn add_static(&mut self, center: Vec3, rotation: Quat, half: Vec3) -> Body {
        self.add(
            RigidBodyBuilder::fixed().pose(Pose::from_parts(center, rotation)),
            ColliderBuilder::cuboid(half.x, half.y, half.z),
        )
    }

    pub fn add_box(&mut self, center: Vec3, rotation: Quat, half: Vec3) -> Body {
        self.add(
            RigidBodyBuilder::dynamic()
                .pose(Pose::from_parts(center, rotation))
                .ccd_enabled(true),
            ColliderBuilder::cuboid(half.x, half.y, half.z),
        )
    }

    pub fn add_character(&mut self, center: Vec3, half_height: f32, radius: f32) -> Body {
        let body = self.add(
            RigidBodyBuilder::kinematic_position_based().translation(center),
            ColliderBuilder::capsule_y(half_height, radius),
        );
        if let Some(entry) = self.entries.get_mut(&body.key()) {
            entry.walk = Some(Walk::default());
        }
        body
    }

    pub fn remove(&mut self, body: Body) {
        if self.entries.remove(&body.key()).is_some() {
            self.world.remove_body(body.0);
        }
    }

    pub fn set_velocity(&mut self, body: Body, velocity: Vec3) {
        if let Some(rigid) = self.world.bodies.get_mut(body.0) {
            rigid.set_linvel(velocity, true);
        }
    }

    pub fn push(&mut self, body: Body, impulse: Vec3) {
        if let Some(rigid) = self.world.bodies.get_mut(body.0) {
            rigid.apply_impulse(impulse, true);
        }
    }

    pub fn walk(&mut self, body: Body, velocity: Vec3) {
        if let Some(walk) = self.walker(body) {
            walk.velocity = velocity;
        }
    }

    pub fn grounded(&self, body: Body) -> bool {
        self.entries
            .get(&body.key())
            .and_then(|e| e.walk)
            .is_some_and(|w| w.grounded)
    }

    pub fn current(&self, body: Body) -> Option<Pose> {
        self.world.bodies.get(body.0).map(|b| *b.position())
    }

    pub fn pose(&self, body: Body) -> Option<Pose> {
        let now = self.current(body)?;
        let then = self.entries.get(&body.key())?.previous;
        let along = (self.owed / f64::from(self.step())).clamp(0.0, 1.0) as f32;
        Some(Pose::from_parts(
            then.translation.lerp(now.translation, along),
            then.rotation.slerp(now.rotation, along),
        ))
    }

    pub fn advance(&mut self, dt: f32) -> u32 {
        if !(dt > 0.0 && dt.is_finite()) {
            return 0;
        }
        let step = f64::from(self.step());
        self.owed += f64::from(dt.min(self.longest_frame));
        let mut taken = 0;
        while self.owed >= step * (1.0 - EARLY) {
            self.tick();
            self.owed -= step;
            taken += 1;
        }
        self.owed = self.owed.max(0.0);
        taken
    }

    pub fn cast(&self, from: Vec3, to: Vec3, radius: f32, ignore: Option<Body>) -> Option<f32> {
        let mut filter = QueryFilter::default().exclude_sensors();
        if let Some(body) = ignore {
            filter = filter.exclude_rigid_body(body.0);
        }
        self.sweep(from, to, radius, filter)
    }

    pub fn cast_fixed(&self, from: Vec3, to: Vec3, radius: f32) -> Option<f32> {
        let filter = QueryFilter::only_fixed().exclude_sensors();
        self.sweep(from, to, radius, filter)
    }

    fn sweep(&self, from: Vec3, to: Vec3, radius: f32, filter: QueryFilter) -> Option<f32> {
        let travel = to - from;
        let options = ShapeCastOptions {
            max_time_of_impact: 1.0,
            stop_at_penetration: false,
            ..ShapeCastOptions::default()
        };
        self.world
            .cast_shape(
                &Pose::from_translation(from),
                travel,
                &Ball::new(radius),
                options,
                filter,
            )
            .map(|(_, hit)| hit.time_of_impact * travel.length())
    }

    fn walker(&mut self, body: Body) -> Option<&mut Walk> {
        self.entries.get_mut(&body.key())?.walk.as_mut()
    }

    fn tick(&mut self) {
        for entry in self.entries.values_mut() {
            entry.previous = *self.world.bodies[entry.body.0].position();
        }
        self.move_characters();
        self.world.step();
        self.steps += 1;
    }

    fn move_characters(&mut self) {
        let dt = self.step();
        let world = &mut self.world;
        for entry in self.entries.values_mut() {
            let Some(walk) = entry.walk.as_mut() else {
                continue;
            };
            let handle = entry.body.0;
            let body = &world.bodies[handle];
            let position = *body.position();
            let Some(&collider) = body.colliders().first() else {
                continue;
            };
            let shape = world.colliders[collider].shared_shape().clone();
            let mass = world.colliders[collider].mass();
            let mut queries = world.broad_phase.as_query_pipeline_mut(
                world.narrow_phase.query_dispatcher(),
                &mut world.bodies,
                &mut world.colliders,
                QueryFilter::default()
                    .exclude_sensors()
                    .exclude_rigid_body(handle),
            );
            let mut hits = Vec::new();
            let moved = self.controller.move_shape(
                dt,
                &queries.as_ref(),
                &*shape,
                &position,
                walk.velocity * dt,
                |hit| hits.push(hit),
            );
            self.controller.solve_character_collision_impulses(
                dt,
                &mut queries,
                &*shape,
                mass,
                &hits,
            );
            walk.grounded = moved.grounded;
            world.bodies[handle]
                .set_next_kinematic_translation(position.translation + moved.translation);
        }
    }
}
