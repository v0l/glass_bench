use crate::course::{Course, MoverKind};
use glasswork_game::glam::{Quat, Vec2, Vec3};
use glasswork_game::particles::{Burst, Emitter};
use glasswork_game::physics::{Body, Physics, Platform, Trigger, TriggerEvent};
use glasswork_game::{Camera, FirstPerson, Orbit, Rig, Shot, Subject, ThirdPerson, TopDown};
use std::f32::consts::TAU;

pub const TICK: f32 = 1.0 / 60.0;
pub const HEARTS: u32 = 3;
pub const PLATFORM_HALF: Vec3 = Vec3::new(1.0, 0.25, 1.0);
pub const RUN: f32 = 4.8;
pub const SEA: f32 = -4.0;
const MOST_TICKS: u32 = 8;
const HALF_HEIGHT: f32 = 0.15;
const RADIUS: f32 = 0.3;
const FEET: f32 = HALF_HEIGHT + RADIUS;
const GRIP: f32 = 14.0;
const AIR_GRIP: f32 = 6.0;
const JUMP: f32 = 7.4;
const SECOND_JUMP: f32 = 6.6;
const BOUNCE: f32 = 13.0;
const STOMP: f32 = 7.0;
const PULL: f32 = 19.0;
const LET_GO_PULL: f32 = 2.2;
const FASTEST_FALL: f32 = 14.0;
const PRESS: f32 = 1.0;
const LATE_JUMP: f32 = 0.1;
const EARLY_JUMP: f32 = 0.13;
const SAFE: f32 = 1.6;
const FOE_SPEED: f32 = 1.3;
const FOE_REACH: f32 = 0.6;
const DROWNED: f32 = 0.9;
const PITCH: (f32, f32) = (0.1, 1.3);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Playing,
    Won,
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Chase,
    Above,
    Eyes,
}

impl View {
    pub const ALL: [View; 3] = [View::Chase, View::Above, View::Eyes];

    pub fn name(self) -> &'static str {
        match self {
            View::Chase => "Chase camera",
            View::Above => "Camera above",
            View::Eyes => "Hero's eyes",
        }
    }

    pub fn next(self) -> View {
        View::ALL[(self as usize + 1) % View::ALL.len()]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Happened {
    Jumped,
    Landed,
    Coin,
    Jewel,
    Stomped,
    Bounced,
    Hurt,
    Fell,
    Checkpoint,
    Won,
    Lost,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Intent {
    pub walk: Vec2,
    pub turn: Vec2,
    pub jump: bool,
    pub hold: bool,
}

pub struct Mover {
    pub kind: MoverKind,
    pub at: Vec3,
    before: Vec3,
    home: Vec3,
    to: Vec3,
    seconds: f32,
    platform: Option<Platform>,
}

impl Mover {
    pub fn path(&self, time: f32) -> Vec3 {
        let along = 0.5 - 0.5 * (time / self.seconds * TAU).cos();
        self.home + self.to * along
    }

    pub fn ends(&self) -> [Vec3; 2] {
        [self.home, self.home + self.to]
    }
}

pub struct Foe {
    pub at: Vec3,
    pub heading: f32,
    pub flat: Option<f32>,
    before: Vec3,
}

pub struct Pickup {
    pub at: Vec3,
    pub taken: bool,
    pub trigger: Option<Trigger>,
}

pub const SPARK_COLOURS: [[f32; 3]; 5] = [
    [1.0, 0.72, 0.12],
    [0.2, 0.75, 1.0],
    [0.95, 0.3, 0.3],
    [0.9, 0.95, 0.9],
    [0.6, 0.85, 1.0],
];

pub fn spark_burst(colour: usize, count: usize) -> Burst {
    let start = SPARK_COLOURS[colour.min(SPARK_COLOURS.len() - 1)];
    Burst {
        count,
        speed_min: 1.6,
        speed_max: 2.6,
        spread: std::f32::consts::FRAC_PI_3,
        direction: Vec3::Y,
        gravity: Vec3::new(0.0, -11.4, 0.0),
        life_min: 0.45,
        life_max: 0.7,
        size_start: 0.28,
        size_end: 0.05,
        colour_start: start,
        colour_end: start.map(|c| c * 0.35),
        kind: colour,
    }
}

pub struct World {
    pub course: Course,
    pub physics: Physics,
    pub movers: Vec<Mover>,
    pub foes: Vec<Foe>,
    pub coins: Vec<Pickup>,
    pub jewels: Vec<Pickup>,
    pub flags: Vec<Pickup>,
    pub springs: Vec<(Vec3, f32)>,
    pub spikes: Vec<Vec3>,
    pub trees: Vec<Vec3>,
    pub goal: Vec3,
    pub emitter: Emitter,
    pub happened: Vec<Happened>,
    pub outcome: Outcome,
    pub hearts: u32,
    pub clock: f32,
    pub time: f32,
    pub since_end: f32,
    pub stride: f32,
    pub facing: f32,
    pub rise: f32,
    pub safe: f32,
    pub view: View,
    pub yaw: f32,
    pub pitch: f32,
    pub shot: Shot,
    pub showing: bool,
    camera: Camera,
    hero: Body,
    feet: Vec3,
    before: Vec3,
    speed: Vec3,
    grounded: bool,
    in_air: f32,
    wants_jump: f32,
    second: bool,
    leaping: bool,
    home: Vec3,
    owed: f32,
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

fn near(a: Vec3, b: Vec3, reach: f32, tall: f32) -> bool {
    flat(a - b).length() < reach && (a.y - b.y).abs() < tall
}

impl World {
    pub fn new(course: Course) -> World {
        let mut physics = Physics::default();
        for block in course.ground.blocks() {
            physics.add_static(block.center, Quat::IDENTITY, block.half);
        }
        let trees = course.places("tree");
        for at in &trees {
            physics.add_static(*at + Vec3::Y, Quat::IDENTITY, Vec3::new(0.25, 1.0, 0.25));
        }
        let movers = course
            .movers
            .iter()
            .map(|(home, plan)| {
                let platform = (plan.kind == MoverKind::Platform).then(|| {
                    let home = *home;
                    let to = Vec3::from(plan.to);
                    let seconds = plan.seconds;
                    physics.add_platform(
                        home - Vec3::Y * PLATFORM_HALF.y,
                        PLATFORM_HALF,
                        move |t| {
                            home - Vec3::Y * PLATFORM_HALF.y
                                + to * (0.5 - 0.5 * (t / seconds * TAU).cos())
                        },
                    )
                });
                Mover {
                    kind: plan.kind,
                    at: *home,
                    before: *home,
                    home: *home,
                    to: Vec3::from(plan.to),
                    seconds: plan.seconds,
                    platform,
                }
            })
            .collect();
        let foes = course
            .places("foe")
            .into_iter()
            .map(|at| Foe {
                at,
                before: at,
                heading: 1.0,
                flat: None,
            })
            .collect();
        let start = course.places("start")[0];
        let hero = physics.add_character(start + Vec3::Y * FEET, HALF_HEIGHT, RADIUS);
        let coins = course
            .places("coin")
            .into_iter()
            .map(|at| Pickup {
                at,
                taken: false,
                trigger: Some(physics.add_trigger(
                    at + Vec3::Y * FEET,
                    Quat::IDENTITY,
                    Vec3::new(0.75, 0.9, 0.75),
                )),
            })
            .collect();
        let jewels = course
            .places("jewel")
            .into_iter()
            .map(|at| Pickup {
                at,
                taken: false,
                trigger: Some(physics.add_trigger(
                    at + Vec3::Y * FEET,
                    Quat::IDENTITY,
                    Vec3::new(0.8, 1.0, 0.8),
                )),
            })
            .collect();
        let flags = course
            .places("flag")
            .into_iter()
            .map(|at| Pickup {
                at,
                taken: false,
                trigger: Some(physics.add_trigger(at, Quat::IDENTITY, Vec3::new(1.2, 1.5, 1.2))),
            })
            .collect();
        let mut world = World {
            movers,
            foes,
            coins,
            jewels,
            flags,
            springs: course
                .places("spring")
                .into_iter()
                .map(|at| (at, 1.0))
                .collect(),
            spikes: course.places("spikes"),
            goal: course.places("goal")[0],
            trees,
            emitter: Emitter::new(0x4408),
            happened: Vec::new(),
            outcome: Outcome::Playing,
            hearts: HEARTS,
            clock: 0.0,
            time: 0.0,
            since_end: 0.0,
            stride: 0.0,
            facing: 0.0,
            rise: 0.0,
            safe: 0.0,
            view: View::Chase,
            yaw: 0.0,
            pitch: 0.55,
            shot: Shot {
                eye: Vec3::Y,
                target: Vec3::NEG_Z,
                up: Vec3::Y,
                fov_y: 1.0,
            },
            showing: false,
            camera: Camera::default(),
            hero,
            feet: start,
            before: start,
            speed: Vec3::ZERO,
            grounded: true,
            in_air: 0.0,
            wants_jump: 0.0,
            second: false,
            leaping: false,
            home: start,
            owed: 0.0,
            physics,
            course,
        };
        world.film(0.0, 1.0);
        world
    }

    pub fn playing(&self) -> bool {
        self.outcome == Outcome::Playing
    }

    fn along(&self) -> f32 {
        (self.owed / TICK).clamp(0.0, 1.0)
    }

    pub fn hero(&self) -> Vec3 {
        self.before.lerp(self.feet, self.along())
    }

    pub fn hero_body(&self) -> Body {
        self.hero
    }

    pub fn feet(&self) -> Vec3 {
        self.feet
    }

    pub fn mover_at(&self, mover: &Mover) -> Vec3 {
        mover.before.lerp(mover.at, self.along())
    }

    pub fn foe_at(&self, foe: &Foe) -> Vec3 {
        foe.before.lerp(foe.at, self.along())
    }

    pub fn movers_end(&self, (mover, end): (usize, usize)) -> Vec3 {
        self.movers.get(mover).map_or(Vec3::ZERO, |m| m.ends()[end])
    }

    pub fn grounded(&self) -> bool {
        self.grounded
    }

    pub fn pace(&self) -> f32 {
        flat(self.speed).length()
    }

    pub fn coins_taken(&self) -> usize {
        self.coins.iter().filter(|c| c.taken).count()
    }

    pub fn jewels_taken(&self) -> usize {
        self.jewels.iter().filter(|c| c.taken).count()
    }

    pub fn stars(&self) -> [bool; 3] {
        let won = self.outcome == Outcome::Won;
        [
            won,
            won && self.jewels.iter().all(|j| j.taken),
            won && self.clock <= self.course.par,
        ]
    }

    pub fn next_view(&mut self) {
        self.view = self.view.next();
        self.camera.cut();
    }

    pub fn look(&mut self, turn: f32, tilt: f32) {
        self.yaw = (self.yaw + turn).rem_euclid(TAU);
        self.pitch = (self.pitch + tilt).clamp(PITCH.0, PITCH.1);
    }

    pub fn put(&mut self, at: Vec3) {
        self.physics.remove(self.hero);
        let centre = at + Vec3::Y * (FEET + 0.05);
        self.hero = self.physics.add_character(centre, HALF_HEIGHT, RADIUS);
        self.feet = at;
        self.before = at;
        self.speed = Vec3::ZERO;
        self.rise = 0.0;
        self.leaping = false;
        self.wants_jump = 0.0;
    }

    pub fn burst(&mut self, at: Vec3, colour: usize, count: usize) {
        self.emitter.burst(at, spark_burst(colour, count));
    }

    fn hurt(&mut self, fell: bool) {
        self.hearts = self.hearts.saturating_sub(1);
        self.safe = SAFE;
        self.happened
            .push(if fell { Happened::Fell } else { Happened::Hurt });
        if self.hearts == 0 {
            self.outcome = Outcome::Lost;
            self.happened.push(Happened::Lost);
        }
    }

    pub fn step(&mut self, intent: Intent, dt: f32, aspect: f32) {
        self.look(intent.turn.x, intent.turn.y);
        if intent.jump {
            self.wants_jump = EARLY_JUMP;
        }
        self.owed += dt.max(0.0);
        let mut ticks = 0;
        while self.owed >= TICK * 0.999 && ticks < MOST_TICKS {
            self.owed = (self.owed - TICK).max(0.0);
            self.tick(intent);
            ticks += 1;
        }
        if ticks == MOST_TICKS {
            self.owed = 0.0;
        }
        self.film(dt, aspect);
    }

    fn wish(&self, intent: Intent) -> Vec3 {
        let ahead = flat(self.shot.target - self.shot.eye);
        let ahead = if ahead.length() > 0.05 {
            ahead.normalize()
        } else {
            flat(self.shot.up).normalize_or(Vec3::NEG_Z)
        };
        let right = ahead.cross(Vec3::Y);
        (right * intent.walk.x + ahead * intent.walk.y).clamp_length_max(1.0)
    }

    fn tick(&mut self, intent: Intent) {
        self.time += TICK;
        self.safe = (self.safe - TICK).max(0.0);
        self.emitter.step(TICK);
        for (_, squash) in &mut self.springs {
            *squash += (1.0 - *squash) * 0.12;
        }
        for mover in &mut self.movers {
            mover.before = mover.at;
            mover.at = match mover.platform {
                Some(platform) => self
                    .physics
                    .platform_position(platform)
                    .map_or(mover.at, |p| p + Vec3::Y * PLATFORM_HALF.y),
                None => mover.path(self.time),
            };
        }
        self.walk_foes();
        let playing = self.playing();
        if playing {
            self.clock += TICK;
        } else {
            self.since_end += TICK;
        }
        let intent = if playing { intent } else { Intent::default() };
        self.steer(intent);
        self.physics.advance(TICK);
        self.before = self.feet;
        if let Some(pose) = self.physics.current(self.hero) {
            self.feet = pose.translation - Vec3::Y * FEET;
        }
        let was = self.grounded;
        self.grounded = self.physics.grounded(self.hero) && self.rise <= 0.0;
        if self.grounded {
            if !was && self.rise < -4.0 {
                self.happened.push(Happened::Landed);
                self.burst(self.feet, 3, 6);
            }
            self.in_air = 0.0;
            self.second = false;
            self.leaping = false;
        } else {
            self.in_air += TICK;
        }
        if playing {
            self.meet();
        }
    }

    fn steer(&mut self, intent: Intent) {
        let wish = self.wish(intent) * RUN;
        let grip = if self.grounded { GRIP } else { AIR_GRIP };
        self.speed += (wish - self.speed) * (1.0 - (-grip * TICK).exp());
        if self.view == View::Eyes {
            self.facing = self.yaw;
        } else if wish.length() > 0.2 {
            let towards = (-wish.x).atan2(-wish.z);
            let away = (towards - self.facing + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
            self.facing += away * (1.0 - (-16.0 * TICK).exp());
        }
        self.stride += flat(self.speed).length() * TICK;
        self.wants_jump = (self.wants_jump - TICK).max(0.0);
        if self.wants_jump > 0.0 && self.in_air < LATE_JUMP && self.rise <= 0.0 {
            self.leap(JUMP, true);
            self.happened.push(Happened::Jumped);
        } else if self.wants_jump > 0.0 && !self.second && self.in_air >= LATE_JUMP {
            self.leap(SECOND_JUMP, true);
            self.second = true;
            self.burst(self.feet, 3, 8);
            self.happened.push(Happened::Jumped);
        } else if self.grounded {
            self.rise = -PRESS;
        } else {
            let cut = self.leaping && self.rise > 0.0 && !intent.hold;
            let pull = PULL * if cut { LET_GO_PULL } else { 1.0 };
            self.rise = (self.rise - pull * TICK).max(-FASTEST_FALL);
        }
        let velocity = self.speed + Vec3::Y * self.rise;
        self.physics.walk(self.hero, velocity);
    }

    fn leap(&mut self, speed: f32, leaping: bool) {
        self.rise = speed;
        self.leaping = leaping;
        self.wants_jump = 0.0;
        self.grounded = false;
        self.in_air = LATE_JUMP;
    }

    fn walk_foes(&mut self) {
        for foe in &mut self.foes {
            foe.before = foe.at;
            if let Some(since) = &mut foe.flat {
                *since += TICK;
                continue;
            }
            let ahead = foe.at + Vec3::X * foe.heading * 0.6;
            let blocked = self.trees.iter().any(|t| near(*t, ahead, 0.6, 1.0))
                || (self.course.height(ahead) - foe.at.y).abs() > 0.1;
            if blocked {
                foe.heading = -foe.heading;
            } else {
                foe.at.x += foe.heading * FOE_SPEED * TICK;
            }
        }
    }

    fn meet(&mut self) {
        let feet = self.feet;
        let middle = feet + Vec3::Y * FEET;
        for event in self.physics.take_trigger_events() {
            let TriggerEvent::Entered(trigger, body) = event else {
                continue;
            };
            if body != self.hero {
                continue;
            }
            let coin = self
                .coins
                .iter_mut()
                .find(|c| c.trigger == Some(trigger) && !c.taken);
            if let Some(coin) = coin {
                let at = coin.at;
                coin.taken = true;
                self.burst(at + Vec3::Y * FEET, 0, 8);
                self.happened.push(Happened::Coin);
            }
            let jewel = self
                .jewels
                .iter_mut()
                .find(|j| j.trigger == Some(trigger) && !j.taken);
            if let Some(jewel) = jewel {
                let at = jewel.at;
                jewel.taken = true;
                self.burst(at + Vec3::Y * FEET, 1, 16);
                self.happened.push(Happened::Jewel);
            }
            let flag = self
                .flags
                .iter_mut()
                .find(|f| f.trigger == Some(trigger) && !f.taken);
            if let Some(flag) = flag {
                let at = flag.at;
                flag.taken = true;
                self.home = at;
                self.burst(at + Vec3::Y, 2, 12);
                self.happened.push(Happened::Checkpoint);
            }
        }
        for i in 0..self.springs.len() {
            if self.rise <= 0.0 && near(self.springs[i].0, feet, 0.65, 0.45) {
                self.springs[i].1 = 0.3;
                self.leap(BOUNCE, false);
                self.second = false;
                self.happened.push(Happened::Bounced);
            }
        }
        for i in 0..self.foes.len() {
            let foe = &self.foes[i];
            if foe.flat.is_some() || !near(foe.at, feet, FOE_REACH, 0.8) {
                continue;
            }
            if self.rise < -1.5 && feet.y > foe.at.y + 0.2 {
                let at = foe.at;
                self.foes[i].flat = Some(0.0);
                self.leap(STOMP, false);
                self.second = false;
                self.burst(at + Vec3::Y * 0.4, 2, 12);
                self.happened.push(Happened::Stomped);
            } else if self.safe <= 0.0 {
                self.knock(self.foes[i].at);
            }
        }
        let sharp = self
            .spikes
            .iter()
            .copied()
            .find(|s| near(*s, feet, 0.7, 0.35))
            .or_else(|| {
                self.movers
                    .iter()
                    .filter(|m| m.kind == MoverKind::Saw)
                    .map(|m| m.at)
                    .find(|at| near(*at, middle, 0.75, 0.8))
            });
        if let Some(at) = sharp.filter(|_| self.safe <= 0.0) {
            self.knock(at);
        }
        if near(self.goal, feet, 1.0, 1.6) && self.playing() {
            self.outcome = Outcome::Won;
            self.burst(self.goal + Vec3::Y, 0, 24);
            self.happened.push(Happened::Won);
        }
        if feet.y < SEA + DROWNED && self.playing() {
            self.burst(Vec3::new(feet.x, SEA, feet.z), 4, 16);
            self.hurt(true);
            if self.playing() {
                self.put(self.home);
            }
        }
    }

    fn knock(&mut self, from: Vec3) {
        let away = flat(self.feet - from).normalize_or(Vec3::Z);
        self.burst(self.feet + Vec3::Y * 0.5, 2, 10);
        self.hurt(false);
        self.speed = away * RUN * 1.2;
        self.leap(4.5, false);
    }

    fn rig_now(&self) -> Box<dyn Rig> {
        if self.showing {
            let (width, depth) = self.course.ground.size();
            return Box::new(Orbit {
                yaw: self.time * 0.12,
                pitch: 0.42,
                distance: width.max(depth) * 0.62,
                offset: Vec3::ZERO,
                ..Orbit::default()
            });
        }
        match self.view {
            View::Chase => Box::new(ThirdPerson {
                yaw: self.yaw,
                pitch: self.pitch,
                distance: 6.5,
                height: 0.8,
                shoulder: Vec2::ZERO,
                ..ThirdPerson::default()
            }),
            View::Above => Box::new(TopDown {
                yaw: self.yaw,
                tilt: 0.35,
                distance: 13.0,
                ..TopDown::default()
            }),
            View::Eyes => Box::new(FirstPerson {
                eye_height: 0.7,
                ..FirstPerson::default()
            }),
        }
    }

    pub fn film(&mut self, dt: f32, aspect: f32) {
        let rotation = if self.view == View::Eyes {
            Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(0.35 - self.pitch)
        } else {
            Quat::from_rotation_y(self.facing)
        };
        let subject = Subject {
            position: if self.showing {
                Vec3::Y
            } else {
                self.hero().max(Vec3::new(f32::MIN, SEA + 2.0, f32::MIN))
            },
            rotation,
        };
        let rig = self.rig_now();
        let physics = &self.physics;
        let showing = self.showing;
        let mut shot = self
            .camera
            .step(rig.as_ref(), &subject, dt, |from, to, radius| {
                if showing {
                    None
                } else {
                    physics.cast_fixed(from, to, radius)
                }
            });
        let narrow = (1.0 / aspect.max(0.1)).max(1.0).powf(0.6);
        shot.fov_y = 2.0 * ((shot.fov_y * 0.5).tan() * narrow).atan();
        self.shot = shot;
    }
}
