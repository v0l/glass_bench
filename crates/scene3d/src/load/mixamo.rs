use crate::rig::{Node, Transform, solving_order};
use glam::Mat4;
use std::collections::BTreeMap;

const SIDES: [(&str, &str); 2] = [("Left", "left"), ("Right", "right")];
const TIP: &str = "Tip";
const FINGERS: [(&str, &str); 5] = [
    ("Thumb", "Thumb"),
    ("Index", "Index"),
    ("Middle", "Middle"),
    ("Ring", "Ring"),
    ("Pinky", "Little"),
];
const THUMB_JOINTS: [&str; 4] = ["Metacarpal", "Proximal", "Distal", TIP];
const FINGER_JOINTS: [&str; 4] = ["Proximal", "Intermediate", "Distal", TIP];
const MIDDLE: [(&str, &str); 7] = [
    ("Hips", "hips"),
    ("Spine", "spine"),
    ("Spine1", "chest"),
    ("Spine2", "upperChest"),
    ("Neck", "neck"),
    ("Head", "head"),
    ("HeadTop_End", "headTip"),
];
const LIMBS: [(&str, &str); 9] = [
    ("Shoulder", "Shoulder"),
    ("Arm", "UpperArm"),
    ("ForeArm", "LowerArm"),
    ("Hand", "Hand"),
    ("UpLeg", "UpperLeg"),
    ("Leg", "LowerLeg"),
    ("Foot", "Foot"),
    ("ToeBase", "Toes"),
    ("Toe_End", "ToesTip"),
];
const ABOVE: [(&str, &str); 6] = [
    ("headTip", "head"),
    ("head", "neck"),
    ("neck", "upperChest"),
    ("upperChest", "chest"),
    ("chest", "spine"),
    ("spine", "hips"),
];
const ABOVE_IN_LIMB: [(&str, &str); 7] = [
    ("UpperArm", "Shoulder"),
    ("LowerArm", "UpperArm"),
    ("Hand", "LowerArm"),
    ("LowerLeg", "UpperLeg"),
    ("Foot", "LowerLeg"),
    ("Toes", "Foot"),
    ("ToesTip", "Toes"),
];

fn found<'a>(table: &[(&str, &'a str)], name: &str) -> Option<&'a str> {
    table.iter().find(|(n, _)| *n == name).map(|(_, to)| *to)
}

fn finger_joints(finger: &str) -> [&'static str; 4] {
    if finger == "Thumb" {
        THUMB_JOINTS
    } else {
        FINGER_JOINTS
    }
}

fn mixamo_bone(name: &str) -> Option<String> {
    let name = name.rsplit(':').next()?;
    let name = name.strip_prefix("mixamorig").map_or(name, |rest| {
        rest.trim_start_matches(|c: char| c == '_' || c.is_ascii_digit())
    });
    if let Some(bone) = found(&MIDDLE, name) {
        return Some(bone.into());
    }
    let (rest, side) = SIDES
        .iter()
        .find_map(|(from, to)| Some((name.strip_prefix(from)?, to)))?;
    if let Some(bone) = found(&LIMBS, rest) {
        return Some(format!("{side}{bone}"));
    }
    let rest = rest.strip_prefix("Hand")?;
    FINGERS.iter().find_map(|(from, finger)| {
        let joint: usize = rest.strip_prefix(from)?.parse().ok()?;
        let joint = finger_joints(finger).get(joint.checked_sub(1)?).copied()?;
        Some(format!("{side}{finger}{joint}"))
    })
}

fn above(bone: &str) -> Option<String> {
    if let Some(up) = found(&ABOVE, bone) {
        return Some(up.into());
    }
    let (part, side) = SIDES
        .iter()
        .find_map(|(_, side)| Some((bone.strip_prefix(side)?, side)))?;
    match part {
        "Shoulder" => return Some("upperChest".into()),
        "UpperLeg" => return Some("hips".into()),
        _ => {}
    }
    if let Some(up) = found(&ABOVE_IN_LIMB, part) {
        return Some(format!("{side}{up}"));
    }
    FINGERS.iter().find_map(|(_, finger)| {
        let joint = part.strip_prefix(finger)?;
        let joints = finger_joints(finger);
        let at = joints.iter().position(|j| *j == joint)?;
        Some(match at {
            0 => format!("{side}Hand"),
            at => format!("{side}{finger}{}", joints[at - 1]),
        })
    })
}

fn named(nodes: &[Node]) -> BTreeMap<String, usize> {
    let mut all = BTreeMap::new();
    for (i, node) in nodes.iter().enumerate() {
        if let Some(bone) = mixamo_bone(&node.name) {
            all.entry(bone).or_insert(i);
        }
    }
    all
}

pub(super) fn bones_by_name(nodes: &[Node]) -> BTreeMap<String, usize> {
    let mut bones = named(nodes);
    bones.retain(|name, _| !name.ends_with(TIP));
    bones
}

pub(super) fn nest(nodes: &mut [Node]) -> usize {
    let bones = named(nodes);
    let Ok(order) = solving_order(nodes, &[]) else {
        return 0;
    };
    let mut worlds = vec![Mat4::IDENTITY; nodes.len()];
    for i in order {
        let parent = nodes[i].parent.map_or(Mat4::IDENTITY, |p| worlds[p]);
        worlds[i] = parent * nodes[i].rest.matrix();
    }
    let outer: Vec<Option<usize>> = nodes.iter().map(|n| n.parent).collect();
    let mut nested = 0;
    for (bone, &node) in &bones {
        let up = std::iter::successors(above(bone), |up| above(up))
            .find_map(|up| bones.get(&up).copied());
        let Some(up) = up.filter(|up| outer[*up] == outer[node]) else {
            continue;
        };
        let local = worlds[up].inverse() * worlds[node];
        if !local.is_finite() {
            continue;
        }
        let (scale, rotation, translation) = local.to_scale_rotation_translation();
        nodes[node].parent = Some(up);
        nodes[node].rest = Transform {
            translation: translation.to_array(),
            rotation: rotation.to_array(),
            scale: scale.to_array(),
        };
        nested += 1;
    }
    nested
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rig, RigSource, V3};
    use glam::Vec3;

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

    #[test]
    fn mixamo_names_are_read_with_any_prefix() {
        let cases = [
            ("mixamorig:Hips", "hips"),
            ("mixamorig1:Spine2", "upperChest"),
            ("mixamorig_LeftForeArm", "leftLowerArm"),
            ("RightUpLeg", "rightUpperLeg"),
            ("Armature:LeftHandPinky1", "leftLittleProximal"),
            ("mixamorig:RightHandThumb1", "rightThumbMetacarpal"),
            ("mixamorig:LeftToeBase", "leftToes"),
        ];
        for (name, bone) in cases {
            assert_eq!(mixamo_bone(name).as_deref(), Some(bone), "{name}");
        }
        for other in [
            "",
            "Armature",
            "LeftHandIndex0",
            "LeftHandIndex5",
            "LeftWing",
        ] {
            assert_eq!(mixamo_bone(other), None, "{other}");
        }
    }

    #[test]
    fn every_bone_hangs_from_the_hips() {
        let names = MIDDLE.iter().map(|(n, _)| n.to_string());
        let limbs = LIMBS.iter().map(|(n, _)| n.to_string());
        let fingers = FINGERS
            .iter()
            .flat_map(|(f, _)| (1..=4).map(move |i| format!("Hand{f}{i}")));
        let sided = limbs.chain(fingers).flat_map(|n| {
            SIDES
                .iter()
                .map(|(s, _)| format!("{s}{n}"))
                .collect::<Vec<_>>()
        });
        for name in names.chain(sided) {
            let bone = mixamo_bone(&name).unwrap();
            let top = std::iter::successors(Some(bone), |b| above(b)).last();
            assert_eq!(top.as_deref(), Some("hips"), "{name}");
        }
    }

    #[test]
    fn a_flat_skeleton_is_nested_where_it_stands_and_a_nested_one_is_left_alone() {
        let mut nodes = vec![
            at("mixamorig:LeftForeArm", Some(4), [0.5, 0.0, 1.4]),
            at("mixamorig:LeftArm", Some(4), [0.2, 0.0, 1.4]),
            at("mixamorig:Hips", Some(4), [0.0, 0.0, 1.0]),
            at("mixamorig:LeftHandIndex4", Some(4), [0.9, 0.0, 1.4]),
            at("Char", None, [0.0, 0.0, 0.5]),
        ];
        nodes[1].rest.rotation = [0.6, 0.0, 0.0, 0.8];
        let places = |nodes: &[Node]| {
            let source = RigSource {
                nodes: nodes.to_vec(),
                ..Default::default()
            };
            let rig = Rig::new(source).unwrap();
            (0..nodes.len())
                .map(|i| rig.rest().place(&rig, i))
                .collect::<Vec<_>>()
        };
        let before = places(&nodes);
        assert_eq!(nest(&mut nodes), 3);
        let parents: Vec<_> = nodes.iter().map(|n| n.parent).collect();
        assert_eq!(parents, [Some(1), Some(2), Some(4), Some(0), None]);
        for (a, b) in before.iter().zip(places(&nodes)) {
            assert!(Vec3::from(*a).distance(b.into()) < 1.0e-5, "{a:?} {b:?}");
        }
        assert_eq!(nest(&mut nodes), 0);
    }
}
