use glasswork_game::glam::{Quat, Vec2, Vec3};
use glasswork_game::level::Level;
use glasswork_game::physics::{Body, Physics};
use glasswork_game::{
    Camera, FirstPerson, Follow, Orbit, Rig, Shot, Side, Subject, ThirdPerson, TopDown,
};

const HALF_HEIGHT: f32 = 0.5;
const RADIUS: f32 = 0.35;
const FEET: f32 = HALF_HEIGHT + RADIUS;
const WALK: f32 = 5.0;
const JUMP: f32 = 5.0;
const FALL: f32 = 12.0;
const STICK_DOWN: f32 = -1.0;
const THROW: f32 = 18.0;
const CUBE: f32 = 0.45;
const SHOT: f32 = 0.3;
const PILE: usize = 4;
const MOST_THROWN: usize = 24;
const ARRIVED: f32 = 0.15;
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
            Demo::Walk => "Third person walk",
            Demo::Sandbox => "Cube sandbox",
            Demo::Map => "Top down map",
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

pub struct World {
    pub demo: Demo,
    pub level: Level,
    pub physics: Physics,
    pub solids: Vec<Solid>,
    pub moving: Vec<Solid>,
    pub rig: RigKind,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub shot: Shot,
    pub destination: Option<Vec3>,
    camera: Camera,
    walker: Option<Body>,
    focus: Vec3,
    facing: f32,
    rising: f32,
    thrown: usize,
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

impl World {
    pub fn new(demo: Demo, level: Level) -> World {
        let mut physics = Physics::default();
        let (width, depth) = level.size();
        let floor = Vec3::new(width * 0.5, 0.5, depth * 0.5);
        let mut solids = vec![Solid {
            body: physics.add_static(Vec3::NEG_Y * floor.y, Quat::IDENTITY, floor),
            half: floor,
            colour: [0.16, 0.18, 0.21],
        }];
        for block in level.blocks() {
            let tile = level.tiles.get(&block.tile);
            solids.push(Solid {
                body: physics.add_static(block.center, Quat::IDENTITY, block.half),
                half: block.half,
                colour: tile.and_then(|t| t.colour).unwrap_or([0.5; 3]),
            });
        }
        let mut moving = Vec::new();
        let half = Vec3::splat(CUBE);
        for at in level.marks("cube") {
            moving.push(Solid {
                body: physics.add_box(at + Vec3::Y * CUBE, Quat::IDENTITY, half),
                half,
                colour: [0.9, 0.7, 0.2],
            });
        }
        for at in level.marks("pile") {
            for row in 0..PILE {
                for column in 0..PILE - row {
                    let along = column as f32 + row as f32 * 0.5 - (PILE - 1) as f32 * 0.5;
                    let up = CUBE + row as f32 * CUBE * 2.0;
                    let place = at + Vec3::new(along * CUBE * 2.05, up, 0.0);
                    let shade = row as f32 / PILE as f32;
                    moving.push(Solid {
                        body: physics.add_box(place, Quat::IDENTITY, half),
                        half,
                        colour: [0.25 + 0.7 * shade, 0.45, 0.9 - 0.6 * shade],
                    });
                }
            }
        }
        let start = level.marks("start").first().copied().unwrap_or(Vec3::ZERO);
        let walker = (demo != Demo::Sandbox)
            .then(|| physics.add_character(start + Vec3::Y * FEET, HALF_HEIGHT, RADIUS));
        let focus = match demo {
            Demo::Sandbox => Vec3::ZERO,
            _ => start,
        };
        let mut world = World {
            demo,
            level,
            physics,
            solids,
            moving,
            rig: demo.rig(),
            yaw: 0.0,
            pitch: 0.45,
            zoom: match demo {
                Demo::Walk => 1.0,
                Demo::Sandbox => 1.8,
                Demo::Map => 1.6,
            },
            shot: Shot {
                eye: Vec3::ZERO,
                target: Vec3::NEG_Z,
                up: Vec3::Y,
                fov_y: 1.0,
            },
            destination: None,
            camera: Camera::default(),
            walker,
            focus,
            facing: 0.0,
            rising: STICK_DOWN,
            thrown: 0,
        };
        world.film(0.0, 1.0);
        world
    }

    pub fn player(&self) -> Vec3 {
        self.walker
            .and_then(|b| self.physics.pose(b))
            .map_or(self.focus, |p| p.translation - Vec3::Y * FEET)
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
        let (from, ahead) = self.shot.ray(uv, aspect);
        match self.demo {
            Demo::Sandbox => self.throw(from + ahead, ahead),
            Demo::Map if ahead.y < 0.0 => {
                self.destination = Some(from - ahead * (from.y / ahead.y));
            }
            _ => {}
        }
    }

    fn throw(&mut self, from: Vec3, ahead: Vec3) {
        let half = Vec3::splat(SHOT);
        let body = self.physics.add_box(from, Quat::IDENTITY, half);
        self.physics.set_velocity(body, ahead * THROW);
        self.moving.push(Solid {
            body,
            half,
            colour: [0.95, 0.3, 0.25],
        });
        self.thrown += 1;
        if self.thrown > MOST_THROWN {
            let first = self.moving.len() - self.thrown;
            let old = self.moving.remove(first);
            self.physics.remove(old.body);
            self.thrown -= 1;
        }
    }

    pub fn thrown(&self) -> usize {
        self.thrown
    }

    pub fn step(&mut self, intent: Intent, dt: f32, aspect: f32) {
        self.look(intent.turn.x, intent.turn.y);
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
        match self.walker {
            Some(body) => {
                if self.physics.grounded(body) && self.rising <= 0.0 {
                    self.rising = STICK_DOWN;
                    if intent.act && self.demo == Demo::Walk {
                        self.rising = JUMP;
                    }
                } else {
                    self.rising -= FALL * dt;
                }
                self.physics.walk(body, wish * WALK + Vec3::Y * self.rising);
            }
            None => {
                let (width, depth) = self.level.size();
                let most = Vec3::new(width * 0.5, 0.0, depth * 0.5);
                self.focus = (self.focus + wish * WALK * dt).clamp(-most, most);
                if intent.act {
                    let ahead = (self.shot.target - self.shot.eye).normalize_or(Vec3::NEG_Z);
                    self.throw(self.shot.eye + ahead, ahead);
                }
            }
        }
        self.physics.advance(dt);
        self.film(dt, aspect);
    }

    fn rig_now(&self) -> Box<dyn Rig> {
        let zoom = self.zoom;
        match self.rig {
            RigKind::Orbit => Box::new(Orbit {
                yaw: self.yaw,
                pitch: self.pitch,
                distance: Orbit::default().distance * zoom,
                offset: Vec3::Y,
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
                distance: ThirdPerson::default().distance * zoom,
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
