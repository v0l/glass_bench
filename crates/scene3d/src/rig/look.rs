use super::{Pose, Rig, V3, apart};
use glam::{Mat3, Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookAt {
    pub rest_forward: V3,
    pub rest_up: V3,
    pub most_yaw: f32,
    pub most_up: f32,
    pub most_down: f32,
}

fn held(angle: f32, least: f32, most: f32) -> f32 {
    angle.max(-least.max(0.0)).min(most.max(0.0))
}

impl Pose {
    pub fn look_at(&mut self, rig: &Rig, node: usize, target: V3, look: &LookAt) -> bool {
        let rest = rig.rest();
        let Some((frame, rest_frame)) = self.frame(rig, node).zip(rest.frame(rig, node)) else {
            return false;
        };
        let at_rest = |v: V3| rest_frame.inverse().transform_vector3(Vec3::from(v));
        let Some(forward) = at_rest(look.rest_forward).try_normalize() else {
            return false;
        };
        let up = at_rest(look.rest_up).reject_from_normalized(forward);
        let Some(up) = up.try_normalize() else {
            return false;
        };
        let here = Vec3::from(self.nodes[node].translation);
        let target = Vec3::from(target);
        if !apart(frame.transform_point3(here), target) {
            return false;
        }
        let there = frame.inverse().transform_point3(target);
        let Some(toward) = (there - here).try_normalize() else {
            return false;
        };
        let side = up.cross(forward);
        let yaw = toward.dot(side).atan2(toward.dot(forward));
        let level = toward.dot(side).hypot(toward.dot(forward));
        let pitch = toward.dot(up).atan2(level);
        let turned = held(yaw, look.most_yaw, look.most_yaw);
        let raised = held(pitch, look.most_down, look.most_up);
        let basis = Mat3::from_cols(side, up, forward);
        let facing = Quat::from_rotation_y(turned) * Quat::from_rotation_x(-raised);
        let by = Quat::from_mat3(&(basis * Mat3::from_quat(facing) * basis.transpose()));
        self.nodes[node].rotation = rest.nodes[node].rotation;
        self.turn_local(node, by);
        turned == yaw && raised == pitch
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Channel, ChannelTarget, Clip, Interpolation, Mixer, Node, Playback};
    use crate::{RigSource, Transform};
    use glam::Mat4;
    use std::sync::Arc;

    const HEAD: usize = 1;
    const NOSE: usize = 2;
    const CROWN: usize = 3;
    const LOOK: LookAt = LookAt {
        rest_forward: [0.0, -1.0, 0.0],
        rest_up: [0.0, 0.0, 1.0],
        most_yaw: 1.2,
        most_up: 0.8,
        most_down: 0.6,
    };

    fn person(root: V3, chest: V3) -> Arc<Rig> {
        let odd = Quat::from_axis_angle(Vec3::new(1.0, 2.0, 3.0).normalize(), 0.9);
        let node = |parent, translation: Vec3, rotation: Quat, scale| Node {
            parent,
            rest: Transform {
                translation: translation.to_array(),
                rotation: rotation.to_array(),
                scale,
            },
            ..Default::default()
        };
        let root = Mat4::from_scale(root.into());
        let to_chest = (root * Mat4::from_scale(chest.into())).inverse();
        let inward = |v: Vec3| odd.inverse() * to_chest.transform_vector3(v);
        let source = RigSource {
            root: root.to_cols_array(),
            nodes: vec![
                node(None, Vec3::Z, Quat::IDENTITY, chest),
                node(Some(0), Vec3::Z * 0.4, odd, [1.0; 3]),
                node(Some(1), inward(Vec3::NEG_Y), Quat::IDENTITY, [1.0; 3]),
                node(Some(1), inward(Vec3::Z), Quat::IDENTITY, [1.0; 3]),
            ],
            ..Default::default()
        };
        Arc::new(Rig::new(source).unwrap())
    }

    fn facing(rig: &Rig, pose: &Pose) -> Vec3 {
        pose.between(rig, HEAD, NOSE).normalize()
    }

    fn way(yaw: f32, pitch: f32) -> Vec3 {
        Quat::from_rotation_z(yaw) * Quat::from_rotation_x(-pitch) * Vec3::NEG_Y
    }

    fn target(rig: &Rig, pose: &Pose, way: Vec3) -> V3 {
        let chest = rig.worlds(pose)[0];
        let toward = chest.transform_vector3(way).normalize();
        (Vec3::from(pose.place(rig, HEAD)) + toward * 3.0).to_array()
    }

    fn nodding() -> Mixer {
        let turns = [Quat::from_rotation_x(0.4), Quat::from_rotation_y(-0.7)];
        let channel = Channel::new(
            ChannelTarget::Rotation(HEAD),
            Interpolation::Linear,
            vec![0.0, 1.0],
            turns.iter().flat_map(|q| q.to_array()).collect(),
        );
        let clip = Clip::new("nod", vec![channel.unwrap()]);
        let mut mixer = Mixer::default();
        mixer.play(Arc::new(clip), Playback::default());
        mixer.advance(0.4);
        mixer
    }

    #[test]
    fn a_head_faces_what_it_looks_at_after_a_clip_and_under_scaled_parents() {
        for (root, chest) in [
            ([1.0; 3], [1.0; 3]),
            ([0.01; 3], [3.0; 3]),
            ([-1.0, 1.0, 1.0], [1.0; 3]),
            ([1.0; 3], [-2.0, 2.0, 2.0]),
        ] {
            let rig = person(root, chest);
            let mut start = rig.rest();
            nodding().apply(&mut start);
            start.turn(&rig, 0, [0.1, 0.3, 1.0], 0.8);
            for (yaw, pitch) in [(0.0, 0.0), (1.1, 0.5), (-1.1, -0.5), (0.3, 0.7)] {
                let mut pose = start.clone();
                let at = target(&rig, &start, way(yaw, pitch));
                assert!(pose.look_at(&rig, HEAD, at, &LOOK));
                let wanted = (Vec3::from(at) - Vec3::from(pose.place(&rig, HEAD))).normalize();
                assert!(facing(&rig, &pose).distance(wanted) < 1.0e-3);
            }
        }
    }

    #[test]
    fn a_level_look_keeps_the_crown_up() {
        let rig = person([1.0; 3], [1.0; 3]);
        let mut pose = rig.rest();
        nodding().apply(&mut pose);
        let at = target(&rig, &pose, way(0.9, 0.0));
        assert!(pose.look_at(&rig, HEAD, at, &LOOK));
        let crown = pose.between(&rig, HEAD, CROWN).normalize();
        assert!(crown.distance(Vec3::Z) < 1.0e-3, "{crown}");
    }

    #[test]
    fn a_look_stops_at_its_limits_and_says_so() {
        let rig = person([1.0; 3], [1.0; 3]);
        for (asked, held) in [
            ((2.5, 0.0), (1.2, 0.0)),
            ((-2.5, 0.2), (-1.2, 0.2)),
            ((0.0, 1.4), (0.0, 0.8)),
            ((0.0, -1.4), (0.0, -0.6)),
        ] {
            let mut pose = rig.rest();
            let at = target(&rig, &pose, way(asked.0, asked.1));
            assert!(!pose.look_at(&rig, HEAD, at, &LOOK));
            let (now, wanted) = (facing(&rig, &pose), way(held.0, held.1));
            assert!(now.distance(wanted) < 1.0e-3, "{asked:?} {now} {wanted}");
        }
    }

    #[test]
    fn a_look_that_cannot_be_solved_leaves_the_pose_alone() {
        let rig = person([1.0; 3], [1.0; 3]);
        let start = rig.rest();
        let mut pose = start.clone();
        let flat = LookAt {
            rest_up: LOOK.rest_forward,
            ..LOOK
        };
        let on_joint = pose.place(&rig, HEAD);
        assert!(!pose.look_at(&rig, HEAD, on_joint, &LOOK));
        assert!(!pose.look_at(&rig, HEAD, [f32::NAN; 3], &LOOK));
        assert!(!pose.look_at(&rig, HEAD, [1.0; 3], &flat));
        assert!(!pose.look_at(&rig, 99, [1.0; 3], &LOOK));
        assert_eq!(pose, start);
        let broken = LookAt {
            most_yaw: f32::NAN,
            most_up: -1.0,
            ..LOOK
        };
        pose.look_at(&rig, HEAD, [1.0, -1.0, 9.0], &broken);
        assert!(facing(&rig, &pose).distance(Vec3::NEG_Y) < 1.0e-3);
    }

    #[test]
    fn a_weight_moves_a_pose_part_of_the_way() {
        let rig = person([1.0; 3], [1.0; 3]);
        let mut start = rig.rest();
        nodding().apply(&mut start);
        let at = target(&rig, &start, way(1.0, 0.0));
        let mut whole = start.clone();
        whole.look_at(&rig, HEAD, at, &LOOK);
        let apart = |a: &Pose, b: &Pose| {
            let turn = |p: &Pose| Quat::from_array(p.nodes[HEAD].rotation);
            turn(a).angle_between(turn(b))
        };
        for weight in [0.0, 0.25, 0.5, 1.0, 7.0, -1.0, f32::NAN] {
            let mut pose = start.clone();
            assert!(pose.weighted(weight, |p| p.look_at(&rig, HEAD, at, &LOOK)));
            let share = if weight.is_nan() { 0.0 } else { weight };
            let wanted = apart(&start, &whole) * share.clamp(0.0, 1.0);
            assert!((apart(&start, &pose) - wanted).abs() < 2.0e-3, "{weight}");
            assert_eq!(pose.nodes[0], start.nodes[0]);
        }
    }
}
