#[cfg(test)]
mod alpha_scene_tests;
mod area;
#[cfg(test)]
mod area_tests;
mod explicit_image;
#[cfg(test)]
mod extra_maps_tests;
#[cfg(test)]
mod gpu_tests;
pub use explicit_image::{ExplicitImage, ImageEncoding, UploadedImage};
mod blend_order;
#[cfg(test)]
mod blend_order_tests;
mod blocks;
#[cfg(test)]
mod blocks_tests;
#[cfg(test)]
mod brow_tests;
mod clip;
mod cull;
#[cfg(test)]
mod cull_tests;
mod deform;
mod environment;
mod finish;
#[cfg(test)]
mod finish_tests;
mod focus;
mod fog;
#[cfg(test)]
mod fog_tests;
mod fringe;
#[cfg(all(test, target_os = "linux"))]
mod gl_tests;
mod gpu;
mod hidden;
mod humanoid;
mod ibl;
mod levels;
mod live;
#[cfg(test)]
mod live_tests;
#[cfg(feature = "gltf")]
mod load;
mod local;
mod maps;
mod mips;
mod model;
mod pass;
#[cfg(test)]
mod point_gpu_tests;
mod point_light;
mod post;
#[cfg(test)]
mod quality_tests;
mod recorder;
mod reflect;
#[cfg(test)]
mod region_tests;
mod rig;
#[cfg(test)]
mod rig_gpu_tests;
mod scatter;
mod shade;
mod stage;
mod trace;
mod up;
#[cfg(test)]
mod up_tests;
mod vantage;
#[cfg(test)]
mod vantage_tests;

use glasswork_core::geom::{Color, Rect};
use glasswork_core::input::Point;
use std::hash::Hash;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub use area::AreaLight;
pub use blocks::{MOST_COVERAGE_CHANGE, MOST_TEXTURE_ERROR, SceneTexture};
pub use clip::{BoneMask, Channel, ChannelTarget, Clip, Interpolation, Mixer, Playback};
pub use cull::{Culling, Drawn, When};
pub use deform::DeformRoute;
pub use environment::{Environment, EnvironmentLight};
pub use finish::Finish;
pub use focus::Focus;
pub use fog::Fog;
pub use glasswork_gpu as gpu_timer;
pub use glasswork_gpu::PassTime;
pub use gpu::{
    DEPTH as DEPTH_FORMAT, FORMAT, MISBOUND_GL, OUT_OF_MEMORY, PassMark, Renderer3d,
    SAMPLES as SCENE_SAMPLES, guarded,
};
pub use humanoid::{HandRest, HumanArm, SkinPatch};
pub use levels::LevelChain;
#[cfg(feature = "gltf")]
pub use load::{LoadError, LoadOptions};
pub use model::{Model, ModelMaterial};
pub use pass::{HDR as SCENE_FORMAT, PassTiming};
pub use point_light::{PointLight, Spot};
pub use post::{Bloom, NeutralToneMap};
pub use reflect::Reflections;
pub use rig::{ColliderShape, SpringChain, SpringCollider, SpringLink, SpringSet, SpringSim};
pub use rig::{
    Constraint, Expression, Follow, GrownHair, HairGrowth, Joint, LookAt, Morph, MorphTarget, Node,
    Pose, Posed, Rig, RigSource, Skin, Transform,
};
pub use stage::{
    DepthTarget, ScenePrepare, SceneStage, ShaderStage, Stage, StageContext, StageView, Stages,
    SurfaceBuffers,
};
pub use up::Up;
pub use vantage::Vantage;

pub type V3 = [f32; 3];
pub type Placement = [f32; 16];

pub const IDENTITY: Placement = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];
pub const BACKGROUND: Color = rgb8(20, 22, 26);
const DISTANCE: f32 = 2.6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shading {
    pub gloss: f32,
    pub sharpness: f32,
    pub metal: f32,
    pub capped: bool,
    pub tinted: bool,
}

impl Default for Shading {
    fn default() -> Self {
        Shading {
            gloss: 0.12,
            sharpness: 40.0,
            metal: 0.0,
            capped: false,
            tinted: true,
        }
    }
}

impl Shading {
    pub fn pbr(&self) -> Pbr {
        Pbr {
            roughness: (2.0 / (self.sharpness.max(0.0) + 2.0)).powf(0.25),
            metallic: self.metal.clamp(0.0, 1.0),
            specular: self.gloss.max(0.0) / 0.24,
            ..Pbr::default()
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AlphaMode {
    Opaque,
    Blend,
    Mask { cutoff: f32 },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pbr {
    pub uv_transform: [f32; 4],
    pub alpha: AlphaMode,
    pub base_alpha: f32,
    pub roughness: f32,
    pub metallic: f32,
    pub specular: f32,
    pub emission: V3,
    pub occlusion_strength: f32,
    pub transmission: f32,
    pub ior: f32,
    pub clearcoat: f32,
    pub clearcoat_roughness: f32,
    pub normal_scale: f32,
}

impl Default for Pbr {
    fn default() -> Self {
        Pbr {
            alpha: AlphaMode::Opaque,
            uv_transform: [1., 1., 0., 0.],
            base_alpha: 1.0,
            roughness: 0.5,
            metallic: 0.0,
            specular: 0.5,
            emission: [0.0; 3],
            occlusion_strength: 1.0,
            transmission: 0.0,
            ior: 1.5,
            clearcoat: 0.0,
            clearcoat_roughness: 0.05,
            normal_scale: 1.0,
        }
    }
}

impl Pbr {
    pub fn sharpness(&self) -> f32 {
        let r = self.roughness.clamp(0.02, 1.0);
        (2.0 / (r * r * r * r) - 2.0).min(4096.0)
    }

    pub fn gloss(&self) -> f32 {
        self.specular.max(0.0) * 0.24
    }

    pub fn see_through(&self) -> bool {
        self.transmission > 0.0
    }

    pub fn raster_opacity(&self) -> f32 {
        1.0 - 0.75 * self.transmission.clamp(0.0, 1.0)
    }
}

pub trait Material: Copy + Eq + Hash + Default + Send + Sync + 'static {
    fn shading(&self) -> Shading {
        Shading::default()
    }

    fn pbr(&self) -> Pbr {
        self.shading().pbr()
    }

    fn shader(&self) -> Option<&'static str> {
        None
    }

    fn shader_params(&self) -> [f32; 4] {
        [0.0; 4]
    }

    fn tints_texture(&self) -> bool {
        false
    }

    fn finish(&self) -> Finish {
        Finish::Plain
    }

    fn double_sided(&self) -> bool {
        false
    }
}

impl Material for () {}

#[derive(Clone, Default)]
pub struct Surface<M = ()> {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    pub uvs: Vec<[f32; 2]>,
    pub tangents: Vec<[f32; 4]>,
    pub colours: Vec<V3>,
    pub colour: V3,
    pub texture: Option<usize>,
    pub normal_map: Option<usize>,
    pub metal_rough_map: Option<usize>,
    pub occlusion_map: Option<usize>,
    pub emission_map: Option<usize>,
    pub material: M,
    pub group: usize,
}

impl<M: Default> Surface<M> {
    pub fn ellipsoid(centre: V3, half_axes: [V3; 3], colour: V3, material: M) -> Surface<M> {
        const AROUND: usize = 16;
        const DOWN: usize = 10;
        let mut made = Surface {
            colour,
            material,
            ..Default::default()
        };
        let size = half_axes.map(|a| a.iter().map(|v| v * v).sum::<f32>().sqrt());
        let units = [0, 1, 2].map(|i| scale(half_axes[i], 1.0 / size[i].max(f32::MIN_POSITIVE)));
        let point = |i: usize, j: usize| {
            let turn = i as f32 / AROUND as f32 * std::f32::consts::TAU;
            let tilt = j as f32 / DOWN as f32 * std::f32::consts::PI;
            let on = [tilt.sin() * turn.sin(), tilt.cos(), tilt.sin() * turn.cos()];
            let mut at = centre;
            let mut normal = [0.0; 3];
            for axis in 0..3 {
                at = add(at, scale(half_axes[axis], on[axis]));
                let lean = on[axis] / size[axis].max(f32::MIN_POSITIVE);
                normal = add(normal, scale(units[axis], lean));
            }
            let length = normal.iter().map(|v| v * v).sum::<f32>().sqrt();
            let normal = scale(normal, 1.0 / length.max(f32::MIN_POSITIVE));
            let uv = [i as f32 / AROUND as f32, j as f32 / DOWN as f32];
            (at, normal, uv)
        };
        for j in 0..DOWN {
            for i in 0..AROUND {
                let corners = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)];
                let halves = [(j + 1 < DOWN, [0, 1, 2]), (j > 0, [0, 2, 3])];
                for (_, triangle) in halves.into_iter().filter(|(kept, _)| *kept) {
                    for corner in triangle {
                        let (at, normal, uv) = point(corners[corner].0, corners[corner].1);
                        made.positions.push(at);
                        made.normals.push(normal);
                        made.uvs.push(uv);
                    }
                }
            }
        }
        made
    }

    pub fn cuboid(centre: V3, half_axes: [V3; 3], colour: V3, material: M) -> Surface<M> {
        const FACES: [[(usize, f32); 3]; 6] = [
            [(2, 1.0), (0, 1.0), (1, 1.0)],
            [(2, -1.0), (1, 1.0), (0, 1.0)],
            [(0, 1.0), (1, 1.0), (2, 1.0)],
            [(0, -1.0), (1, -1.0), (2, 1.0)],
            [(1, 1.0), (0, -1.0), (2, 1.0)],
            [(1, -1.0), (0, 1.0), (2, 1.0)],
        ];
        const CORNERS: [[f32; 2]; 6] = [
            [0.0, 0.0],
            [1.0, 0.0],
            [1.0, 1.0],
            [0.0, 0.0],
            [1.0, 1.0],
            [0.0, 1.0],
        ];
        let mut made = Surface {
            colour,
            material,
            ..Default::default()
        };
        for face in FACES {
            let [n, right, up] = face.map(|(axis, sign)| scale(half_axes[axis], sign));
            let length = n.iter().map(|v| v * v).sum::<f32>().sqrt();
            let normal = scale(n, 1.0 / length.max(f32::MIN_POSITIVE));
            for [u, v] in CORNERS {
                let across = add(scale(right, u * 2.0 - 1.0), scale(up, v * 2.0 - 1.0));
                made.positions.push(add(centre, add(n, across)));
                made.normals.push(normal);
                made.uvs.push([u, v]);
            }
        }
        made
    }

    pub fn flat_shade(mut self) -> Self {
        if self.normals.len() != self.positions.len() {
            self.normals.resize(self.positions.len(), [0.0; 3]);
        }
        let mut index = 0;
        while index + 2 < self.positions.len() {
            let (a, b, c) = (
                self.positions[index],
                self.positions[index + 1],
                self.positions[index + 2],
            );
            let face = cross(sub(b, a), sub(c, a));
            let length = dot(face, face).sqrt();
            if length > 1.0e-12 {
                let normal = scale(face, 1.0 / length);
                for offset in 0..3 {
                    self.normals[index + offset] = normal;
                }
            }
            index += 3;
        }
        self
    }

    pub fn wedge(centre: V3, half_axes: [V3; 3], colour: V3, material: M) -> Surface<M> {
        let at = |x: f32, y: f32, z: f32| {
            add(
                centre,
                add(
                    add(scale(half_axes[0], x), scale(half_axes[1], y)),
                    scale(half_axes[2], z),
                ),
            )
        };
        let (a, b, c, d, e, f) = (
            at(-1.0, -1.0, -1.0),
            at(1.0, -1.0, -1.0),
            at(1.0, 1.0, -1.0),
            at(-1.0, 1.0, -1.0),
            at(1.0, 1.0, 1.0),
            at(-1.0, 1.0, 1.0),
        );
        let mut made = Surface {
            colour,
            material,
            ..Default::default()
        };
        push_flat(&mut made, [a, d, c]);
        push_flat(&mut made, [a, c, b]);
        push_flat(&mut made, [d, f, e]);
        push_flat(&mut made, [d, e, c]);
        push_flat(&mut made, [d, a, f]);
        push_flat(&mut made, [b, c, e]);
        push_flat(&mut made, [a, b, e]);
        push_flat(&mut made, [a, e, f]);
        made
    }

    pub fn prism(
        centre: V3,
        half_axes: [V3; 3],
        sides: usize,
        colour: V3,
        material: M,
    ) -> Surface<M> {
        let mut made = Surface {
            colour,
            material,
            ..Default::default()
        };
        let (bottom, top) = ring_pair(centre, half_axes, sides);
        caps(&mut made, &bottom, &top);
        sides_of(&mut made, &bottom, &top);
        made
    }

    pub fn cone(
        centre: V3,
        half_axes: [V3; 3],
        sides: usize,
        colour: V3,
        material: M,
    ) -> Surface<M> {
        let sides = sides.max(3);
        let mut made = Surface {
            colour,
            material,
            ..Default::default()
        };
        let apex = add(centre, half_axes[2]);
        let base_origin = add(centre, scale(half_axes[2], -1.0));
        let base: Vec<V3> = (0..sides)
            .map(|i| {
                let turn = i as f32 / sides as f32 * std::f32::consts::TAU;
                add(
                    base_origin,
                    add(
                        scale(half_axes[0], turn.cos()),
                        scale(half_axes[1], turn.sin()),
                    ),
                )
            })
            .collect();
        let base_centre = base_origin;
        for i in 0..sides {
            push_flat(&mut made, [base[i], base[(i + 1) % sides], apex]);
            push_flat(&mut made, [base_centre, base[(i + 1) % sides], base[i]]);
        }
        made
    }

    pub fn cylinder(
        centre: V3,
        half_axes: [V3; 3],
        sides: usize,
        colour: V3,
        material: M,
    ) -> Surface<M> {
        Self::prism(centre, half_axes, sides, colour, material)
    }

    pub fn icosphere(
        centre: V3,
        half_axes: [V3; 3],
        detail: u32,
        colour: V3,
        material: M,
    ) -> Surface<M> {
        let t = (1.0 + 5.0_f32.sqrt()) / 2.0;
        let raw: [[f32; 3]; 12] = [
            [-1.0, t, 0.0],
            [1.0, t, 0.0],
            [-1.0, -t, 0.0],
            [1.0, -t, 0.0],
            [0.0, -1.0, t],
            [0.0, 1.0, t],
            [0.0, -1.0, -t],
            [0.0, 1.0, -t],
            [t, 0.0, -1.0],
            [t, 0.0, 1.0],
            [-t, 0.0, -1.0],
            [-t, 0.0, 1.0],
        ];
        let mut faces: Vec<[usize; 3]> = vec![
            [0, 11, 5],
            [0, 5, 1],
            [0, 1, 7],
            [0, 7, 10],
            [0, 10, 11],
            [1, 5, 9],
            [5, 11, 4],
            [11, 10, 2],
            [10, 7, 6],
            [7, 1, 8],
            [3, 9, 4],
            [3, 4, 2],
            [3, 2, 6],
            [3, 6, 8],
            [3, 8, 9],
            [4, 9, 5],
            [2, 4, 11],
            [6, 2, 10],
            [8, 6, 7],
            [9, 8, 1],
        ];
        let mut verts: Vec<[f32; 3]> = raw.into_iter().map(norm).collect();
        for _ in 0..detail {
            let mut next = Vec::with_capacity(faces.len() * 4);
            for [a, b, c] in faces {
                let mut mid = |p: usize, q: usize| {
                    let m = norm(scale(add(verts[p], verts[q]), 0.5));
                    verts.push(m);
                    verts.len() - 1
                };
                let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
                next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
            }
            faces = next;
        }
        let mut made = Surface {
            colour,
            material,
            ..Default::default()
        };
        let point = |v: [f32; 3]| {
            add(
                centre,
                add(
                    add(scale(half_axes[0], v[0]), scale(half_axes[1], v[1])),
                    scale(half_axes[2], v[2]),
                ),
            )
        };
        for [a, b, c] in faces {
            push_flat(
                &mut made,
                [point(verts[a]), point(verts[b]), point(verts[c])],
            );
        }
        made
    }
}

fn push_flat<M>(made: &mut Surface<M>, corners: [V3; 3]) {
    let [a, b, c] = corners;
    let normal = norm(cross(sub(b, a), sub(c, a)));
    for (at, uv) in corners
        .into_iter()
        .zip([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]])
    {
        made.positions.push(at);
        made.normals.push(normal);
        made.uvs.push(uv);
    }
}

fn ring_pair(centre: V3, half_axes: [V3; 3], sides: usize) -> (Vec<V3>, Vec<V3>) {
    let sides = sides.max(3);
    let ring = |z: f32| -> Vec<V3> {
        (0..sides)
            .map(|i| {
                let turn = i as f32 / sides as f32 * std::f32::consts::TAU;
                add(
                    add(centre, scale(half_axes[2], z)),
                    add(
                        scale(half_axes[0], turn.cos()),
                        scale(half_axes[1], turn.sin()),
                    ),
                )
            })
            .collect()
    };
    (ring(-1.0), ring(1.0))
}

fn caps<M>(made: &mut Surface<M>, bottom: &[V3], top: &[V3]) {
    let centre_of = |ring: &[V3]| {
        scale(
            ring.iter().fold([0.0; 3], |sum, v| add(sum, *v)),
            1.0 / ring.len() as f32,
        )
    };
    let top_centre = centre_of(top);
    let bottom_centre = centre_of(bottom);
    for i in 0..bottom.len() {
        let next = (i + 1) % bottom.len();
        push_flat(made, [top_centre, top[i], top[next]]);
        push_flat(made, [bottom_centre, bottom[next], bottom[i]]);
    }
}

fn sides_of<M>(made: &mut Surface<M>, bottom: &[V3], top: &[V3]) {
    for i in 0..bottom.len() {
        let next = (i + 1) % bottom.len();
        push_flat(made, [bottom[i], bottom[next], top[next]]);
        push_flat(made, [bottom[i], top[next], top[i]]);
    }
}

#[derive(Clone, Default)]
pub struct Lines<M = ()> {
    pub segments: Vec<[V3; 2]>,
    pub colour: V3,
    pub material: M,
    pub group: usize,
    pub width: f32,
}

#[derive(Clone, Default)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelCut {
    pub surface: usize,
    pub cut: f32,
}

pub struct Scene<M = ()> {
    pub id: u64,
    pub surfaces: Vec<Surface<M>>,
    pub lines: Vec<Lines<M>>,
    pub images: Vec<Image>,
    pub explicit_images: std::collections::BTreeMap<usize, ExplicitImage>,
    pub levels: Vec<Vec<LevelCut>>,
    pub centre: V3,
    pub radius: f32,
    pub up: Up,
}

impl<M> Default for Scene<M> {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Scene {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            surfaces: Vec::new(),
            lines: Vec::new(),
            images: Vec::new(),
            explicit_images: Default::default(),
            levels: Vec::new(),
            up: Up::default(),
            centre: [0.0; 3],
            radius: 1.0,
        }
    }
}

impl<M> Scene<M> {
    pub fn uses_uv_transform(&self) -> bool
    where
        M: Material,
    {
        self.surfaces
            .iter()
            .any(|s| s.material.pbr().uv_transform != [1., 1., 0., 0.])
    }
    pub fn uses_extra_maps(&self) -> bool {
        self.surfaces
            .iter()
            .any(|s| s.occlusion_map.is_some() || s.emission_map.is_some())
    }

    pub fn uses_material_alpha(&self) -> bool
    where
        M: Material,
    {
        self.surfaces
            .iter()
            .any(|s| s.material.pbr().alpha != AlphaMode::Opaque)
    }

    pub fn validate_explicit_images(&self) -> Result<(), &'static str>
    where
        M: Material,
    {
        for surface in &self.surfaces {
            let p = surface.material.pbr();
            if p.uv_transform.iter().any(|v| !v.is_finite())
                || p.uv_transform[0] <= 0.
                || p.uv_transform[1] <= 0.
            {
                return Err("UV transform requires finite values and positive scale");
            }
            if !p.occlusion_strength.is_finite() || !(0.0..=1.0).contains(&p.occlusion_strength) {
                return Err("occlusion strength must be finite and in 0..1");
            }
            if [surface.occlusion_map, surface.emission_map]
                .into_iter()
                .flatten()
                .any(|i| i >= self.images.len())
            {
                return Err("occlusion/emission image index is missing");
            }
            if !p.base_alpha.is_finite() || !(0.0..=1.0).contains(&p.base_alpha) {
                return Err("material alpha factor must be finite and in 0..1");
            }
            if let AlphaMode::Mask { cutoff } = p.alpha
                && (!cutoff.is_finite() || !(0.0..=1.0).contains(&cutoff))
            {
                return Err("material alpha cutoff must be finite and in 0..1");
            }
        }
        for (&index, explicit) in &self.explicit_images {
            let base = self
                .images
                .get(index)
                .ok_or("explicit image index is missing")?;
            let level = &explicit.levels()[0];
            if base.width != level.width || base.height != level.height || base.rgba != level.rgba {
                return Err("explicit image base differs from scene image");
            }
        }
        for surface in &self.surfaces {
            let maps = [
                surface.texture,
                surface.normal_map,
                surface.metal_rough_map,
                surface.occlusion_map,
                surface.emission_map,
            ];
            let explicit = maps.map(|i| i.and_then(|i| self.explicit_images.get(&i)));
            if explicit.iter().any(Option::is_some) {
                if maps
                    .iter()
                    .zip(&explicit)
                    .any(|(map, image)| map.is_some() && image.is_none())
                {
                    return Err("material mixes explicit and legacy images");
                }
                explicit_image::explicit_material_lod_with_extras(explicit)?;
            }
        }
        Ok(())
    }

    pub fn triangles(&self) -> usize {
        self.surfaces.iter().map(|s| s.positions.len() / 3).sum()
    }

    pub fn segments(&self) -> usize {
        self.lines.iter().map(|l| l.segments.len()).sum()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    pub placement: Placement,
    pub opacity: f32,
    pub selected: bool,
    pub tint: Option<V3>,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            placement: IDENTITY,
            opacity: 1.0,
            selected: false,
            tint: None,
        }
    }
}

impl Look {
    pub const HIDDEN: Look = Look {
        placement: IDENTITY,
        opacity: 0.0,
        selected: false,
        tint: None,
    };

    pub fn visible(&self) -> bool {
        self.opacity > 0.0
    }

    pub fn place(&self, p: V3) -> V3 {
        let m = &self.placement;
        [
            m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
            m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
            m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
        ]
    }

    pub fn turn(&self, v: V3) -> V3 {
        let m = &self.placement;
        [
            m[0] * v[0] + m[4] * v[1] + m[8] * v[2],
            m[1] * v[0] + m[5] * v[1] + m[9] * v[2],
            m[2] * v[0] + m[6] * v[1] + m[10] * v[2],
        ]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light {
    pub azimuth: f32,
    pub elevation: f32,
    pub intensity: f32,
    pub colour: Color,
    pub spread: f32,
}

impl Light {
    pub const KEY: Light = Light {
        azimuth: -0.436_6,
        elevation: 0.586_6,
        intensity: 0.78,
        colour: Color::WHITE,
        spread: 0.05,
    };
    pub const FILL: Light = Light {
        azimuth: 0.602_2,
        elevation: -0.252_0,
        intensity: 0.25,
        colour: Color::WHITE,
        spread: 0.3,
    };

    pub fn radiance(&self) -> V3 {
        rgb(self.colour).map(|c| to_linear(c) * self.intensity.max(0.0))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lighting {
    pub key: Light,
    pub fill: Light,
    pub ambient: f32,
    pub sky: Color,
    pub ground: Color,
    pub exposure: f32,
    pub follow: bool,
}

impl Default for Lighting {
    fn default() -> Self {
        Lighting::STUDIO
    }
}

impl Lighting {
    pub const STUDIO: Lighting = Lighting {
        key: Light::KEY,
        fill: Light::FILL,
        ambient: 0.32,
        sky: Color::WHITE,
        ground: Color::WHITE,
        exposure: 1.0,
        follow: true,
    };

    pub const OVERCAST: Lighting = Lighting {
        key: Light {
            azimuth: 0.7,
            elevation: 1.2,
            intensity: 0.3,
            colour: rgb8(235, 238, 245),
            spread: 0.5,
        },
        fill: Light {
            azimuth: -2.4,
            elevation: 0.5,
            intensity: 0.1,
            colour: rgb8(225, 230, 240),
            spread: 0.5,
        },
        ambient: 0.8,
        sky: rgb8(228, 232, 240),
        ground: rgb8(150, 146, 138),
        exposure: 1.0,
        follow: false,
    };

    pub const PORTRAIT: Lighting = Lighting {
        key: Light {
            azimuth: -2.25,
            elevation: 0.62,
            intensity: 0.85,
            colour: rgb8(255, 244, 232),
            spread: 0.22,
        },
        fill: Light {
            azimuth: 0.95,
            elevation: 0.55,
            intensity: 0.4,
            colour: rgb8(222, 234, 255),
            spread: 0.2,
        },
        ambient: 0.3,
        sky: Color::WHITE,
        ground: rgb8(170, 165, 160),
        exposure: 1.25,
        follow: false,
    };

    pub fn outdoor(hour: f32) -> Lighting {
        let d = sun_direction(hour.rem_euclid(24.0));
        let elevation = d[2].asin().to_degrees();
        let day = smoothstep(-6.0, 4.0, elevation);
        let high = smoothstep(0.0, 30.0, elevation);
        let sun = mix(rgb8(255, 128, 56), rgb8(255, 246, 232), high);
        let blue = rgb8(140, 180, 255);
        let sky = mix(rgb8(36, 46, 84), mix(rgb8(240, 160, 130), blue, high), day);
        let sun_strength = 1.15 * smoothstep(-1.0, 10.0, elevation);
        let moon_strength = 0.14 * (1.0 - day);
        let key = if sun_strength >= moon_strength {
            toward(d, sun_strength, sun, 0.01)
        } else {
            let moon = norm([-d[0], -d[1], 0.6]);
            toward(moon, moon_strength, rgb8(170, 190, 255), 0.02)
        };
        let bounce = norm([-d[0], -d[1], 0.4]);
        Lighting {
            key,
            fill: toward(bounce, 0.2 * day, blue, 0.5),
            ambient: 0.1 + 0.32 * day,
            sky,
            ground: mix(rgb8(40, 40, 46), rgb8(130, 122, 104), day),
            exposure: 1.0 + 1.4 * (1.0 - day),
            follow: false,
        }
    }

    pub fn direction(&self, light: &Light, vw: &View) -> V3 {
        self.direction_in(light, vw, Up::default())
    }

    pub fn direction_in(&self, light: &Light, vw: &View, up: Up) -> V3 {
        let (sa, ca) = light.azimuth.sin_cos();
        let (se, ce) = light.elevation.sin_cos();
        if self.follow {
            let back = scale(vw.forward, -1.0);
            norm(add(
                add(scale(vw.right, ce * sa), scale(vw.up, se)),
                scale(back, ce * ca),
            ))
        } else {
            up.turned_from_z_up([ce * ca, ce * sa, se])
        }
    }

    pub fn sky(&self) -> V3 {
        rgb(self.sky).map(|c| to_linear(c) * self.ambient.max(0.0))
    }

    pub fn ground(&self) -> V3 {
        rgb(self.ground).map(|c| to_linear(c) * self.ambient.max(0.0))
    }

    pub fn environment(&self, n: V3) -> V3 {
        let (sky, ground) = (self.sky(), self.ground());
        let t = (n[2] * 0.5 + 0.5).clamp(0.0, 1.0);
        [0, 1, 2].map(|k| ground[k] + (sky[k] - ground[k]) * t)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Preset {
    #[default]
    Studio,
    Overcast,
    Outdoor {
        hour: f32,
    },
}

const LATITUDE: f32 = 52.0;
const DECLINATION: f32 = 12.0;

impl Preset {
    pub fn name(&self) -> &'static str {
        match self {
            Preset::Studio => "indoor studio",
            Preset::Overcast => "outdoor overcast",
            Preset::Outdoor { .. } => "outdoor sun",
        }
    }

    pub fn lighting(&self) -> Lighting {
        match *self {
            Preset::Studio => Lighting::STUDIO,
            Preset::Overcast => Lighting::OVERCAST,
            Preset::Outdoor { hour } => Lighting::outdoor(hour),
        }
    }
}

fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let m = |x: f32, y: f32| ((x + (y - x) * t) * 255.0).round() / 255.0;
    Color::new(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), 1.0)
}

pub fn sun_direction(hour: f32) -> V3 {
    let (lat, dec) = (LATITUDE.to_radians(), DECLINATION.to_radians());
    let angle = ((hour - 12.0) * 15.0).to_radians();
    [
        -dec.cos() * angle.sin(),
        dec.sin() * lat.cos() - dec.cos() * angle.cos() * lat.sin(),
        dec.sin() * lat.sin() + dec.cos() * angle.cos() * lat.cos(),
    ]
}

fn toward(d: V3, intensity: f32, colour: Color, spread: f32) -> Light {
    Light {
        azimuth: d[1].atan2(d[0]),
        elevation: d[2].clamp(-1.0, 1.0).asin(),
        intensity,
        colour,
        spread,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Trace {
    pub samples: u32,
    pub bounces: u32,
    pub per_frame: u32,
}

impl Default for Trace {
    fn default() -> Self {
        Trace {
            samples: 256,
            bounces: 4,
            per_frame: 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Painted {
    pub samples: u32,
    pub target: u32,
    pub hardware: bool,
    pub drawn: Drawn,
}

impl Painted {
    pub fn traced(&self) -> bool {
        self.samples > 0
    }

    pub fn settled(&self) -> bool {
        self.target > 0 && self.samples >= self.target
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum RenderMode {
    #[default]
    Shaded,
    Wireframe,
    Triangles,
    Normals,
    Facets,
    Depth,
    Uv,
    Groups,
    Batches,
    Backfaces,
    Overdraw,
    Traversal,
}

impl RenderMode {
    pub const ALL: [RenderMode; 12] = [
        RenderMode::Shaded,
        RenderMode::Wireframe,
        RenderMode::Triangles,
        RenderMode::Normals,
        RenderMode::Facets,
        RenderMode::Depth,
        RenderMode::Uv,
        RenderMode::Groups,
        RenderMode::Batches,
        RenderMode::Backfaces,
        RenderMode::Overdraw,
        RenderMode::Traversal,
    ];

    pub(crate) fn untouched(&self) -> bool {
        matches!(
            self,
            RenderMode::Wireframe
                | RenderMode::Normals
                | RenderMode::Depth
                | RenderMode::Uv
                | RenderMode::Overdraw
                | RenderMode::Traversal
        )
    }

    pub fn name(&self) -> &'static str {
        match self {
            RenderMode::Shaded => "shaded",
            RenderMode::Wireframe => "wireframe",
            RenderMode::Triangles => "triangles",
            RenderMode::Normals => "normals",
            RenderMode::Facets => "facets",
            RenderMode::Depth => "depth",
            RenderMode::Uv => "uv",
            RenderMode::Groups => "groups",
            RenderMode::Batches => "batches",
            RenderMode::Backfaces => "backfaces",
            RenderMode::Overdraw => "overdraw",
            RenderMode::Traversal => "traversal",
        }
    }
}

pub fn palette(index: usize) -> V3 {
    let h = (index as f32 * 0.618_034 + 0.12).fract() * 6.0;
    let (s, v) = (0.55, 0.85);
    let f = h.fract();
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let c = match h as u32 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    };
    c.map(to_linear)
}

pub(crate) type BatchKey<M> = (usize, M, [Option<usize>; 5]);

pub(crate) fn batch_key<M: Material>(scene: &Scene<M>, s: &Surface<M>) -> BatchKey<M> {
    let image = |i: Option<usize>| i.filter(|i| *i < scene.images.len());
    (
        s.group,
        s.material,
        [
            image(s.texture),
            image(s.normal_map),
            image(s.metal_rough_map),
            image(s.occlusion_map),
            image(s.emission_map),
        ],
    )
}

pub(crate) fn batches<M: Material>(scene: &Scene<M>) -> (Vec<Option<usize>>, usize) {
    let mut keys: Vec<BatchKey<M>> = Vec::new();
    let ids = scene
        .surfaces
        .iter()
        .map(|s| {
            if s.positions.len() < 3 {
                return None;
            }
            let key = batch_key(scene, s);
            Some(keys.iter().position(|k| *k == key).unwrap_or_else(|| {
                keys.push(key);
                keys.len() - 1
            }))
        })
        .collect();
    (ids, keys.len())
}

pub(crate) type Aabb = (V3, V3);

pub(crate) const EMPTY: Aabb = ([f32::MAX; 3], [f32::MIN; 3]);

pub(crate) fn grow(aabb: &mut Aabb, p: V3) {
    aabb.0 = std::array::from_fn(|k| aabb.0[k].min(p[k]));
    aabb.1 = std::array::from_fn(|k| aabb.1[k].max(p[k]));
}

pub(crate) fn placed(aabb: &Aabb, look: &Look) -> [V3; 8] {
    let (lo, hi) = aabb;
    std::array::from_fn(|k| {
        look.place([
            if k & 1 == 0 { lo[0] } else { hi[0] },
            if k & 2 == 0 { lo[1] } else { hi[1] },
            if k & 4 == 0 { lo[2] } else { hi[2] },
        ])
    })
}

pub(crate) fn depth_range(corners: &[[V3; 8]], vw: &View, ortho: bool) -> (f32, f32) {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for c in corners.iter().flatten() {
        let depth = dot(sub(*c, vw.eye), vw.forward);
        lo = lo.min(depth);
        hi = hi.max(depth);
    }
    if hi < lo || (!ortho && hi <= 0.0) {
        return (vw.near, vw.far);
    }
    let pad = (hi - lo).max(vw.dist * 1.0e-3) * 0.01;
    let (near, far) = (lo - pad, hi + pad);
    if ortho {
        (near, far)
    } else {
        (near.max(far * 1.0e-3), far)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub background: Color,
    pub lighting: Lighting,
    pub cap: Color,
    pub selected: Color,
    pub selected_tint: f32,
}

impl Default for Style {
    fn default() -> Self {
        Style::BENCH
    }
}

impl Style {
    pub const BENCH: Style = Style {
        background: BACKGROUND,
        lighting: Lighting::STUDIO,
        cap: rgb8(237, 140, 46),
        selected: rgb8(245, 166, 59),
        selected_tint: 0.35,
    };
}

pub const fn point(x: f32, y: f32) -> Point {
    Point { x, y }
}

fn centre_of(rect: Rect) -> Point {
    let (x, y) = rect.center();
    point(x, y)
}

const fn rgb8(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba8(r, g, b, 255)
}

fn size_of(rect: Rect) -> Point {
    point(rect.w, rect.h)
}

pub fn rgb(c: Color) -> V3 {
    [c.r, c.g, c.b]
}

pub fn to_srgb(l: f32) -> f32 {
    if l <= 0.0031308 {
        l.max(0.0) * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

pub fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn norm(a: V3) -> V3 {
    scale(a, 1.0 / dot(a, a).sqrt().max(1.0e-12))
}

pub fn hit_triangle(origin: V3, direction: V3, [a, b, c]: [V3; 3]) -> Option<f32> {
    let (e1, e2) = (sub(b, a), sub(c, a));
    let p = cross(direction, e2);
    let det = dot(e1, p);
    if det.abs() < 1.0e-12 {
        return None;
    }
    let s = sub(origin, a);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(direction, q) / det;
    let t = dot(e2, q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub shift: V3,
    pub ortho: bool,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            yaw: 0.6,
            pitch: 0.55,
            zoom: 1.0,
            shift: [0.0; 3],
            ortho: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cut {
    pub normal: V3,
    pub offset: f32,
}

impl Cut {
    pub fn keeps(&self, p: V3) -> bool {
        dot(p, self.normal) <= self.offset
    }
}

pub struct View {
    pub dist: f32,
    pub focal: f32,
    pub eye: V3,
    pub target: V3,
    pub right: V3,
    pub up: V3,
    pub forward: V3,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

pub fn view<M>(scene: &Scene<M>, cam: &Camera, size: Point) -> View {
    let (cy, sy, cp, sp) = (
        cam.yaw.cos(),
        cam.yaw.sin(),
        cam.pitch.cos(),
        cam.pitch.sin(),
    );
    let eye_dir = scene.up.turned_from_z_up([sy * cp, -cy * cp, sp]);
    let dist = scene.radius * DISTANCE;
    let forward = norm(scale(eye_dir, -1.0));
    let right = norm(cross(forward, scene.up.axis()));
    let right = if dot(right, right) < 0.5 {
        [1.0, 0.0, 0.0]
    } else {
        right
    };
    let up = cross(right, forward);
    let focal = size.x.min(size.y) * 1.25 * cam.zoom;
    let target = add(scene.centre, cam.shift);
    let eye = add(target, scale(eye_dir, dist));
    View {
        dist,
        focal,
        eye,
        target,
        right,
        up,
        forward,
        fov_y: 2.0 * (size.y * 0.5 / focal).atan(),
        near: dist * 0.02,
        far: dist * 10.0,
    }
}

impl Camera {
    pub fn panned<M>(self, scene: &Scene<M>, size: Point, delta: Point) -> Camera {
        let f = view(scene, &self, size);
        let per_pixel = f.dist / f.focal;
        let moved = add(
            scale(f.right, -delta.x * per_pixel),
            scale(f.up, delta.y * per_pixel),
        );
        Camera {
            shift: add(self.shift, moved),
            ..self
        }
    }

    pub fn zoomed<M>(
        self,
        scene: &Scene<M>,
        rect: Rect,
        at: Point,
        factor: f32,
        anchor: Option<V3>,
    ) -> Camera {
        let zoom = (self.zoom * factor).clamp(0.1, 400.0);
        let before = view(scene, &self, size_of(rect));
        let after = Camera { zoom, ..self };
        let focal_after = view(scene, &after, size_of(rect)).focal;
        let depth = match (self.ortho, anchor) {
            (false, Some(p)) => dot(sub(p, before.eye), before.forward).max(before.dist * 0.02),
            _ => before.dist,
        };
        let change = depth / before.focal - depth / focal_after;
        let (dx, dy) = (at.x - centre_of(rect).x, at.y - centre_of(rect).y);
        let moved = add(
            scale(before.right, dx * change),
            scale(before.up, -dy * change),
        );
        Camera {
            shift: add(self.shift, moved),
            ..after
        }
    }

    pub fn orbited<M>(
        self,
        scene: &Scene<M>,
        size: Point,
        yaw: f32,
        pitch: f32,
        pivot: V3,
    ) -> Camera {
        let before = view(scene, &self, size);
        let turned = Camera {
            yaw: self.yaw + yaw,
            pitch: (self.pitch + pitch).clamp(-1.5699, 1.5699),
            ..self
        };
        let after = view(scene, &turned, size);
        let offset = sub(before.target, pivot);
        let local = [
            dot(offset, before.right),
            dot(offset, before.up),
            dot(offset, before.forward),
        ];
        let rotated = add(
            add(scale(after.right, local[0]), scale(after.up, local[1])),
            scale(after.forward, local[2]),
        );
        let target = add(pivot, rotated);
        Camera {
            shift: add(turned.shift, sub(target, after.target)),
            ..turned
        }
    }

    pub fn framed<M>(self, scene: &Scene<M>, centre: V3, span: f32) -> Camera {
        let dist = scene.radius * DISTANCE;
        Camera {
            shift: sub(centre, scene.centre),
            zoom: dist / (1.25 * span.max(1.0e-6) * 1.15),
            ..self
        }
    }
}

pub struct Projector {
    pub ortho: Option<f32>,
    pub eye: V3,
    pub right: V3,
    pub up: V3,
    pub forward: V3,
    pub focal: f32,
    pub centre: Point,
}

impl Projector {
    pub fn new<M>(scene: &Scene<M>, cam: &Camera, rect: Rect) -> Projector {
        let vw = view(scene, cam, size_of(rect));
        Projector::of(&vw, cam.ortho, rect)
    }

    fn of(vw: &View, ortho: bool, rect: Rect) -> Projector {
        Projector {
            ortho: ortho.then_some(vw.dist),
            eye: vw.eye,
            right: vw.right,
            up: vw.up,
            forward: vw.forward,
            focal: vw.focal,
            centre: centre_of(rect),
        }
    }

    pub fn project(&self, p: V3) -> Option<Point> {
        let d = sub(p, self.eye);
        let z = dot(d, self.forward);
        if let Some(dist) = self.ortho {
            return Some(point(
                self.centre.x + dot(d, self.right) / dist * self.focal,
                self.centre.y - dot(d, self.up) / dist * self.focal,
            ));
        }
        (z > 1.0e-6).then(|| {
            point(
                self.centre.x + dot(d, self.right) / z * self.focal,
                self.centre.y - dot(d, self.up) / z * self.focal,
            )
        })
    }

    pub fn ray(&self, at: Point) -> (V3, V3) {
        let (dx, dy) = (
            (at.x - self.centre.x) / self.focal,
            (at.y - self.centre.y) / self.focal,
        );
        if let Some(dist) = self.ortho {
            let origin = add(
                add(self.eye, scale(self.right, dx * dist)),
                scale(self.up, -dy * dist),
            );
            return (origin, self.forward);
        }
        let direction = norm(add(
            add(self.forward, scale(self.right, dx)),
            scale(self.up, -dy),
        ));
        (self.eye, direction)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hit {
    pub surface: usize,
    pub point: V3,
    pub distance: f32,
}

#[derive(Clone)]
pub struct Viewer<M: Material = ()> {
    scene: Arc<Scene<M>>,
    camera: Camera,
    vantage: Option<Vantage>,
    looks: Arc<[Look]>,
    cut: Option<Cut>,
    style: Style,
    trace: Option<Trace>,
    environment: Option<EnvironmentLight>,
    mode: RenderMode,
    edges: bool,
    line_scale: f32,
    effects: Effects,
    globals: [[f32; 4]; 4],
    rigs: Arc<[Posed]>,
    culling: Culling,
    live: live::LiveImages,
    area_lights: Arc<[AreaLight]>,
    point_lights: Arc<[PointLight]>,
    fog: Option<Fog>,
    region: Option<Rect>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Effects {
    pub bloom: f32,
    pub shadows: bool,
    pub shadow_size: u32,
    pub occlusion: bool,
    pub occlusion_radius: f32,
    pub reflections: bool,
    pub soft_shadows: bool,
    pub contact_shadows: f32,
    pub fill_shadows: bool,
    pub sky_shadows: bool,
    pub scatter: u32,
    pub detail: bool,
    pub tone: Tone,
    pub aperture: f32,
    pub focus: f32,
    pub supersample: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tone {
    #[default]
    Neutral,
    Filmic,
}

impl Effects {
    pub const NONE: Effects = Effects {
        bloom: 0.0,
        shadows: false,
        shadow_size: 2048,
        occlusion: false,
        occlusion_radius: 0.12,
        reflections: false,
        soft_shadows: false,
        contact_shadows: 0.0,
        fill_shadows: false,
        sky_shadows: false,
        scatter: 0,
        detail: false,
        tone: Tone::Neutral,
        aperture: 0.0,
        focus: 1.0,
        supersample: 1,
    };
    pub const LOW: Effects = Effects {
        shadows: true,
        shadow_size: 1024,
        tone: Tone::Filmic,
        ..Effects::NONE
    };
    pub const MEDIUM: Effects = Effects {
        bloom: 0.15,
        shadow_size: 2048,
        soft_shadows: true,
        occlusion: true,
        occlusion_radius: 0.05,
        scatter: 11,
        detail: true,
        ..Effects::LOW
    };
    pub const HIGH: Effects = Effects {
        shadow_size: 4096,
        occlusion_radius: 0.1,
        contact_shadows: 0.015,
        fill_shadows: true,
        sky_shadows: true,
        scatter: 25,
        reflections: true,
        ..Effects::MEDIUM
    };
    pub const ULTRA: Effects = Effects {
        supersample: 2,
        ..Effects::HIGH
    };
    pub const LEVELS: [(&'static str, Effects); 4] = [
        ("low", Effects::LOW),
        ("medium", Effects::MEDIUM),
        ("high", Effects::HIGH),
        ("ultra", Effects::ULTRA),
    ];

    pub fn focused(self, aperture: f32, focus: f32) -> Effects {
        Effects {
            aperture: aperture.max(0.0),
            focus: focus.max(1.0e-3),
            ..self
        }
    }
}

impl Default for Effects {
    fn default() -> Self {
        Effects {
            bloom: 0.8,
            shadows: true,
            occlusion: true,
            reflections: true,
            scatter: 11,
            detail: true,
            ..Effects::NONE
        }
    }
}

impl<M: Material> Viewer<M> {
    pub fn new(scene: Arc<Scene<M>>, camera: Camera) -> Viewer<M> {
        Viewer {
            scene,
            camera,
            vantage: None,
            looks: Arc::new([]),
            cut: None,
            style: Style::default(),
            trace: None,
            environment: None,
            mode: RenderMode::Shaded,
            edges: true,
            line_scale: 1.0,
            effects: Effects::default(),
            globals: [[0.0; 4]; 4],
            rigs: Arc::new([]),
            culling: Culling::default(),
            live: Default::default(),
            area_lights: Arc::new([]),
            point_lights: Arc::new([]),
            fog: None,
            region: None,
        }
    }

    pub fn live_image(
        mut self,
        slot: usize,
        view: wgpu::TextureView,
        encoding: ImageEncoding,
    ) -> Viewer<M> {
        self.live.insert(slot, live::LiveImage::new(view, encoding));
        self
    }

    pub fn culling(mut self, culling: Culling) -> Viewer<M> {
        self.culling = culling;
        self
    }

    pub fn rigs(mut self, rigs: impl Into<Arc<[Posed]>>) -> Viewer<M> {
        self.rigs = rigs.into();
        self
    }

    pub(crate) fn rig_part(&self, surface: usize) -> Option<(&Posed, usize)> {
        self.rigs
            .iter()
            .find_map(|posed| Some((posed, posed.part_of(surface)?)))
    }

    pub fn globals(mut self, globals: [[f32; 4]; 4]) -> Viewer<M> {
        self.globals = globals;
        self
    }

    pub fn effects(mut self, effects: Effects) -> Viewer<M> {
        self.effects = effects;
        self
    }

    pub fn scale_lines(mut self, by: f32) -> Viewer<M> {
        self.line_scale = (self.line_scale * by).max(self.line_scale.min(1.0));
        self
    }

    pub fn line_scale(mut self, pixels_per_unit: f32) -> Viewer<M> {
        self.line_scale = pixels_per_unit;
        self
    }

    pub(crate) fn sky_patches(&self) -> Vec<(V3, f32)> {
        let patches: Vec<(V3, f32)> = match &self.environment {
            Some(e) => e.patches().collect(),
            None => environment::even_patches(|d| self.style.lighting.environment(d)).collect(),
        };
        let turned = |(toward, light)| (self.scene.up.turned_from_z_up(toward), light);
        patches.into_iter().map(turned).collect()
    }

    pub(crate) fn ambient(&self) -> (V3, V3) {
        match &self.environment {
            Some(e) => (e.up(), e.down()),
            None => (self.style.lighting.sky(), self.style.lighting.ground()),
        }
    }

    pub fn fog(mut self, fog: Option<Fog>) -> Viewer<M> {
        self.fog = fog;
        self
    }

    pub fn region(mut self, region: Option<Rect>) -> Viewer<M> {
        self.region = region;
        self
    }

    pub fn area_lights(mut self, lights: impl Into<Arc<[AreaLight]>>) -> Viewer<M> {
        self.area_lights = lights.into();
        self
    }

    pub fn point_lights(mut self, lights: impl Into<Arc<[PointLight]>>) -> Viewer<M> {
        self.point_lights = lights.into();
        self
    }

    pub fn environment(mut self, environment: Option<EnvironmentLight>) -> Viewer<M> {
        self.environment = environment;
        self
    }

    pub fn mode(mut self, mode: RenderMode) -> Viewer<M> {
        self.mode = mode;
        self
    }

    pub fn edges(mut self, on: bool) -> Viewer<M> {
        self.edges = on;
        self
    }

    pub fn lighting(mut self, lighting: Lighting) -> Viewer<M> {
        self.style.lighting = lighting;
        self
    }

    pub fn trace(mut self, trace: Option<Trace>) -> Viewer<M> {
        self.trace = trace;
        self
    }

    pub fn looks(mut self, looks: impl Into<Arc<[Look]>>) -> Viewer<M> {
        self.looks = looks.into();
        self
    }

    pub fn cut(mut self, cut: Option<Cut>) -> Viewer<M> {
        self.cut = cut;
        self
    }

    pub fn style(mut self, style: Style) -> Viewer<M> {
        self.style = style;
        self
    }

    pub fn camera(&self) -> Camera {
        self.camera
    }

    pub fn camera_at(mut self, camera: Camera) -> Viewer<M> {
        self.camera = camera;
        self
    }

    pub fn vantage(mut self, vantage: Option<Vantage>) -> Viewer<M> {
        self.vantage = vantage;
        self
    }

    pub(crate) fn ortho(&self) -> bool {
        self.vantage.is_none() && self.camera.ortho
    }

    pub fn scene(&self) -> &Scene<M> {
        &self.scene
    }

    pub fn look(&self, group: usize) -> Look {
        self.looks.get(group).copied().unwrap_or_default()
    }

    pub fn projector(&self, rect: Rect) -> Projector {
        Projector::of(&self.view(size_of(rect)), self.ortho(), rect)
    }

    pub fn view(&self, size: Point) -> View {
        match &self.vantage {
            Some(vantage) => vantage.view_in(size, self.scene.up),
            None => view(&self.scene, &self.camera, size),
        }
    }

    pub fn pick(&self, rect: Rect, at: Point) -> Option<Hit> {
        let (origin, direction) = self.projector(rect).ray(at);
        let along = |d: f32| add(origin, scale(direction, d));
        let kept = |p: V3| self.cut.is_none_or(|c| c.keeps(p));
        let slope = dot(direction, self.view(size_of(rect)).forward);
        let in_range = |d: f32| {
            self.vantage
                .is_none_or(|p| (p.near..=p.far).contains(&(d * slope)))
        };
        self.scene
            .surfaces
            .iter()
            .enumerate()
            .filter(|(_, s)| self.look(s.group).visible())
            .flat_map(|(index, s)| {
                let look = self.look(s.group);
                let ghost = look.opacity < 1.0;
                let posed = self
                    .rig_part(index)
                    .and_then(|(posed, _)| Some(posed.shape(index)?.0));
                let positions = posed.as_deref().unwrap_or(&s.positions);
                positions
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .filter_map(|t| {
                        let corners = [look.place(t[0]), look.place(t[1]), look.place(t[2])];
                        hit_triangle(origin, direction, corners)
                            .filter(|d| in_range(*d) && kept(along(*d)))
                    })
                    .min_by(f32::total_cmp)
                    .map(|d| (ghost, d, index))
            })
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|(_, distance, surface)| Hit {
                surface,
                point: along(distance),
                distance,
            })
    }
    pub fn unsupported(&self) -> Option<&'static str> {
        if let Err(error) = self.scene.validate_explicit_images() {
            return Some(error);
        }
        if !self.rigs.iter().all(|posed| posed.matches(&self.scene)) {
            return Some("a rig does not match the scene's surfaces");
        }
        if self.rigs.iter().any(|p| p.rig().up() != self.scene.up) {
            return Some(
                "a rig and its scene have another way up, see Scene::up, Model::load_for and Rig::with_up",
            );
        }
        if let Some(error) = self.vantage.and_then(|p| p.invalid()) {
            return Some(error);
        }
        let traced = self.mode == RenderMode::Traversal
            || (self.mode == RenderMode::Shaded && self.trace.is_some());
        if !traced {
            return None;
        }
        [
            (
                !self.live.is_empty(),
                "live images do not support tracing preview",
            ),
            (
                self.scene
                    .surfaces
                    .iter()
                    .any(|s| s.material.shader().is_some()),
                "material shaders do not support tracing preview",
            ),
            (
                self.point_lights.iter().any(PointLight::shines),
                "point and spot lights do not support tracing preview",
            ),
            (!self.rigs.is_empty(), "rigs do not support tracing preview"),
            (
                self.scene
                    .surfaces
                    .iter()
                    .any(|s| s.texture.is_some() && s.material.tints_texture()),
                "tinted textures do not support tracing preview",
            ),
            (
                self.scene.uses_uv_transform(),
                "UV transform does not support tracing preview",
            ),
            (
                self.scene.uses_extra_maps(),
                "occlusion/emission maps do not support tracing preview",
            ),
            (
                self.scene.uses_material_alpha(),
                "material alpha does not support tracing preview",
            ),
            (
                !self.scene.explicit_images.is_empty(),
                "explicit mip images do not support tracing preview",
            ),
        ]
        .into_iter()
        .find_map(|(used, refusal)| used.then_some(refusal))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        Scene {
            centre: [1.0, 2.0, 3.0],
            radius: 10.0,
            ..Default::default()
        }
    }

    fn rect() -> Rect {
        Rect::new(0.0, 0.0, 800.0, 600.0)
    }

    fn apart(a: Point, b: Point) -> f32 {
        (a.x - b.x).hypot(a.y - b.y)
    }

    fn cameras() -> [Camera; 2] {
        [false, true].map(|ortho| Camera {
            ortho,
            ..Camera::default()
        })
    }

    #[test]
    fn picking_rays_land_where_points_project() {
        for cam in cameras() {
            let projector = Projector::new(&scene(), &cam, rect());
            let at = point(250.0, 410.0);
            let (origin, direction) = projector.ray(at);
            let back = projector
                .project(add(origin, scale(direction, 23.0)))
                .expect("in front");
            assert!(apart(back, at) < 1.0e-2, "ortho {}: {back:?}", cam.ortho);
        }
    }

    #[test]
    fn zoom_keeps_the_point_under_the_cursor() {
        for cam in cameras() {
            let point = [4.0, -3.0, 6.0];
            let at = Projector::new(&scene(), &cam, rect())
                .project(point)
                .expect("in front");
            for factor in [1.8, 0.6] {
                let zoomed = cam.zoomed(&scene(), rect(), at, factor, Some(point));
                let after = Projector::new(&scene(), &zoomed, rect())
                    .project(point)
                    .expect("in front");
                assert!(
                    apart(after, at) < 1.0e-2,
                    "ortho {}: {at:?} -> {after:?}",
                    cam.ortho
                );
                assert!((zoomed.zoom - factor).abs() < 1.0e-6);
            }
        }
    }

    #[test]
    fn orbit_keeps_the_pivot_in_place() {
        for cam in cameras() {
            let pivot = [6.0, 1.0, -2.0];
            let at = Projector::new(&scene(), &cam, rect())
                .project(pivot)
                .expect("in front");
            let turned = cam.orbited(&scene(), size_of(rect()), 0.4, -0.3, pivot);
            let after = Projector::new(&scene(), &turned, rect())
                .project(pivot)
                .expect("in front");
            assert!(
                apart(after, at) < 1.0e-2,
                "ortho {}: {at:?} -> {after:?}",
                cam.ortho
            );
            assert!((turned.yaw - cam.yaw - 0.4).abs() < 1.0e-6);
        }
    }

    #[test]
    fn pan_moves_the_model_with_the_pointer() {
        for cam in cameras() {
            let point = scene().centre;
            let at = Projector::new(&scene(), &cam, rect())
                .project(point)
                .expect("in front");
            let delta = crate::point(30.0, -12.0);
            let panned = cam.panned(&scene(), size_of(rect()), delta);
            let after = Projector::new(&scene(), &panned, rect())
                .project(point)
                .expect("in front");
            assert!(
                apart(after, crate::point(at.x + delta.x, at.y + delta.y)) < 1.0e-2,
                "ortho {}: {after:?}",
                cam.ortho
            );
        }
    }

    #[test]
    fn framing_fits_the_span_across_the_short_side() {
        for cam in cameras() {
            let centre = [5.0, -4.0, 0.0];
            let framed = cam.framed(&scene(), centre, 8.0);
            let projector = Projector::new(&scene(), &framed, rect());
            let a = projector
                .project(add(centre, scale(projector.right, -4.0)))
                .unwrap();
            let b = projector
                .project(add(centre, scale(projector.right, 4.0)))
                .unwrap();
            assert!(apart(projector.project(centre).unwrap(), centre_of(rect())) < 1.0e-2);
            if cam.ortho {
                assert!((b.x - a.x - 600.0 / 1.15).abs() < 1.0e-2, "{}", b.x - a.x);
            }
        }
    }

    #[test]
    fn the_studio_lights_sit_where_the_old_fixed_lights_did() {
        let vw = view(&scene(), &Camera::default(), size_of(rect()));
        let l = Lighting::STUDIO;
        let back = scale(vw.forward, -1.0);
        let old = |r: f32, u: f32, b: f32| {
            norm(add(
                add(scale(vw.right, r), scale(vw.up, u)),
                scale(back, b),
            ))
        };
        for (light, want) in [
            (&l.key, old(-0.35, 0.55, 0.75)),
            (&l.fill, old(0.55, -0.25, 0.8)),
        ] {
            let got = l.direction(light, &vw);
            assert!(dot(got, want) > 0.99999, "{got:?} vs {want:?}");
        }
        let world = Lighting { follow: false, ..l };
        let up = Light {
            elevation: std::f32::consts::FRAC_PI_2,
            ..Light::KEY
        };
        assert!(world.direction(&up, &vw)[2] > 0.9999);
    }

    #[test]
    fn a_cut_keeps_one_side() {
        let cut = Cut {
            normal: [0.0, -1.0, 0.0],
            offset: -2.0,
        };
        assert!(cut.keeps([0.0, 3.0, 0.0]) && !cut.keeps([0.0, 1.0, 0.0]));
    }

    fn square(group: usize, z: f32) -> Surface {
        let (a, b, c, d) = (
            [-1.0, -1.0, z],
            [1.0, -1.0, z],
            [1.0, 1.0, z],
            [-1.0, 1.0, z],
        );
        Surface {
            positions: vec![a, b, c, a, c, d],
            normals: vec![[0.0, 0.0, 1.0]; 6],
            colour: [0.5; 3],
            group,
            ..Default::default()
        }
    }

    #[test]
    fn lines_scale_down_to_one_pixel_and_thinner_ones_stay() {
        let lines = |pixels: f32, by: f32| {
            let viewer: Viewer = Viewer::new(Arc::new(Scene::default()), Camera::default());
            viewer.line_scale(pixels).scale_lines(by).line_scale
        };
        assert_eq!(lines(4.0, 0.5), 2.0);
        assert_eq!(lines(1.5, 0.5), 1.0);
        assert_eq!(lines(0.5, 0.5), 0.5);
    }

    #[test]
    fn picking_prefers_solid_parts_over_ghosts_in_front() {
        let scene = Scene {
            surfaces: vec![square(0, 1.0), square(1, 0.0)],
            radius: 2.0,
            ..Default::default()
        };
        let top = Camera {
            pitch: 1.5699,
            yaw: 0.0,
            ..Camera::default()
        };
        let viewer = Viewer::new(Arc::new(scene), top);
        assert_eq!(
            viewer.pick(rect(), centre_of(rect())).map(|h| h.surface),
            Some(0)
        );
        let ghost = Look {
            opacity: 0.4,
            ..Look::default()
        };
        let viewer = viewer.looks(vec![ghost, Look::default()]);
        let hit = viewer.pick(rect(), centre_of(rect())).unwrap();
        assert_eq!(hit.surface, 1);
        assert!(hit.point[2].abs() < 1.0e-4, "{hit:?}");
        let viewer = viewer.looks(vec![Look::HIDDEN, Look::HIDDEN]);
        assert!(viewer.pick(rect(), centre_of(rect())).is_none());
    }
}
