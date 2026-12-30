use crate::course::MoverKind;
use crate::world::{Outcome, PLATFORM_HALF, SEA, View as Eye, World};
use anyhow::{Context, Result};
use glasswork::Renderer;
use glasswork::render::TextureLayers;
use glasswork_3d::{
    Camera, Effects, Environment, EnvironmentLight, Light, Lighting, LoadOptions, Look, Mixer,
    Model, ModelMaterial, Pbr, Playback, Posed, Renderer3d, Scene, Style, Surface, Vantage, Viewer,
};
use glasswork_game::glam::{Mat3, Mat4, Quat, Vec3};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

macro_rules! kit {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../assets/", $name, ".glb")))),*]
    };
}

const KIT: &[(&str, &[u8])] = kit![
    "character_oobi",
    "character_oozi",
    "block_grass_large",
    "block_snow_large",
    "block_moving_blue",
    "coin_gold",
    "jewel",
    "star",
    "flag",
    "spring",
    "saw",
    "trap_spikes",
    "tree",
    "tree_pine",
    "tree_snow",
    "tree_pine_snow",
    "rocks",
    "flowers",
    "mushrooms",
    "grass",
];
const SPARKS: usize = 24;
const SPARK_COLOURS: [[f32; 3]; 5] = [
    [1.0, 0.72, 0.12],
    [0.2, 0.75, 1.0],
    [0.95, 0.3, 0.3],
    [0.9, 0.95, 0.9],
    [0.6, 0.85, 1.0],
];
const SHORE: f32 = 26.0;
const FOE: [f32; 3] = [0.85, 0.12, 0.16];
const FADE: f32 = 0.12;

fn drawn(v: Vec3) -> Vec3 {
    Vec3::new(v.x, -v.z, v.y)
}

fn played(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.z, -v.y)
}

fn matrix(at: Vec3, turned: Quat, size: Vec3) -> Mat4 {
    let upright = Mat4::from_rotation_x(PI * 0.5);
    let own = Mat4::from_scale_rotation_translation(size, turned, at);
    upright * own * upright.inverse()
}

fn look(at: Vec3, turned: Quat, size: Vec3) -> Look {
    Look {
        placement: matrix(at, turned, size).to_cols_array(),
        ..Look::default()
    }
}

fn paint(roughness: f32, glow: [f32; 3]) -> ModelMaterial {
    ModelMaterial {
        pbr: Pbr {
            roughness,
            emission: glow,
            ..Pbr::default()
        },
        ..ModelMaterial::default()
    }
}

fn scattered(x: i32, z: i32, salt: i32) -> f32 {
    let mut n = (x * 374_761 + z * 668_265 + salt * 974_711) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

fn faceted(triangles: impl IntoIterator<Item = [Vec3; 3]>) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    for [a, b, c] in triangles {
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Y).to_array();
        for p in [a, b, c] {
            positions.push(p.to_array());
            normals.push(normal);
        }
    }
    (positions, normals)
}

struct Stage {
    scene: Scene<ModelMaterial>,
    groups: usize,
}

impl Stage {
    fn group(&mut self) -> usize {
        self.groups += 1;
        self.groups - 1
    }

    fn add(&mut self, model: &Model, group: usize, place: impl Fn(Vec3) -> Vec3, turned: Mat3) {
        let rest = model.rig.solve(&model.rig.rest());
        for (i, surface) in model.surfaces.iter().enumerate() {
            let (positions, normals) = rest
                .shape(i)
                .unwrap_or_else(|| (surface.positions.clone(), surface.normals.clone()));
            self.shape(Surface {
                positions: positions
                    .into_iter()
                    .map(|p| place(played(Vec3::from(p))).to_array())
                    .collect(),
                normals: normals
                    .into_iter()
                    .map(|n| {
                        (turned * played(Vec3::from(n)))
                            .normalize_or(Vec3::Y)
                            .to_array()
                    })
                    .collect(),
                uvs: surface.uvs.clone(),
                colours: surface.colours.clone(),
                colour: surface.colour,
                texture: surface.texture.map(|_| 0),
                material: surface.material,
                group,
                ..Surface::default()
            });
        }
    }

    fn prop(&mut self, model: &Model, at: Vec3, yaw: f32, size: f32) {
        let turned = Quat::from_rotation_y(yaw);
        self.add(
            model,
            0,
            |p| at + turned * (p * size),
            Mat3::from_quat(turned),
        );
    }

    fn moving(&mut self, model: &Model) -> usize {
        let group = self.group();
        self.add(model, group, |p| p, Mat3::IDENTITY);
        group
    }

    fn actor(&mut self, model: &Model, tint: Option<[f32; 3]>) -> (usize, usize) {
        let group = self.group();
        let first = self.scene.surfaces.len();
        for surface in &model.surfaces {
            let mut own = Surface {
                texture: surface.texture.map(|_| 0),
                group,
                ..surface.clone()
            };
            if let Some(tint) = tint {
                own.colour = tint;
                own.material.tinted = true;
            }
            self.scene.surfaces.push(own);
        }
        (group, first)
    }

    fn shape(&mut self, mut surface: Surface<ModelMaterial>) {
        for v in surface.positions.iter_mut().chain(&mut surface.normals) {
            *v = drawn(Vec3::from(*v)).to_array();
        }
        self.scene.surfaces.push(surface);
    }
}

struct Actor {
    group: usize,
    first: usize,
    mixer: Mixer,
    clip: &'static str,
}

impl Actor {
    fn play(&mut self, model: &Model, clip: &'static str, speed: f32) {
        if self.clip == clip {
            return;
        }
        self.clip = clip;
        if let Some(found) = model.clip(clip) {
            let playback = Playback {
                looped: !matches!(clip, "jump" | "die"),
                speed,
                fade: FADE,
                ..Playback::default()
            };
            self.mixer.play(found.clone(), playback);
        }
    }

    fn pose(&mut self, model: &Model, dt: f32) -> Posed {
        self.mixer.advance(dt);
        let mut pose = model.rig.rest();
        self.mixer.apply(&mut pose);
        model.rig.solve(&pose).at_surface(self.first)
    }
}

struct Built {
    scene: Arc<Scene<ModelMaterial>>,
    groups: usize,
    hero: Actor,
    foes: Vec<Actor>,
    coins: Vec<usize>,
    jewels: Vec<usize>,
    movers: Vec<usize>,
    flags: Vec<usize>,
    springs: Vec<usize>,
    goal: usize,
    blob: usize,
    sparks: Vec<Vec<usize>>,
}

fn island(stage: &mut Stage, world: &World, kit: &BTreeMap<&'static str, Model>) {
    let snow = world.course.snow;
    let block = &kit[if snow {
        "block_snow_large"
    } else {
        "block_grass_large"
    }];
    let busy: Vec<Vec3> = world
        .trees
        .iter()
        .chain(&world.spikes)
        .copied()
        .chain(world.springs.iter().map(|(at, _)| *at))
        .chain(world.flags.iter().map(|f| f.at))
        .chain([world.goal])
        .collect();
    for (i, solid) in world.course.ground.blocks().into_iter().enumerate() {
        let top = solid.center.with_y(solid.half.y * 2.0);
        let deep = top.y - 1.0 - (SEA - 1.0);
        stage.add(
            block,
            0,
            |p| top + Vec3::new(p.x, p.y - 1.0 - if p.y < 0.4 { deep } else { 0.0 }, p.z),
            Mat3::IDENTITY,
        );
        let (x, z) = (top.x as i32, top.z as i32);
        if busy.iter().any(|b| b.distance(top) < 1.0) {
            continue;
        }
        let corner = |salt| {
            Vec3::new(
                0.72 * (scattered(x, z, salt) - 0.5).signum(),
                0.0,
                0.72 * (scattered(x, z, salt + 1) - 0.5).signum(),
            )
        };
        let growing = match (snow, (scattered(x, z, 7) * 6.0) as u32) {
            (false, 0 | 1) => "grass",
            (false, 2) => "flowers",
            (false, 3) => "mushrooms",
            (_, 4) => "rocks",
            _ => continue,
        };
        let yaw = scattered(x, z, 9) * TAU;
        stage.prop(&kit[growing], top + corner(i as i32), yaw, 0.7);
    }
    for at in &world.trees {
        let pine = scattered(at.x as i32, at.z as i32, 3) > 0.5;
        let kind = match (snow, pine) {
            (false, false) => "tree",
            (false, true) => "tree_pine",
            (true, false) => "tree_snow",
            (true, true) => "tree_pine_snow",
        };
        let yaw = scattered(at.x as i32, at.z as i32, 5) * TAU;
        stage.prop(&kit[kind], *at, yaw, 1.0);
    }
    for at in &world.spikes {
        stage.prop(&kit["trap_spikes"], *at, 0.0, 2.2);
    }
}

fn scenery(stage: &mut Stage, world: &World, kit: &BTreeMap<&'static str, Model>) {
    let (width, depth) = world.course.ground.size();
    let snow = world.course.snow;
    let side = 5.0;
    let across = ((width * 0.5 + 90.0) / side) as i32;
    let along = ((depth * 0.5 + 90.0) / side) as i32;
    let wave = |x: i32, z: i32| {
        Vec3::new(
            (x as f32 + scattered(x, z, 21) * 0.6) * side,
            SEA + scattered(x, z, 22) * 0.55 - 0.3,
            (z as f32 + scattered(x, z, 23) * 0.6) * side,
        )
    };
    let water = (-across..across).flat_map(|x| {
        (-along..along).flat_map(move |z| {
            let (a, b) = (wave(x, z), wave(x + 1, z));
            let (c, d) = (wave(x, z + 1), wave(x + 1, z + 1));
            [[a, c, b], [b, c, d]]
        })
    });
    let (positions, normals) = faceted(water);
    stage.shape(Surface {
        positions,
        normals,
        colour: if snow {
            [0.12, 0.36, 0.56]
        } else {
            [0.04, 0.4, 0.58]
        },
        material: paint(0.35, [0.0; 3]),
        ..Surface::default()
    });
    let cloud = paint(0.95, [0.12; 3]);
    let far = [width * 0.5 + SHORE, depth * 0.5 + SHORE];
    for i in 0..14 {
        let turn = (i as f32 + scattered(i, 1, 31) * 0.7) / 14.0 * TAU;
        let out = 1.0 + scattered(i, 2, 32) * 0.7;
        let at = Vec3::new(
            turn.cos() * far[0] * out,
            7.0 + scattered(i, 3, 33) * 11.0,
            turn.sin() * far[1] * out,
        );
        for puff in 0..4 {
            let size = 1.8 + scattered(i, puff, 34) * 1.8;
            let shift = Vec3::new(puff as f32 * 2.6 - 4.0, scattered(i, puff, 35), 0.0);
            let turned = Quat::from_rotation_y(turn);
            let round: Surface<ModelMaterial> = Surface::ellipsoid(
                (at + turned * shift).to_array(),
                [[size, 0.0, 0.0], [0.0, size * 0.7, 0.0], [0.0, 0.0, size]],
                [0.95, 0.97, 1.0],
                cloud,
            );
            let flat = round
                .positions
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(Vec3::from));
            let (positions, normals) = faceted(flat);
            stage.shape(Surface {
                positions,
                normals,
                uvs: Vec::new(),
                ..round
            });
        }
    }
    let block = &kit[if snow {
        "block_snow_large"
    } else {
        "block_grass_large"
    }];
    let trees = if snow {
        ["tree_snow", "tree_pine_snow"]
    } else {
        ["tree", "tree_pine"]
    };
    for i in 0..10 {
        let turn = (i as f32 + scattered(i, 4, 41) * 0.8) / 10.0 * TAU;
        let out = 0.62 + scattered(i, 5, 42) * 0.5;
        let size = 1.5 + scattered(i, 6, 43) * 2.5;
        let at = Vec3::new(
            turn.cos() * far[0] * out,
            SEA - 0.3,
            turn.sin() * far[1] * out,
        );
        stage.add(
            block,
            0,
            |p| at + Vec3::new(p.x * size, p.y * size * 0.8, p.z * size),
            Mat3::IDENTITY,
        );
        let top = at + Vec3::Y * size * 0.8;
        stage.prop(&kit[trees[i as usize % 2]], top, turn, 0.8 + size * 0.25);
        stage.prop(
            &kit["rocks"],
            top + Vec3::new(size * 0.5, 0.0, 0.3),
            turn,
            size * 0.5,
        );
    }
}

fn build(world: &World, kit: &BTreeMap<&'static str, Model>) -> Built {
    let (width, depth) = world.course.ground.size();
    let mut stage = Stage {
        scene: Scene {
            images: kit["coin_gold"].images.clone(),
            radius: width.max(depth) * 0.5 + SHORE,
            ..Scene::default()
        },
        groups: 1,
    };
    island(&mut stage, world, kit);
    scenery(&mut stage, world, kit);
    let actor = |stage: &mut Stage, name: &str, tint| {
        let (group, first) = stage.actor(&kit[name], tint);
        Actor {
            group,
            first,
            mixer: Mixer::default(),
            clip: "",
        }
    };
    let hero = actor(&mut stage, "character_oobi", None);
    let foes = world
        .foes
        .iter()
        .map(|_| actor(&mut stage, "character_oozi", Some(FOE)))
        .collect();
    let mut each = |name: &str, count: usize| -> Vec<usize> {
        (0..count).map(|_| stage.moving(&kit[name])).collect()
    };
    let coins = each("coin_gold", world.coins.len());
    let jewels = each("jewel", world.jewels.len());
    let flags = each("flag", world.flags.len());
    let springs = each("spring", world.springs.len());
    let goal = each("star", 1)[0];
    let movers = world
        .movers
        .iter()
        .map(|m| match m.kind {
            MoverKind::Platform => each("block_moving_blue", 1)[0],
            MoverKind::Saw => each("saw", 1)[0],
        })
        .collect();
    let blob = stage.group();
    let mut shadow: Surface<ModelMaterial> = Surface::ellipsoid(
        [0.0; 3],
        [[1.0, 0.0, 0.0], [0.0, 0.03, 0.0], [0.0, 0.0, 1.0]],
        [0.02, 0.05, 0.08],
        paint(1.0, [0.0; 3]),
    );
    shadow.group = blob;
    stage.shape(shadow);
    let sparks = SPARK_COLOURS
        .iter()
        .map(|colour| {
            (0..SPARKS)
                .map(|_| {
                    let group = stage.group();
                    let mut cube = Surface::cuboid(
                        [0.0; 3],
                        [[0.5, 0.0, 0.0], [0.0, 0.5, 0.0], [0.0, 0.0, 0.5]],
                        *colour,
                        paint(0.6, colour.map(|c| c * 0.5)),
                    );
                    cube.group = group;
                    stage.shape(cube);
                    group
                })
                .collect()
        })
        .collect();
    Built {
        scene: Arc::new(stage.scene),
        groups: stage.groups,
        hero,
        foes,
        coins,
        jewels,
        movers,
        flags,
        springs,
        goal,
        blob,
        sparks,
    }
}

impl Built {
    fn hero(&mut self, world: &World, kit: &BTreeMap<&'static str, Model>, looks: &mut [Look]) {
        let model = &kit["character_oobi"];
        let (clip, speed) = match world.outcome {
            Outcome::Won => ("emote-yes", 1.0),
            Outcome::Lost => ("die", 1.0),
            Outcome::Playing if !world.grounded() && world.rise > 0.0 => ("jump", 1.0),
            Outcome::Playing if !world.grounded() => ("fall", 1.0),
            Outcome::Playing if world.running() => ("sprint", 1.1),
            Outcome::Playing => ("idle", 1.0),
        };
        self.hero.play(model, clip, speed);
        let feet = world.hero();
        let blink = world.safe > 0.0 && world.playing() && (world.time * 14.0).sin() < -0.2;
        let seen = world.view != Eye::Eyes || world.showing;
        if seen && !blink {
            let stretch = (world.rise * 0.012).clamp(-0.1, 0.14);
            let size = Vec3::new(1.0 - stretch * 0.5, 1.0 + stretch, 1.0 - stretch * 0.5);
            let turned = Quat::from_rotation_y(world.facing + PI);
            looks[self.hero.group] = look(feet, turned, size);
        }
        let middle = feet + Vec3::Y * 0.5;
        let below =
            world
                .physics
                .cast(middle, middle - Vec3::Y * 9.0, 0.1, Some(world.hero_body()));
        if let Some(down) = below.filter(|_| seen) {
            let height = (down - 0.4).max(0.0);
            let size = 0.32 * (1.0 - height * 0.07).max(0.4);
            let ground = middle - Vec3::Y * (down + 0.1);
            let flat = Vec3::new(size, 1.0, size);
            looks[self.blob] = Look {
                opacity: 0.45,
                ..look(ground + Vec3::Y * 0.02, Quat::IDENTITY, flat)
            };
        }
    }

    fn looks(&mut self, world: &World, kit: &BTreeMap<&'static str, Model>) -> Vec<Look> {
        let mut looks = vec![Look::HIDDEN; self.groups];
        looks[0] = Look::default();
        let time = world.time;
        self.hero(world, kit, &mut looks);
        for (actor, foe) in self.foes.iter_mut().zip(&world.foes) {
            let flat = foe.flat.unwrap_or(0.0);
            actor.play(&kit["character_oozi"], "walk", 1.0);
            if flat < 0.5 {
                let squash = if foe.flat.is_some() { 0.15 } else { 1.0 };
                let wide = 1.1 + (1.0 - squash) * 0.35;
                let turned = Quat::from_rotation_y(foe.heading * PI * 0.5);
                let size = Vec3::new(wide, squash * 1.1, wide);
                looks[actor.group] = look(world.foe_at(foe), turned, size);
            }
        }
        let spun = [
            (&self.coins, &world.coins, 1.5),
            (&self.jewels, &world.jewels, 1.9),
        ];
        for (groups, items, size) in spun {
            for (i, (group, item)) in groups.iter().zip(items).enumerate() {
                if !item.taken {
                    let bob = 0.2 + (time * 2.6 + i as f32 * 0.7).sin() * 0.07;
                    let turned = Quat::from_rotation_y(time * 2.4 + i as f32 * 0.5);
                    looks[*group] = look(item.at + Vec3::Y * bob, turned, Vec3::splat(size));
                }
            }
        }
        for (group, mover) in self.movers.iter().zip(&world.movers) {
            let at = world.mover_at(mover);
            looks[*group] = match mover.kind {
                MoverKind::Platform => {
                    let half = PLATFORM_HALF;
                    let size = Vec3::new(half.x * 2.0, half.y * 4.0, half.z * 2.0);
                    look(at - Vec3::Y * half.y * 2.0, Quat::IDENTITY, size)
                }
                MoverKind::Saw => {
                    let turned = Quat::from_rotation_z(-time * 9.0);
                    look(at, turned, Vec3::new(1.4, 1.4, 1.4))
                }
            };
        }
        for (group, flag) in self.flags.iter().zip(&world.flags) {
            let turned = Quat::from_rotation_y((time * 2.0).sin() * 0.2);
            let size = if flag.taken { 1.9 } else { 1.3 };
            let aside = Vec3::new(0.7, 0.0, 0.0);
            looks[*group] = look(flag.at + aside, turned, Vec3::splat(size));
        }
        for (group, (at, squash)) in self.springs.iter().zip(&world.springs) {
            looks[*group] = look(*at, Quat::IDENTITY, Vec3::new(1.5, 1.7 * squash, 1.5));
        }
        let beat = 3.0 + (time * 3.0).sin() * 0.2;
        let turned = Quat::from_rotation_y(time * 1.6);
        let lift = if world.outcome == Outcome::Won {
            0.4 + world.since_end * 1.2
        } else {
            0.4
        };
        looks[self.goal] = look(world.goal + Vec3::Y * lift, turned, Vec3::splat(beat));
        let mut used = [0; SPARK_COLOURS.len()];
        for spark in &world.sparks {
            let colour = spark.colour.min(used.len() - 1);
            if let Some(group) = self.sparks[colour].get(used[colour]) {
                used[colour] += 1;
                let turned = Quat::from_rotation_y(spark.life * 9.0);
                let size = Vec3::splat(spark.life * 0.28);
                looks[*group] = look(spark.at, turned, size);
            }
        }
        looks
    }
}

fn sky(snow: bool) -> Environment {
    const WIDE: usize = 64;
    const HIGH: usize = 32;
    let (top, horizon) = if snow {
        ([0.3, 0.42, 0.78], [0.96, 0.8, 0.82])
    } else {
        ([0.1, 0.4, 0.95], [0.6, 0.86, 1.0])
    };
    let sea = if snow {
        [0.2, 0.34, 0.46]
    } else {
        [0.12, 0.42, 0.52]
    };
    let rgb = (0..WIDE * HIGH)
        .map(|i| {
            let theta = ((i / WIDE) as f32 + 0.5) / HIGH as f32 * PI;
            let height = theta.cos();
            std::array::from_fn(|c| {
                if height > 0.0 {
                    horizon[c] + (top[c] - horizon[c]) * height.powf(0.6)
                } else {
                    horizon[c] + (sea[c] - horizon[c]) * (-height * 6.0).min(1.0)
                }
            })
        })
        .collect();
    Environment::new(WIDE, HIGH, rgb)
}

pub struct View {
    renderer: Renderer3d,
    layers: TextureLayers,
    kit: BTreeMap<&'static str, Model>,
    skies: [EnvironmentLight; 2],
    target: Option<([u32; 2], wgpu::TextureView)>,
    built: Option<(u64, Built)>,
    shown: bool,
}

impl View {
    pub fn new(r: &Renderer) -> Result<View> {
        let kit = KIT
            .iter()
            .map(|(name, bytes)| {
                let model = Model::load(bytes, LoadOptions::default())
                    .map_err(|e| anyhow::anyhow!("{e:?}"))
                    .with_context(|| format!("model {name}"))?;
                Ok((*name, model))
            })
            .collect::<Result<_>>()?;
        Ok(View {
            renderer: Renderer3d::new(&r.gpu.adapter, &r.gpu.device, &r.gpu.queue),
            layers: TextureLayers::new(&r.gpu.device),
            kit,
            skies: [false, true].map(|snow| EnvironmentLight {
                strength: 0.9,
                ..EnvironmentLight::new(Arc::new(sky(snow)))
            }),
            target: None,
            built: None,
            shown: false,
        })
    }

    fn aim(&mut self, r: &mut Renderer, size: [u32; 2]) {
        if self.target.as_ref().is_some_and(|(s, _)| *s == size) {
            return;
        }
        r.set_video(None);
        self.shown = false;
        let texture = r.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("game"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: glasswork_3d::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        self.target = Some((size, texture.create_view(&Default::default())));
    }

    pub fn paint(
        &mut self,
        r: &mut Renderer,
        world: &World,
        round: u64,
        dt: f32,
        size: [u32; 2],
    ) -> Result<(), &'static str> {
        self.aim(r, size);
        if self.built.as_ref().is_none_or(|(of, _)| *of != round) {
            self.built = Some((round, build(world, &self.kit)));
        }
        let (Some((_, target)), Some((_, built))) = (&self.target, &mut self.built) else {
            return Ok(());
        };
        let looks = built.looks(world, &self.kit);
        let mut rigs = vec![built.hero.pose(&self.kit["character_oobi"], dt)];
        for foe in &mut built.foes {
            rigs.push(foe.pose(&self.kit["character_oozi"], dt));
        }
        let shot = world.shot;
        let vantage = Vantage {
            eye: drawn(shot.eye).to_array(),
            target: drawn(shot.target).to_array(),
            up: drawn(shot.up).to_array(),
            fov_y: shot.fov_y,
            near: 0.1,
            far: 260.0,
        };
        let lighting = Lighting {
            key: Light {
                azimuth: -2.3,
                elevation: 0.95,
                intensity: 2.4,
                colour: glasswork::Color::new(1.0, 0.87, 0.68, 1.0),
                ..Lighting::STUDIO.key
            },
            fill: Light {
                intensity: 0.0,
                ..Lighting::STUDIO.fill
            },
            follow: false,
            ..Lighting::STUDIO
        };
        let viewer = Viewer::new(built.scene.clone(), Camera::default())
            .vantage(Some(vantage))
            .style(Style {
                lighting,
                ..Style::default()
            })
            .effects(Effects {
                shadow_size: 4096,
                reflections: false,
                bloom: 0.35,
                ..Effects::default()
            })
            .looks(looks)
            .rigs(rigs)
            .environment(Some(self.skies[usize::from(world.course.snow)].clone()));
        self.renderer.render(&viewer, target, size)?;
        if !self.shown {
            r.set_video(Some(Arc::new(self.layers.layer(&r.gpu.device, target))));
            self.shown = true;
        }
        Ok(())
    }
}
