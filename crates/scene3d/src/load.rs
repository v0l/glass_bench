use super::clip::{Channel, ChannelTarget, Clip, Interpolation};
use super::model::{Model, ModelMaterial};
use super::rig::{
    Constraint, Expression, Follow, Joint, Morph, MorphTarget, Node, Rig, RigSource, Skin,
    Transform, solving_order,
};
use super::{
    AlphaMode, Finish, IDENTITY, Image, LevelCut, Pbr, Placement, Surface, Up, V3, cross, norm,
    sub, to_srgb,
};
use gltf::animation::util::ReadOutputs;
use gltf::mesh::Mode;
use serde_json::Value;
use serde_vrm::vrm0::{self, PresetName};
use serde_vrm::vrm1::vrmc_node_constraint::{
    self as follow, AimAxis, RollAxis, VrmcNodeConstraint,
};
use serde_vrm::vrm1::vrmc_vrm::VrmcVrm;
use serde_vrm::vrm1::vrmc_vrm::expressions::Expressions;
use serde_vrm::vrm1::vrmc_vrm::humanoid::{HumanBoneName, Humanoid};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

mod mixamo;
mod spring;

const MATTE: f32 = 0.9;
const SKIN_ROUGHNESS: f32 = 0.45;
const EYE_ROUGHNESS: f32 = 0.4;
const VRM0_FULL_WEIGHT: f32 = 100.0;

#[derive(Debug)]
pub enum LoadError {
    Gltf(gltf::Error),
    Broken(&'static str),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            LoadError::Gltf(error) => write!(f, "{error}"),
            LoadError::Broken(reason) => write!(f, "broken model: {reason}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadError::Gltf(error) => Some(error),
            LoadError::Broken(_) => None,
        }
    }
}

impl From<gltf::Error> for LoadError {
    fn from(error: gltf::Error) -> Self {
        LoadError::Gltf(error)
    }
}

impl From<&'static str> for LoadError {
    fn from(reason: &'static str) -> Self {
        LoadError::Broken(reason)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadOptions {
    pub relight_unlit: bool,
}

struct Loader<'a> {
    document: &'a gltf::Document,
    buffers: &'a [gltf::buffer::Data],
    base: Option<&'a Path>,
    options: LoadOptions,
    source: RigSource,
    surfaces: Vec<Surface<ModelMaterial>>,
    materials: Vec<String>,
    images: Vec<Image>,
    loaded: HashMap<(usize, bool), Option<usize>>,
    morphs: HashMap<usize, Range<usize>>,
    notes: Vec<String>,
    levels_loaded: HashMap<usize, Vec<usize>>,
    chains: Vec<Vec<LevelCut>>,
}

fn readable(document: &gltf::Document, buffers: &[gltf::buffer::Data]) -> Result<(), &'static str> {
    let whole = |view: gltf::buffer::View| {
        let end = view.offset().checked_add(view.length());
        end.is_some_and(|end| end <= buffers[view.buffer().index()].len())
    };
    if !document.views().all(whole) {
        return Err("a buffer view ends past its buffer");
    }
    let fits = |view: gltf::buffer::View, offset: usize, size: usize, count: usize| {
        let stride = view.stride().unwrap_or(size);
        count == 0
            || stride
                .checked_mul(count - 1)
                .and_then(|n| n.checked_add(size)?.checked_add(offset))
                .is_some_and(|end| end <= view.length())
    };
    for accessor in document.accessors() {
        let (size, count) = (accessor.size(), accessor.count());
        if let Some(view) = accessor.view()
            && !fits(view, accessor.offset(), size, count)
        {
            return Err("an accessor ends past its buffer view");
        }
        if let Some(sparse) = accessor.sparse() {
            let (indices, values) = (sparse.indices(), sparse.values());
            let index = indices.index_type().size();
            if !fits(indices.view(), indices.offset(), index, sparse.count())
                || !fits(values.view(), values.offset(), size, sparse.count())
            {
                return Err("a sparse accessor ends past its buffer view");
            }
        }
    }
    Ok(())
}

fn triangles(mode: Mode, order: &[u32]) -> Option<Vec<u32>> {
    match mode {
        Mode::Triangles => Some(order.as_chunks::<3>().0.as_flattened().to_vec()),
        Mode::TriangleStrip => Some(
            order
                .windows(3)
                .enumerate()
                .flat_map(|(i, t)| {
                    if i % 2 == 0 {
                        [t[0], t[1], t[2]]
                    } else {
                        [t[1], t[0], t[2]]
                    }
                })
                .collect(),
        ),
        Mode::TriangleFan => Some(
            order
                .get(1..)
                .unwrap_or_default()
                .windows(2)
                .flat_map(|t| [order[0], t[0], t[1]])
                .collect(),
        ),
        _ => None,
    }
}

fn picked<T: Clone>(items: &[T], order: &[u32]) -> Vec<T> {
    order
        .iter()
        .filter_map(|i| items.get(*i as usize))
        .cloned()
        .collect()
}

fn flat(skin: &Skin) -> Skin {
    let positions = picked(&skin.positions, &skin.indices);
    let normals = positions
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|t| [norm(cross(sub(t[1], t[0]), sub(t[2], t[0]))); 3])
        .collect();
    let targets = skin
        .targets
        .iter()
        .map(|t| MorphTarget {
            morph: t.morph,
            positions: picked(&t.positions, &skin.indices),
            normals: Vec::new(),
        })
        .collect();
    Skin {
        normals,
        uvs: picked(&skin.uvs, &skin.indices),
        tangents: Vec::new(),
        indices: (0..skin.indices.len() as u32).collect(),
        influences: picked(&skin.influences, &skin.indices),
        targets,
        positions,
    }
}

fn eight_bit(data: &gltf::image::Data) -> Image {
    use gltf::image::Format;
    let (channels, bytes) = match data.format {
        Format::R8 => (1, 1),
        Format::R8G8 => (2, 1),
        Format::R8G8B8 => (3, 1),
        Format::R8G8B8A8 => (4, 1),
        Format::R16 => (1, 2),
        Format::R16G16 => (2, 2),
        Format::R16G16B16 => (3, 2),
        Format::R16G16B16A16 => (4, 2),
        Format::R32G32B32FLOAT => (3, 4),
        Format::R32G32B32A32FLOAT => (4, 4),
    };
    let level = |b: &[u8]| match *b {
        [v] => v,
        [a, b] => (u16::from_ne_bytes([a, b]) >> 8) as u8,
        [a, b, c, d] => {
            (f32::from_ne_bytes([a, b, c, d]).clamp(0.0, 1.0) * u8::MAX as f32).round() as u8
        }
        _ => 0,
    };
    let rgba = data
        .pixels
        .chunks_exact(channels * bytes)
        .flat_map(|pixel| {
            let at = |channel: usize| level(&pixel[channel * bytes..][..bytes]);
            match channels {
                1 => [at(0), at(0), at(0), u8::MAX],
                2 => [at(0), at(0), at(0), at(1)],
                3 => [at(0), at(1), at(2), u8::MAX],
                _ => [at(0), at(1), at(2), at(3)],
            }
        })
        .collect();
    Image {
        width: data.width as usize,
        height: data.height as usize,
        rgba,
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Mapping {
    set: u32,
    offset: [f32; 2],
    rotation: f32,
    scale: [f32; 2],
}

impl Mapping {
    fn plain(set: u32) -> Mapping {
        Mapping {
            set,
            offset: [0.0; 2],
            rotation: 0.0,
            scale: [1.0; 2],
        }
    }

    fn of(info: &gltf::texture::Info) -> Mapping {
        info.texture_transform()
            .map_or(Mapping::plain(info.tex_coord()), |t| Mapping {
                set: t.tex_coord().unwrap_or(info.tex_coord()),
                offset: t.offset(),
                rotation: t.rotation(),
                scale: t.scale(),
            })
    }

    fn keeps_direction(&self) -> bool {
        self.rotation == 0.0 && self.scale.iter().all(|s| *s > 0.0)
    }

    fn place(&self, [u, v]: [f32; 2]) -> [f32; 2] {
        let (sin, cos) = self.rotation.sin_cos();
        let (u, v) = (u * self.scale[0], v * self.scale[1]);
        [
            cos * u + sin * v + self.offset[0],
            cos * v - sin * u + self.offset[1],
        ]
    }
}

fn usable([x, y, z, w]: &[f32; 4]) -> bool {
    let length = x * x + y * y + z * z;
    length.is_finite() && length > 1.0e-6 && w.abs() == 1.0
}

fn mappings(material: &gltf::Material) -> Vec<Mapping> {
    let pbr = material.pbr_metallic_roughness();
    let placed = [
        pbr.base_color_texture(),
        pbr.metallic_roughness_texture(),
        material.emissive_texture(),
    ];
    let plain = [
        material.normal_texture().map(|t| t.tex_coord()),
        material.occlusion_texture().map(|t| t.tex_coord()),
    ];
    placed
        .iter()
        .flatten()
        .map(Mapping::of)
        .chain(plain.into_iter().flatten().map(Mapping::plain))
        .collect()
}

fn target_names(mesh: &gltf::Mesh) -> Vec<String> {
    let extras = std::iter::once(mesh.extras()).chain(mesh.primitives().map(|p| p.extras()));
    extras
        .flatten()
        .filter_map(|raw| serde_json::from_str::<Value>(raw.get()).ok())
        .find_map(|extras| {
            let names = extras.get("targetNames")?.as_array()?;
            let name = |n: &Value| n.as_str().unwrap_or_default().to_string();
            Some(names.iter().map(name).collect())
        })
        .unwrap_or_default()
}

fn shown(document: &gltf::Document) -> Vec<gltf::Node<'_>> {
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next());
    let Some(scene) = scene else {
        return document.nodes().collect();
    };
    let mut out: Vec<gltf::Node> = scene.nodes().collect();
    let mut at = 0;
    while at < out.len() && out.len() <= document.nodes().len() {
        let children: Vec<gltf::Node> = out[at].children().collect();
        out.extend(children);
        at += 1;
    }
    out
}

fn preset(name: &PresetName) -> Option<&'static str> {
    Some(match name {
        PresetName::Unknown => return None,
        PresetName::Neutral => "neutral",
        PresetName::A => "aa",
        PresetName::I => "ih",
        PresetName::U => "ou",
        PresetName::E => "ee",
        PresetName::O => "oh",
        PresetName::Blink => "blink",
        PresetName::Joy => "happy",
        PresetName::Angry => "angry",
        PresetName::Sorrow => "sad",
        PresetName::Fun => "relaxed",
        PresetName::LookUp => "lookUp",
        PresetName::LookDown => "lookDown",
        PresetName::LookLeft => "lookLeft",
        PresetName::LookRight => "lookRight",
        PresetName::BlinkLeft => "blinkLeft",
        PresetName::BlinkRight => "blinkRight",
    })
}

impl<'a> Loader<'a> {
    fn note(&mut self, text: String) {
        if !self.notes.contains(&text) {
            log::warn!("scene3d: {text}");
            self.notes.push(text);
        }
    }

    fn vrm0(&self) -> Option<&'a Value> {
        self.document.extension_value(vrm0::Vrm::EXTENSION_NAME)
    }

    fn vrm1(&self) -> Option<&'a Value> {
        self.document.extension_value(VrmcVrm::EXTENSION_NAME)
    }

    fn nodes(&mut self) {
        self.source.nodes = self
            .document
            .nodes()
            .map(|node| {
                let (translation, rotation, scale) = node.transform().decomposed();
                Node {
                    name: node.name().unwrap_or_default().into(),
                    parent: None,
                    rest: Transform {
                        translation,
                        rotation,
                        scale,
                    },
                }
            })
            .collect();
        for node in self.document.nodes() {
            for child in node.children() {
                self.source.nodes[child.index()].parent = Some(node.index());
            }
        }
    }

    fn map(&mut self, texture: &gltf::Texture, normal: bool) -> Option<usize> {
        let image = texture.source();
        let key = (image.index(), normal);
        if let Some(known) = self.loaded.get(&key) {
            return *known;
        }
        let made = match gltf::image::Data::from_source(image.source(), self.base, self.buffers) {
            Ok(data) => {
                let mut image = eight_bit(&data);
                if normal {
                    for pixel in image.rgba.as_chunks_mut::<4>().0 {
                        pixel[1] = u8::MAX - pixel[1];
                    }
                }
                self.images.push(image);
                Some(self.images.len() - 1)
            }
            Err(error) => {
                self.note(format!("image {} is left out: {error}", image.index()));
                None
            }
        };
        self.loaded.insert(key, made);
        made
    }

    fn toon(&self, material: &gltf::Material) -> bool {
        let old = || {
            let shader = self
                .vrm0()?
                .get("materialProperties")?
                .get(material.index()?)?
                .get("shader")?;
            Some(shader.as_str()?.ends_with("MToon"))
        };
        material.extension_value("VRMC_materials_mtoon").is_some() || old().unwrap_or(false)
    }

    fn surface(&mut self, material: &gltf::Material, coloured: bool) -> Surface<ModelMaterial> {
        let pbr = material.pbr_metallic_roughness();
        let [red, green, blue, alpha] = pbr.base_color_factor();
        let relit = material.unlit() && (self.options.relight_unlit || self.toon(material));
        let strength = material.emissive_strength().unwrap_or(1.0);
        let finish = if relit || material.unlit() || self.document.skins().len() == 0 {
            Finish::Plain
        } else {
            let texture = pbr.base_color_texture().map(|t| t.texture());
            let image = texture.and_then(|t| t.source().name());
            match Finish::of_name(material.name().unwrap_or_default()) {
                Finish::Plain => image.map_or(Finish::Plain, Finish::of_name),
                named => named,
            }
        };
        let roughest = match finish {
            Finish::Skin { .. } if pbr.metallic_roughness_texture().is_none() => SKIN_ROUGHNESS,
            Finish::Eye { .. } => EYE_ROUGHNESS,
            _ => 1.0,
        };
        let [texture, metal_rough_map, emission_map] = [
            pbr.base_color_texture(),
            pbr.metallic_roughness_texture().filter(|_| !relit),
            material.emissive_texture(),
        ]
        .map(|info| info.and_then(|t| self.map(&t.texture(), false)));
        Surface {
            colour: [red, green, blue].map(to_srgb),
            texture,
            metal_rough_map,
            emission_map,
            normal_map: material
                .normal_texture()
                .and_then(|t| self.map(&t.texture(), true)),
            occlusion_map: material
                .occlusion_texture()
                .and_then(|t| self.map(&t.texture(), false)),
            material: ModelMaterial {
                pbr: Pbr {
                    alpha: match material.alpha_mode() {
                        gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
                        gltf::material::AlphaMode::Blend => AlphaMode::Blend,
                        gltf::material::AlphaMode::Mask => AlphaMode::Mask {
                            cutoff: material.alpha_cutoff().unwrap_or(0.5).clamp(0.0, 1.0),
                        },
                    },
                    base_alpha: alpha.clamp(0.0, 1.0),
                    roughness: if relit {
                        MATTE
                    } else {
                        pbr.roughness_factor().min(roughest)
                    },
                    metallic: if relit { 0.0 } else { pbr.metallic_factor() },
                    emission: material.emissive_factor().map(|c| c * strength),
                    occlusion_strength: material
                        .occlusion_texture()
                        .map_or(1.0, |t| t.strength().clamp(0.0, 1.0)),
                    normal_scale: material.normal_texture().map_or(1.0, |t| t.scale()),
                    specular: material.specular().map_or(0.5, |s| {
                        let tint = s.specular_color_factor().into_iter().fold(0.0, f32::max);
                        0.5 * s.specular_factor() * tint
                    }),
                    ..Pbr::default()
                },
                unlit: material.unlit() && !relit,
                tinted: coloured || [red, green, blue] != [1.0; 3],
                finish,
                double_sided: material.double_sided(),
            },
            ..Default::default()
        }
    }

    fn levels(&mut self, document: &gltf::Document) {
        let mut seen: Vec<usize> = Vec::new();
        for node in document.nodes() {
            let Some(ids) = node
                .extension_value("MSFT_lod")
                .and_then(|value| value.get("ids"))
                .and_then(Value::as_array)
            else {
                continue;
            };
            let mut members = vec![node.index()];
            for id in ids.iter().filter_map(Value::as_u64) {
                if let Ok(index) = usize::try_from(id) {
                    members.push(index);
                }
            }
            if members.len() < 2 || members.iter().any(|i| seen.contains(i)) {
                continue;
            }
            seen.extend(members.iter().copied());
            let mut cuts = node
                .extras()
                .as_deref()
                .and_then(|raw| serde_json::from_str::<Value>(raw.get()).ok())
                .and_then(|value| {
                    value
                        .get("MSFT_screencoverage")
                        .and_then(Value::as_array)
                        .map(|list| {
                            list.iter()
                                .filter_map(Value::as_f64)
                                .map(|cut| cut as f32)
                                .collect::<Vec<_>>()
                        })
                })
                .unwrap_or_default();
            cuts.resize_with(members.len(), || 0.0);
            let chain = members
                .into_iter()
                .zip(cuts)
                .filter_map(|(index, cut)| {
                    self.levels_loaded
                        .get(&index)
                        .filter(|surfaces| !surfaces.is_empty())
                        .map(|surfaces| LevelCut {
                            surfaces: surfaces.clone(),
                            cut,
                        })
                })
                .collect::<Vec<_>>();
            if chain.len() >= 2 {
                self.chains.push(chain);
            }
        }
    }

    fn level_meshes(&mut self, document: &gltf::Document) -> Result<(), LoadError> {
        let mut held: Vec<(usize, usize)> = Vec::new();
        for node in document.nodes() {
            let Some(ids) = node
                .extension_value("MSFT_lod")
                .and_then(|value| value.get("ids"))
                .and_then(Value::as_array)
            else {
                continue;
            };
            let animated = |index: usize| {
                document.animations().any(|animation| {
                    animation
                        .channels()
                        .any(|channel| channel.target().node().index() == index)
                })
            };
            if node.skin().is_some()
                || animated(node.index())
                || ids
                    .iter()
                    .filter_map(Value::as_u64)
                    .any(|id| match usize::try_from(id) {
                        Ok(index) => animated(index),
                        Err(_) => false,
                    })
            {
                self.note(format!(
                    "MSFT_lod on {:?} is not used on a skinned or animated model",
                    node.name().unwrap_or_default()
                ));
                continue;
            }
            for id in ids.iter().filter_map(Value::as_u64) {
                if let Ok(index) = usize::try_from(id)
                    && !held.iter().any(|(held, _)| *held == index)
                    && !self.levels_loaded.contains_key(&index)
                {
                    held.push((index, node.index()));
                }
            }
        }
        for (index, base) in held {
            let Some(node) = document.nodes().find(|n| n.index() == index) else {
                continue;
            };
            let Some(mesh) = node.mesh() else {
                continue;
            };
            self.source.nodes[index] = self.source.nodes[base].clone();
            self.mesh(&node, &mesh)?;
        }
        Ok(())
    }

    fn joints(&mut self, node: &gltf::Node) -> usize {
        let first = self.source.joints.len();
        let Some(skin) = node.skin() else {
            self.source.joints.push(Joint {
                node: node.index(),
                inverse_bind: IDENTITY,
            });
            return first;
        };
        let binds: Vec<Placement> = skin
            .reader(|b| self.buffers.get(b.index()).map(|d| &d.0[..]))
            .read_inverse_bind_matrices()
            .map(|all| all.map(|m| flatten(&m)).collect())
            .unwrap_or_default();
        let joints = skin.joints().enumerate().map(|(i, joint)| Joint {
            node: joint.index(),
            inverse_bind: binds.get(i).copied().unwrap_or(IDENTITY),
        });
        self.source.joints.extend(joints);
        first
    }

    fn mesh(&mut self, node: &gltf::Node, mesh: &gltf::Mesh) -> Result<(), LoadError> {
        let first = self.surfaces.len();
        let joint = self.joints(node);
        let targets = mesh
            .primitives()
            .map(|p| p.morph_targets().count())
            .max()
            .unwrap_or(0);
        let morph = self.source.morphs.len();
        let names = target_names(mesh);
        let weights = node.weights().or(mesh.weights()).unwrap_or_default();
        self.source.morphs.extend((0..targets).map(|i| Morph {
            name: names.get(i).cloned().unwrap_or_default(),
            rest: weights.get(i).copied().unwrap_or(0.0),
        }));
        self.morphs.insert(node.index(), morph..morph + targets);
        for primitive in mesh.primitives() {
            self.primitive(node, &primitive, (joint, morph))?;
        }
        self.levels_loaded
            .insert(node.index(), (first..self.surfaces.len()).collect());
        Ok(())
    }

    fn primitive(
        &mut self,
        node: &gltf::Node,
        primitive: &gltf::Primitive,
        firsts: (usize, usize),
    ) -> Result<(), LoadError> {
        let Some(mut skin) = self.skin(node, primitive, firsts)? else {
            self.note(format!(
                "a primitive of {:?} has no triangles and is left out",
                node.name().unwrap_or_default()
            ));
            return Ok(());
        };
        let material = primitive.material();
        let mappings = mappings(&material);
        if mappings.iter().any(|m| *m != mappings[0]) {
            self.note(format!(
                "material {:?} maps its textures differently, all follow the first",
                material.name().unwrap_or_default()
            ));
        }
        let buffers = self.buffers;
        let reader = primitive.reader(|b| buffers.get(b.index()).map(|d| &d.0[..]));
        if let Some(mapping) = mappings.first()
            && let Some(uvs) = reader.read_tex_coords(mapping.set)
        {
            skin.uvs = uvs.into_f32().map(|uv| mapping.place(uv)).collect();
            if mapping.keeps_direction()
                && let Some(tangents) = reader.read_tangents()
            {
                skin.tangents = tangents.map(|[x, y, z, w]| [x, y, z, -w]).collect();
                if !skin.tangents.iter().all(usable) {
                    skin.tangents.clear();
                    self.note(format!(
                        "the tangents of {:?} are broken, new ones are made",
                        node.name().unwrap_or_default()
                    ));
                }
            }
        }
        let factor = material.pbr_metallic_roughness().base_color_factor();
        let colours: Vec<V3> = reader.read_colors(0).map_or(Vec::new(), |colours| {
            let own = colours.into_rgb_f32();
            own.map(|c| [0, 1, 2].map(|k| to_srgb(c[k] * factor[k])))
                .collect()
        });
        let mut surface = self.surface(&material, !colours.is_empty());
        surface.uvs = picked(&skin.uvs, &skin.indices);
        surface.colours = picked(&colours, &skin.indices);
        if skin.normals.is_empty() {
            skin = flat(&skin);
        }
        self.surfaces.push(surface);
        self.materials
            .push(material.name().unwrap_or_default().into());
        self.source.skins.push(skin);
        Ok(())
    }

    fn skin(
        &self,
        node: &gltf::Node,
        primitive: &gltf::Primitive,
        (joint, morph): (usize, usize),
    ) -> Result<Option<Skin>, LoadError> {
        let reader = primitive.reader(|b| self.buffers.get(b.index()).map(|d| &d.0[..]));
        let Some(positions) = reader.read_positions() else {
            return Ok(None);
        };
        let positions: Vec<V3> = positions.collect();
        let order: Vec<u32> = match reader.read_indices() {
            Some(indices) => indices.into_u32().collect(),
            None => (0..positions.len() as u32).collect(),
        };
        let Some(indices) = triangles(primitive.mode(), &order) else {
            return Ok(None);
        };
        if indices.iter().any(|i| *i as usize >= positions.len()) {
            return Err(LoadError::Broken("an index is past the last vertex"));
        }
        let mut influences: Vec<Vec<(usize, f32)>> = vec![Vec::new(); positions.len()];
        if node.skin().is_none() {
            influences.fill(vec![(joint, 1.0)]);
        } else {
            for set in 0.. {
                let (Some(joints), Some(weights)) =
                    (reader.read_joints(set), reader.read_weights(set))
                else {
                    break;
                };
                let rows = joints.into_u16().zip(weights.into_f32());
                for (held, (joints, weights)) in influences.iter_mut().zip(rows) {
                    let used = joints.iter().zip(weights).filter(|(_, w)| *w > 0.0);
                    held.extend(used.map(|(j, w)| (joint + *j as usize, w)));
                }
            }
        }
        let targets = reader
            .read_morph_targets()
            .enumerate()
            .map(|(i, (moved, bent, _))| MorphTarget {
                morph: morph + i,
                positions: moved.map_or_else(|| vec![[0.0; 3]; positions.len()], |p| p.collect()),
                normals: bent.map(|n| n.collect()).unwrap_or_default(),
            })
            .collect();
        let normals = reader
            .read_normals()
            .map(|n| n.collect())
            .unwrap_or_default();
        Ok(Some(Skin {
            positions,
            normals,
            uvs: Vec::new(),
            tangents: Vec::new(),
            indices,
            influences,
            targets,
        }))
    }

    fn clips(&self) -> Result<Vec<Arc<Clip>>, LoadError> {
        let clip = |animation: gltf::Animation| {
            let channels = animation
                .channels()
                .filter_map(|channel| self.channel(&channel).transpose())
                .collect::<Result<_, _>>()?;
            let name = animation.name().unwrap_or_default();
            Ok(Arc::new(Clip::new(name, channels)))
        };
        self.document.animations().map(clip).collect()
    }

    fn channel(&self, channel: &gltf::animation::Channel) -> Result<Option<Channel>, LoadError> {
        let reader = channel.reader(|b| self.buffers.get(b.index()).map(|d| &d.0[..]));
        let (Some(times), Some(values)) = (reader.read_inputs(), reader.read_outputs()) else {
            return Err(LoadError::Broken("an animation channel has no keys"));
        };
        let node = channel.target().node().index();
        let (target, values) = match values {
            ReadOutputs::Translations(v) => {
                (ChannelTarget::Translation(node), v.flatten().collect())
            }
            ReadOutputs::Rotations(v) => (
                ChannelTarget::Rotation(node),
                v.into_f32().flatten().collect(),
            ),
            ReadOutputs::Scales(v) => (ChannelTarget::Scale(node), v.flatten().collect()),
            ReadOutputs::MorphTargetWeights(v) => {
                let Some(slots) = self.morphs.get(&node).filter(|s| !s.is_empty()) else {
                    return Ok(None);
                };
                (ChannelTarget::Morphs(slots.clone()), v.into_f32().collect())
            }
        };
        let interpolation = match channel.sampler().interpolation() {
            gltf::animation::Interpolation::Step => Interpolation::Step,
            gltf::animation::Interpolation::Linear => Interpolation::Linear,
            gltf::animation::Interpolation::CubicSpline => Interpolation::Cubic,
        };
        Ok(Some(Channel::new(
            target,
            interpolation,
            times.collect(),
            values,
        )?))
    }

    fn part<T: serde::de::DeserializeOwned>(&mut self, extension: &Value, name: &str) -> Option<T> {
        let value = extension.get(name).filter(|v| !v.is_null())?;
        self.whole(value, name)
    }

    fn whole<T: serde::de::DeserializeOwned>(&mut self, value: &Value, name: &str) -> Option<T> {
        match serde_json::from_value(value.clone()) {
            Ok(part) => Some(part),
            Err(error) => {
                self.note(format!("the avatar's {name} is left out: {error}"));
                None
            }
        }
    }

    fn constraints(&mut self) {
        for node in self.document.nodes() {
            let Some(value) = node.extension_value(VrmcNodeConstraint::EXTENSION_NAME) else {
                continue;
            };
            let Some(constraint) = self.part::<follow::Constraint>(value, "constraint") else {
                continue;
            };
            let (source, follow, weight) = match constraint {
                follow::Constraint::Roll(c) => {
                    let axis = match c.roll_axis {
                        RollAxis::X => [1.0, 0.0, 0.0],
                        RollAxis::Y => [0.0, 1.0, 0.0],
                        RollAxis::Z => [0.0, 0.0, 1.0],
                    };
                    (c.source, Follow::Roll(axis), c.weight)
                }
                follow::Constraint::Aim(c) => {
                    let axis = match c.aim_axis {
                        AimAxis::PositiveX => [1.0, 0.0, 0.0],
                        AimAxis::NegativeX => [-1.0, 0.0, 0.0],
                        AimAxis::PositiveY => [0.0, 1.0, 0.0],
                        AimAxis::NegativeY => [0.0, -1.0, 0.0],
                        AimAxis::PositiveZ => [0.0, 0.0, 1.0],
                        AimAxis::NegativeZ => [0.0, 0.0, -1.0],
                    };
                    (c.source, Follow::Aim(axis), c.weight)
                }
                follow::Constraint::Rotation(c) => (c.source, Follow::Rotation, c.weight),
            };
            self.source.constraints.push(Constraint {
                node: node.index(),
                source: source as usize,
                follow,
                weight,
            });
        }
        if let Err(reason) = solving_order(&self.source.nodes, &self.source.constraints) {
            self.note(format!("the avatar's constraints are left out: {reason}"));
            self.source.constraints.clear();
        }
    }

    fn slot(&self, node: usize, index: u32) -> Option<usize> {
        self.morphs.get(&node)?.clone().nth(index as usize)
    }

    fn bones(&mut self) -> BTreeMap<String, usize> {
        let mut bones = BTreeMap::new();
        if let Some(extension) = self.vrm1() {
            if let Some(humanoid) = self.part::<Humanoid>(extension, "humanoid") {
                for (name, bone) in humanoid.human_bones {
                    bones.insert(name.as_str().into(), bone.node as usize);
                }
            }
        } else if let Some(extension) = self.vrm0()
            && let Some(humanoid) = self.part::<vrm0::Humanoid>(extension, "humanoid")
        {
            for bone in humanoid.human_bones.into_iter().flatten() {
                if let (Some(name), Some(node)) = (bone.bone, bone.node) {
                    bones.insert(HumanBoneName::from(name).as_str().into(), node as usize);
                }
            }
        } else {
            bones = mixamo::bones_by_name(&self.source.nodes);
        }
        let nodes = self.source.nodes.len();
        bones.retain(|_, node| *node < nodes);
        bones
    }

    fn expressions(&mut self) -> Vec<Expression> {
        if let Some(extension) = self.vrm1() {
            self.part(extension, "expressions")
                .map_or(Vec::new(), |all| self.new_expressions(all))
        } else if let Some(extension) = self.vrm0() {
            self.part(extension, "blendShapeMaster")
                .map_or(Vec::new(), |all| self.old_expressions(all))
        } else {
            Vec::new()
        }
    }

    fn new_expressions(&self, all: Expressions) -> Vec<Expression> {
        let p = all.preset;
        let presets = [
            ("happy", p.happy),
            ("angry", p.angry),
            ("sad", p.sad),
            ("relaxed", p.relaxed),
            ("surprised", p.surprised),
            ("aa", p.aa),
            ("ih", p.ih),
            ("ou", p.ou),
            ("ee", p.ee),
            ("oh", p.oh),
            ("blink", p.blink),
            ("blinkLeft", p.blink_left),
            ("blinkRight", p.blink_right),
            ("lookUp", p.look_up),
            ("lookDown", p.look_down),
            ("lookLeft", p.look_left),
            ("lookRight", p.look_right),
            ("neutral", p.neutral),
        ];
        let custom: BTreeMap<_, _> = all.custom.into_iter().collect();
        presets
            .into_iter()
            .filter_map(|(name, e)| Some((name.to_string(), e?)))
            .chain(custom)
            .map(|(name, e)| Expression {
                name,
                binary: e.is_binary,
                binds: e
                    .morph_target_binds
                    .iter()
                    .filter_map(|b| Some((self.slot(b.node as usize, b.index)?, b.weight)))
                    .collect(),
            })
            .collect()
    }

    fn old_expressions(&self, all: vrm0::BlendShapeMaster) -> Vec<Expression> {
        let binds = |bind: &vrm0::Bind| -> Vec<(usize, f32)> {
            let (Some(mesh), Some(index)) = (bind.mesh, bind.index) else {
                return Vec::new();
            };
            let share = bind.weight.unwrap_or(0.0) / VRM0_FULL_WEIGHT;
            self.document
                .nodes()
                .filter(|n| n.mesh().is_some_and(|m| m.index() == mesh as usize))
                .filter_map(|n| Some((self.slot(n.index(), index)?, share)))
                .collect()
        };
        all.blend_shape_groups
            .into_iter()
            .flatten()
            .map(|group| Expression {
                name: group
                    .preset_name
                    .as_ref()
                    .and_then(preset)
                    .map(String::from)
                    .or(group.name)
                    .unwrap_or_default(),
                binary: group.is_binary.unwrap_or(false),
                binds: group.binds.iter().flatten().flat_map(binds).collect(),
            })
            .collect()
    }
}

fn flatten(m: &[[f32; 4]; 4]) -> Placement {
    let mut out = IDENTITY;
    out.copy_from_slice(m.as_flattened());
    out
}

impl<'a> Loader<'a> {
    fn new(
        document: &'a gltf::Document,
        buffers: &'a [gltf::buffer::Data],
        base: Option<&'a Path>,
        options: LoadOptions,
    ) -> Self {
        Loader {
            document,
            buffers,
            base,
            options,
            source: RigSource::default(),
            surfaces: Vec::new(),
            materials: Vec::new(),
            images: Vec::new(),
            loaded: HashMap::new(),
            morphs: HashMap::new(),
            notes: Vec::new(),
            levels_loaded: HashMap::new(),
            chains: Vec::new(),
        }
    }
}

fn build(
    gltf: gltf::Gltf,
    base: Option<&Path>,
    options: LoadOptions,
    up: Up,
) -> Result<Model, LoadError> {
    let gltf::Gltf { document, blob } = gltf;
    let buffers = gltf::import_buffers(&document, base, blob)?;
    readable(&document, &buffers)?;
    let mut loader = Loader::new(&document, &buffers, base, options);
    loader.source.root = up.turned_from_y_up();
    if loader.vrm0().is_some() && loader.vrm1().is_none() {
        for turned in [0, 1, 2, 8, 9, 10] {
            loader.source.root[turned] *= -1.0;
        }
    }
    loader.nodes();
    if loader.vrm0().or(loader.vrm1()).is_none() && document.animations().len() == 0 {
        let nested = mixamo::nest(&mut loader.source.nodes);
        if nested > 0 {
            loader.note(format!("{nested} bones side by side are nested by name"));
        }
    }
    for node in shown(&document) {
        if let Some(mesh) = node.mesh() {
            loader.mesh(&node, &mesh)?;
        }
    }
    loader.level_meshes(&document)?;
    loader.levels(&document);
    let clips = loader.clips()?;
    loader.constraints();
    let bones = loader.bones();
    let expressions = loader.expressions();
    let springs = loader.springs();
    let authored: Vec<bool> = loader
        .source
        .skins
        .iter()
        .map(|s| !s.tangents.is_empty())
        .collect();
    let rig = Rig::new(loader.source)?.with_up(up);
    let rig = Arc::new(rig.with_springs(springs)?);
    let rest = rig.solve(&rig.rest());
    let mut surfaces = loader.surfaces;
    for (i, surface) in surfaces.iter_mut().enumerate() {
        (surface.positions, surface.normals) = rest.shape(i).unwrap_or_default();
        if authored[i] {
            surface.tangents = rest.tangents(i).unwrap_or_default();
        }
    }
    Ok(Model {
        rig,
        surfaces,
        materials: loader.materials,
        images: loader.images,
        clips,
        expressions,
        bones,
        notes: loader.notes,
        levels: loader.chains,
    })
}

impl Model {
    pub fn load(bytes: &[u8], options: LoadOptions) -> Result<Model, LoadError> {
        Model::load_for(Up::default(), bytes, options)
    }

    pub fn load_for(up: Up, bytes: &[u8], options: LoadOptions) -> Result<Model, LoadError> {
        Model::load_beside(bytes, None, options, up)
    }

    pub fn open(path: impl AsRef<Path>, options: LoadOptions) -> Result<Model, LoadError> {
        Model::open_for(Up::default(), path, options)
    }

    pub fn open_for(
        up: Up,
        path: impl AsRef<Path>,
        options: LoadOptions,
    ) -> Result<Model, LoadError> {
        let path = path.as_ref();
        let bytes = std::fs::read(path).map_err(gltf::Error::Io)?;
        Model::load_beside(&bytes, path.parent(), options, up)
    }

    pub fn bones_in(path: impl AsRef<Path>) -> Result<BTreeMap<String, usize>, LoadError> {
        let bytes = std::fs::read(path).map_err(gltf::Error::Io)?;
        let gltf = gltf::Gltf::from_slice(&bytes)?;
        let mut loader = Loader::new(&gltf.document, &[], None, LoadOptions::default());
        loader.nodes();
        Ok(loader.bones())
    }

    fn load_beside(
        bytes: &[u8],
        base: Option<&Path>,
        options: LoadOptions,
        up: Up,
    ) -> Result<Model, LoadError> {
        let began = Instant::now();
        log::debug!("scene3d: loading a model of {} bytes", bytes.len());
        let made = gltf::Gltf::from_slice(bytes)
            .map_err(LoadError::from)
            .and_then(|gltf| build(gltf, base, options, up));
        match &made {
            Ok(model) => log::info!(
                "scene3d: loaded {} triangles, {} joints, {} morphs, {} clips in {:?}",
                model.rig.triangles(),
                model.rig.joints(),
                model.rig.morphs().len(),
                model.clips.len(),
                began.elapsed()
            ),
            Err(error) => log::error!("scene3d: model not loaded: {error}"),
        }
        made
    }
}
