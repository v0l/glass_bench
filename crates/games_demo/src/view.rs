use crate::world::{BALL, Demo, RigKind, World};
use glasswork::Renderer;
use glasswork::render::TextureLayers;
use glasswork_3d::{
    Camera, Environment, EnvironmentLight, Material, Pbr, Renderer3d, Scene, Surface, Vantage,
    Viewer,
};
use glasswork_game::glam::{Quat, Vec3};
use std::sync::Arc;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Look {
    #[default]
    Matte,
    Shiny,
    Glow,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Paint {
    look: Look,
    colour: [u8; 3],
}

impl Material for Paint {
    fn pbr(&self) -> Pbr {
        let (roughness, shine) = match self.look {
            Look::Matte => (0.7, 0.0),
            Look::Shiny => (0.2, 0.0),
            Look::Glow => (0.35, 0.7),
        };
        Pbr {
            roughness,
            emission: self.colour.map(|c| f32::from(c) / 255.0 * shine),
            ..Pbr::default()
        }
    }
}

fn paint(look: Look, colour: [f32; 3]) -> Paint {
    Paint {
        look,
        colour: colour.map(|c| (c * 255.0) as u8),
    }
}

struct Shapes {
    surfaces: Vec<Surface<Paint>>,
    at: Vec3,
    turned: Quat,
}

impl Shapes {
    fn axes(&self, rotation: Quat, half: Vec3) -> [[f32; 3]; 3] {
        let turned = self.turned * rotation;
        [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z].map(|a| (turned * a).to_array())
    }

    fn cube(&mut self, at: Vec3, rotation: Quat, half: Vec3, look: Look, colour: [f32; 3]) {
        let centre = (self.at + self.turned * at).to_array();
        let axes = self.axes(rotation, half);
        let material = paint(look, colour);
        self.surfaces
            .push(Surface::cuboid(centre, axes, colour, material));
    }

    fn ball(&mut self, at: Vec3, rotation: Quat, half: Vec3, look: Look, colour: [f32; 3]) {
        let centre = (self.at + self.turned * at).to_array();
        let axes = self.axes(rotation, half);
        let material = paint(look, colour);
        self.surfaces
            .push(Surface::ellipsoid(centre, axes, colour, material));
    }

    fn place(&mut self, at: Vec3, turned: Quat) {
        self.at = at;
        self.turned = turned;
    }
}

const SKIN: [f32; 3] = [1.0, 0.78, 0.6];
const SHIRT: [f32; 3] = [0.1, 0.55, 0.95];
const TROUSERS: [f32; 3] = [0.12, 0.16, 0.34];
const CAP: [f32; 3] = [0.95, 0.2, 0.25];
const DARK: [f32; 3] = [0.03, 0.03, 0.05];
const WHITE: [f32; 3] = [0.95, 0.95, 0.95];
const GOLD: [f32; 3] = [1.0, 0.78, 0.15];
const GEM: [f32; 3] = [0.15, 0.95, 0.85];
const RED: [f32; 3] = [0.95, 0.15, 0.2];

fn eyes(s: &mut Shapes, height: f32, front: f32, apart: f32, size: f32) {
    for side in [-apart, apart] {
        let white = Vec3::new(side, height, -front);
        s.ball(white, Quat::IDENTITY, Vec3::splat(size), Look::Matte, WHITE);
        let pupil = white + Vec3::NEG_Z * size * 0.8;
        s.ball(
            pupil,
            Quat::IDENTITY,
            Vec3::splat(size * 0.55),
            Look::Shiny,
            DARK,
        );
    }
}

fn runner(s: &mut Shapes, stride: f32, moving: bool) {
    let swing = if moving {
        (stride * 3.2).sin() * 0.8
    } else {
        0.0
    };
    let bob = if moving {
        (stride * 6.4).sin().abs() * 0.07
    } else {
        0.0
    };
    let limb = |s: &mut Shapes, hip: Vec3, angle: f32, length: f32, wide: f32, colour| {
        let turn = Quat::from_rotation_x(angle);
        let middle = hip + turn * Vec3::NEG_Y * length * 0.5;
        let half = Vec3::new(wide, length * 0.55, wide);
        s.ball(middle, turn, half, Look::Matte, colour);
    };
    for side in [-1.0f32, 1.0] {
        let hip = Vec3::new(side * 0.17, 0.55, 0.0);
        limb(s, hip, swing * side, 0.55, 0.14, TROUSERS);
        let shoulder = Vec3::new(side * 0.4, 1.05 + bob, 0.0);
        limb(s, shoulder, -swing * side, 0.5, 0.1, SHIRT);
    }
    s.ball(
        Vec3::new(0.0, 0.85 + bob, 0.0),
        Quat::IDENTITY,
        Vec3::new(0.34, 0.42, 0.28),
        Look::Matte,
        SHIRT,
    );
    let head = Vec3::new(0.0, 1.48 + bob, 0.0);
    s.ball(head, Quat::IDENTITY, Vec3::splat(0.34), Look::Matte, SKIN);
    s.ball(
        head + Vec3::Y * 0.17,
        Quat::IDENTITY,
        Vec3::new(0.36, 0.23, 0.36),
        Look::Matte,
        CAP,
    );
    s.ball(
        head + Vec3::new(0.0, 0.17, -0.32),
        Quat::IDENTITY,
        Vec3::new(0.2, 0.04, 0.18),
        Look::Matte,
        CAP,
    );
    eyes(s, 1.48 + bob, 0.29, 0.12, 0.08);
}

fn car(s: &mut Shapes, stride: f32) {
    let body = Vec3::new(0.45, 0.25, 0.75);
    s.ball(Vec3::Y * 0.45, Quat::IDENTITY, body, Look::Shiny, RED);
    s.ball(
        Vec3::new(0.0, 0.66, 0.1),
        Quat::IDENTITY,
        Vec3::new(0.32, 0.25, 0.35),
        Look::Shiny,
        [0.6, 0.85, 1.0],
    );
    let spin = Quat::from_rotation_x(-stride * 3.0);
    for x in [-0.45, 0.45] {
        for z in [-0.45, 0.45] {
            let hub = Vec3::new(x, 0.26, z);
            s.ball(hub, spin, Vec3::new(0.14, 0.26, 0.26), Look::Matte, DARK);
            s.cube(hub, spin, Vec3::new(0.15, 0.15, 0.04), Look::Shiny, WHITE);
        }
    }
    for x in [-0.22, 0.22] {
        let lamp = Vec3::new(x, 0.48, -0.72);
        s.ball(lamp, Quat::IDENTITY, Vec3::splat(0.08), Look::Glow, GOLD);
    }
}

fn slime(s: &mut Shapes, time: f32) {
    let squash = (time * 7.0).sin() * 0.08;
    let half = Vec3::new(0.55 - squash, 0.45 + squash, 0.55 - squash);
    s.ball(
        Vec3::Y * half.y,
        Quat::IDENTITY,
        half,
        Look::Shiny,
        [0.75, 0.1, 0.55],
    );
    eyes(s, half.y * 1.3, half.z * 0.8, 0.18, 0.13);
}

fn gem(s: &mut Shapes, time: f32) {
    let spin = Quat::from_rotation_y(time * 2.5)
        * Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)
        * Quat::from_rotation_x(std::f32::consts::FRAC_PI_4);
    let lift = 0.8 + (time * 3.0).sin() * 0.12;
    s.cube(Vec3::Y * lift, spin, Vec3::splat(0.26), Look::Glow, GEM);
}

fn ground(s: &mut Shapes, world: &World) {
    let (width, depth) = world.level.size();
    let (one, other) = match world.demo {
        Demo::Walk => ([0.36, 0.72, 0.3], [0.31, 0.64, 0.27]),
        Demo::Sandbox => ([0.86, 0.66, 0.42], [0.78, 0.58, 0.36]),
        Demo::Map => ([0.3, 0.32, 0.38], [0.27, 0.29, 0.35]),
    };
    let cell = 2.0;
    let columns = (width / cell).ceil() as usize;
    let rows = (depth / cell).ceil() as usize;
    for row in 0..rows {
        for column in 0..columns {
            let half = Vec3::new(cell * 0.5, 0.25, cell * 0.5);
            let at = Vec3::new(
                column as f32 * cell - width * 0.5 + half.x,
                -half.y,
                row as f32 * cell - depth * 0.5 + half.z,
            );
            let colour = if (row + column) % 2 == 0 { one } else { other };
            s.cube(at, Quat::IDENTITY, half, Look::Matte, colour);
        }
    }
}

fn blocks(s: &mut Shapes, world: &World) {
    for solid in &world.solids {
        let Some(pose) = world.physics.pose(solid.body) else {
            continue;
        };
        let (at, half) = (pose.translation, solid.half);
        s.cube(at, pose.rotation, half, Look::Matte, solid.colour);
        let lid = Vec3::new(half.x + 0.06, 0.1, half.z + 0.06);
        let top = at + Vec3::Y * (half.y - 0.04);
        let light = solid.colour.map(|c| (c * 1.35).min(1.0));
        s.cube(top, pose.rotation, lid, Look::Matte, light);
    }
}

fn scene(world: &World) -> Scene<Paint> {
    let mut s = Shapes {
        surfaces: Vec::new(),
        at: Vec3::ZERO,
        turned: Quat::IDENTITY,
    };
    ground(&mut s, world);
    blocks(&mut s, world);
    for cube in &world.cubes {
        if let Some(pose) = world.physics.pose(cube.solid.body) {
            let look = if cube.down { Look::Matte } else { Look::Shiny };
            let colour = if cube.down {
                cube.solid.colour.map(|c| c * 0.35)
            } else {
                cube.solid.colour
            };
            let half = cube.solid.half * 0.97;
            s.cube(pose.translation, pose.rotation, half, look, colour);
        }
    }
    for ball in &world.balls {
        if let Some(pose) = world.physics.pose(*ball) {
            let half = Vec3::splat(BALL);
            s.ball(
                pose.translation,
                pose.rotation,
                half,
                Look::Shiny,
                [0.16, 0.18, 0.25],
            );
        }
    }
    for at in &world.gems {
        s.place(*at, Quat::IDENTITY);
        gem(&mut s, world.time);
    }
    for guard in &world.guards {
        let facing = -guard.heading * std::f32::consts::FRAC_PI_4;
        s.place(guard.at, Quat::from_rotation_y(facing));
        slime(&mut s, world.time);
    }
    if let Some(at) = world.target() {
        s.place(at, Quat::IDENTITY);
        let pulse = 1.0 + (world.time * 5.0).sin() * 0.15;
        let pad = Vec3::new(1.2 * pulse, 0.05, 1.2 * pulse);
        s.ball(Vec3::Y * 0.05, Quat::IDENTITY, pad, Look::Glow, GOLD);
        let spin = Quat::from_rotation_y(world.time * 2.0);
        let parcel = Vec3::Y * (1.3 + (world.time * 3.0).sin() * 0.2);
        s.cube(parcel, spin, Vec3::splat(0.4), Look::Glow, GOLD);
        s.cube(parcel, spin, Vec3::new(0.42, 0.42, 0.09), Look::Shiny, RED);
    }
    if world.demo != Demo::Sandbox && world.rig != RigKind::FirstPerson {
        let feet = world.player();
        let turned = Quat::from_rotation_y(world.facing());
        s.place(feet, turned);
        let blink = world.rules.safe() && (world.time * 12.0).sin() < 0.0;
        match world.demo {
            Demo::Map => car(&mut s, world.stride),
            _ if !blink => {
                let moving = world.rules.playing() && world.moving;
                runner(&mut s, world.stride, moving);
            }
            _ => {}
        }
    }
    if let (Some(to), Demo::Map) = (world.destination, world.demo) {
        s.place(to, Quat::IDENTITY);
        let dot = Vec3::new(0.3, 0.05, 0.3);
        s.ball(Vec3::Y * 0.05, Quat::IDENTITY, dot, Look::Glow, WHITE);
    }
    s.place(Vec3::ZERO, Quat::IDENTITY);
    for spark in &world.sparks {
        let colour = if spark.gold { GOLD } else { RED };
        let half = Vec3::splat(0.05 + spark.life * 0.12);
        s.cube(spark.at, Quat::IDENTITY, half, Look::Glow, colour);
    }
    let (width, depth) = world.level.size();
    Scene {
        surfaces: s.surfaces,
        radius: width.max(depth),
        ..Default::default()
    }
}

fn sky(demo: Demo) -> Environment {
    const WIDE: usize = 64;
    const HIGH: usize = 32;
    let (top, horizon) = match demo {
        Demo::Walk => ([0.18, 0.45, 0.95], [0.75, 0.9, 1.0]),
        Demo::Sandbox => ([0.3, 0.18, 0.55], [1.0, 0.62, 0.45]),
        Demo::Map => ([0.25, 0.5, 0.9], [0.85, 0.9, 1.0]),
    };
    let ground = match demo {
        Demo::Walk => [0.16, 0.34, 0.15],
        Demo::Sandbox => [0.42, 0.3, 0.2],
        Demo::Map => [0.16, 0.18, 0.24],
    };
    let mut rgb = Vec::with_capacity(WIDE * HIGH);
    for y in 0..HIGH {
        let theta = (y as f32 + 0.5) / HIGH as f32 * std::f32::consts::PI;
        for x in 0..WIDE {
            let phi = (x as f32 + 0.5) / WIDE as f32 * std::f32::consts::TAU;
            let way = Vec3::new(
                theta.sin() * phi.cos(),
                theta.sin() * phi.sin(),
                theta.cos(),
            );
            let height = way.y;
            let sun = way.distance(Vec3::new(0.4, 0.75, 0.55).normalize());
            let glare = if sun < 0.2 { 6.0 } else { 0.0 };
            let pixel = std::array::from_fn(|i| {
                let base = if height > -0.05 {
                    horizon[i] + (top[i] - horizon[i]) * height.max(0.0).sqrt()
                } else {
                    ground[i]
                };
                base + glare
            });
            rgb.push(pixel);
        }
    }
    Environment::new(WIDE, HIGH, rgb)
}

pub struct View {
    renderer: Renderer3d,
    layers: TextureLayers,
    skies: [EnvironmentLight; 3],
    target: Option<([u32; 2], wgpu::TextureView)>,
    shown: bool,
}

impl View {
    pub fn new(r: &Renderer) -> View {
        View {
            renderer: Renderer3d::new(&r.gpu.adapter, &r.gpu.device, &r.gpu.queue),
            layers: TextureLayers::new(&r.gpu.device),
            skies: Demo::ALL.map(|d| EnvironmentLight::new(Arc::new(sky(d)))),
            target: None,
            shown: false,
        }
    }

    pub fn hide(&mut self, r: &mut Renderer) {
        if self.shown {
            r.set_video(None);
            self.shown = false;
        }
    }

    pub fn paint(
        &mut self,
        r: &mut Renderer,
        world: &World,
        size: [u32; 2],
    ) -> Result<(), &'static str> {
        let fits = self.target.as_ref().is_some_and(|(s, _)| *s == size);
        if !fits {
            self.hide(r);
            let target = r
                .gpu
                .device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("games demo"),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: glasswork_3d::FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default());
            self.target = Some((size, target));
        }
        let Some((_, target)) = &self.target else {
            return Ok(());
        };
        let shot = world.shot;
        let vantage = Vantage {
            eye: shot.eye.to_array(),
            target: shot.target.to_array(),
            up: shot.up.to_array(),
            fov_y: shot.fov_y,
            near: 0.1,
            far: 200.0,
        };
        let viewer = Viewer::new(Arc::new(scene(world)), Camera::default())
            .vantage(Some(vantage))
            .environment(Some(self.skies[world.demo as usize].clone()));
        self.renderer.render(&viewer, target, size)?;
        if !self.shown {
            r.set_video(Some(Arc::new(self.layers.layer(&r.gpu.device, target))));
            self.shown = true;
        }
        Ok(())
    }
}
