use crate::rules::{GEM_POINTS, Rules, START_SECONDS};
use glasswork_game::glam::{Quat, Vec2, Vec3};
use glasswork_game::level::Level;
use glasswork_game::physics::rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};
use glasswork_game::physics::{Body, Physics};
use glasswork_game::{
    Camera, FirstPerson, Follow, Orbit, Rig, Shot, Side, Subject, ThirdPerson, TopDown,
};

const HALF_HEIGHT: f32 = 0.35;
const RADIUS: f32 = 0.4;
const FEET: f32 = HALF_HEIGHT + RADIUS;
const WALK: f32 = 5.0;
const DRIVE: f32 = 7.0;
const JUMP: f32 = 6.5;
const FALL: f32 = 16.0;
const STICK_DOWN: f32 = -1.0;
const THROW: f32 = 24.0;
const GRAVITY: f32 = 9.80665;
const FAR: f32 = 60.0;
const MISS: f32 = 20.0;
const AIM_RADIUS: f32 = 0.05;
pub const CUBE: f32 = 0.4;
pub const BALL: f32 = 0.5;
const PILE: usize = 3;
const MOST_THROWN: usize = 6;
const ARRIVED: f32 = 0.15;
const PICKUP: f32 = 1.0;
const DROP_REACH: f32 = 1.6;
const GUARD_SPEED: f32 = 2.6;
const GUARD_REACH: f32 = 0.85;
const GUARD_TOP: f32 = 0.9;
const KNOCKED: f32 = 0.6;
const BURST: usize = 14;
const PITCH: (f32, f32) = (-0.4, 1.4);
const ZOOM: (f32, f32) = (0.5, 2.5);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Demo {
    Walk,
    Sandbox,
    Map,
}

impl Demo {
    pub const ALL: [Demo; 3] = [Demo::Walk, Demo::Sandbox, Demo::Map];

    pub fn key(self) -> &'static str {
        match self {
            Demo::Walk => "walk",
            Demo::Sandbox => "sandbox",
            Demo::Map => "map",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Demo::Walk => "Gem Run",
            Demo::Sandbox => "Knockdown",
            Demo::Map => "Courier",
        }
    }

    pub fn pitch(self) -> &'static str {
        match self {
            Demo::Walk => "Grab every gem. Jump the guards.",
            Demo::Sandbox => "Clear the stacks with ten balls.",
            Demo::Map => "Deliver before the clock runs out.",
        }
    }

    pub fn action(self) -> Option<&'static str> {
        match self {
            Demo::Walk => Some("Jump"),
            Demo::Sandbox => Some("Throw"),
            Demo::Map => None,
        }
    }

    pub fn built_in(self) -> &'static str {
        match self {
            Demo::Walk => include_str!("../levels/yard.toml"),
            Demo::Sandbox => include_str!("../levels/pit.toml"),
            Demo::Map => include_str!("../levels/town.toml"),
        }
    }

    fn rig(self) -> RigKind {
        match self {
            Demo::Walk => RigKind::ThirdPerson,
            Demo::Sandbox => RigKind::Orbit,
            Demo::Map => RigKind::TopDown,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RigKind {
    Orbit,
    Follow,
    FirstPerson,
    ThirdPerson,
    Side,
    TopDown,
}

impl RigKind {
    pub const ALL: [RigKind; 6] = [
        RigKind::Orbit,
        RigKind::Follow,
        RigKind::FirstPerson,
        RigKind::ThirdPerson,
        RigKind::Side,
        RigKind::TopDown,
    ];

    pub fn name(self) -> &'static str {
        match self {
            RigKind::Orbit => "Orbit",
            RigKind::Follow => "Follow",
            RigKind::FirstPerson => "First person",
            RigKind::ThirdPerson => "Third person",
            RigKind::Side => "Side",
            RigKind::TopDown => "Top down",
        }
    }

    pub fn next(self) -> RigKind {
        let at = RigKind::ALL.iter().position(|r| *r == self).unwrap_or(0);
        RigKind::ALL[(at + 1) % RigKind::ALL.len()]
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Intent {
    pub walk: Vec2,
    pub turn: Vec2,
    pub act: bool,
}

pub struct Solid {
    pub body: Body,
    pub half: Vec3,
    pub colour: [f32; 3],
}

pub struct Cube {
    pub solid: Solid,
    pub home: Vec3,
    pub down: bool,
}

pub struct Guard {
    pub at: Vec3,
    pub heading: f32,
}

pub struct Spark {
    pub at: Vec3,
    pub velocity: Vec3,
    pub life: f32,
    pub gold: bool,
}

pub struct World {
    pub demo: Demo,
    pub level: Level,
    pub physics: Physics,
    pub solids: Vec<Solid>,
    pub cubes: Vec<Cube>,
    pub balls: Vec<Body>,
    pub gems: Vec<Vec3>,
    pub guards: Vec<Guard>,
    pub drops: Vec<Vec3>,
    pub sparks: Vec<Spark>,
    pub rules: Rules,
    pub rig: RigKind,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub shot: Shot,
    pub destination: Option<Vec3>,
    pub time: f32,
    pub stride: f32,
    pub moving: bool,
    camera: Camera,
    walker: Option<Body>,
    start: Vec3,
    facing: f32,
    rising: f32,
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

impl World {
    pub fn new(demo: Demo, level: Level) -> World {
        let mut physics = Physics::default();
        let (width, depth) = level.size();
        let floor = Vec3::new(width * 0.5, 0.5, depth * 0.5);
        physics.add_static(Vec3::NEG_Y * floor.y, Quat::IDENTITY, floor);
        let blocks = level.blocks();
        let mut solids = Vec::new();
        for block in &blocks {
            let tile = level.tiles.get(&block.tile);
            solids.push(Solid {
                body: physics.add_static(block.center, Quat::IDENTITY, block.half),
                half: block.half,
                colour: tile.and_then(|t| t.colour).unwrap_or([0.5; 3]),
            });
        }
        let mut cubes = Vec::new();
        let half = Vec3::splat(CUBE);
        for at in level.marks("pile") {
            let top = blocks
                .iter()
                .find(|b| flat(b.center).distance(at) < 0.1)
                .map_or(0.0, |b| b.half.y * 2.0);
            for row in 0..PILE {
                for column in 0..PILE - row {
                    let along = column as f32 + row as f32 * 0.5 - (PILE - 1) as f32 * 0.5;
                    let up = top + CUBE + row as f32 * CUBE * 2.0;
                    let home = at + Vec3::new(along * CUBE * 2.05, up, 0.0);
                    let colour = [[0.95, 0.25, 0.3], [1.0, 0.65, 0.1], [0.2, 0.75, 0.95]][row % 3];
                    cubes.push(Cube {
                        solid: Solid {
                            body: physics.add_box(home, Quat::IDENTITY, half),
                            half,
                            colour,
                        },
                        home,
                        down: false,
                    });
                }
            }
        }
        let start = level.marks("start").first().copied().unwrap_or(Vec3::ZERO);
        let gems = level.marks("gem");
        let guards = level
            .marks("guard")
            .into_iter()
            .map(|at| Guard {
                at,
                heading: if at.x > 0.0 { -1.0 } else { 1.0 },
            })
            .collect();
        let drops = level.marks("drop");
        let walker = (demo != Demo::Sandbox)
            .then(|| physics.add_character(start + Vec3::Y * FEET, HALF_HEIGHT, RADIUS));
        let goal = match demo {
            Demo::Walk => gems.len(),
            Demo::Sandbox => cubes.len(),
            Demo::Map => drops.len(),
        };
        let mut rules = Rules::new(goal as u32);
        rules.seconds = START_SECONDS;
        let mut world = World {
            demo,
            level,
            physics,
            solids,
            cubes,
            balls: Vec::new(),
            gems,
            guards,
            drops,
            sparks: Vec::new(),
            rules,
            rig: demo.rig(),
            yaw: 0.0,
            pitch: match demo {
                Demo::Sandbox => 0.25,
                _ => 0.6,
            },
            zoom: match demo {
                Demo::Walk => 1.0,
                Demo::Sandbox => 1.7,
                Demo::Map => 1.7,
            },
            shot: Shot {
                eye: Vec3::ZERO,
                target: Vec3::NEG_Z,
                up: Vec3::Y,
                fov_y: 1.0,
            },
            destination: None,
            time: 0.0,
            stride: 0.0,
            moving: false,
            camera: Camera::default(),
            walker,
            start,
            facing: 0.0,
            rising: STICK_DOWN,
        };
        world.film(0.0, 1.0);
        world
    }

    pub fn player(&self) -> Vec3 {
        self.walker
            .and_then(|b| self.physics.pose(b))
            .map_or(Vec3::ZERO, |p| p.translation - Vec3::Y * FEET)
    }

    pub fn put(&mut self, at: Vec3) {
        if let Some(body) = self.walker {
            self.physics.remove(body);
            let centre = at + Vec3::Y * FEET;
            self.walker = Some(self.physics.add_character(centre, HALF_HEIGHT, RADIUS));
            self.destination = None;
            self.rising = STICK_DOWN;
        }
    }

    pub fn target(&self) -> Option<Vec3> {
        match self.demo {
            Demo::Map => self.drops.get(self.rules.done as usize).copied(),
            _ => None,
        }
    }

    pub fn facing(&self) -> f32 {
        self.facing
    }

    pub fn grounded(&self) -> bool {
        self.walker.is_none_or(|b| self.physics.grounded(b))
    }

    pub fn next_rig(&mut self) {
        self.rig = self.rig.next();
        self.camera.cut();
    }

    pub fn look(&mut self, turn: f32, tilt: f32) {
        self.yaw = (self.yaw + turn).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + tilt).clamp(PITCH.0, PITCH.1);
    }

    pub fn zoom_by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.zoom = (self.zoom * factor).clamp(ZOOM.0, ZOOM.1);
        }
    }

    pub fn point(&mut self, uv: Vec2, aspect: f32) {
        if !self.rules.playing() {
            return;
        }
        let (from, ahead) = self.shot.ray(uv, aspect);
        match self.demo {
            Demo::Sandbox => self.throw(uv, aspect),
            Demo::Map if ahead.y < 0.0 => {
                self.destination = Some(from - ahead * (from.y / ahead.y));
            }
            _ => {}
        }
    }

    fn throw(&mut self, uv: Vec2, aspect: f32) {
        if !self.rules.throw() {
            return;
        }
        let (eye, ahead) = self.shot.ray(uv, aspect);
        let reach = self
            .physics
            .cast(eye, eye + ahead * FAR, AIM_RADIUS, None)
            .unwrap_or(MISS);
        let from = eye + ahead;
        let flight = (reach - 1.0).max(1.0) / THROW;
        let lift = Vec3::Y * 0.5 * GRAVITY * flight;
        let body = self.physics.add(
            RigidBodyBuilder::dynamic()
                .translation(from)
                .linvel((eye + ahead * reach - from) / flight + lift)
                .ccd_enabled(true),
            ColliderBuilder::ball(BALL).density(7.0),
        );
        self.balls.push(body);
        if self.balls.len() > MOST_THROWN {
            let old = self.balls.remove(0);
            self.physics.remove(old);
        }
    }

    fn burst(&mut self, at: Vec3, gold: bool) {
        for i in 0..BURST {
            let turn = i as f32 / BURST as f32 * std::f32::consts::TAU;
            let lift = 3.0 + (i % 3) as f32;
            self.sparks.push(Spark {
                at,
                velocity: Vec3::new(turn.cos() * 3.0, lift, turn.sin() * 3.0),
                life: 0.7,
                gold,
            });
        }
    }

    fn solid_at(&self, at: Vec3) -> bool {
        self.level
            .blocks()
            .iter()
            .any(|b| (at.x - b.center.x).abs() < b.half.x && (at.z - b.center.z).abs() < b.half.z)
    }

    fn walk(&mut self, intent: Intent, dt: f32) {
        let ahead = flat(self.shot.target - self.shot.eye);
        let ahead = if ahead.length_squared() > 1e-4 {
            ahead.normalize()
        } else {
            flat(self.shot.up).normalize_or(Vec3::NEG_Z)
        };
        let right = ahead.cross(Vec3::Y);
        let mut wish = right * intent.walk.x + ahead * intent.walk.y;
        if intent.walk != Vec2::ZERO {
            self.destination = None;
        } else if let Some(to) = self.destination {
            let away = flat(to - self.player());
            if away.length() > ARRIVED {
                wish = away.normalize();
            } else {
                self.destination = None;
            }
        }
        if self.rig == RigKind::FirstPerson {
            self.facing = self.yaw;
        } else if wish.length_squared() > 1e-4 {
            self.facing = (-wish.x).atan2(-wish.z);
        }
        let Some(body) = self.walker else {
            return;
        };
        if self.physics.grounded(body) && self.rising <= 0.0 {
            self.rising = STICK_DOWN;
            if intent.act && self.demo == Demo::Walk {
                self.rising = JUMP;
            }
        } else {
            self.rising -= FALL * dt;
        }
        self.moving = wish.length_squared() > 1e-4;
        let speed = if self.demo == Demo::Map { DRIVE } else { WALK };
        self.stride += wish.length().min(1.0) * speed * dt;
        self.physics
            .walk(body, wish * speed + Vec3::Y * self.rising);
    }

    fn play_walk(&mut self, dt: f32) {
        for i in 0..self.guards.len() {
            let guard = &self.guards[i];
            let next = guard.at + Vec3::X * guard.heading * GUARD_SPEED * dt;
            if self.solid_at(next + Vec3::X * guard.heading * RADIUS) {
                self.guards[i].heading = -self.guards[i].heading;
            } else {
                self.guards[i].at = next;
            }
        }
        let feet = self.player();
        let near = |at: Vec3, reach: f32| flat(at - feet).length() < reach;
        if let Some(i) = self.gems.iter().position(|g| near(*g, PICKUP)) {
            let gem = self.gems.remove(i);
            self.burst(gem + Vec3::Y, true);
            self.rules.progress(GEM_POINTS);
        }
        let caught = feet.y < GUARD_TOP && self.guards.iter().any(|g| near(g.at, GUARD_REACH));
        if caught && self.rules.hit() {
            self.burst(feet + Vec3::Y, false);
            self.put(self.start);
        }
    }

    fn play_sandbox(&mut self) {
        let mut fallen = Vec::new();
        for cube in &mut self.cubes {
            if cube.down {
                continue;
            }
            if let Some(pose) = self.physics.current(cube.solid.body) {
                let at = pose.translation;
                if at.y < cube.home.y - KNOCKED || flat(at - cube.home).length() > KNOCKED * 2.0 {
                    cube.down = true;
                    fallen.push(at);
                }
            }
        }
        for at in fallen {
            self.burst(at, true);
        }
        let down = self.cubes.iter().filter(|c| c.down).count();
        self.rules.toppled(down as u32);
    }

    fn play_map(&mut self, dt: f32) {
        self.rules.run_down(dt);
        if let Some(drop) = self.target()
            && flat(drop - self.player()).length() < DROP_REACH
        {
            self.burst(drop + Vec3::Y, true);
            self.rules.delivered();
        }
    }

    pub fn step(&mut self, intent: Intent, dt: f32, aspect: f32) {
        self.time += dt;
        for spark in &mut self.sparks {
            spark.velocity.y -= FALL * dt;
            spark.at += spark.velocity * dt;
            spark.life -= dt;
        }
        self.sparks.retain(|s| s.life > 0.0);
        self.look(intent.turn.x, intent.turn.y);
        if self.rules.playing() {
            self.walk(intent, dt);
            if intent.act && self.demo == Demo::Sandbox {
                self.throw(Vec2::splat(0.5), aspect);
            }
        } else if let Some(body) = self.walker {
            self.physics.walk(body, Vec3::Y * STICK_DOWN);
        }
        self.physics.advance(dt);
        if self.rules.playing() {
            self.rules.tick(dt);
            match self.demo {
                Demo::Walk => self.play_walk(dt),
                Demo::Sandbox => self.play_sandbox(),
                Demo::Map => self.play_map(dt),
            }
        }
        self.film(dt, aspect);
    }

    fn rig_now(&self) -> Box<dyn Rig> {
        let zoom = self.zoom;
        match self.rig {
            RigKind::Orbit => Box::new(Orbit {
                yaw: self.yaw,
                pitch: self.pitch,
                distance: Orbit::default().distance * zoom,
                offset: if self.demo == Demo::Sandbox {
                    Vec3::new(0.0, 2.0, -3.0)
                } else {
                    Vec3::Y
                },
                ..Orbit::default()
            }),
            RigKind::Follow => Box::new(Follow {
                eye: Follow::default().eye * zoom,
                ..Follow::default()
            }),
            RigKind::FirstPerson => Box::new(FirstPerson::default()),
            RigKind::ThirdPerson => Box::new(ThirdPerson {
                yaw: self.yaw,
                pitch: self.pitch,
                distance: 7.0 * zoom,
                height: 1.0,
                shoulder: Vec2::ZERO,
                ..ThirdPerson::default()
            }),
            RigKind::Side => Box::new(Side {
                yaw: self.yaw,
                distance: Side::default().distance * zoom,
                ..Side::default()
            }),
            RigKind::TopDown => Box::new(TopDown {
                yaw: self.yaw,
                distance: TopDown::default().distance * zoom,
                ..TopDown::default()
            }),
        }
    }

    fn film(&mut self, dt: f32, aspect: f32) {
        let rotation = if self.rig == RigKind::FirstPerson {
            Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-(self.pitch - 0.3))
        } else {
            Quat::from_rotation_y(self.facing)
        };
        let subject = Subject {
            position: self.player(),
            rotation,
        };
        let rig = self.rig_now();
        let physics = &self.physics;
        let mut shot = self
            .camera
            .step(rig.as_ref(), &subject, dt, |from, to, radius| {
                physics.cast_fixed(from, to, radius)
            });
        let narrow = (1.0 / aspect.max(0.1)).max(1.0).sqrt();
        shot.fov_y = 2.0 * ((shot.fov_y * 0.5).tan() * narrow).atan();
        self.shot = shot;
    }
}
