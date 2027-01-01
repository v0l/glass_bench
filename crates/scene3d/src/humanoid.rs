use super::rig::{Pose, Rig, apart};
use super::{Finish, Model, V3};
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const FACE_HAIR: [&str; 2] = ["brow", "lash"];
const MOSTLY: f32 = 0.25;
const SHOVE: f32 = 10.0;

impl Model {
    pub fn plain_face_hair(&mut self) {
        for (name, surface) in self.materials.iter().zip(&mut self.surfaces) {
            let name = name.to_lowercase();
            if FACE_HAIR.iter().any(|hair| name.contains(hair)) {
                surface.material.finish = Finish::Plain;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HumanArm {
    pub upper: usize,
    pub lower: usize,
    pub hand: usize,
    pub middle: usize,
    pub index: usize,
    pub little: usize,
}

impl HumanArm {
    pub const BONES: [&str; 6] = [
        "UpperArm",
        "LowerArm",
        "Hand",
        "MiddleProximal",
        "IndexProximal",
        "LittleProximal",
    ];

    pub fn find(bones: &BTreeMap<String, usize>, side: &str) -> Result<HumanArm, String> {
        let bone = |name: &str| {
            let name = format!("{side}{name}");
            bones.get(&name).copied().ok_or(name)
        };
        let [upper, lower, hand, middle, index, little] = Self::BONES.map(bone);
        Ok(HumanArm {
            upper: upper?,
            lower: lower?,
            hand: hand?,
            middle: middle?,
            index: index?,
            little: little?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandRest {
    pub wrist: V3,
    pub fingers: V3,
    pub elbow: V3,
    pub thumb_side_up: f32,
    pub forearm_twist: f32,
}

impl Pose {
    pub fn place(&self, rig: &Rig, node: usize) -> V3 {
        let at = rig.worlds(self).get(node).map(|m| m.w_axis.truncate());
        at.unwrap_or_default().to_array()
    }

    pub(super) fn between(&self, rig: &Rig, from: usize, to: usize) -> Vec3 {
        Vec3::from(self.place(rig, to)) - Vec3::from(self.place(rig, from))
    }

    pub fn shift(&mut self, rig: &Rig, node: usize, by: V3) {
        let Some(at) = rig.nodes().get(node) else {
            return;
        };
        let parent = at.parent.map_or(rig.root(), |p| rig.worlds(self)[p]);
        let local = parent.inverse().transform_vector3(Vec3::from(by));
        if let Some(own) = self.nodes.get_mut(node).filter(|_| local.is_finite()) {
            own.translation = (Vec3::from(own.translation) + local).to_array();
        }
    }

    pub fn aim(&mut self, rig: &Rig, node: usize, tip: usize, toward: V3) {
        if tip < rig.nodes().len() {
            self.swing(rig, node, self.between(rig, node, tip), toward.into());
        }
    }

    pub fn aim_at(&mut self, rig: &Rig, node: usize, tip: usize, point: V3) {
        let (here, point) = (Vec3::from(self.place(rig, node)), Vec3::from(point));
        if apart(here, point) {
            self.aim(rig, node, tip, (point - here).to_array());
        }
    }

    fn palm_down(
        &mut self,
        rig: &Rig,
        arm: &HumanArm,
        node: usize,
        axis: Vec3,
        thumb: f32,
        share: f32,
    ) {
        let axis = axis.normalize_or_zero();
        let ahead = self.between(rig, arm.hand, arm.middle);
        let side = self.place(rig, arm.upper)[0].signum();
        let up = Vec3::from(rig.up().axis());
        let level = (ahead.cross(up) * side).normalize_or_zero() + up * thumb;
        let across = self.between(rig, arm.little, arm.index);
        let flat = |v: Vec3| (v - axis * v.dot(axis)).normalize_or_zero();
        let (from, to) = (flat(across), flat(level));
        let angle = from.cross(to).dot(axis).atan2(from.dot(to));
        self.turn(rig, node, axis.to_array(), angle * share);
    }

    pub fn rest_hand(&mut self, rig: &Rig, arm: &HumanArm, rest: &HandRest) -> bool {
        let limb = [arm.upper, arm.lower, arm.hand];
        let reached = self.reach_through(rig, limb, rest.wrist, rest.elbow);
        self.aim(rig, arm.hand, arm.middle, rest.fingers);
        let forearm = self.between(rig, arm.lower, arm.hand);
        let (thumb, twist) = (rest.thumb_side_up, rest.forearm_twist);
        self.palm_down(rig, arm, arm.lower, forearm, thumb, twist);
        self.aim(rig, arm.hand, arm.middle, rest.fingers);
        self.palm_down(rig, arm, arm.hand, Vec3::from(rest.fingers), thumb, 1.0);
        reached
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkinPatch {
    pub parts: Vec<(usize, Vec<usize>)>,
}

impl SkinPatch {
    pub fn moved_by(rig: &Arc<Rig>, pose: &Pose, node: usize) -> SkinPatch {
        if node >= pose.nodes.len() {
            return SkinPatch::default();
        }
        let mut shoved = pose.clone();
        shoved.nodes[node].translation[0] += SHOVE;
        let whole = Vec3::from(pose.place(rig, node)).distance(shoved.place(rig, node).into());
        let (still, moved) = (rig.solve(pose), rig.solve(&shoved));
        let parts = (0..rig.surfaces())
            .filter_map(|surface| {
                let (a, b) = (still.shape(surface)?.0, moved.shape(surface)?.0);
                let far = |i: usize| Vec3::from(a[i]).distance(Vec3::from(b[i]));
                let held: Vec<usize> = (0..a.len()).filter(|&i| far(i) > whole * MOSTLY).collect();
                (!held.is_empty()).then_some((surface, held))
            })
            .collect();
        SkinPatch { parts }
    }

    pub fn without(mut self, others: &SkinPatch) -> SkinPatch {
        for (surface, held) in &mut self.parts {
            if let Some((_, gone)) = others.parts.iter().find(|(other, _)| other == surface) {
                let gone: BTreeSet<usize> = gone.iter().copied().collect();
                held.retain(|i| !gone.contains(i));
            }
        }
        self
    }

    pub fn joined(patches: impl IntoIterator<Item = SkinPatch>) -> SkinPatch {
        let mut all = BTreeMap::<usize, BTreeSet<usize>>::new();
        for (surface, held) in patches.into_iter().flat_map(|p| p.parts) {
            all.entry(surface).or_default().extend(held);
        }
        let parts = all.into_iter().map(|(s, held)| (s, Vec::from_iter(held)));
        SkinPatch {
            parts: parts.collect(),
        }
    }

    pub fn whole_faces(self) -> SkinPatch {
        let grown = |held: Vec<usize>| {
            let faces: BTreeSet<usize> = held.iter().map(|i| i / 3).collect();
            let corners = faces
                .into_iter()
                .flat_map(|f| [f * 3, f * 3 + 1, f * 3 + 2]);
            corners.collect()
        };
        let parts = self.parts.into_iter().map(|(s, held)| (s, grown(held)));
        SkinPatch {
            parts: parts.collect(),
        }
    }

    pub fn placed(&self, rig: &Arc<Rig>, pose: &Pose) -> Vec<V3> {
        let posed = rig.solve(pose);
        self.parts
            .iter()
            .filter_map(|(surface, held)| Some((posed.shape(*surface)?.0, held)))
            .flat_map(|(all, held)| held.iter().map(move |&i| all[i]))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IDENTITY, Joint, Node, RigSource, Skin, Transform, Up};

    fn at(name: &str, parent: Option<usize>, translation: V3) -> Node {
        Node {
            name: name.into(),
            parent,
            rest: Transform {
                translation,
                ..Default::default()
            },
        }
    }

    fn arm() -> (Arc<Rig>, HumanArm) {
        arm_in(Up::Z)
    }

    fn arm_in(up: Up) -> (Arc<Rig>, HumanArm) {
        let root = glam::Mat3::from_cols_array_2d(&[
            up.turned_from_z_up([1.0, 0.0, 0.0]),
            up.turned_from_z_up([0.0, 1.0, 0.0]),
            up.axis(),
        ]);
        let nodes = vec![
            at("", None, [0.2, 0.0, 1.4]),
            at("", Some(0), [0.28, 0.0, 0.0]),
            at("", Some(1), [0.26, 0.0, 0.0]),
            at("", Some(2), [0.09, 0.0, 0.0]),
            at("", Some(2), [0.09, -0.03, 0.0]),
            at("", Some(2), [0.09, 0.03, 0.0]),
        ];
        let mut inverse_bind = IDENTITY;
        inverse_bind[12..15].copy_from_slice(&[-0.74, 0.0, -1.4]);
        let source = RigSource {
            root: glam::Mat4::from_mat3(root).to_cols_array(),
            nodes,
            joints: vec![Joint {
                node: 2,
                inverse_bind,
            }],
            skins: vec![Skin {
                positions: vec![[0.74, 0.0, 1.4], [0.9, 0.0, 1.4], [0.9, 0.05, 1.4]],
                normals: vec![[0.0, 0.0, 1.0]; 3],
                indices: vec![0, 1, 2],
                influences: vec![vec![(0, 1.0)]; 3],
                ..Default::default()
            }],
            ..Default::default()
        };
        let arm = HumanArm {
            upper: 0,
            lower: 1,
            hand: 2,
            middle: 3,
            index: 4,
            little: 5,
        };
        (Arc::new(Rig::new(source).unwrap().with_up(up)), arm)
    }

    #[test]
    fn an_arm_with_a_bone_missing_says_which() {
        let named = |(i, name): (usize, &str)| (format!("left{name}"), i);
        let mut bones: BTreeMap<String, usize> =
            HumanArm::BONES.into_iter().enumerate().map(named).collect();
        assert_eq!(HumanArm::find(&bones, "left"), Ok(arm().1));
        bones.remove("leftHand");
        assert_eq!(HumanArm::find(&bones, "left"), Err("leftHand".into()));
    }

    #[test]
    fn a_resting_hand_reaches_points_and_turns_its_palm_down() {
        let (rig, arm) = arm();
        let mut pose = rig.rest();
        let rest = HandRest {
            wrist: [0.25, -0.35, 1.2],
            fingers: [0.0, -1.0, 0.0],
            elbow: [1.0, 0.0, -1.0],
            thumb_side_up: 0.0,
            forearm_twist: 0.6,
        };
        assert!(pose.rest_hand(&rig, &arm, &rest));
        let wrist = Vec3::from(pose.place(&rig, arm.hand));
        assert!(wrist.distance(rest.wrist.into()) < 1.0e-3, "{wrist}");
        let ahead = pose.between(&rig, arm.hand, arm.middle).normalize();
        assert!(ahead.distance(Vec3::NEG_Y) < 1.0e-3, "{ahead}");
        let thumb_side = pose.between(&rig, arm.little, arm.index).normalize();
        assert!(thumb_side.distance(Vec3::NEG_X) < 1.0e-3, "{thumb_side}");
        let far = HandRest {
            wrist: [0.25, -3.0, 1.2],
            ..rest
        };
        assert!(!pose.rest_hand(&rig, &arm, &far));
    }

    #[test]
    fn a_resting_hand_turns_its_palm_down_in_a_y_up_world_too() {
        let (rig, arm) = arm_in(Up::Y);
        let turned = |v: V3| Up::Y.turned_from_z_up(v);
        let rest = HandRest {
            wrist: turned([0.25, -0.35, 1.2]),
            fingers: turned([0.0, -1.0, 0.0]),
            elbow: turned([1.0, 0.0, -1.0]),
            thumb_side_up: 0.0,
            forearm_twist: 0.6,
        };
        let mut pose = rig.rest();
        assert!(pose.rest_hand(&rig, &arm, &rest));
        let thumb_side = pose.between(&rig, arm.little, arm.index).normalize();
        assert!(thumb_side.distance(Vec3::NEG_X) < 1.0e-3, "{thumb_side}");
    }

    #[test]
    fn a_bone_aims_every_way_even_straight_behind_it() {
        let (rig, arm) = arm();
        for toward in [Vec3::NEG_X, Vec3::X, Vec3::Y, Vec3::new(-1.0, 1.0e-4, 0.0)] {
            let mut pose = rig.rest();
            pose.aim(&rig, arm.upper, arm.lower, toward.to_array());
            let along = pose.between(&rig, arm.upper, arm.lower).normalize();
            assert!(along.distance(toward.normalize()) < 1.0e-3, "{along}");
        }
        let mut pose = rig.rest();
        pose.aim(&rig, arm.upper, arm.lower, [0.0; 3]);
        pose.aim(&rig, arm.upper, arm.upper, [1.0, 0.0, 0.0]);
        pose.aim(&rig, arm.upper, 99, [1.0, 0.0, 0.0]);
        pose.aim(&rig, 99, arm.upper, [1.0, 0.0, 0.0]);
        pose.aim_at(&rig, arm.upper, arm.lower, pose.place(&rig, arm.upper));
        assert_eq!(pose, rig.rest());
        let point = Vec3::new(0.5, -2.0, 0.3);
        pose.aim_at(&rig, arm.lower, arm.hand, point.to_array());
        let along = pose.between(&rig, arm.lower, arm.hand).normalize();
        let wanted = (point - Vec3::from(pose.place(&rig, arm.lower))).normalize();
        assert!(along.distance(wanted) < 1.0e-4, "{along}");
    }

    #[test]
    fn a_shift_moves_a_node_in_the_scene_whatever_its_parents_do() {
        let (rig, arm) = arm();
        let mut pose = rig.rest();
        pose.turn(&rig, arm.upper, [0.3, 1.0, 0.2], 0.8);
        let before = Vec3::from(pose.place(&rig, arm.lower));
        pose.shift(&rig, arm.lower, [0.0, 0.0, 0.1]);
        let moved = Vec3::from(pose.place(&rig, arm.lower)) - before;
        assert!(moved.distance(Vec3::Z * 0.1) < 1.0e-5, "{moved}");
    }

    #[test]
    fn a_skin_patch_holds_what_its_bone_moves() {
        let (rig, arm) = arm();
        let pose = rig.rest();
        let hand = SkinPatch::moved_by(&rig, &pose, arm.hand);
        assert_eq!(hand.parts, [(0, vec![0, 1, 2])]);
        assert_eq!(hand.placed(&rig, &pose).len(), 3);
        assert!(
            SkinPatch::moved_by(&rig, &pose, arm.middle)
                .parts
                .is_empty()
        );
        let one = SkinPatch {
            parts: vec![(0, vec![1])],
        };
        assert_eq!(hand.clone().without(&one).parts, [(0, vec![0, 2])]);
        assert_eq!(SkinPatch::joined([one.clone(), one.clone()]), one);
        assert_eq!(one.whole_faces(), hand);
    }
}
