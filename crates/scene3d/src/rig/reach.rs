use super::{Pose, Rig, V3, apart};
use glam::{Quat, Vec3};

const PARALLEL: f32 = 1.0e-4;

struct Bend {
    from: Vec3,
    upper: f32,
    lower: f32,
}

impl Bend {
    fn solve(&self, target: Vec3, toward: [Vec3; 2]) -> Option<(Vec3, Vec3, bool)> {
        let (shortest, longest) = ((self.upper - self.lower).abs(), self.upper + self.lower);
        let apart = target - self.from;
        let line = apart.try_normalize()?;
        let distance = apart.length().clamp(shortest, longest);
        let along = (self.upper * self.upper + distance * distance - self.lower * self.lower)
            / (2.0 * distance);
        let aside = (self.upper * self.upper - along * along).max(0.0).sqrt();
        let out = toward
            .into_iter()
            .find_map(|t| {
                let out = t.try_normalize()?.reject_from_normalized(line);
                (out.length() > PARALLEL).then(|| out.reject_from_normalized(line).normalize())
            })
            .unwrap_or_else(|| line.any_orthonormal_vector());
        let middle = self.from + line * along + out * aside;
        let end = self.from + line * distance;
        let slack = longest * 1.0e-5;
        Some((middle, end, end.distance(target) <= slack))
    }
}

impl Pose {
    pub fn reach(&mut self, rig: &Rig, end: usize, target: V3, bend: V3) -> bool {
        let parent = |node: usize| rig.nodes.get(node).and_then(|n| n.parent);
        let Some((middle, start)) = parent(end).and_then(|m| Some((m, parent(m)?))) else {
            return false;
        };
        self.reach_through(rig, [start, middle, end], target, bend)
    }

    pub fn reach_through(&mut self, rig: &Rig, joints: [usize; 3], target: V3, bend: V3) -> bool {
        let above = |joint: usize, node: usize| {
            let parent = |n: &usize| rig.nodes.get(*n).and_then(|n| n.parent);
            std::iter::successors(parent(&node), parent).any(|n| n == joint)
        };
        let [start, middle, end] = joints;
        if !above(start, middle) || !above(middle, end) {
            return false;
        }
        let (target, bend) = (Vec3::from(target), Vec3::from(bend));
        if !target.is_finite() || !bend.is_finite() || self.nodes.len() < rig.nodes.len() {
            return false;
        }
        let Some(frame) = self.frame(rig, start) else {
            return false;
        };
        let inward = frame.inverse();
        let worlds = rig.worlds(self);
        if !apart(worlds[start].w_axis.truncate(), target) {
            return false;
        }
        let [from, elbow, tip] =
            joints.map(|n| inward.transform_point3(worlds[n].w_axis.truncate()));
        let target = inward.transform_point3(target);
        let bend = inward.transform_vector3(bend);
        let limb = Bend {
            from,
            upper: from.distance(elbow),
            lower: elbow.distance(tip),
        };
        if limb.upper <= 0.0 || limb.lower <= 0.0 {
            return false;
        }
        let Some((new_elbow, new_tip, reached)) = limb.solve(target, [bend, elbow - from]) else {
            return false;
        };
        let outward = |v: Vec3| frame.transform_vector3(v);
        let swung = self.swing(rig, start, outward(elbow - from), outward(new_elbow - from));
        let lower = self.between(rig, middle, end);
        swung && self.swing(rig, middle, lower, outward(new_tip - new_elbow)) && reached
    }

    pub fn orient(&mut self, rig: &Rig, node: usize, rotation: [f32; 4]) {
        let rotation = Quat::from_array(rotation);
        if node < self.nodes.len() && rotation.is_finite() && rotation.length_squared() > 0.0 {
            let local = self.parent_rotation(rig, node).inverse() * rotation.normalize();
            self.nodes[node].rotation = local.normalize().to_array();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, RigSource, Transform};
    use std::sync::Arc;

    const UPPER: f32 = 0.7;
    const LOWER: f32 = 0.5;

    fn limb() -> (Arc<Rig>, Pose) {
        let node = |parent, translation| Node {
            parent,
            rest: Transform {
                translation,
                ..Default::default()
            },
            ..Default::default()
        };
        let source = RigSource {
            nodes: vec![
                node(Some(2), [0.3, 0.0, -0.4]),
                node(None, [0.1, 0.2, 0.3]),
                node(Some(3), [0.0, 0.0, -UPPER]),
                node(Some(1), [0.0, 0.0, 1.0]),
            ],
            ..Default::default()
        };
        let rig = Arc::new(Rig::new(source).unwrap());
        let mut pose = rig.rest();
        pose.turn(&rig, 1, [0.3, 1.0, 0.2], 0.8);
        (rig, pose)
    }

    fn places(rig: &Arc<Rig>, pose: &Pose) -> [Vec3; 3] {
        let solved = rig.solve(pose);
        [3, 2, 0].map(|n| Vec3::from_slice(&solved.node(n).unwrap()[12..15]))
    }

    fn directions() -> impl Iterator<Item = Vec3> {
        (0..200).map(|i| {
            let (turn, z) = (i as f32 * 2.4, 1.0 - (i as f32 + 0.5) / 100.0);
            Vec3::new(turn.cos(), turn.sin(), 0.0) * (1.0 - z * z).sqrt() + Vec3::Z * z
        })
    }

    #[test]
    fn the_end_lands_on_every_target_in_range_and_no_bone_stretches() {
        let (rig, start) = limb();
        let shoulder = places(&rig, &start)[0];
        for (i, way) in directions().enumerate() {
            let share = (i % 11) as f32 / 10.0;
            let distance = (UPPER - LOWER) + share * 2.0 * LOWER;
            let target = shoulder + way * distance;
            let bend = Vec3::new(0.2, -1.0, 0.4);
            let mut pose = start.clone();
            pose.reach(&rig, 0, target.to_array(), bend.to_array());
            let [s, e, w] = places(&rig, &pose);
            assert!(w.distance(target) < 1.0e-3, "{w} misses {target}");
            assert!((s.distance(e) - UPPER).abs() < 1.0e-4);
            assert!((e.distance(w) - LOWER).abs() < 1.0e-4);
            assert!((e - s).reject_from(way).dot(bend) > -1.0e-3, "wrong way");
        }
    }

    #[test]
    fn joints_with_twist_bones_between_them_still_reach() {
        let node = |parent, x: f32| Node {
            parent,
            rest: Transform {
                translation: [x, 0.0, 0.0],
                ..Default::default()
            },
            ..Default::default()
        };
        let source = RigSource {
            nodes: vec![
                node(None, 0.0),
                node(Some(0), UPPER / 2.0),
                node(Some(1), UPPER / 2.0),
                node(Some(2), LOWER / 2.0),
                node(Some(3), LOWER / 2.0),
            ],
            ..Default::default()
        };
        let rig = Arc::new(Rig::new(source).unwrap());
        let mut pose = rig.rest();
        let target = Vec3::new(0.5, 0.6, 0.2);
        assert!(pose.reach_through(&rig, [0, 2, 4], target.to_array(), [0.0, 0.0, 1.0]));
        let solved = rig.solve(&pose);
        let [elbow, tip] = [2, 4].map(|n| Vec3::from_slice(&solved.node(n).unwrap()[12..15]));
        assert!(tip.distance(target) < 1.0e-5);
        assert!((elbow.length() - UPPER).abs() < 1.0e-5);
        assert!((elbow.distance(tip) - LOWER).abs() < 1.0e-5);
        let before = pose.clone();
        assert!(!pose.reach_through(&rig, [2, 0, 4], target.to_array(), [0.0, 0.0, 1.0]));
        assert_eq!(pose.nodes, before.nodes);
    }

    #[test]
    fn a_target_out_of_range_is_pointed_at_and_reported() {
        let (rig, start) = limb();
        let shoulder = places(&rig, &start)[0];
        for (distance, held) in [(3.0, UPPER + LOWER), (0.05, UPPER - LOWER), (0.9, 0.9)] {
            for way in directions() {
                let mut pose = start.clone();
                let target = shoulder + way * distance;
                let reached = pose.reach(&rig, 0, target.to_array(), [0.0, 0.0, 1.0]);
                let end = places(&rig, &pose)[2];
                assert_eq!(reached, distance == held);
                assert!(end.distance(shoulder + way * held) < 2.0e-3, "{end}");
            }
        }
    }

    #[test]
    fn a_reach_that_cannot_be_solved_leaves_the_pose_alone() {
        let (rig, start) = limb();
        let shoulder = places(&rig, &start)[0].to_array();
        let mut pose = start.clone();
        assert!(!pose.reach(&rig, 1, [0.0; 3], [1.0, 0.0, 0.0]));
        assert!(!pose.reach(&rig, 3, [0.0; 3], [1.0, 0.0, 0.0]));
        assert!(!pose.reach(&rig, 99, [0.0; 3], [1.0, 0.0, 0.0]));
        assert!(!pose.reach(&rig, 0, [f32::NAN; 3], [1.0, 0.0, 0.0]));
        assert!(!pose.reach(&rig, 0, shoulder, [1.0, 0.0, 0.0]));
        assert_eq!(pose, start);
    }

    fn two_arms(root: [f32; 3], chest: [f32; 3], right: [f32; 3]) -> Arc<Rig> {
        let node = |parent, translation, scale| Node {
            parent,
            rest: Transform {
                translation,
                scale,
                ..Default::default()
            },
            ..Default::default()
        };
        let whole = [1.0; 3];
        let side = right[0].signum();
        let source = RigSource {
            root: (glam::Mat4::from_rotation_x(1.1) * glam::Mat4::from_scale(root.into()))
                .to_cols_array(),
            nodes: vec![
                node(None, [0.0, 0.0, 1.2], chest),
                node(Some(0), [0.2, 0.0, 0.2], whole),
                node(Some(1), [UPPER, 0.0, 0.0], whole),
                node(Some(2), [LOWER, 0.0, 0.0], whole),
                node(Some(0), [-0.2, 0.0, 0.2], right),
                node(Some(4), [-UPPER * side, 0.0, 0.0], whole),
                node(Some(5), [-LOWER * side, 0.0, 0.0], whole),
            ],
            ..Default::default()
        };
        Arc::new(Rig::new(source).unwrap())
    }

    #[test]
    fn both_hands_reach_under_scaled_stretched_and_mirrored_parents() {
        let plain = [1.0; 3];
        let mirrored = [-1.0, 1.0, 1.0];
        for (root, chest, right) in [
            (plain, plain, plain),
            ([0.01; 3], plain, plain),
            (plain, [2.5; 3], plain),
            ([3.0; 3], [0.5; 3], mirrored),
            (mirrored, plain, plain),
            (plain, [1.3, 1.0, 0.7], plain),
        ] {
            let rig = two_arms(root, chest, right);
            let mut start = rig.rest();
            start.turn(&rig, 0, [0.2, 0.4, 1.0], 0.5);
            let chest = rig.worlds(&start)[0];
            for (shoulder, hand) in [(1, 3), (4, 6)] {
                for way in directions() {
                    let from = Vec3::from(start.nodes[shoulder].translation);
                    let target = chest.transform_point3(from + way * 0.8);
                    let bend = chest.transform_vector3(Vec3::new(0.1, 1.0, -0.3));
                    let mut pose = start.clone();
                    let reached = pose.reach(&rig, hand, target.to_array(), bend.to_array());
                    let missed = Vec3::from(pose.place(&rig, hand)).distance(target);
                    let size = chest.transform_vector3(way).length();
                    assert!(reached && missed < size * 1.0e-3, "{root:?} {missed}");
                }
            }
        }
    }

    #[test]
    fn an_oriented_node_faces_the_scene_under_a_scaled_root() {
        for size in [0.01, 1.0, 40.0] {
            let rig = two_arms([size; 3], [0.5; 3], [1.0; 3]);
            let mut pose = rig.rest();
            let wanted = Quat::from_axis_angle(Vec3::Y, 0.4);
            pose.orient(&rig, 3, wanted.to_array());
            let (_, turned, _) = rig.worlds(&pose)[3].to_scale_rotation_translation();
            assert!(turned.angle_between(wanted) < 1.0e-3);
        }
    }

    #[test]
    fn a_node_turns_about_a_scene_axis_under_a_scaled_or_mirrored_parent() {
        for root in [[0.01; 3], [3.0; 3], [-1.0, 1.0, 1.0]] {
            let rig = two_arms(root, [-1.0, 1.0, 1.0], [1.0; 3]);
            let mut pose = rig.rest();
            let forearm =
                |pose: &Pose| Vec3::from(pose.place(&rig, 2)) - Vec3::from(pose.place(&rig, 1));
            let axis = Vec3::new(0.3, 0.5, 1.0).normalize();
            let wanted = Quat::from_axis_angle(axis, 0.7) * forearm(&pose);
            pose.turn(&rig, 1, axis.to_array(), 0.7);
            assert!(forearm(&pose).distance(wanted) < wanted.length() * 1.0e-4);
        }
    }

    #[test]
    fn a_bend_along_the_limb_still_solves() {
        let (rig, start) = limb();
        let shoulder = places(&rig, &start)[0];
        for bend in [Vec3::X, Vec3::ZERO] {
            let mut pose = start.clone();
            let target = shoulder + Vec3::X * 0.9;
            assert!(pose.reach(&rig, 0, target.to_array(), bend.to_array()));
            assert!(places(&rig, &pose)[2].distance(target) < 1.0e-3);
        }
    }

    #[test]
    fn an_oriented_node_faces_the_scene_whatever_its_parents_do() {
        let (rig, mut pose) = limb();
        pose.reach(&rig, 0, [0.5, 0.1, 0.9], [0.0, 1.0, 0.0]);
        let wanted = Quat::from_axis_angle(Vec3::Y, 0.4);
        pose.orient(&rig, 0, wanted.to_array());
        pose.orient(&rig, 0, [0.0; 4]);
        let world = glam::Mat4::from_cols_array(&rig.solve(&pose).node(0).unwrap());
        assert!(Quat::from_mat4(&world).angle_between(wanted) < 1.0e-3);
    }
}
