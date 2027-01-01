use super::scenes::{Finish, V3, capsule};
use glasswork_3d::{
    Channel, ChannelTarget, Clip, IDENTITY, Interpolation, Joint, LookAt, Mixer, Node, Playback,
    Pose, Posed, Rig, RigSource, Skin, Surface, Transform, add, norm, scale, sub,
};
use std::f32::consts::TAU;
use std::sync::Arc;

pub const BALL_RADIUS: f32 = 0.08;
const WRIST_TO_BALL: f32 = 0.25;
const SWAY_SECONDS: f32 = 4.0;
const SHARED: f32 = 0.15;
const SHELL: V3 = [0.82, 0.84, 0.88];
const JOINTS: V3 = [0.14, 0.15, 0.19];
const GAZE: LookAt = LookAt {
    rest_forward: [0.0, -1.0, 0.0],
    rest_up: [0.0, 0.0, 1.0],
    most_yaw: 1.2,
    most_up: 0.6,
    most_down: 0.9,
};

#[derive(Clone, Copy)]
pub struct Arm {
    pub side: f32,
    pub shoulder: usize,
    pub hand: usize,
    pub tip: usize,
}

#[derive(Clone, Copy)]
pub struct Leg {
    pub foot: usize,
    pub stands: V3,
}

pub struct Reacher {
    pub rig: Arc<Rig>,
    pub head: usize,
    pub arms: [Arm; 2],
    pub legs: [Leg; 2],
    sway: Arc<Clip>,
}

pub fn ball_at(time: f32) -> V3 {
    [
        0.6 * (time * 0.8).sin(),
        -0.44 + 0.08 * (time * 1.7).cos(),
        1.4 + 0.3 * (time * 1.3).sin(),
    ]
}

#[derive(Default)]
struct Body {
    source: RigSource,
    places: Vec<V3>,
    surfaces: Vec<Surface<Finish>>,
}

impl Body {
    fn bone(&mut self, parent: Option<usize>, translation: V3) -> usize {
        let node = self.places.len();
        let place = parent.map_or(translation, |p| add(self.places[p], translation));
        let mut inverse_bind = IDENTITY;
        inverse_bind[12..15].copy_from_slice(&scale(place, -1.0));
        self.places.push(place);
        self.source.joints.push(Joint { node, inverse_bind });
        self.source.nodes.push(Node {
            parent,
            rest: Transform {
                translation,
                ..Default::default()
            },
            ..Default::default()
        });
        node
    }

    fn flesh(
        &mut self,
        bone: usize,
        from: V3,
        to: V3,
        radius: f32,
        (colour, finish): (V3, Finish),
    ) {
        let at = self.places[bone];
        let shape = capsule([add(at, from), add(at, to)], radius, colour, finish);
        let count = shape.positions.len();
        self.source.skins.push(Skin {
            positions: shape.positions.clone(),
            normals: shape.normals.clone(),
            uvs: shape.uvs.clone(),
            indices: (0..count as u32).collect(),
            influences: vec![vec![(bone, 1.0)]; count],
            ..Default::default()
        });
        self.surfaces.push(shape);
    }
}

fn sway(hips: usize, chest: usize) -> Clip {
    let times: Vec<f32> = (0..=16).map(|i| i as f32 / 16.0 * SWAY_SECONDS).collect();
    let phase = |t: &f32| t / SWAY_SECONDS * TAU;
    let channel = |target, values| {
        Channel::new(target, Interpolation::Linear, times.clone(), values)
            .expect("the sway has a value for every key")
    };
    let moved = |t: &f32| {
        let (s, c) = phase(t).sin_cos();
        [0.05 * s, 0.0, 0.88 + 0.03 * c]
    };
    let leaned = |t: &f32| {
        let (s, c) = (phase(t).sin() * 0.04).sin_cos();
        [0.0, s, 0.0, c]
    };
    Clip::new(
        "Sway",
        vec![
            channel(
                ChannelTarget::Translation(hips),
                times.iter().flat_map(moved).collect(),
            ),
            channel(
                ChannelTarget::Rotation(chest),
                times.iter().flat_map(leaned).collect(),
            ),
        ],
    )
}

impl Reacher {
    pub fn new() -> (Reacher, Vec<Surface<Finish>>) {
        let shell = (SHELL, Finish::solid(0.3, 0.0, 1.0));
        let joint = (JOINTS, Finish::solid(0.45, 0.6, 0.0));
        let light = ([0.3, 0.9, 1.0], Finish::Glow([70, 220, 255]));
        let mut body = Body::default();
        let hips = body.bone(None, [0.0, 0.0, 0.95]);
        body.flesh(hips, [-0.08, 0.0, 0.0], [0.08, 0.0, 0.0], 0.11, joint);
        let chest = body.bone(Some(hips), [0.0, 0.0, 0.3]);
        body.flesh(chest, [0.0, 0.0, -0.14], [0.0, 0.0, 0.1], 0.17, shell);
        let head = body.bone(Some(chest), [0.0, 0.0, 0.3]);
        body.flesh(head, [0.0, 0.0, -0.06], [0.0, 0.0, 0.04], 0.05, joint);
        body.flesh(head, [0.0, 0.0, 0.14], [0.0, 0.0, 0.19], 0.13, shell);
        for x in [-0.05, 0.05] {
            body.flesh(head, [x, -0.115, 0.16], [x, -0.115, 0.19], 0.022, light);
        }
        let arms = [1.0, -1.0].map(|side| {
            let shoulder = body.bone(Some(chest), [0.24 * side, 0.0, 0.13]);
            body.flesh(shoulder, [0.0; 3], [0.0, 0.0, -0.3], 0.05, shell);
            let elbow = body.bone(Some(shoulder), [0.0, 0.0, -0.3]);
            body.flesh(elbow, [0.0; 3], [0.0; 3], 0.056, joint);
            body.flesh(elbow, [0.0, 0.0, -0.04], [0.0, 0.0, -0.25], 0.043, shell);
            let hand = body.bone(Some(elbow), [0.0, 0.0, -0.28]);
            body.flesh(hand, [0.0, 0.0, -0.02], [0.0, 0.0, -0.12], 0.04, joint);
            let tip = body.bone(Some(hand), [0.0, 0.0, -0.16]);
            Arm {
                side,
                shoulder,
                hand,
                tip,
            }
        });
        let legs = [1.0, -1.0].map(|side| {
            let thigh = body.bone(Some(hips), [0.11 * side, 0.0, -0.03]);
            body.flesh(thigh, [0.0; 3], [0.0, 0.0, -0.42], 0.07, shell);
            let knee = body.bone(Some(thigh), [0.0, 0.0, -0.42]);
            body.flesh(knee, [0.0; 3], [0.0; 3], 0.074, joint);
            body.flesh(knee, [0.0, 0.0, -0.05], [0.0, 0.0, -0.38], 0.055, shell);
            let foot = body.bone(Some(knee), [0.0, 0.0, -0.42]);
            body.flesh(foot, [0.0, 0.03, -0.03], [0.0, -0.14, -0.03], 0.05, joint);
            Leg {
                foot,
                stands: [0.14 * side, 0.0, 0.08],
            }
        });
        let reacher = Reacher {
            rig: Arc::new(Rig::new(body.source).expect("the body is a valid rig")),
            head,
            arms,
            legs,
            sway: Arc::new(sway(hips, chest)),
        };
        (reacher, body.surfaces)
    }

    pub fn pose(&self, time: f32) -> Pose {
        let rig = &self.rig;
        let mut pose = rig.rest();
        let mut mixer = Mixer::default();
        mixer.play(self.sway.clone(), Playback::default());
        mixer.advance(time);
        mixer.apply(&mut pose);
        for leg in &self.legs {
            pose.reach(rig, leg.foot, leg.stands, [0.0, -1.0, 0.0]);
            pose.orient(rig, leg.foot, [0.0, 0.0, 0.0, 1.0]);
        }
        let ball = ball_at(time);
        for arm in &self.arms {
            let near = ((ball[0] * arm.side / SHARED + 1.0) * 0.5).clamp(0.0, 1.0);
            let away = norm(sub(pose.place(rig, arm.shoulder), ball));
            let wrist = add(ball, scale(away, WRIST_TO_BALL));
            pose.weighted(near * near * (3.0 - 2.0 * near), |pose| {
                pose.reach(rig, arm.hand, wrist, [arm.side, 0.3, -1.0]);
                pose.aim_at(rig, arm.hand, arm.tip, ball);
            });
        }
        pose.look_at(rig, self.head, ball, &GAZE);
        pose
    }

    pub fn posed(&self, time: f32) -> Posed {
        self.rig.solve(&self.pose(time))
    }
}
