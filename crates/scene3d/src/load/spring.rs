use super::Loader;
use crate::rig::{ColliderShape, SpringChain, SpringCollider, SpringLink, SpringSet};
use glam::{Mat4, Quat, Vec3};
use serde_vrm::vrm0;
use serde_vrm::vrm1::vrmc_spring_bone::{Shape, VrmcSpringBone};

const OLD_LEAF_TAIL: f32 = 0.07;
const OLD_DRAG: f32 = 0.4;

fn old_vector(v: Option<&vrm0::Vec3>) -> Option<[f32; 3]> {
    v.map(|v| [v.x, v.y, v.z])
}

fn gravity(direction: [f32; 3], power: f32) -> [f32; 3] {
    (Vec3::from(direction).normalize_or_zero() * power).to_array()
}

impl Loader<'_> {
    pub(super) fn springs(&mut self) -> SpringSet {
        let mut set = if let Some(value) = self
            .document
            .extension_value(VrmcSpringBone::EXTENSION_NAME)
        {
            self.whole::<VrmcSpringBone>(value, "spring bones")
                .map_or_else(SpringSet::default, |all| self.new_springs(all))
        } else if let Some(extension) = self.vrm0() {
            self.part(extension, "secondaryAnimation")
                .map_or_else(SpringSet::default, |all| self.old_springs(all))
        } else {
            SpringSet::default()
        };
        let mut taken = vec![false; self.source.nodes.len()];
        let mut shared = 0;
        for chain in &mut set.chains {
            chain.links.retain(|link| {
                let again = std::mem::replace(&mut taken[link.node], true);
                shared += usize::from(again);
                !again
            });
        }
        set.chains.retain(|chain| !chain.links.is_empty());
        if shared > 0 {
            self.note(format!(
                "{shared} spring joints are in two springs and follow the first"
            ));
        }
        set
    }

    fn offset_of(&self, ancestor: usize, node: usize) -> Option<Vec3> {
        let mut local = Mat4::IDENTITY;
        let mut at = node;
        for _ in 0..self.source.nodes.len() {
            if at == ancestor {
                return Some(local.transform_point3(Vec3::ZERO));
            }
            local = self.source.nodes.get(at)?.rest.matrix() * local;
            at = self.source.nodes[at].parent?;
        }
        None
    }

    fn new_springs(&mut self, all: VrmcSpringBone) -> SpringSet {
        let nodes = self.source.nodes.len();
        let mut set = SpringSet::default();
        let kept: Vec<Option<usize>> = all
            .colliders
            .iter()
            .map(|collider| {
                let node = collider.node as usize;
                if node >= nodes {
                    return None;
                }
                let shape = match collider.shape {
                    Shape::Sphere(s) => ColliderShape::Sphere {
                        offset: s.offset,
                        radius: s.radius,
                    },
                    Shape::Capsule(c) => ColliderShape::Capsule {
                        offset: c.offset,
                        tail: c.tail,
                        radius: c.radius,
                    },
                };
                set.colliders.push(SpringCollider { node, shape });
                Some(set.colliders.len() - 1)
            })
            .collect();
        for spring in all.springs {
            let colliders = spring
                .collider_groups
                .iter()
                .filter_map(|g| all.collider_groups.get(*g as usize))
                .flat_map(|group| &group.colliders)
                .filter_map(|c| kept.get(*c as usize).copied().flatten())
                .collect();
            let links = spring
                .joints
                .windows(2)
                .filter_map(|pair| {
                    let joint = pair[0];
                    let node = joint.node as usize;
                    let tail = self.offset_of(node, pair[1].node as usize)?;
                    (node < nodes).then(|| SpringLink {
                        node,
                        tail: tail.to_array(),
                        hit_radius: joint.hit_radius,
                        stiffness: joint.stiffness,
                        drag: joint.drag_force,
                        gravity: gravity(joint.gravity_dir, joint.gravity_power),
                    })
                })
                .collect();
            set.chains.push(SpringChain {
                links,
                colliders,
                center: spring.center.map(|c| c as usize).filter(|c| *c < nodes),
            });
        }
        set
    }

    fn old_springs(&mut self, all: vrm0::SecondaryAnimation) -> SpringSet {
        let nodes = self.source.nodes.len();
        let mut set = SpringSet::default();
        let groups: Vec<Vec<usize>> = all
            .collider_groups
            .unwrap_or_default()
            .into_iter()
            .map(|group| {
                let Some(node) = group.node.map(|n| n as usize).filter(|n| *n < nodes) else {
                    return Vec::new();
                };
                let first = set.colliders.len();
                for collider in group.colliders.into_iter().flatten() {
                    let [x, y, z] = old_vector(collider.offset.as_ref()).unwrap_or_default();
                    set.colliders.push(SpringCollider {
                        node,
                        shape: ColliderShape::Sphere {
                            offset: [x, y, -z],
                            radius: collider.radius.unwrap_or(0.0),
                        },
                    });
                }
                (first..set.colliders.len()).collect()
            })
            .collect();
        let children: Vec<Vec<usize>> = self
            .document
            .nodes()
            .map(|node| node.children().map(|c| c.index()).collect())
            .collect();
        for group in all.bone_groups.into_iter().flatten() {
            let direction = old_vector(group.gravity_dir.as_ref()).unwrap_or([0.0, -1.0, 0.0]);
            let mut chain = SpringChain {
                links: Vec::new(),
                colliders: group
                    .collider_groups
                    .iter()
                    .flatten()
                    .filter_map(|g| groups.get(*g as usize))
                    .flatten()
                    .copied()
                    .collect(),
                center: group
                    .center
                    .filter(|c| *c >= 0.0)
                    .map(|c| c as usize)
                    .filter(|c| *c < nodes),
            };
            let mut waiting: Vec<usize> = group
                .bones
                .iter()
                .flatten()
                .map(|b| *b as usize)
                .filter(|b| *b < nodes)
                .collect();
            let mut left = nodes;
            while let Some(node) = waiting.pop() {
                if left == 0 {
                    break;
                }
                left -= 1;
                waiting.extend(&children[node]);
                let tail = match children[node].first() {
                    Some(child) => Vec3::from(self.source.nodes[*child].rest.translation),
                    None => {
                        let rest = self.source.nodes[node].rest;
                        let along = Vec3::from(rest.translation).normalize_or_zero();
                        Quat::from_array(rest.rotation).normalize().inverse()
                            * along
                            * OLD_LEAF_TAIL
                    }
                };
                chain.links.push(SpringLink {
                    node,
                    tail: tail.to_array(),
                    hit_radius: group.hit_radius.unwrap_or(0.0),
                    stiffness: group.stiffiness.unwrap_or(1.0),
                    drag: group.drag_force.unwrap_or(OLD_DRAG),
                    gravity: gravity(direction, group.gravity_power.unwrap_or(0.0)),
                });
            }
            set.chains.push(chain);
        }
        set
    }
}
