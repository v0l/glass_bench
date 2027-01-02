mod grown;
mod look;
mod reach;
mod spring;

pub use grown::{GrownHair, HairGrowth};
pub use look::LookAt;
pub use spring::{ColliderShape, SpringChain, SpringCollider, SpringLink, SpringSet, SpringSim};

use super::clip::{around, straight};
use super::maps::tangents;
use super::{Aabb, EMPTY, IDENTITY, Placement, Scene, Surface, Up, V3, grow};
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

const ROUNDING: f32 = 16.0 * f32::EPSILON;

pub(super) fn apart(a: Vec3, b: Vec3) -> bool {
    a.distance(b) > (a.length() + b.length()) * ROUNDING
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Transform {
    pub translation: V3,
    pub rotation: [f32; 4],
    pub scale: V3,
}

impl Default for Transform {
    fn default() -> Self {
        Transform {
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        }
    }
}

impl Transform {
    pub(super) fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            Vec3::from(self.scale),
            Quat::from_array(self.rotation).normalize(),
            Vec3::from(self.translation),
        )
    }

    fn mixed(&self, other: &Transform, t: f32) -> Transform {
        Transform {
            translation: straight(self.translation, other.translation, t),
            rotation: around(self.rotation, other.rotation, t),
            scale: straight(self.scale, other.scale, t),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub rest: Transform,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    pub node: usize,
    pub inverse_bind: Placement,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Morph {
    pub name: String,
    pub rest: f32,
}

#[derive(Clone, Debug, Default)]
pub struct MorphTarget {
    pub morph: usize,
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
}

#[derive(Clone, Debug, Default)]
pub struct Skin {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    pub uvs: Vec<[f32; 2]>,
    pub tangents: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    pub influences: Vec<Vec<(usize, f32)>>,
    pub targets: Vec<MorphTarget>,
}

#[derive(Clone, Debug)]
pub struct RigSource {
    pub root: Placement,
    pub nodes: Vec<Node>,
    pub joints: Vec<Joint>,
    pub morphs: Vec<Morph>,
    pub skins: Vec<Skin>,
    pub constraints: Vec<Constraint>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Follow {
    Roll(V3),
    Aim(V3),
    Rotation,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Constraint {
    pub node: usize,
    pub source: usize,
    pub follow: Follow,
    pub weight: f32,
}

impl Constraint {
    fn rotation(&self, rest: [Quat; 2], source: Quat, parent: Mat4, at: [Vec3; 2]) -> Quat {
        let [own, source_rest] = rest;
        let moved = own.inverse() * source * source_rest.inverse() * own;
        let wanted = match self.follow {
            Follow::Rotation => own * source_rest.inverse() * source,
            Follow::Roll(axis) => {
                let axis = Vec3::from(axis).normalize_or(Vec3::X);
                let swing = Quat::from_rotation_arc(axis, (moved * axis).normalize_or(axis));
                own * swing.inverse() * moved
            }
            Follow::Aim(axis) => {
                let above = parent.to_scale_rotation_translation().1;
                let from = (above * own * Vec3::from(axis)).normalize_or(Vec3::X);
                let toward = (at[1] - at[0]).normalize_or(from);
                above.inverse() * Quat::from_rotation_arc(from, toward) * above * own
            }
        };
        own.slerp(wanted.normalize(), self.weight.clamp(0.0, 1.0))
            .normalize()
    }
}

impl Default for RigSource {
    fn default() -> Self {
        RigSource {
            root: IDENTITY,
            nodes: Vec::new(),
            joints: Vec::new(),
            morphs: Vec::new(),
            skins: Vec::new(),
            constraints: Vec::new(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct SourceVertex {
    position: V3,
    influence_start: u32,
    normal: V3,
    influence_count: u32,
    tangent: [f32; 4],
    delta_start: u32,
    delta_count: u32,
    pad: [u32; 2],
}

pub(super) fn widest(linear: &Mat3) -> f32 {
    let squared = linear.transpose() * *linear;
    let rows = [squared.x_axis, squared.y_axis, squared.z_axis];
    let most = rows.iter().map(|r| r.abs().element_sum());
    most.fold(0.0, f32::max).sqrt()
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Influence {
    joint: u32,
    weight: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Delta {
    position: V3,
    morph: u32,
    normal: V3,
    pad: u32,
}

#[derive(Clone)]
pub(super) struct Part {
    pub corners: Vec<u32>,
    vertices: Range<usize>,
    reach: Vec<(Option<usize>, Aabb)>,
    stretch: Vec<(usize, Aabb)>,
}

fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone)]
pub struct Rig {
    pub(super) id: u64,
    root: Mat4,
    up: Up,
    nodes: Vec<Node>,
    order: Vec<usize>,
    constraints: BTreeMap<usize, Constraint>,
    springs: SpringSet,
    joints: Vec<Joint>,
    morphs: Vec<Morph>,
    pub(super) vertices: Vec<SourceVertex>,
    pub(super) influences: Vec<Influence>,
    pub(super) deltas: Vec<Delta>,
    pub(super) parts: Vec<Part>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Bent {
    pub position: V3,
    pub normal: V3,
    pub tangent: [f32; 4],
}

pub(super) fn solving_order(
    nodes: &[Node],
    constraints: &[Constraint],
) -> Result<Vec<usize>, &'static str> {
    let mut followers = vec![Vec::new(); nodes.len()];
    let mut waiting = vec![0usize; nodes.len()];
    let parents = nodes
        .iter()
        .enumerate()
        .filter_map(|(i, node)| Some((i, node.parent?)));
    let sources = constraints.iter().map(|c| (c.node, c.source));
    for (node, before) in parents.chain(sources) {
        *waiting
            .get_mut(node)
            .ok_or("a constraint's node is missing")? += 1;
        followers
            .get_mut(before)
            .ok_or("a node's parent or source is missing")?
            .push(node);
    }
    let mut order: Vec<usize> = (0..nodes.len()).filter(|i| waiting[*i] == 0).collect();
    let mut at = 0;
    while at < order.len() {
        for &node in &followers[order[at]] {
            waiting[node] -= 1;
            if waiting[node] == 0 {
                order.push(node);
            }
        }
        at += 1;
    }
    if order.len() == nodes.len() {
        Ok(order)
    } else {
        Err("the nodes follow each other in a circle")
    }
}

fn check(source: &RigSource) -> Result<(), &'static str> {
    if source.joints.iter().any(|j| j.node >= source.nodes.len()) {
        return Err("a joint's node is missing");
    }
    for skin in &source.skins {
        let count = skin.positions.len();
        if skin.normals.len() != count || skin.influences.len() != count {
            return Err("a skin needs a normal and influences for every position");
        }
        if !skin.uvs.is_empty() && skin.uvs.len() != count {
            return Err("a skin needs a uv for every position, or none");
        }
        if !skin.tangents.is_empty() && skin.tangents.len() != count {
            return Err("a skin needs a tangent for every position, or none");
        }
        if !skin.indices.len().is_multiple_of(3)
            || skin.indices.iter().any(|i| *i as usize >= count)
        {
            return Err("a skin's indices are not triangles of its positions");
        }
        if skin
            .influences
            .iter()
            .flatten()
            .any(|(joint, weight)| *joint >= source.joints.len() || !weight.is_finite())
        {
            return Err("a skin's influence has no joint or no finite weight");
        }
        for target in &skin.targets {
            if target.morph >= source.morphs.len() {
                return Err("a morph target's morph is missing");
            }
            if target.positions.len() != count
                || !(target.normals.is_empty() || target.normals.len() == count)
            {
                return Err("a morph target needs an offset for every position");
            }
        }
    }
    Ok(())
}

fn vertex_tangents(skin: &Skin) -> Vec<[f32; 4]> {
    if !skin.tangents.is_empty() {
        return skin.tangents.clone();
    }
    let mut out = vec![[0.0; 4]; skin.positions.len()];
    if skin.uvs.is_empty() {
        return out;
    }
    let corner = |i: &u32| *i as usize;
    let expanded: Surface = Surface {
        positions: skin
            .indices
            .iter()
            .map(|i| skin.positions[corner(i)])
            .collect(),
        normals: skin
            .indices
            .iter()
            .map(|i| skin.normals[corner(i)])
            .collect(),
        uvs: skin.indices.iter().map(|i| skin.uvs[corner(i)]).collect(),
        ..Default::default()
    };
    for (i, tangent) in skin.indices.iter().zip(tangents(&expanded)) {
        out[corner(i)] = tangent;
    }
    out
}

impl Rig {
    pub fn new(source: RigSource) -> Result<Rig, &'static str> {
        check(&source)?;
        let order = solving_order(&source.nodes, &source.constraints)?;
        let mut rig = Rig {
            id: next_id(),
            root: Mat4::from_cols_array(&source.root),
            up: Up::default(),
            nodes: source.nodes,
            order,
            constraints: source.constraints.iter().map(|c| (c.node, *c)).collect(),
            springs: SpringSet::default(),
            joints: source.joints,
            morphs: source.morphs,
            vertices: Vec::new(),
            influences: Vec::new(),
            deltas: Vec::new(),
            parts: Vec::new(),
        };
        for skin in source.skins {
            rig.add(skin);
        }
        Ok(rig)
    }

    pub fn with_up(mut self, up: Up) -> Rig {
        self.up = up;
        self
    }

    pub fn up(&self) -> Up {
        self.up
    }

    pub fn with_springs(mut self, springs: SpringSet) -> Result<Rig, &'static str> {
        self.set_springs(springs)?;
        Ok(self)
    }

    pub(super) fn set_springs(&mut self, springs: SpringSet) -> Result<(), &'static str> {
        springs.check(self.nodes.len())?;
        self.springs = springs;
        Ok(())
    }

    pub fn springs(&self) -> &SpringSet {
        &self.springs
    }

    fn add(&mut self, skin: Skin) {
        let first = self.vertices.len();
        let mut reach: BTreeMap<Option<usize>, Aabb> = BTreeMap::new();
        let mut stretch: BTreeMap<usize, Aabb> = BTreeMap::new();
        let tangents = vertex_tangents(&skin);
        let mut kept: Vec<usize> = skin.indices.iter().map(|i| *i as usize).collect();
        kept.sort_unstable();
        kept.dedup();
        for &i in &kept {
            let position = skin.positions[i];
            let influence_start = self.influences.len() as u32;
            let total: f32 = skin.influences[i].iter().map(|(_, w)| w.max(0.0)).sum();
            for (joint, weight) in skin.influences[i].iter().filter(|(_, w)| *w > 0.0) {
                grow(reach.entry(Some(*joint)).or_insert(EMPTY), position);
                self.influences.push(Influence {
                    joint: *joint as u32,
                    weight: weight / total,
                });
            }
            if total <= 0.0 {
                grow(reach.entry(None).or_insert(EMPTY), position);
            }
            let delta_start = self.deltas.len() as u32;
            for target in &skin.targets {
                let offset = target.positions[i];
                let normal = target.normals.get(i).copied().unwrap_or_default();
                if offset != [0.0; 3] || normal != [0.0; 3] {
                    grow(
                        stretch.entry(target.morph).or_insert(([0.0; 3], [0.0; 3])),
                        offset,
                    );
                    self.deltas.push(Delta {
                        position: offset,
                        morph: target.morph as u32,
                        normal,
                        pad: 0,
                    });
                }
            }
            self.vertices.push(SourceVertex {
                position,
                influence_start,
                normal: skin.normals[i],
                influence_count: self.influences.len() as u32 - influence_start,
                tangent: tangents[i],
                delta_start,
                delta_count: self.deltas.len() as u32 - delta_start,
                pad: [0; 2],
            });
        }
        self.parts.push(Part {
            corners: skin
                .indices
                .iter()
                .map(|i| (first + kept.partition_point(|k| *k < *i as usize)) as u32)
                .collect(),
            vertices: first..self.vertices.len(),
            reach: reach.into_iter().collect(),
            stretch: stretch.into_iter().collect(),
        });
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub(super) fn root(&self) -> Mat4 {
        self.root
    }

    pub fn node(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name)
    }

    pub fn morphs(&self) -> &[Morph] {
        &self.morphs
    }

    pub fn joints(&self) -> usize {
        self.joints.len()
    }

    pub fn surfaces(&self) -> usize {
        self.parts.len()
    }

    pub fn triangles(&self) -> usize {
        self.corners() / 3
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn morphed(&self, vertex: u32) -> bool {
        self.vertices[vertex as usize].delta_count > 0
    }

    pub(super) fn moves_alike(&self, a: u32, b: u32) -> bool {
        let run = |start: u32, count: u32| start as usize..(start + count) as usize;
        let [a, b] = [a, b].map(|i| &self.vertices[i as usize]);
        let influences = |v: &SourceVertex| {
            self.influences[run(v.influence_start, v.influence_count)]
                .iter()
                .map(|i| (i.joint, i.weight))
        };
        let deltas = |v: &SourceVertex| {
            self.deltas[run(v.delta_start, v.delta_count)]
                .iter()
                .map(|d| (d.morph, d.position))
        };
        a.position == b.position && influences(a).eq(influences(b)) && deltas(a).eq(deltas(b))
    }

    pub(super) fn corners(&self) -> usize {
        self.parts.iter().map(|p| p.corners.len()).sum()
    }

    pub fn rest(&self) -> Pose {
        Pose {
            nodes: self.nodes.iter().map(|n| n.rest).collect(),
            morphs: self.morphs.iter().map(|m| m.rest).collect(),
        }
    }

    pub(super) fn worlds(&self, pose: &Pose) -> Vec<Mat4> {
        self.worlds_with(pose, |_, _, _| ())
    }

    fn worlds_with(
        &self,
        pose: &Pose,
        mut adjust: impl FnMut(usize, &Mat4, &mut Transform),
    ) -> Vec<Mat4> {
        let mut worlds = vec![Mat4::IDENTITY; self.nodes.len()];
        let mut locals: Vec<Transform> = (0..self.nodes.len())
            .map(|i| pose.nodes.get(i).copied().unwrap_or(self.nodes[i].rest))
            .collect();
        for &i in &self.order {
            let parent = self.nodes[i].parent.map_or(self.root, |p| worlds[p]);
            if let Some(constraint) = self.constraints.get(&i) {
                let turned = |t: &Transform| Quat::from_array(t.rotation).normalize();
                let from = constraint.source;
                let rest = [i, from].map(|n| turned(&self.nodes[n].rest));
                let here = parent.transform_point3(Vec3::from(locals[i].translation));
                let there = worlds[from].w_axis.truncate();
                locals[i].rotation = constraint
                    .rotation(rest, turned(&locals[from]), parent, [here, there])
                    .to_array();
            }
            adjust(i, &parent, &mut locals[i]);
            worlds[i] = parent * locals[i].matrix();
        }
        worlds
    }

    pub fn solve(self: &Arc<Self>, pose: &Pose) -> Posed {
        let worlds = self.worlds(pose);
        let joints = self
            .joints
            .iter()
            .map(|j| worlds[j.node] * Mat4::from_cols_array(&j.inverse_bind))
            .collect();
        let weights = (0..self.morphs.len())
            .map(|i| {
                let weight = pose.morphs.get(i).copied().unwrap_or(self.morphs[i].rest);
                if weight.is_finite() { weight } else { 0.0 }
            })
            .collect();
        Posed {
            rig: self.clone(),
            first: 0,
            worlds,
            joints,
            weights,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub nodes: Vec<Transform>,
    pub morphs: Vec<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Expression {
    pub name: String,
    pub binds: Vec<(usize, f32)>,
    pub binary: bool,
}

impl Expression {
    pub fn apply(&self, pose: &mut Pose, weight: f32) {
        let weight = if self.binary { weight.round() } else { weight };
        for (morph, share) in &self.binds {
            if let Some(value) = pose.morphs.get_mut(*morph) {
                *value += share * weight;
            }
        }
    }
}

impl Pose {
    pub fn set_morph(&mut self, rig: &Rig, name: &str, weight: f32) -> bool {
        let mut found = false;
        for (morph, value) in rig.morphs.iter().zip(&mut self.morphs) {
            if morph.name == name {
                *value = weight;
                found = true;
            }
        }
        found
    }

    pub fn turn(&mut self, rig: &Rig, node: usize, axis: V3, angle: f32) {
        let Some(axis) = Vec3::from(axis).try_normalize() else {
            return;
        };
        self.spin(rig, node, axis, angle);
    }

    fn parent_rotation(&self, rig: &Rig, node: usize) -> Quat {
        let mut parent = rig.root.to_scale_rotation_translation().1;
        let mut chain = Vec::new();
        let mut at = rig.nodes.get(node).and_then(|n| n.parent);
        while let Some(i) = at {
            chain.push(i);
            at = rig.nodes[i].parent;
        }
        for i in chain.into_iter().rev() {
            parent *= Quat::from_array(self.nodes[i].rotation);
        }
        parent
    }

    fn frame(&self, rig: &Rig, node: usize) -> Option<Mat4> {
        let at = rig.nodes.get(node).filter(|_| node < self.nodes.len())?;
        let frame = at.parent.map_or(rig.root, |p| rig.worlds(self)[p]);
        frame.inverse().is_finite().then_some(frame)
    }

    fn spin(&mut self, rig: &Rig, node: usize, axis: Vec3, angle: f32) {
        let Some(frame) = self.frame(rig, node) else {
            return;
        };
        let handed = frame.determinant().signum();
        let axis = frame.inverse().transform_vector3(axis) * handed;
        if let Some(axis) = axis.try_normalize() {
            self.turn_local(node, Quat::from_axis_angle(axis, angle));
        }
    }

    pub(super) fn swing(&mut self, rig: &Rig, node: usize, from: Vec3, to: Vec3) -> bool {
        let Some(frame) = self.frame(rig, node) else {
            return false;
        };
        let local = |v: Vec3| frame.inverse().transform_vector3(v).try_normalize();
        let Some((from, to)) = local(from).zip(local(to)) else {
            return false;
        };
        self.turn_local(node, Quat::from_rotation_arc(from, to));
        true
    }

    fn turn_local(&mut self, node: usize, by: Quat) {
        let own = &mut self.nodes[node].rotation;
        *own = (by * Quat::from_array(*own)).normalize().to_array();
    }

    pub fn blend(&mut self, other: &Pose, weight: f32) {
        if weight.is_nan() || weight <= 0.0 {
            return;
        }
        let weight = weight.min(1.0);
        for (own, other) in self.nodes.iter_mut().zip(&other.nodes) {
            if own != other {
                *own = own.mixed(other, weight);
            }
        }
        for (own, other) in self.morphs.iter_mut().zip(&other.morphs) {
            *own += (other - *own) * weight;
        }
    }

    pub fn weighted<T>(&mut self, weight: f32, change: impl FnOnce(&mut Pose) -> T) -> T {
        let mut changed = self.clone();
        let answer = change(&mut changed);
        self.blend(&changed, weight);
        answer
    }
}

#[derive(Clone)]
pub struct Posed {
    pub(super) rig: Arc<Rig>,
    pub(super) first: usize,
    worlds: Vec<Mat4>,
    pub(super) joints: Vec<Mat4>,
    pub(super) weights: Vec<f32>,
}

impl Posed {
    pub fn at_surface(mut self, first: usize) -> Posed {
        self.first = first;
        self
    }

    pub fn rig(&self) -> &Arc<Rig> {
        &self.rig
    }

    pub fn node(&self, node: usize) -> Option<Placement> {
        self.worlds.get(node).map(Mat4::to_cols_array)
    }

    pub(super) fn root(&self) -> Mat4 {
        self.rig.root
    }

    pub(super) fn largest_scale(&self) -> f32 {
        let all = self.joints.iter().chain([&self.rig.root]);
        all.map(|m| widest(&Mat3::from_mat4(*m)))
            .fold(0.0, f32::max)
    }

    pub(super) fn mirrored(&self) -> bool {
        let mut all = self.joints.iter().chain([&self.rig.root]);
        all.any(|m| Mat3::from_mat4(*m).determinant() <= 0.0)
    }

    pub(super) fn part_of(&self, surface: usize) -> Option<usize> {
        surface
            .checked_sub(self.first)
            .filter(|part| *part < self.rig.parts.len())
    }

    pub(super) fn matches<M>(&self, scene: &Scene<M>) -> bool {
        self.rig.parts.iter().enumerate().all(|(i, part)| {
            scene
                .surfaces
                .get(self.first + i)
                .is_some_and(|s| s.positions.len() == part.corners.len())
        })
    }

    fn bend(&self, vertex: &SourceVertex) -> Bent {
        let run = |start: u32, count: u32| start as usize..(start + count) as usize;
        let mut position = Vec3::from(vertex.position);
        let mut normal = Vec3::from(vertex.normal);
        for delta in &self.rig.deltas[run(vertex.delta_start, vertex.delta_count)] {
            let weight = self.weights[delta.morph as usize];
            position += Vec3::from(delta.position) * weight;
            normal += Vec3::from(delta.normal) * weight;
        }
        let influences = &self.rig.influences[run(vertex.influence_start, vertex.influence_count)];
        let skin = if influences.is_empty() {
            self.rig.root
        } else {
            influences.iter().fold(Mat4::ZERO, |sum, i| {
                sum + self.joints[i.joint as usize] * i.weight
            })
        };
        let linear = Mat3::from_mat4(skin);
        let (x, y, z) = (linear.x_axis, linear.y_axis, linear.z_axis);
        let cofactor = Mat3::from_cols(y.cross(z), z.cross(x), x.cross(y));
        let side = if x.dot(cofactor.x_axis) < 0.0 {
            -1.0
        } else {
            1.0
        };
        let tangent = Vec4::from(vertex.tangent);
        let along = (linear * tangent.truncate()).normalize_or_zero();
        Bent {
            position: skin.transform_point3(position).to_array(),
            normal: (cofactor * normal * side).normalize_or_zero().to_array(),
            tangent: along.extend(tangent.w * side).to_array(),
        }
    }

    pub(super) fn bent(&self, part: usize) -> impl Iterator<Item = Bent> {
        let part = &self.rig.parts[part];
        let unique: Vec<Bent> = self.rig.vertices[part.vertices.clone()]
            .iter()
            .map(|v| self.bend(v))
            .collect();
        let first = part.vertices.start;
        part.corners
            .iter()
            .map(move |corner| unique[*corner as usize - first])
    }

    pub fn tangents(&self, surface: usize) -> Option<Vec<[f32; 4]>> {
        let part = self.part_of(surface)?;
        Some(self.bent(part).map(|b| b.tangent).collect())
    }

    pub fn shape(&self, surface: usize) -> Option<(Vec<V3>, Vec<V3>)> {
        let part = self.part_of(surface)?;
        Some(self.bent(part).map(|b| (b.position, b.normal)).unzip())
    }

    pub(super) fn bounds(&self, part: usize) -> Aabb {
        let part = &self.rig.parts[part];
        let (mut low, mut high) = (Vec3::ZERO, Vec3::ZERO);
        for (morph, (lo, hi)) in &part.stretch {
            let weight = self.weights[*morph];
            let (a, b) = (Vec3::from(*lo) * weight, Vec3::from(*hi) * weight);
            low += a.min(b);
            high += a.max(b);
        }
        let mut out = EMPTY;
        for (joint, (lo, hi)) in &part.reach {
            let placed = joint.map_or(self.rig.root, |j| self.joints[j]);
            let ends = [Vec3::from(*lo) + low, Vec3::from(*hi) + high];
            for corner in 0..8usize {
                let pick = |axis: usize| ends[corner >> axis & 1][axis];
                let p = placed.transform_point3(Vec3::new(pick(0), pick(1), pick(2)));
                grow(&mut out, p.to_array());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::BoneMask;

    #[test]
    fn a_mask_under_a_bone_holds_it_and_everything_below() {
        let rig = Rig::new(arm()).unwrap();
        assert_eq!(BoneMask::under(&rig, &[1]), BoneMask::new([0, 1]));
        assert_eq!(BoneMask::under(&rig, &[0]), BoneMask::new([0]));
        assert_eq!(BoneMask::under(&rig, &[]), BoneMask::new([]));
    }

    fn arm() -> RigSource {
        let node = |name: &str, parent, z| Node {
            name: name.into(),
            parent,
            rest: Transform {
                translation: [0.0, 0.0, z],
                ..Default::default()
            },
        };
        let mut lifted = IDENTITY;
        lifted[14] = -1.0;
        RigSource {
            nodes: vec![node("elbow", Some(1), 1.0), node("shoulder", None, 0.0)],
            joints: vec![
                Joint {
                    node: 1,
                    inverse_bind: IDENTITY,
                },
                Joint {
                    node: 0,
                    inverse_bind: lifted,
                },
            ],
            morphs: vec![Morph {
                name: "bulge".into(),
                rest: 0.0,
            }],
            skins: vec![Skin {
                positions: vec![[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, 2.0]],
                normals: vec![[1.0, 0.0, 0.0]; 3],
                uvs: Vec::new(),
                tangents: Vec::new(),
                indices: vec![0, 1, 2],
                influences: vec![vec![(0, 1.0)], vec![(0, 2.0), (1, 2.0)], vec![(1, 1.0)]],
                targets: vec![MorphTarget {
                    morph: 0,
                    positions: vec![[0.0; 3], [0.5, 0.0, 0.0], [0.0; 3]],
                    normals: Vec::new(),
                }],
            }],
            ..Default::default()
        }
    }

    fn near(a: V3, b: V3) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-5)
    }

    #[test]
    fn a_child_listed_before_its_parent_follows_the_parent() {
        let rig = Arc::new(Rig::new(arm()).unwrap());
        let mut pose = rig.rest();
        pose.turn(&rig, 1, [0.0, 1.0, 0.0], std::f32::consts::FRAC_PI_2);
        let (positions, normals) = rig.solve(&pose).shape(0).unwrap();
        assert!(near(positions[2], [2.0, 0.0, 0.0]), "{positions:?}");
        assert!(near(normals[2], [0.0, 0.0, -1.0]), "{normals:?}");
    }

    #[test]
    fn influences_are_normalised_and_morphs_move_only_their_vertices() {
        let rig = Arc::new(Rig::new(arm()).unwrap());
        let mut pose = rig.rest();
        assert!(pose.set_morph(&rig, "bulge", 0.5));
        assert!(!pose.set_morph(&rig, "smile", 1.0));
        let (positions, _) = rig.solve(&pose).shape(0).unwrap();
        assert!(near(positions[0], [0.0; 3]));
        assert!(near(positions[1], [0.25, 0.0, 1.0]), "{positions:?}");
        assert!(near(positions[2], [0.0, 0.0, 2.0]));
    }

    #[test]
    fn a_turn_is_about_a_scene_axis_whatever_the_parents_do() {
        let rig = Arc::new(Rig::new(arm()).unwrap());
        let mut pose = rig.rest();
        pose.turn(&rig, 1, [0.0, 0.0, 1.0], 1.1);
        pose.turn(&rig, 0, [0.0, 1.0, 0.0], std::f32::consts::FRAC_PI_2);
        let (positions, _) = rig.solve(&pose).shape(0).unwrap();
        assert!(near(positions[2], [1.0, 0.0, 1.0]), "{positions:?}");
    }

    fn follower(follow: Follow, weight: f32) -> (Arc<Rig>, Pose) {
        let mut source = arm();
        source.nodes.push(Node {
            name: "sleeve".into(),
            parent: None,
            rest: Transform::default(),
        });
        source.constraints = vec![Constraint {
            node: 2,
            source: 1,
            follow,
            weight,
        }];
        let rig = Arc::new(Rig::new(source).unwrap());
        let pose = rig.rest();
        (rig, pose)
    }

    fn heading(rig: &Arc<Rig>, pose: &Pose, axis: V3) -> V3 {
        let world = Mat4::from_cols_array(&rig.solve(pose).node(2).unwrap());
        world.transform_vector3(Vec3::from(axis)).to_array()
    }

    #[test]
    fn a_node_follows_its_source_by_rotation_roll_or_aim() {
        let quarter = std::f32::consts::FRAC_PI_2;
        let (rig, mut pose) = follower(Follow::Rotation, 0.5);
        pose.turn(&rig, 1, [0.0, 0.0, 1.0], quarter);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert!(near(
            heading(&rig, &pose, [1.0, 0.0, 0.0]),
            [half, half, 0.0]
        ));

        let (rig, mut pose) = follower(Follow::Roll([1.0, 0.0, 0.0]), 1.0);
        pose.turn(&rig, 1, [1.0, 0.0, 0.0], quarter);
        pose.turn(&rig, 1, [0.0, 0.0, 1.0], 0.7);
        assert!(near(heading(&rig, &pose, [1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]));
        assert!(near(heading(&rig, &pose, [0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]));

        let (rig, mut pose) = follower(Follow::Aim([1.0, 0.0, 0.0]), 1.0);
        pose.nodes[1].translation = [0.0, 3.0, 0.0];
        assert!(near(heading(&rig, &pose, [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn posed_bounds_hold_every_vertex_of_every_pose() {
        let rig = Arc::new(Rig::new(arm()).unwrap());
        for step in 0..60 {
            let t = step as f32 * 0.37;
            let mut pose = rig.rest();
            pose.turn(&rig, 1, [t.sin(), 1.0, t.cos()], t);
            pose.turn(&rig, 0, [1.0, t.cos(), 0.0], -2.0 * t);
            pose.set_morph(&rig, "bulge", 3.0 * t.sin());
            pose.nodes[1].scale = [1.0 + t.sin().abs(), 1.0, 0.5];
            let posed = rig.solve(&pose);
            let (lo, hi) = posed.bounds(0);
            for p in posed.shape(0).unwrap().0 {
                for k in 0..3 {
                    assert!(p[k] >= lo[k] - 1.0e-4 && p[k] <= hi[k] + 1.0e-4, "{p:?}");
                }
            }
        }
    }

    #[test]
    fn a_broken_source_is_refused_with_a_reason() {
        let refused = |edit: fn(&mut RigSource)| {
            let mut source = arm();
            edit(&mut source);
            Rig::new(source).err()
        };
        for edit in [
            (|s| s.nodes[1].parent = Some(0)) as fn(&mut RigSource),
            |s| s.nodes[1].parent = Some(9),
            |s| {
                s.constraints.push(Constraint {
                    node: 1,
                    source: 0,
                    follow: Follow::Rotation,
                    weight: 1.0,
                })
            },
            |s| s.joints[0].node = 9,
            |s| s.skins[0].indices[0] = 9,
            |s| s.skins[0].influences[0][0].0 = 9,
            |s| s.skins[0].targets[0].morph = 9,
            |s| s.skins[0].targets[0].positions.clear(),
            |s| s.skins[0].normals.clear(),
        ] {
            assert!(refused(edit).is_some());
        }
        assert!(refused(|_| ()).is_none());
    }
}
