use crate::course::MoverKind;
use crate::hero;
use crate::world::{Outcome, PLATFORM_HALF, SEA, SPARK_COLOURS, View as Eye, World};
use anyhow::{Context, Result};
use glasswork::Renderer;
use glasswork::scene_view::SceneView;
use glasswork_3d::{
    Camera, Effects, Environment, EnvironmentLight, Light, Lighting, LoadOptions, Look, Mixer,
    Model, ModelMaterial, Pbr, Playback, Posed, Scene, Style, Surface, Up, Vantage, Viewer,
};
use glasswork_game::anim::{Animator, Graph};
use glasswork_game::level::PlacedModel;
use glasswork_game::glam::{Mat3, Mat4, Quat, Vec3};
use serde::Serialize;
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
const SHORE: f32 = 26.0;
const FOE: [f32; 3] = [0.85, 0.12, 0.16];
const FADE: f32 = 0.12;

fn look(at: Vec3, turned: Quat, size: Vec3) -> Look {
    Look {
        placement: Mat4::from_scale_rotation_translation(size, turned, at).to_cols_array(),
        ..Look::default()
    }
}

fn spark_look(at: Vec3, turned: Quat, size: f32, colour: [f32; 3], fraction: f32) -> Look {
    Look {
        placement: Mat4::from_scale_rotation_translation(Vec3::splat(size), turned, at)
            .to_cols_array(),
        opacity: (1.0 - fraction).clamp(0.0, 1.0),
        tint: Some(colour),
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
                    .map(|p| place(Vec3::from(p)).to_array())
                    .collect(),
                normals: normals
                    .into_iter()
                    .map(|n| (turned * Vec3::from(n)).normalize_or(Vec3::Y).to_array())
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

    fn shape(&mut self, surface: Surface<ModelMaterial>) {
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
    fn play(&mut self, model: &Model, clip: &'static str) {
        if self.clip == clip {
            return;
        }
        self.clip = clip;
        if let Some(found) = model.clip(clip) {
            let playback = Playback {
                fade: FADE,
                ..Playback::default()
            };
            self.mixer.play(found.clone(), playback);
        }
    }

    fn follow(&mut self, model: &Model, animator: &Animator) {
        let parts = animator.samples().into_iter().filter_map(|s| {
            let clip = model.clip(s.clip)?.clone();
            Some((clip, s.seconds, s.weight))
        });
        self.mixer.hold(parts);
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
    embedded: Vec<(usize, PlacedModel)>,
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

fn build(world: &World, kit: &BTreeMap<&'static str, Model>, embedded: &BTreeMap<String, Model>) -> Built {
    let (width, depth) = world.course.ground.size();
    let mut stage = Stage {
        scene: Scene {
            images: kit["coin_gold"].images.clone(),
            radius: width.max(depth) * 0.5 + SHORE,
            up: Up::Y,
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
    let mut embedded_groups: Vec<(usize, PlacedModel)> = Vec::new();
    for placement in &world.course.placements {
        if let Some(model) = embedded.get(&placement.model) {
            let group = stage.group();
            stage.add(model, group, |p| p, Mat3::IDENTITY);
            embedded_groups.push((group, placement.clone()));
        }
    }
    let mut each = |name: &str, count: usize| -> Vec<usize> {
        (0..count).map(|_| stage.moving(&kit[name])).collect()
    };
    let coins = each("coin_gold", world.coins.len());
    let jewels = each("jewel", world.jewels.len());
    let flags = each("flag", world.flags.len());
    let springs = each("spring", world.springs.len());
    let goal = each("star", 1)[0];
    let embedded = embedded_groups;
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
                        [1.0; 3],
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
        embedded,
        blob,
        sparks,
    }
}

impl Built {
    fn hero(&mut self, world: &World, looks: &mut [Look]) {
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
        self.hero(world, &mut looks);
        for (actor, foe) in self.foes.iter_mut().zip(&world.foes) {
            let flat = foe.flat.unwrap_or(0.0);
            actor.play(&kit["character_oozi"], "walk");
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
        for (group, placement) in &self.embedded {
            let turned = Quat::from_rotation_y(placement.yaw);
            looks[*group] = look(
                placement.at_vec(),
                turned,
                Vec3::splat(placement.scale),
            );
        }
        let mut next = 0usize;
        for spark in world.emitter.particles() {
            if let Some(group) = self.sparks.iter().flatten().nth(next) {
                next += 1;
                let turned = Quat::from_rotation_y(spark.age * 9.0);
                looks[*group] = spark_look(
                    spark.at,
                    turned,
                    spark.size(),
                    spark.colour(),
                    spark.fraction(),
                );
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
    scene: SceneView,
    kit: BTreeMap<&'static str, Model>,
    embedded: BTreeMap<String, Model>,
    skies: [EnvironmentLight; 2],
    built: Option<(u64, Built)>,
    graph: Graph,
    animator: Animator,
    footsteps: u32,
    landings: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct HeroPlay {
    pub state: String,
    pub footsteps: u32,
    pub landings: u32,
}

impl View {
    pub fn new(r: &Renderer) -> Result<View> {
        let kit = KIT
            .iter()
            .map(|(name, bytes)| {
                let model = Model::load_for(Up::Y, bytes, LoadOptions::default())
                    .map_err(|e| anyhow::anyhow!("{e:?}"))
                    .with_context(|| format!("model {name}"))?;
                Ok((*name, model))
            })
            .collect::<Result<BTreeMap<_, _>>>()?;
        let graph = hero::graph(|clip| {
            kit["character_oobi"]
                .clip(clip)
                .map_or(0.0, |c| c.duration())
        })
        .context("hero animation")?;
        Ok(View {
            animator: Animator::new(graph.clone()),
            graph,
            footsteps: 0,
            landings: 0,
            scene: SceneView::new(r),
            kit,
            embedded: Default::default(),
            skies: [false, true].map(|snow| EnvironmentLight {
                strength: 0.9,
                ..EnvironmentLight::new(Arc::new(sky(snow)))
            }),
            built: None,
        })
    }

    pub fn hero(&self) -> HeroPlay {
        HeroPlay {
            state: self.animator.state().to_string(),
            footsteps: self.footsteps,
            landings: self.landings,
        }
    }

    pub fn paint(
        &mut self,
        r: &mut Renderer,
        world: &World,
        round: u64,
        dt: f32,
        size: [u32; 2],
    ) -> Result<(), &'static str> {
        if self.built.as_ref().is_none_or(|(of, _)| *of != round) {
            let mut embedded = BTreeMap::new();
            if !world.course.models.is_empty() {
                let level = glasswork_game::level::Level {
                    cell: world.course.ground.cell,
                    rows: Vec::new(),
                    tiles: Default::default(),
                    models: world.course.models.clone(),
                    placements: world.course.placements.clone(),
                };
                embedded = crate::loaders::load_course_models(&level, &crate::loaders::glb_loaders())
                    .map_err(|_| "embedded model")?;
            }
            self.embedded = embedded;
            self.built = Some((round, build(world, &self.kit, &self.embedded)));
            self.animator = Animator::new(self.graph.clone());
            self.footsteps = 0;
            self.landings = 0;
        }
        let Some((_, built)) = &mut self.built else {
            return Ok(());
        };
        let looks = built.looks(world, &self.kit);
        hero::feed(&mut self.animator, world);
        for cue in self.animator.update(dt) {
            log::debug!("hero cue {cue} at {:.2} s", world.clock);
            if hero::FOOTSTEPS.contains(&cue.as_str()) {
                self.footsteps += 1;
            }
            if cue == hero::LANDED {
                self.landings += 1;
            }
        }
        built
            .hero
            .follow(&self.kit["character_oobi"], &self.animator);
        let mut rigs = vec![built.hero.pose(&self.kit["character_oobi"], dt)];
        for foe in &mut built.foes {
            rigs.push(foe.pose(&self.kit["character_oozi"], dt));
        }
        let shot = world.shot;
        let vantage = Vantage {
            eye: shot.eye.to_array(),
            target: shot.target.to_array(),
            up: shot.up.to_array(),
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
        self.scene.draw(r, &viewer, size).map(|_| ())
    }
}
