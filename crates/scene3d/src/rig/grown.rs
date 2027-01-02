use super::{
    ColliderShape, Influence, Joint, Node, Rig, SpringChain, SpringCollider, SpringLink, SpringSet,
    Transform,
};
use crate::{Finish, Model, grow};
use glam::{Mat4, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;
use std::sync::Arc;

const HEAD: &str = "head";
const NARROW: f32 = 1.0;
const FILL: f32 = 0.5;
const ALIKE: f32 = 1.0e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairGrowth {
    pub strands: usize,
    pub links: usize,
    pub stiffness: f32,
    pub hang: f32,
    pub drag: f32,
    pub closeness: f32,
}

impl Default for HairGrowth {
    fn default() -> HairGrowth {
        HairGrowth {
            strands: 24,
            links: 8,
            stiffness: 0.3,
            hang: 1.0,
            drag: 0.4,
            closeness: 0.015,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrownHair {
    pub strands: usize,
    pub links: usize,
    pub colliders: usize,
}

#[derive(Clone, Copy)]
struct Skinned {
    at: Vec3,
    out: Vec3,
    node: usize,
}

struct Ball {
    centre: Vec3,
    radius: f32,
    node: usize,
}

type Shares = [(usize, f32); 2];

struct Ring {
    centre: Vec3,
    spacing: f32,
    strands: usize,
}

impl Ring {
    fn depth(&self, p: Vec3) -> f32 {
        (self.centre.z - p.z) / self.spacing
    }

    fn turn(&self, p: Vec3) -> f32 {
        let from = p - self.centre;
        from.y.atan2(from.x).rem_euclid(TAU) / TAU * self.strands as f32
    }

    fn shares(&self, hair: &[Vec3], lock: &[usize]) -> Vec<Shares> {
        let hanging = |i: &&usize| self.depth(hair[**i]) > 0.0;
        let low: Vec<Vec3> = lock.iter().filter(hanging).map(|i| hair[*i]).collect();
        let middle = low.iter().sum::<Vec3>() / low.len().max(1) as f32;
        let at = self.turn(middle);
        let half = self.strands as f32 * 0.5;
        let apart = |p: &Vec3| ((self.turn(*p) - at + half).rem_euclid(half * 2.0) - half).abs();
        if low.iter().map(apart).fold(0.0, f32::max) <= NARROW {
            let strand = at.round() as usize % self.strands;
            return vec![[(strand, 1.0), (strand, 0.0)]; lock.len()];
        }
        let blended = |i: &usize| {
            let at = self.turn(hair[*i]);
            let strand = at.floor() as usize % self.strands;
            let past = at.fract();
            [(strand, 1.0 - past), ((strand + 1) % self.strands, past)]
        };
        lock.iter().map(blended).collect()
    }

    fn strand(&self, hair: &[Vec3], shares: &[Shares], strand: usize) -> Vec<Vec3> {
        let near: Vec<(Vec3, f32, f32)> = hair
            .iter()
            .zip(shares)
            .map(|(p, shares)| {
                let mine = shares.iter().filter(|s| s.0 == strand).map(|s| s.1);
                (*p, self.depth(*p), mine.sum::<f32>())
            })
            .filter(|(_, depth, share)| *depth > -1.0 && *share > 0.0)
            .collect();
        let lowest = near.iter().map(|n| n.1).fold(0.0, f32::max);
        if lowest <= 0.0 {
            return Vec::new();
        }
        let mut points: Vec<Vec3> = Vec::new();
        for band in 0..=lowest.ceil() as usize {
            let (mut sum, mut total) = (Vec3::ZERO, 0.0);
            for (p, depth, share) in &near {
                let weight = share * (1.0 - (depth - band as f32).abs()).max(0.0);
                sum += *p * weight;
                total += weight;
            }
            let height = self.centre.z - band as f32 * self.spacing;
            let middle = match points.last() {
                _ if total > 0.0 => sum / total,
                Some(above) => *above,
                None => self.centre,
            };
            points.push(middle.with_z(height));
        }
        points
    }
}

fn locks(points: &[Vec3], triangles: &[[usize; 3]]) -> Vec<Vec<usize>> {
    fn top(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i {
            up[i] = up[up[i]];
            i = up[i];
        }
        i
    }
    let mut first = BTreeMap::new();
    let key = |p: &Vec3| p.to_array().map(f32::to_bits);
    let mut up: Vec<usize> = (0..points.len())
        .map(|i| *first.entry(key(&points[i])).or_insert(i))
        .collect();
    for [a, b, c] in triangles {
        for other in [b, c] {
            let (from, to) = (top(&mut up, *a), top(&mut up, *other));
            up[from] = to;
        }
    }
    let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..points.len() {
        out.entry(top(&mut up, i)).or_default().push(i);
    }
    out.into_values().collect()
}

fn spread(corners: [Skinned; 3], cell: f32, mut take: impl FnMut(Skinned)) {
    let [a, b, c] = corners;
    let widest = a.at.distance(b.at).max(b.at.distance(c.at));
    let steps = (widest.max(c.at.distance(a.at)) / cell).ceil().max(1.0) as usize;
    for i in 0..=steps {
        for j in 0..=steps - i {
            let shares = [steps - i - j, i, j].map(|n| n as f32 / steps as f32);
            let mixed = |of: fn(&Skinned) -> Vec3| {
                of(&a) * shares[0] + of(&b) * shares[1] + of(&c) * shares[2]
            };
            let most = (0..3).max_by(|x, y| shares[*x].total_cmp(&shares[*y]));
            take(Skinned {
                at: mixed(|p| p.at),
                out: mixed(|p| p.out).normalize_or_zero(),
                node: corners[most.unwrap_or(0)].node,
            });
        }
    }
}

fn thinned(points: &[Skinned], cell: f32) -> Vec<Skinned> {
    let mut seen = BTreeSet::new();
    let key = |p: &Skinned| (p.at / cell).floor().as_ivec3().to_array();
    points
        .iter()
        .filter(|p| seen.insert((key(p), p.node)))
        .copied()
        .collect()
}

fn inscribed(p: &Skinned, walls: &[Skinned], slack: f32, widest: f32) -> Ball {
    let radius = walls.iter().fold(widest, |radius, wall| {
        let apart = p.at - wall.at;
        let inward = p.out.dot(apart) - slack;
        if inward > 0.0 {
            radius.min((apart.length_squared() - slack * slack) / (2.0 * inward))
        } else {
            radius
        }
    });
    Ball {
        centre: p.at - p.out * radius,
        radius,
        node: p.node,
    }
}

fn filled(body: &[Skinned], near: impl Fn(Vec3) -> bool, slack: f32, widest: f32) -> Vec<Ball> {
    let walls = thinned(body, slack);
    let mut seeds = thinned(body, slack * 2.0);
    seeds.retain(|p| near(p.at));
    let balls: Vec<Ball> = seeds
        .iter()
        .map(|p| inscribed(p, &walls, slack, widest))
        .collect();
    let covers: Vec<Vec<usize>> = balls
        .iter()
        .map(|ball| {
            let on = |p: &Skinned| {
                p.node == ball.node && (p.at.distance(ball.centre) - ball.radius).abs() <= slack
            };
            (0..seeds.len()).filter(|i| on(&seeds[*i])).collect()
        })
        .collect();
    let mut bare = vec![true; seeds.len()];
    let mut kept = BTreeSet::new();
    loop {
        let gain = |i: &usize| covers[*i].iter().filter(|p| bare[**p]).count();
        let Some(best) = (0..balls.len()).max_by_key(gain).filter(|i| gain(i) > 0) else {
            break;
        };
        for p in &covers[best] {
            bare[*p] = false;
        }
        kept.insert(best);
    }
    let mut at = 0..;
    balls
        .into_iter()
        .filter(|_| at.next().is_some_and(|i| kept.contains(&i)))
        .collect()
}

impl Rig {
    fn heaviest(&self, vertex: usize) -> Option<usize> {
        let vertex = &self.vertices[vertex];
        let first = vertex.influence_start as usize;
        let held = &self.influences[first..first + vertex.influence_count as usize];
        let most = held.iter().max_by(|a, b| a.weight.total_cmp(&b.weight))?;
        Some(most.joint as usize)
    }

    fn bound(&self, worlds: &[Mat4]) -> Vec<Mat4> {
        let bind = |j: &Joint| worlds[j.node] * Mat4::from_cols_array(&j.inverse_bind);
        self.joints.iter().map(bind).collect()
    }

    fn held_by(&self, part: usize, node: usize, bound: &[Mat4]) -> bool {
        let Some(first) = self.heaviest(self.parts[part].vertices.start) else {
            return false;
        };
        let rides = |joint: usize| {
            self.hangs_from(self.joints[joint].node, node)
                && bound[joint].abs_diff_eq(bound[first], ALIKE)
        };
        self.parts[part].vertices.clone().all(|i| {
            let vertex = &self.vertices[i];
            let first = vertex.influence_start as usize;
            let held = &self.influences[first..first + vertex.influence_count as usize];
            !held.is_empty() && held.iter().all(|h| rides(h.joint as usize))
        })
    }

    fn hangs_from(&self, node: usize, above: usize) -> bool {
        std::iter::successors(Some(node), |n| self.nodes[*n].parent).any(|n| n == above)
    }

    fn rebind(&mut self, part: usize, held: impl Fn(usize) -> Vec<(usize, f32)>) {
        let mut reach = BTreeMap::new();
        for i in self.parts[part].vertices.clone() {
            let Some(joint) = self.heaviest(i) else {
                continue;
            };
            let position = self.vertices[i].position;
            let mut influences = held(i);
            if influences.is_empty() {
                influences.push((joint, 1.0));
            }
            let vertex = &mut self.vertices[i];
            vertex.influence_start = self.influences.len() as u32;
            vertex.influence_count = influences.len() as u32;
            for (joint, weight) in influences {
                grow(reach.entry(Some(joint)).or_insert(crate::EMPTY), position);
                let joint = joint as u32;
                self.influences.push(Influence { joint, weight });
            }
        }
        self.parts[part].reach = reach.into_iter().collect();
    }

    fn with_hair(
        &self,
        head: usize,
        hair: &[usize],
        growth: &HairGrowth,
    ) -> Option<(Rig, GrownHair)> {
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        let [x, y, z] = axes.map(|a| Vec3::from(self.up.to_z_up(a.to_array())));
        let upright = Mat4::from_mat3(glam::Mat3::from_cols(x, y, z));
        let worlds = self.worlds(&self.rest());
        let worlds: Vec<Mat4> = worlds.into_iter().map(|w| upright * w).collect();
        let bound = self.bound(&worlds);
        let skinned = |i: usize| {
            let joint = self.heaviest(i)?;
            let vertex = &self.vertices[i];
            let out = bound[joint].transform_vector3(Vec3::from(vertex.normal));
            Some(Skinned {
                at: bound[joint].transform_point3(Vec3::from(vertex.position)),
                out: out.normalize_or_zero(),
                node: self.joints[joint].node,
            })
        };
        let mut strands: Vec<Vec3> = Vec::new();
        let mut slots = BTreeMap::new();
        let mut triangles = Vec::new();
        for part in hair.iter().map(|p| &self.parts[*p]) {
            for i in part.vertices.clone() {
                let joint = self.heaviest(i)?;
                let position = Vec3::from(self.vertices[i].position);
                slots.insert(i, strands.len());
                strands.push(bound[joint].transform_point3(position));
            }
            let corners = part.corners.as_chunks::<3>().0;
            triangles.extend(corners.iter().map(|t| t.map(|i| slots[&(i as usize)])));
        }
        let centre = worlds[head].w_axis.truncate();
        let lowest = strands.iter().map(|p| p.z).fold(f32::INFINITY, f32::min);
        let length = centre.z - lowest;
        if !length.is_finite() || length <= growth.closeness {
            return None;
        }
        let ring = Ring {
            centre,
            spacing: length / growth.links.max(1) as f32,
            strands: growth.strands.max(1),
        };
        let mut shares = vec![[(0, 1.0), (0, 0.0)]; strands.len()];
        for lock in locks(&strands, &triangles) {
            for (i, share) in lock.iter().zip(ring.shares(&strands, &lock)) {
                shares[*i] = share;
            }
        }
        let fill = growth.closeness * FILL;
        let mut body = Vec::new();
        for part in (0..self.parts.len()).filter(|p| !hair.contains(p)) {
            for [a, b, c] in self.parts[part].corners.as_chunks::<3>().0 {
                let corners = [a, b, c].map(|i| skinned(*i as usize));
                if let [Some(a), Some(b), Some(c)] = corners {
                    spread([a, b, c], fill, |p| body.push(p));
                }
            }
        }
        body.retain(|p| p.out != Vec3::ZERO);
        let farthest = strands.iter().map(|p| p.distance(centre));
        let farthest = farthest.fold(0.0, f32::max) + ring.spacing * 2.0;
        let near = |p: Vec3| p.distance(centre) < farthest;
        let balls = filled(&body, near, fill, length);
        let colliders = balls.iter().map(|ball| {
            let into = worlds[ball.node].inverse();
            let radius = ball.radius / super::spring::scale_of(&worlds[ball.node]);
            let offset = into.transform_point3(ball.centre).to_array();
            SpringCollider {
                node: ball.node,
                shape: ColliderShape::Sphere { offset, radius },
            }
        });
        let mut springs = self.springs.clone();
        let first = springs.colliders.len();
        springs.colliders.extend(colliders);
        let near: Vec<usize> = (first..springs.colliders.len()).collect();

        let clearance = |p: Vec3| {
            let gaps = balls.iter().map(|b| p.distance(b.centre) - b.radius);
            gaps.fold(f32::INFINITY, f32::min)
        };
        let mut inner = BTreeMap::new();
        for (p, shares) in strands.iter().zip(&shares) {
            let gap = clearance(*p);
            for (strand, _) in shares.iter().filter(|s| s.1 > 0.0) {
                let at = inner.entry((*strand, ring.depth(*p).round() as isize));
                let least = at.or_insert(f32::INFINITY);
                *least = gap.min(*least);
            }
        }

        let mut rig = self.clone();
        rig.id = super::next_id();
        let head_joint = self.heaviest(self.parts[*hair.first()?].vertices.start)?;
        let scale = super::spring::scale_of(&worlds[head]);
        let down = (upright * self.root).inverse();
        let mut chains: Vec<Vec<usize>> = Vec::new();
        for strand in 0..ring.strands {
            let points = ring.strand(&strands, &shares, strand);
            let mut joints = Vec::new();
            let mut links = Vec::new();
            let (mut parent, mut above) = (head, worlds[head]);
            for pair in points.windows(2) {
                let node = rig.nodes.len();
                let translation = above.inverse().transform_point3(pair[0]).to_array();
                let rest = Transform {
                    translation,
                    ..Default::default()
                };
                let world = above * rest.matrix();
                rig.nodes.push(Node {
                    name: format!("grown hair {strand} {}", links.len()),
                    parent: Some(parent),
                    rest,
                });
                rig.order.push(node);
                joints.push(rig.joints.len());
                rig.joints.push(Joint {
                    node,
                    inverse_bind: (world.inverse() * bound[head_joint]).to_cols_array(),
                });
                let clear = clearance(pair[1]);
                let end = (strand, links.len() as isize + 1);
                let spare = inner
                    .get(&end)
                    .map_or(0.0, |least| least - growth.closeness);
                let thick = clear - spare.max(0.0);
                let hang = (pair[1] - pair[0]).normalize_or_zero() * growth.hang;
                links.push(SpringLink {
                    node,
                    tail: world.inverse().transform_point3(pair[1]).to_array(),
                    hit_radius: if thick.is_finite() {
                        thick / scale
                    } else {
                        0.0
                    },
                    stiffness: growth.stiffness,
                    drag: growth.drag,
                    gravity: down.transform_vector3(hang).to_array(),
                });
                (parent, above) = (node, world);
            }
            chains.push(joints);
            if !links.is_empty() {
                springs.chains.push(SpringChain {
                    links,
                    colliders: near.clone(),
                    center: None,
                });
            }
        }
        let held = |vertex: usize| {
            let slot = slots[&vertex];
            let along = ring.depth(strands[slot]) - 0.5;
            if along <= -1.0 {
                return Vec::new();
            }
            let (upper, past) = (along.floor() as isize, along - along.floor());
            let mut out: BTreeMap<usize, f32> = BTreeMap::new();
            for (strand, share) in shares[slot] {
                let joints = &chains[strand];
                for (link, weight) in [(upper, 1.0 - past), (upper + 1, past)] {
                    let last = joints.len() as isize - 1;
                    let joint = usize::try_from(link.min(last)).map_or(head_joint, |l| joints[l]);
                    *out.entry(joint).or_default() += share * weight;
                }
            }
            out.into_iter()
                .filter(|(_, weight)| *weight > 0.0)
                .collect()
        };
        for part in hair {
            rig.rebind(*part, held);
        }
        let grown = GrownHair {
            strands: chains.iter().filter(|c| !c.is_empty()).count(),
            links: chains.iter().map(Vec::len).sum(),
            colliders: near.len(),
        };
        rig.set_springs(springs).ok()?;
        Some((rig, grown))
    }
}

impl SpringSet {
    fn moves_under(&self, rig: &Rig, node: usize) -> bool {
        let mut links = self.chains.iter().flat_map(|chain| &chain.links);
        links.any(|link| rig.hangs_from(link.node, node))
    }
}

impl Model {
    pub fn grow_hair(&mut self, growth: &HairGrowth) -> Option<GrownHair> {
        let head = *self.bones.get(HEAD)?;
        if self.rig.springs.moves_under(&self.rig, head) {
            return None;
        }
        let bound = self.rig.bound(&self.rig.worlds(&self.rig.rest()));
        let hair: Vec<usize> = (0..self.surfaces.len().min(self.rig.parts.len()))
            .filter(|i| matches!(self.surfaces[*i].material.finish, Finish::Hair { .. }))
            .filter(|i| !self.rig.parts[*i].vertices.is_empty())
            .filter(|i| self.rig.held_by(*i, head, &bound))
            .collect();
        let (rig, grown) = self.rig.with_hair(head, &hair, growth)?;
        self.rig = Arc::new(rig);
        Some(grown)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Pose, RigSource, Skin, SpringSim};
    use super::*;
    use crate::{ModelMaterial, Surface, V3};
    use std::f32::consts::PI;

    const CHEST: usize = 0;
    const NECK: usize = 1;
    const HEAD_BONE: usize = 2;
    const ARMS: [usize; 2] = [3, 4];
    const LIMBS: [(usize, V3, V3, f32); 6] = [
        (CHEST, [0.0, 0.0, 1.0], [0.0, 0.0, 1.3], 0.12),
        (CHEST, [-0.14, 0.0, 1.38], [0.14, 0.0, 1.38], 0.06),
        (NECK, [0.0, 0.0, 1.4], [0.0, 0.0, 1.55], 0.045),
        (HEAD_BONE, [0.0, 0.0, 1.6], [0.0, 0.0, 1.66], 0.09),
        (ARMS[0], [-0.17, 0.0, 1.38], [-0.42, 0.0, 1.38], 0.045),
        (ARMS[1], [0.17, 0.0, 1.38], [0.42, 0.0, 1.38], 0.045),
    ];
    const FRAME: f32 = 1.0 / 30.0;

    fn sheet(rows: usize, columns: usize, at: impl Fn(f32, f32) -> (Vec3, Vec3)) -> Skin {
        let mut skin = Skin::default();
        for row in 0..=rows {
            for column in 0..=columns {
                let (p, out) = at(row as f32 / rows as f32, column as f32 / columns as f32);
                skin.positions.push(p.to_array());
                skin.normals.push(out.to_array());
            }
        }
        let wide = columns + 1;
        for row in 0..rows {
            for column in 0..columns {
                let a = row * wide + column;
                let corners = [a, a + 1, a + wide, a + 1, a + wide + 1, a + wide];
                skin.indices.extend(corners.map(|i| i as u32));
            }
        }
        skin
    }

    fn limb((joint, from, to, radius): (usize, V3, V3, f32)) -> Skin {
        let (from, to) = (Vec3::from(from), Vec3::from(to));
        let along = (to - from).normalize();
        let (x, y) = along.any_orthonormal_pair();
        let mut skin = sheet(24, 24, |v, u| {
            let (side, up) = ((v * PI).sin(), -(v * PI).cos());
            let out = (x * (u * TAU).cos() + y * (u * TAU).sin()) * side + along * up;
            (if v < 0.5 { from } else { to } + out * radius, out)
        });
        skin.influences = vec![vec![(joint, 1.0)]; skin.positions.len()];
        skin
    }

    fn lock(x: [f32; 2], side: f32) -> Skin {
        sheet(40, 24, |v, u| {
            let across = x[0] + (x[1] - x[0]) * u;
            let fall = (v / 0.3).min(1.0) * PI * 0.5;
            let bulge = (1.0 - (across / 0.16).powi(2)).sqrt();
            let high = 1.66 + 0.1 * fall.cos() - ((v - 0.3) / 0.7).max(0.0) * 0.55;
            let lean = ((v - 0.3) / 0.3).clamp(0.0, 1.0) * 0.045;
            let deep = (0.1 + lean) * fall.sin() * bulge;
            (Vec3::new(across, side * deep, high), Vec3::Y * side)
        })
    }

    fn long_hair() -> Skin {
        let mut skin = Skin::default();
        for lock in [
            lock([-0.1, 0.1], 1.0),
            lock([-0.1, -0.06], -1.0),
            lock([0.06, 0.1], -1.0),
        ] {
            let first = skin.positions.len() as u32;
            skin.positions.extend(lock.positions);
            skin.normals.extend(lock.normals);
            skin.indices.extend(lock.indices.iter().map(|i| i + first));
        }
        skin.influences = vec![vec![(HEAD_BONE, 1.0)]; skin.positions.len()];
        skin
    }

    fn figure(turned: [f32; 4]) -> Model {
        let places = [
            (None, [0.0, 0.0, 1.1]),
            (Some(CHEST), [0.0, 0.0, 1.45]),
            (Some(NECK), [0.0, 0.0, 1.58]),
            (Some(CHEST), [-0.17, 0.0, 1.38]),
            (Some(CHEST), [0.17, 0.0, 1.38]),
        ];
        let mut nodes: Vec<Node> = Vec::new();
        let mut worlds: Vec<Mat4> = Vec::new();
        for (parent, at) in places {
            let above: Mat4 = parent.map_or(Mat4::IDENTITY, |p: usize| worlds[p]);
            let rest = Transform {
                translation: above.inverse().transform_point3(Vec3::from(at)).to_array(),
                rotation: turned,
                ..Default::default()
            };
            worlds.push(above * rest.matrix());
            nodes.push(Node {
                parent,
                rest,
                ..Default::default()
            });
        }
        let joints = worlds.iter().enumerate().map(|(node, world)| Joint {
            node,
            inverse_bind: world.inverse().to_cols_array(),
        });
        let mut skins: Vec<Skin> = LIMBS.into_iter().map(limb).collect();
        skins.push(long_hair());
        let surfaces = (0..skins.len()).map(|i| Surface {
            material: ModelMaterial {
                finish: if i == LIMBS.len() {
                    Finish::HAIR
                } else {
                    Finish::SKIN
                },
                ..Default::default()
            },
            ..Default::default()
        });
        Model {
            surfaces: surfaces.collect(),
            materials: Vec::new(),
            images: Vec::new(),
            clips: Vec::new(),
            expressions: Vec::new(),
            bones: BTreeMap::from([(HEAD.to_string(), HEAD_BONE)]),
            notes: Vec::new(),
            levels: Vec::new(),
            rig: Arc::new(
                Rig::new(RigSource {
                    nodes,
                    joints: joints.collect(),
                    skins,
                    ..Default::default()
                })
                .unwrap(),
            ),
        }
    }

    fn bop(rig: &Rig, seconds: f32) -> Pose {
        let mut pose = rig.rest();
        let beat = (seconds * 2.0 * TAU).cos() * 0.5 + 0.5;
        let sway = (seconds * TAU).sin();
        pose.turn(rig, CHEST, [1.0, 0.0, 0.0], beat * 0.1);
        pose.turn(rig, CHEST, [0.0, 1.0, 0.0], sway * 0.1);
        pose.turn(rig, HEAD_BONE, [1.0, 0.0, 0.0], beat * 0.4 - 0.1);
        pose.turn(rig, HEAD_BONE, [0.0, 0.0, 1.0], sway * 0.35);
        pose.turn(rig, ARMS[0], [0.0, 0.0, 1.0], 1.1);
        pose.turn(rig, ARMS[1], [0.0, 0.0, 1.0], -1.1);
        pose
    }

    fn sunk(model: &Model, pose: &Pose) -> f32 {
        let worlds = model.rig.worlds(pose);
        let rest = model.rig.worlds(&model.rig.rest());
        let hair = model.rig.solve(pose).shape(LIMBS.len()).unwrap().0;
        let limbs = LIMBS.map(|(node, from, to, radius)| {
            let moved = worlds[node] * rest[node].inverse();
            let [from, to] = [from, to].map(|p| moved.transform_point3(Vec3::from(p)));
            (from, to, radius)
        });
        let depth = |p: Vec3| {
            limbs.iter().map(move |(from, to, radius)| {
                let along = *to - *from;
                let t = (p - *from).dot(along) / along.length_squared();
                radius - p.distance(*from + along * t.clamp(0.0, 1.0))
            })
        };
        hair.into_iter()
            .flat_map(|p| depth(Vec3::from(p)))
            .fold(0.0, f32::max)
    }

    fn dance(model: &Model) -> (f32, f32) {
        let mut sim = SpringSim::new(&model.rig);
        let (mut deepest, mut swing) = (0.0f32, 0.0f32);
        for frame in 0..240 {
            let mut pose = bop(&model.rig, frame as f32 * FRAME);
            let stiff = model.rig.solve(&pose).shape(LIMBS.len()).unwrap().0;
            sim.step(&mut pose, FRAME, false);
            let loose = model.rig.solve(&pose).shape(LIMBS.len()).unwrap().0;
            let apart = stiff.iter().zip(&loose);
            let apart = apart.map(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b)));
            swing = apart.fold(swing, f32::max);
            deepest = deepest.max(sunk(model, &pose));
        }
        (deepest, swing)
    }

    fn rotations() -> [[f32; 4]; 2] {
        [
            [0.0, 0.0, 0.0, 1.0],
            glam::Quat::from_rotation_y(0.7).to_array(),
        ]
    }

    #[test]
    fn hair_held_by_the_head_alone_swings_and_stays_out_of_the_body_once_grown() {
        for turned in rotations() {
            let mut model = figure(turned);
            let (before, still) = dance(&model);
            assert!(before > 0.03 && still == 0.0, "{before} {still}");
            let grown = model.grow_hair(&HairGrowth::default()).unwrap();
            let (after, swing) = dance(&model);
            println!("{grown:?} sunk {before} to {after}, swings {swing}");
            assert!(after < 0.004, "the hair sinks {after} into the body");
            assert!(swing > 0.04, "the hair swings only {swing}");
        }
    }

    #[test]
    fn a_y_up_rig_grows_the_same_springs_as_a_z_up_one() {
        let grown = |up: crate::Up| {
            let mut model = figure(rotations()[1]);
            let axes = [Vec3::X, Vec3::Y, Vec3::Z];
            let [x, y, z] = axes.map(|a| Vec3::from(up.turned_from_z_up(a.to_array())));
            let mut rig = (*model.rig).clone().with_up(up);
            rig.root = Mat4::from_mat3(glam::Mat3::from_cols(x, y, z));
            model.rig = Arc::new(rig);
            model.grow_hair(&HairGrowth::default()).unwrap();
            model.rig.springs.clone()
        };
        let (z, y) = (grown(crate::Up::Z), grown(crate::Up::Y));
        assert_eq!(z.chains.len(), y.chains.len());
        for (a, b) in z.chains.iter().zip(&y.chains) {
            assert_eq!(a.links.len(), b.links.len());
            for (a, b) in a.links.iter().zip(&b.links) {
                let apart = |a: V3, b: V3| Vec3::from(a).distance(Vec3::from(b));
                assert!(apart(a.tail, b.tail) < 1.0e-3 && apart(a.gravity, b.gravity) < 1.0e-3);
            }
        }
    }

    #[test]
    fn growing_hair_leaves_the_rest_pose_as_it_was() {
        for turned in rotations() {
            let mut model = figure(turned);
            let shapes = |model: &Model| {
                let rest = model.rig.solve(&model.rig.rest());
                (0..model.rig.surfaces())
                    .flat_map(|s| rest.shape(s).unwrap().0)
                    .collect::<Vec<V3>>()
            };
            let before = shapes(&model);
            model.grow_hair(&HairGrowth::default()).unwrap();
            for (a, b) in before.iter().zip(shapes(&model)) {
                assert!(Vec3::from(*a).distance(Vec3::from(b)) < 1.0e-4);
            }
        }
    }

    #[test]
    fn hair_on_bones_of_its_own_that_nothing_moves_is_grown_too() {
        let mut model = figure(rotations()[0]);
        let mut rig = (*model.rig).clone();
        let node = rig.nodes.len();
        rig.nodes.push(Node {
            parent: Some(HEAD_BONE),
            rest: Transform {
                translation: [0.0, 0.1, -0.1],
                ..Default::default()
            },
            ..Default::default()
        });
        rig.order.push(node);
        let world = rig.worlds(&rig.rest())[node];
        let joint = rig.joints.len();
        rig.joints.push(Joint {
            node,
            inverse_bind: world.inverse().to_cols_array(),
        });
        rig.rebind(LIMBS.len(), |_| vec![(joint, 1.0)]);
        model.rig = Arc::new(rig);
        assert!(dance(&model).0 > 0.03);
        model.grow_hair(&HairGrowth::default()).unwrap();
        let (after, swing) = dance(&model);
        assert!(after < 0.004 && swing > 0.04, "{after} {swing}");
    }

    #[test]
    fn hair_that_has_its_own_springs_and_a_bald_head_grow_nothing() {
        let mut model = figure(rotations()[0]);
        model.grow_hair(&HairGrowth::default()).unwrap();
        assert_eq!(model.grow_hair(&HairGrowth::default()), None);
        let mut bald = figure(rotations()[0]);
        bald.surfaces[LIMBS.len()].material.finish = Finish::Plain;
        assert_eq!(bald.grow_hair(&HairGrowth::default()), None);
        let mut headless = figure(rotations()[0]);
        headless.bones.clear();
        assert_eq!(headless.grow_hair(&HairGrowth::default()), None);
    }
}
