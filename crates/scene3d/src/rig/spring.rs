use super::{Pose, Rig, Transform};
use crate::V3;
use glam::{Mat4, Quat, Vec3};
use std::collections::BTreeMap;
use std::sync::Arc;

const TUNED_RATE: f32 = 60.0;
const LONGEST_FRAME: f32 = 0.1;
const PUSHES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringLink {
    pub node: usize,
    pub tail: V3,
    pub hit_radius: f32,
    pub stiffness: f32,
    pub drag: f32,
    pub gravity: V3,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpringChain {
    pub links: Vec<SpringLink>,
    pub colliders: Vec<usize>,
    pub center: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColliderShape {
    Sphere { offset: V3, radius: f32 },
    Capsule { offset: V3, tail: V3, radius: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringCollider {
    pub node: usize,
    pub shape: ColliderShape,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpringSet {
    pub chains: Vec<SpringChain>,
    pub colliders: Vec<SpringCollider>,
}

#[derive(Clone, Copy)]
struct Swing {
    tail: Vec3,
    before: Vec3,
    head: Vec3,
    step: f32,
}

#[derive(Clone, Copy)]
struct Capsule {
    from: Vec3,
    to: Vec3,
    radius: f32,
}

impl Capsule {
    fn nearest(&self, p: Vec3) -> Vec3 {
        let along = self.to - self.from;
        let t =
            ((p - self.from).dot(along) / along.length_squared().max(f32::EPSILON)).clamp(0.0, 1.0);
        self.from + along * t
    }

    fn push(&self, tail: Vec3, hit_radius: f32) -> Vec3 {
        let near = self.nearest(tail);
        let apart = tail - near;
        let reach = self.radius + hit_radius;
        match apart.try_normalize() {
            Some(away) if apart.length() < reach => near + away * reach,
            _ => tail,
        }
    }
}

pub(super) fn scale_of(world: &Mat4) -> f32 {
    world.x_axis.truncate().length()
}

impl SpringCollider {
    fn placed(&self, worlds: &[Mat4]) -> Capsule {
        let world = &worlds[self.node];
        let (offset, tail, radius) = match self.shape {
            ColliderShape::Sphere { offset, radius } => (offset, offset, radius),
            ColliderShape::Capsule {
                offset,
                tail,
                radius,
            } => (offset, tail, radius),
        };
        Capsule {
            from: world.transform_point3(Vec3::from(offset)),
            to: world.transform_point3(Vec3::from(tail)),
            radius: radius * scale_of(world),
        }
    }
}

impl SpringSet {
    pub(super) fn check(&self, nodes: usize) -> Result<(), &'static str> {
        let mut driven = vec![false; nodes];
        if self.colliders.iter().any(|c| c.node >= nodes) {
            return Err("a spring collider's node is missing");
        }
        for chain in &self.chains {
            if chain.center.is_some_and(|c| c >= nodes) {
                return Err("a spring's center node is missing");
            }
            if chain.colliders.iter().any(|c| *c >= self.colliders.len()) {
                return Err("a spring's collider is missing");
            }
            for link in &chain.links {
                let taken = driven
                    .get_mut(link.node)
                    .ok_or("a spring's node is missing")?;
                if std::mem::replace(taken, true) {
                    return Err("two springs move the same node");
                }
            }
        }
        Ok(())
    }
}

pub struct SpringSim {
    rig: Arc<Rig>,
    driven: BTreeMap<usize, (usize, usize)>,
    swings: BTreeMap<usize, Swing>,
}

impl SpringSim {
    pub fn new(rig: &Arc<Rig>) -> SpringSim {
        let driven = rig
            .springs
            .chains
            .iter()
            .enumerate()
            .flat_map(|(c, chain)| {
                chain
                    .links
                    .iter()
                    .enumerate()
                    .map(move |(l, link)| (link.node, (c, l)))
            })
            .collect();
        SpringSim {
            rig: rig.clone(),
            driven,
            swings: BTreeMap::new(),
        }
    }

    pub fn reset(&mut self) {
        self.swings.clear();
    }

    pub fn step(&mut self, pose: &mut Pose, seconds: f32, reduced_motion: bool) {
        if reduced_motion {
            for node in std::mem::take(&mut self.swings).into_keys() {
                if let Some(local) = pose.nodes.get_mut(node) {
                    local.rotation = self.rig.nodes[node].rest.rotation;
                }
            }
            return;
        }
        let seconds = if seconds.is_finite() {
            seconds.clamp(0.0, LONGEST_FRAME)
        } else {
            0.0
        };
        let steps = (seconds * TUNED_RATE - 1.0e-3).ceil().max(1.0);
        let h = seconds / steps;
        let rig = self.rig.clone();
        let base = rig.worlds(pose);
        let colliders: Vec<Capsule> = rig
            .springs
            .colliders
            .iter()
            .map(|c| c.placed(&base))
            .collect();
        let mut turned = Vec::new();
        rig.worlds_with(pose, |node, parent, local| {
            let Some(&(chain, link)) = self.driven.get(&node) else {
                return;
            };
            let chain = &rig.springs.chains[chain];
            let link = &chain.links[link];
            let rest = Quat::from_array(rig.nodes[node].rest.rotation).normalize();
            let unsprung = Transform {
                rotation: rest.to_array(),
                ..*local
            };
            let head = parent.transform_point3(Vec3::from(local.translation));
            let resting = (*parent * unsprung.matrix()).transform_point3(Vec3::from(link.tail));
            let length = head.distance(resting);
            let Some(toward) = (resting - head).try_normalize() else {
                return;
            };
            let center = chain.center.map_or(Mat4::IDENTITY, |c| base[c]);
            let into = center.inverse();
            let swing = self.swings.entry(node).or_insert_with(|| Swing {
                tail: into.transform_point3(resting),
                before: into.transform_point3(resting),
                head: into.transform_point3(head),
                step: 0.0,
            });
            let hit_radius = link.hit_radius * scale_of(parent);
            let force =
                toward * link.stiffness + rig.root.transform_vector3(Vec3::from(link.gravity));
            let started = center.transform_point3(swing.head);
            let mut tail = center.transform_point3(swing.tail);
            if h > 0.0 {
                let reachable = |c: &&usize| {
                    let capsule = &colliders[**c];
                    let reach = capsule.radius + hit_radius + length + started.distance(head);
                    capsule.nearest(head).distance_squared(head) < reach * reach
                };
                let near: Vec<Capsule> = chain
                    .colliders
                    .iter()
                    .filter(reachable)
                    .map(|c| colliders[*c])
                    .collect();
                let mut before = center.transform_point3(swing.before);
                let keep = (1.0 - link.drag.clamp(0.0, 1.0)).powf(h * TUNED_RATE);
                let mut last = swing.step;
                for i in 1..=steps as u32 {
                    let at = started.lerp(head, i as f32 / steps);
                    let carried = if last > 0.0 {
                        (tail - before) * (h / last) * keep
                    } else {
                        Vec3::ZERO
                    };
                    let held = |p: Vec3| at + (p - at).normalize_or(toward) * length;
                    let mut next = held(tail + carried + force * (h * h * TUNED_RATE));
                    for _ in 0..PUSHES {
                        let free = next;
                        for capsule in &near {
                            next = held(capsule.push(next, hit_radius));
                        }
                        if next == free {
                            break;
                        }
                    }
                    before = tail;
                    tail = next;
                    last = h;
                }
                *swing = Swing {
                    tail: into.transform_point3(tail),
                    before: into.transform_point3(before),
                    head: into.transform_point3(head),
                    step: h,
                };
            }
            let back = parent.inverse();
            let from = rest * (Vec3::from(local.scale) * Vec3::from(link.tail));
            let to = back.transform_vector3(tail - head);
            if let (Some(from), Some(to)) = (from.try_normalize(), to.try_normalize()) {
                local.rotation = (Quat::from_rotation_arc(from, to) * rest)
                    .normalize()
                    .to_array();
                turned.push((node, local.rotation));
            }
        });
        for (node, rotation) in turned {
            if let Some(local) = pose.nodes.get_mut(node) {
                local.rotation = rotation;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Node, RigSource};
    use super::*;

    fn link(node: usize) -> SpringLink {
        SpringLink {
            node,
            tail: [0.0, 1.0, 0.0],
            hit_radius: 0.05,
            stiffness: 1.0,
            drag: 0.4,
            gravity: [0.0; 3],
        }
    }

    fn strand(colliders: Vec<SpringCollider>, center: Option<usize>) -> Arc<Rig> {
        let node = |parent, y| Node {
            name: String::new(),
            parent,
            rest: Transform {
                translation: [0.0, y, 0.0],
                ..Default::default()
            },
        };
        let source = RigSource {
            nodes: vec![node(None, 0.0), node(Some(0), 0.0), node(Some(1), 1.0)],
            ..Default::default()
        };
        let chain = SpringChain {
            links: vec![link(1), link(2)],
            colliders: (0..colliders.len()).collect(),
            center,
        };
        let springs = SpringSet {
            chains: vec![chain],
            colliders,
        };
        Arc::new(Rig::new(source).unwrap().with_springs(springs).unwrap())
    }

    fn tip(rig: &Arc<Rig>, pose: &Pose) -> Vec3 {
        rig.worlds(pose)[2].transform_point3(Vec3::Y)
    }

    fn turned(rate: u32, seconds: f32, center: Option<usize>) -> Vec3 {
        let rig = strand(Vec::new(), center);
        let mut sim = SpringSim::new(&rig);
        let dt = 1.0 / rate as f32;
        sim.step(&mut rig.rest(), dt, false);
        let mut pose = rig.rest();
        for _ in 0..(seconds * rate as f32).round() as u32 {
            pose = rig.rest();
            pose.turn(&rig, 0, [0.0, 0.0, 1.0], std::f32::consts::FRAC_PI_2);
            sim.step(&mut pose, dt, false);
        }
        tip(&rig, &pose)
    }

    #[test]
    fn a_chain_lags_a_turn_and_settles_alike_at_any_frame_rate() {
        let rigid = Vec3::new(-2.0, 0.0, 0.0);
        let lagging = [30, 60, 144].map(|rate| turned(rate, 0.1, None));
        for tip in lagging {
            assert!(tip.distance(rigid) > 0.4, "no lag: {tip}");
            assert!(tip.distance(lagging[1]) < 0.2, "{lagging:?}");
        }
        for rate in [15, 30, 60, 144, 240] {
            let tip = turned(rate, 5.0, None);
            assert!(tip.distance(rigid) < 0.02, "{rate} Hz not settled: {tip}");
        }
    }

    #[test]
    fn a_chain_keeps_its_lengths_and_does_not_swing_with_its_center() {
        let tip = turned(60, 0.1, Some(0));
        assert!(tip.distance(Vec3::new(-2.0, 0.0, 0.0)) < 1.0e-3, "{tip}");
        let rig = strand(Vec::new(), None);
        let mut sim = SpringSim::new(&rig);
        let mut pose = rig.rest();
        for i in 0..40 {
            pose = rig.rest();
            pose.turn(&rig, 0, [1.0, 0.0, 1.0], i as f32 * 0.3);
            sim.step(&mut pose, 0.03, false);
            let worlds = rig.worlds(&pose);
            let [a, b] = [1, 2].map(|n| worlds[n].w_axis.truncate());
            assert!((a.distance(b) - 1.0).abs() < 1.0e-4);
        }
        assert_ne!(pose.nodes[1].rotation, rig.rest().nodes[1].rotation);
    }

    #[test]
    fn colliders_hold_a_falling_chain_out() {
        for shape in [
            ColliderShape::Sphere {
                offset: [-1.0, 0.6, 0.0],
                radius: 0.5,
            },
            ColliderShape::Capsule {
                offset: [-1.0, 0.6, -1.0],
                tail: [-1.0, 0.6, 1.0],
                radius: 0.5,
            },
        ] {
            let collider = SpringCollider { node: 0, shape };
            let rig = strand(vec![collider], None);
            let mut sim = SpringSim::new(&rig);
            let mut pose = rig.rest();
            pose.turn(&rig, 0, [0.0, 0.0, 1.0], std::f32::consts::FRAC_PI_2);
            sim.step(&mut pose, 0.0, false);
            let held = collider.placed(&rig.worlds(&pose));
            let mut pose = rig.rest();
            for _ in 0..120 {
                pose = rig.rest();
                sim.step(&mut pose, 1.0 / 60.0, false);
            }
            let worlds = rig.worlds(&pose);
            for end in [worlds[2].w_axis.truncate(), tip(&rig, &pose)] {
                assert_eq!(held.push(end, 0.049), end);
            }
        }
    }

    #[test]
    fn a_chain_pushed_out_of_one_collider_is_not_left_inside_another() {
        let sphere = |offset| SpringCollider {
            node: 0,
            shape: ColliderShape::Sphere {
                offset,
                radius: 0.5,
            },
        };
        let both = [[0.3, 1.0, 0.35], [0.3, 1.0, -0.15]].map(sphere);
        let rig = strand(both.to_vec(), None);
        let mut sim = SpringSim::new(&rig);
        let mut pose = rig.rest();
        pose.turn(&rig, 0, [0.0, 0.0, 1.0], std::f32::consts::FRAC_PI_2);
        for _ in 0..240 {
            let mut next = pose.clone();
            sim.step(&mut next, 1.0 / 60.0, false);
            let worlds = rig.worlds(&next);
            for held in both.map(|c| c.placed(&worlds)) {
                let end = worlds[2].w_axis.truncate();
                let moved = held.push(end, 0.05).distance(end);
                assert!(moved < 2.0e-3, "{moved} inside");
            }
        }
    }

    #[test]
    fn reduced_motion_leaves_the_chain_rigid() {
        let rig = strand(Vec::new(), None);
        let mut sim = SpringSim::new(&rig);
        let mut pose = rig.rest();
        sim.step(&mut pose, 0.016, false);
        pose.turn(&rig, 0, [0.0, 0.0, 1.0], 1.0);
        let mut rigid = pose.clone();
        sim.step(&mut pose, 0.016, false);
        assert_ne!(pose, rigid);
        sim.step(&mut pose, 0.016, true);
        assert_eq!(pose, rigid);
        sim.step(&mut rigid, 0.016, true);
        assert_eq!(pose, rigid);
    }

    #[test]
    fn a_broken_spring_set_is_refused() {
        let chain = |node| SpringChain {
            links: vec![link(node)],
            ..Default::default()
        };
        for chains in [vec![chain(9)], vec![chain(0), chain(0)]] {
            let rig = Rig::new(RigSource {
                nodes: vec![Node::default()],
                ..Default::default()
            });
            let set = SpringSet {
                chains,
                ..Default::default()
            };
            assert!(rig.unwrap().with_springs(set).is_err());
        }
    }
}
