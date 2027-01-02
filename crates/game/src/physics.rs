use std::collections::BTreeMap;

use glam::{Quat, Vec3};
pub use rapier3d;
use rapier3d::control::KinematicCharacterController;
pub use rapier3d::math::Pose;
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::pipeline::EventHandler;
use rapier3d::prelude::{
    Ball, ColliderBuilder, ColliderHandle, PhysicsWorld, QueryFilter, RigidBodyBuilder,
    RigidBodyHandle,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platform(RigidBodyHandle);

impl Platform {
    pub fn body(self) -> Body {
        Body(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trigger(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerEvent {
    Entered(Trigger, Body),
    Exited(Trigger, Body),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactEvent {
    Began(Body, Body),
    Ended(Body, Body),
}

pub trait TickHook {
    fn tick(&mut self, physics: &mut Physics, dt: f32);
}

type BodyKey = (u32, u32);
type ContactKey = (BodyKey, BodyKey);

pub struct Collector {
    pending: std::sync::Mutex<Vec<rapier3d::geometry::CollisionEvent>>,
}

impl EventHandler for Collector {
    fn handle_collision_event(
        &self,
        _bodies: &rapier3d::dynamics::RigidBodySet,
        _colliders: &rapier3d::geometry::ColliderSet,
        event: rapier3d::geometry::CollisionEvent,
        _contact_pair: Option<&rapier3d::geometry::ContactPair>,
    ) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.push(event);
        }
    }
    fn handle_contact_force_event(
        &self,
        _dt: f32,
        _bodies: &rapier3d::dynamics::RigidBodySet,
        _colliders: &rapier3d::geometry::ColliderSet,
        _contact_pair: &rapier3d::geometry::ContactPair,
        _total_force_magnitude: f32,
    ) {
    }
    fn handle_soft_body_tear_event(
        &self,
        _soft_bodies: &rapier3d::dynamics::SoftBodySet,
        _event: &rapier3d::dynamics::SoftBodyTearEvent,
    ) {
    }
}

struct PlatformState {
    body: Platform,
    collider: ColliderHandle,
    path: Box<dyn FnMut(f32) -> Vec3>,
    elapsed: f32,
}

struct TriggerState {
    body: RigidBodyHandle,
    collider: ColliderHandle,
}

pub struct Physics {
    pub longest_frame: f32,
    pub controller: KinematicCharacterController,
    world: PhysicsWorld,
    entries: BTreeMap<(u32, u32), Entry>,
    platforms: Vec<PlatformState>,
    triggers: Vec<Option<TriggerState>>,
    inside: BTreeMap<(u32, (u32, u32)), Trigger>,
    trigger_bodies: std::collections::HashMap<ColliderHandle, u32>,
    contacts: BTreeMap<ContactKey, (Body, Body)>,
    triggers_out: Vec<TriggerEvent>,
    contacts_out: Vec<ContactEvent>,
    hook: Option<Box<dyn TickHook>>,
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
            platforms: Vec::new(),
            triggers: Vec::new(),
            inside: BTreeMap::new(),
            trigger_bodies: std::collections::HashMap::new(),
            contacts: BTreeMap::new(),
            triggers_out: Vec::new(),
            contacts_out: Vec::new(),
            hook: None,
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
        if let Some(c) = self.world.colliders.get_mut(collider) {
            c.set_active_events(rapier3d::prelude::ActiveEvents::COLLISION_EVENTS);
        }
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
        let key = body.key();
        self.contacts.retain(|(a, b), _| *a != key && *b != key);
        if self.entries.remove(&key).is_some() {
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

    pub fn velocity(&self, body: Body) -> Option<Vec3> {
        let rigid = self.world.bodies.get(body.0)?;
        if rigid.is_kinematic()
            && rigid.body_type() == rapier3d::dynamics::RigidBodyType::KinematicPositionBased
        {
            let entry = self.entries.get(&body.key())?;
            let now = *rigid.position();
            Some((now.translation - entry.previous.translation) / self.step())
        } else {
            Some(rigid.linvel())
        }
    }

    pub fn set_tick_hook(&mut self, hook: Box<dyn TickHook>) {
        self.hook = Some(hook);
    }

    pub fn add_platform(
        &mut self,
        home: Vec3,
        half: Vec3,
        path: impl FnMut(f32) -> Vec3 + 'static,
    ) -> Platform {
        let body = self.add(
            RigidBodyBuilder::kinematic_position_based().translation(home),
            ColliderBuilder::cuboid(half.x, half.y, half.z)
                .active_events(rapier3d::prelude::ActiveEvents::COLLISION_EVENTS),
        );
        let platform = Platform(body.0);
        let handle = self
            .world
            .bodies
            .get(body.0)
            .and_then(|b| b.colliders().first().copied())
            .expect("platform collider");
        self.platforms.push(PlatformState {
            body: platform,
            collider: handle,
            path: Box::new(path),
            elapsed: 0.0,
        });
        platform
    }

    pub fn platform_position(&self, platform: Platform) -> Option<Vec3> {
        self.current(platform.body()).map(|p| p.translation)
    }

    pub fn remove_platform(&mut self, platform: Platform) {
        self.platforms.retain(|p| p.body != platform);
        self.remove(platform.body());
    }

    pub fn add_trigger(&mut self, center: Vec3, rotation: Quat, half: Vec3) -> Trigger {
        let (body, collider) = self.world.insert(
            RigidBodyBuilder::fixed().pose(Pose::from_parts(center, rotation)),
            ColliderBuilder::cuboid(half.x, half.y, half.z)
                .sensor(true)
                .active_events(rapier3d::prelude::ActiveEvents::COLLISION_EVENTS)
                .active_collision_types(
                    rapier3d::prelude::ActiveCollisionTypes::default()
                        | rapier3d::prelude::ActiveCollisionTypes::KINEMATIC_FIXED,
                ),
        );
        let id = self.triggers.len() as u32;
        self.trigger_bodies.insert(collider, id);
        self.triggers.push(Some(TriggerState { body, collider }));
        Trigger(id)
    }

    pub fn remove_trigger(&mut self, trigger: Trigger) {
        self.inside.retain(|key, _| key.0 != trigger.0);
        let Some(Some(state)) = self.triggers.get_mut(trigger.0 as usize) else {
            return;
        };
        self.trigger_bodies.remove(&state.collider);
        self.world.remove_body(state.body);
        if let Some(slot) = self.triggers.get_mut(trigger.0 as usize) {
            *slot = None;
        }
    }

    pub fn take_trigger_events(&mut self) -> Vec<TriggerEvent> {
        std::mem::take(&mut self.triggers_out)
    }

    pub fn take_contact_events(&mut self) -> Vec<ContactEvent> {
        std::mem::take(&mut self.contacts_out)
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
        let dt = self.step();
        if let Some(mut hook) = self.hook.take() {
            hook.tick(self, dt);
            self.hook = Some(hook);
        }
        self.move_platforms();
        self.move_characters();
        let collector = Collector {
            pending: std::sync::Mutex::new(Vec::new()),
        };
        self.world.step_with_events(&(), &collector);
        let pending = collector
            .pending
            .lock()
            .map(|events| events.clone())
            .unwrap_or_default();
        self.steps += 1;
        self.collect_events(pending);
    }

    fn move_platforms(&mut self) {
        let dt = self.step();
        for state in &mut self.platforms {
            state.elapsed += dt;
            let next = (state.path)(state.elapsed);
            if let Some(rigid) = self.world.bodies.get_mut(state.body.0) {
                rigid.set_next_kinematic_translation(next);
            }
        }
    }

    fn platform_step(&self, body: RigidBodyHandle) -> Vec3 {
        let Some(rigid) = self.world.bodies.get(body) else {
            return Vec3::ZERO;
        };
        rigid.next_position().translation - rigid.position().translation
    }

    fn collect_events(&mut self, events: Vec<rapier3d::geometry::CollisionEvent>) {
        for event in events {
            let (first, second, started, sensor) = match event {
                rapier3d::geometry::CollisionEvent::Started(a, b, flags) => (
                    a,
                    b,
                    true,
                    flags.contains(rapier3d::geometry::CollisionEventFlags::SENSOR),
                ),
                rapier3d::geometry::CollisionEvent::Stopped(a, b, flags) => (
                    a,
                    b,
                    false,
                    flags.contains(rapier3d::geometry::CollisionEventFlags::SENSOR),
                ),
            };
            if sensor {
                let trigger_collider = if self.trigger_bodies.contains_key(&first) {
                    Some(first)
                } else if self.trigger_bodies.contains_key(&second) {
                    Some(second)
                } else {
                    None
                };
                if let Some(collider) = trigger_collider {
                    let id = self.trigger_bodies[&collider];
                    let other = if collider == first { second } else { first };
                    let Some(parent) = self.world.colliders.get(other).and_then(|c| c.parent())
                    else {
                        continue;
                    };
                    let key = (id, parent.into_raw_parts());
                    if started {
                        if self.inside.insert(key, Trigger(id)).is_none() {
                            self.triggers_out
                                .push(TriggerEvent::Entered(Trigger(id), Body(parent)));
                        }
                    } else if self.inside.remove(&key).is_some() {
                        self.triggers_out
                            .push(TriggerEvent::Exited(Trigger(id), Body(parent)));
                    }
                }
                continue;
            }
            let (Some(ca), Some(cb)) = (
                self.world.colliders.get(first),
                self.world.colliders.get(second),
            ) else {
                continue;
            };
            let (Some(pa), Some(pb)) = (ca.parent(), cb.parent()) else {
                continue;
            };
            let (ka, kb) = (pa.into_raw_parts(), pb.into_raw_parts());
            if ka == kb {
                continue;
            }
            let (lo, hi) = if ka < kb { (ka, kb) } else { (kb, ka) };
            if started {
                let existed = self.contacts.contains_key(&(lo, hi));
                self.contacts.insert((lo, hi), (Body(pa), Body(pb)));
                if !existed {
                    self.contacts_out
                        .push(ContactEvent::Began(Body(pa), Body(pb)));
                }
            } else if self.contacts.remove(&(lo, hi)).is_some() {
                self.contacts_out
                    .push(ContactEvent::Ended(Body(pa), Body(pb)));
            }
        }
    }

    fn underfoot(
        queries: &rapier3d::pipeline::QueryPipelineMut,
        step: f32,
        position: &Pose,
        shape: &dyn rapier3d::geometry::Shape,
        collider: ColliderHandle,
    ) -> bool {
        let ground = queries.as_ref().cast_shape(
            position,
            Vec3::NEG_Y * step,
            shape,
            ShapeCastOptions {
                max_time_of_impact: 1.0,
                target_distance: 0.05,
                stop_at_penetration: false,
                compute_impact_geometry_on_penetration: true,
            },
        );
        ground.is_some_and(|(hit, _)| hit == collider)
    }

    fn move_characters(&mut self) {
        let dt = self.step();
        let platform_steps: Vec<(ColliderHandle, Vec3)> = self
            .platforms
            .iter()
            .map(|p| (p.collider, self.platform_step(p.body.0)))
            .collect();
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
            let mut desired = walk.velocity * dt;
            for (collider, step) in &platform_steps {
                if step.length_squared() == 0.0 {
                    continue;
                }
                if !Self::underfoot(&queries, dt, &position, &*shape, *collider) {
                    continue;
                }
                let moved = self.controller.move_shape(
                    dt,
                    &queries.as_ref(),
                    &*shape,
                    &position,
                    *step,
                    |_| {},
                );
                if moved.grounded {
                    desired += moved.translation;
                }
            }
            let moved = self.controller.move_shape(
                dt,
                &queries.as_ref(),
                &*shape,
                &position,
                desired,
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
