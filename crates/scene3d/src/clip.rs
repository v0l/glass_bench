use super::V3;
use super::rig::{Pose, Rig};
use glam::{Quat, Vec3};
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Interpolation {
    Step,
    Linear,
    Cubic,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ChannelTarget {
    Translation(usize),
    Rotation(usize),
    Scale(usize),
    Morphs(Range<usize>),
}

impl ChannelTarget {
    fn width(&self) -> usize {
        match self {
            ChannelTarget::Translation(_) | ChannelTarget::Scale(_) => 3,
            ChannelTarget::Rotation(_) => 4,
            ChannelTarget::Morphs(slots) => slots.len(),
        }
    }

    fn node(&self) -> Option<usize> {
        match self {
            ChannelTarget::Translation(i)
            | ChannelTarget::Rotation(i)
            | ChannelTarget::Scale(i) => Some(*i),
            ChannelTarget::Morphs(_) => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Channel {
    target: ChannelTarget,
    interpolation: Interpolation,
    times: Vec<f32>,
    values: Vec<f32>,
}

impl Channel {
    pub fn new(
        target: ChannelTarget,
        interpolation: Interpolation,
        times: Vec<f32>,
        values: Vec<f32>,
    ) -> Result<Channel, &'static str> {
        let per_key = match interpolation {
            Interpolation::Cubic => 3,
            _ => 1,
        };
        if times.is_empty() || !times.is_sorted() || times.iter().any(|t| !t.is_finite()) {
            return Err("a channel needs finite key times in order");
        }
        if values.len() != times.len() * target.width() * per_key {
            return Err("a channel needs one value for every key");
        }
        Ok(Channel {
            target,
            interpolation,
            times,
            values,
        })
    }

    fn sample(&self, time: f32, out: &mut Vec<f32>) {
        let width = self.target.width();
        let last = self.times.len() - 1;
        let next = self.times.partition_point(|t| *t <= time);
        let from = next.saturating_sub(1);
        let to = next.min(last);
        let span = self.times[to] - self.times[from];
        let t = if span > 0.0 {
            ((time - self.times[from]) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        out.clear();
        match self.interpolation {
            Interpolation::Step => {
                out.extend_from_slice(&self.values[from * width..][..width]);
            }
            Interpolation::Linear => {
                let (a, b) = (
                    &self.values[from * width..][..width],
                    &self.values[to * width..][..width],
                );
                if matches!(self.target, ChannelTarget::Rotation(_)) {
                    let turned = Quat::from_slice(a).slerp(Quat::from_slice(b), t);
                    out.extend(turned.to_array());
                } else {
                    out.extend(a.iter().zip(b).map(|(a, b)| a + (b - a) * t));
                }
            }
            Interpolation::Cubic => {
                let at =
                    |key: usize, slot: usize, k: usize| self.values[(key * 3 + slot) * width + k];
                let (t2, t3) = (t * t, t * t * t);
                out.extend((0..width).map(|k| {
                    (2.0 * t3 - 3.0 * t2 + 1.0) * at(from, 1, k)
                        + span * (t3 - 2.0 * t2 + t) * at(from, 2, k)
                        + (3.0 * t2 - 2.0 * t3) * at(to, 1, k)
                        + span * (t3 - t2) * at(to, 0, k)
                }));
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub name: String,
    channels: Vec<Channel>,
    duration: f32,
}

impl Clip {
    pub fn new(name: impl Into<String>, channels: Vec<Channel>) -> Clip {
        let duration = channels
            .iter()
            .filter_map(|c| c.times.last())
            .fold(0.0, |a: f32, t| a.max(*t));
        Clip {
            name: name.into(),
            channels,
            duration,
        }
    }

    pub fn duration(&self) -> f32 {
        self.duration
    }

    pub fn channels(&self) -> usize {
        self.channels.len()
    }

    pub fn apply(&self, pose: &mut Pose, time: f32, weight: f32) {
        let mut blend = Blend::new(pose);
        blend.add(self, time, weight, None);
        blend.finish(pose);
    }
}

struct Mixed<T> {
    value: T,
    weight: f32,
}

impl<T: Copy> Mixed<T> {
    fn add(&mut self, value: T, weight: f32, mix: impl Fn(T, T, f32) -> T) {
        self.weight += weight;
        self.value = mix(self.value, value, weight / self.weight);
    }

    fn over(&self, base: T, mix: impl Fn(T, T, f32) -> T) -> T {
        if self.weight > 0.0 {
            mix(base, self.value, self.weight.min(1.0))
        } else {
            base
        }
    }
}

struct Blend {
    translations: Vec<Mixed<V3>>,
    rotations: Vec<Mixed<[f32; 4]>>,
    scales: Vec<Mixed<V3>>,
    morphs: Vec<Mixed<f32>>,
    scratch: Vec<f32>,
}

pub(super) fn straight(a: V3, b: V3, t: f32) -> V3 {
    Vec3::from(a).lerp(Vec3::from(b), t).to_array()
}

pub(super) fn around(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let unit = |q: [f32; 4]| Quat::from_vec4(glam::Vec4::from(q).normalize_or(glam::Vec4::W));
    unit(a).slerp(unit(b), t).normalize().to_array()
}

fn plain(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn still<T: Copy>(values: impl Iterator<Item = T>) -> Vec<Mixed<T>> {
    values.map(|value| Mixed { value, weight: 0.0 }).collect()
}

impl Blend {
    fn new(pose: &Pose) -> Blend {
        Blend {
            translations: still(pose.nodes.iter().map(|n| n.translation)),
            rotations: still(pose.nodes.iter().map(|n| n.rotation)),
            scales: still(pose.nodes.iter().map(|n| n.scale)),
            morphs: still(pose.morphs.iter().copied()),
            scratch: Vec::new(),
        }
    }

    fn add(&mut self, clip: &Clip, time: f32, weight: f32, mask: Option<&BoneMask>) {
        if weight.is_nan() || weight <= 0.0 {
            return;
        }
        for channel in &clip.channels {
            if mask.is_some_and(|m| !channel.target.node().is_some_and(|n| m.holds(n))) {
                continue;
            }
            channel.sample(time, &mut self.scratch);
            let v = &self.scratch;
            match &channel.target {
                ChannelTarget::Translation(i) => {
                    if let Some(m) = self.translations.get_mut(*i) {
                        m.add([v[0], v[1], v[2]], weight, straight);
                    }
                }
                ChannelTarget::Rotation(i) => {
                    if let Some(m) = self.rotations.get_mut(*i) {
                        m.add([v[0], v[1], v[2], v[3]], weight, around);
                    }
                }
                ChannelTarget::Scale(i) => {
                    if let Some(m) = self.scales.get_mut(*i) {
                        m.add([v[0], v[1], v[2]], weight, straight);
                    }
                }
                ChannelTarget::Morphs(slots) => {
                    for (slot, value) in slots.clone().zip(v) {
                        if let Some(m) = self.morphs.get_mut(slot) {
                            m.add(*value, weight, plain);
                        }
                    }
                }
            }
        }
    }

    fn finish(&self, pose: &mut Pose) {
        for (i, node) in pose.nodes.iter_mut().enumerate() {
            node.translation = self.translations[i].over(node.translation, straight);
            node.rotation = self.rotations[i].over(node.rotation, around);
            node.scale = self.scales[i].over(node.scale, straight);
        }
        for (mixed, value) in self.morphs.iter().zip(&mut pose.morphs) {
            *value = mixed.over(*value, plain);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Playback {
    pub looped: bool,
    pub speed: f32,
    pub fade: f32,
    pub weight: f32,
}

impl Default for Playback {
    fn default() -> Self {
        Playback {
            looped: true,
            speed: 1.0,
            fade: 0.0,
            weight: 1.0,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BoneMask(BTreeSet<usize>);

impl BoneMask {
    pub fn new(nodes: impl IntoIterator<Item = usize>) -> BoneMask {
        BoneMask(nodes.into_iter().collect())
    }

    pub fn under(rig: &Rig, roots: &[usize]) -> BoneMask {
        let nodes = rig.nodes();
        let inside = |i: &usize| {
            std::iter::successors(Some(*i), |n| nodes[*n].parent).any(|n| roots.contains(&n))
        };
        BoneMask::new((0..nodes.len()).filter(inside))
    }

    pub fn holds(&self, node: usize) -> bool {
        self.0.contains(&node)
    }
}

#[derive(Clone)]
struct Track {
    mask: Option<BoneMask>,
    clip: Arc<Clip>,
    playback: Playback,
    time: f32,
    level: f32,
    leaving: Option<f32>,
}

#[derive(Clone, Default)]
pub struct Mixer {
    tracks: Vec<Track>,
}

impl Mixer {
    pub fn play(&mut self, clip: Arc<Clip>, playback: Playback) {
        self.stop_where(playback.fade, |mask| mask.is_none());
        self.layer(clip, playback);
    }

    pub fn layer(&mut self, clip: Arc<Clip>, playback: Playback) {
        self.push(None, clip, playback);
    }

    pub fn layer_on(&mut self, mask: BoneMask, clip: Arc<Clip>, playback: Playback) {
        self.stop_on(&mask, playback.fade);
        self.push(Some(mask), clip, playback);
    }

    pub fn hold(&mut self, parts: impl IntoIterator<Item = (Arc<Clip>, f32, f32)>) {
        self.tracks.retain(|t| t.mask.is_some());
        for (clip, time, weight) in parts {
            self.tracks.push(Track {
                mask: None,
                clip,
                playback: Playback {
                    looped: false,
                    speed: 0.0,
                    fade: 0.0,
                    weight,
                },
                time,
                level: 1.0,
                leaving: None,
            });
        }
    }

    fn push(&mut self, mask: Option<BoneMask>, clip: Arc<Clip>, playback: Playback) {
        self.tracks.push(Track {
            mask,
            clip,
            playback,
            time: 0.0,
            level: if playback.fade > 0.0 { 0.0 } else { 1.0 },
            leaving: None,
        });
    }

    pub fn stop(&mut self, fade: f32) {
        self.stop_where(fade, |_| true);
    }

    pub fn stop_on(&mut self, mask: &BoneMask, fade: f32) {
        self.stop_where(fade, |m| m == Some(mask));
    }

    fn stop_where(&mut self, fade: f32, which: impl Fn(Option<&BoneMask>) -> bool) {
        if fade > 0.0 {
            for track in &mut self.tracks {
                if which(track.mask.as_ref()) {
                    track.leaving.get_or_insert(fade);
                }
            }
        } else {
            self.tracks.retain(|t| !which(t.mask.as_ref()));
        }
    }

    pub fn playing(&self) -> usize {
        self.tracks.len()
    }

    pub fn finished(&self) -> bool {
        self.tracks
            .iter()
            .filter(|t| t.mask.is_none())
            .all(|t| !t.playback.looped && t.time >= t.clip.duration)
    }

    pub fn advance(&mut self, seconds: f32) {
        for track in &mut self.tracks {
            let moved = track.time + seconds * track.playback.speed;
            let end = track.clip.duration;
            track.time = if track.playback.looped && end > 0.0 {
                moved.rem_euclid(end)
            } else {
                moved.clamp(0.0, end)
            };
            track.level = match track.leaving {
                Some(fade) => track.level - seconds / fade,
                None if track.playback.fade > 0.0 => track.level + seconds / track.playback.fade,
                None => 1.0,
            }
            .min(1.0);
        }
        self.tracks.retain(|t| t.leaving.is_none() || t.level > 0.0);
    }

    pub fn apply(&self, pose: &mut Pose) {
        let mut masks = vec![None];
        for track in &self.tracks {
            if !masks.contains(&track.mask.as_ref()) {
                masks.push(track.mask.as_ref());
            }
        }
        for mask in masks {
            let mut blend = Blend::new(pose);
            for track in self.tracks.iter().filter(|t| t.mask.as_ref() == mask) {
                let weight = track.level * track.playback.weight;
                blend.add(&track.clip, track.time, weight, mask);
            }
            blend.finish(pose);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::Transform;

    fn slide(to: f32) -> Arc<Clip> {
        let channel = Channel::new(
            ChannelTarget::Translation(0),
            Interpolation::Linear,
            vec![0.0, 2.0],
            vec![to, 0.0, 0.0, to, 0.0, 0.0],
        );
        Arc::new(Clip::new("slide", vec![channel.unwrap()]))
    }

    fn pose() -> Pose {
        Pose {
            nodes: vec![Transform::default()],
            morphs: vec![0.0; 2],
        }
    }

    fn sampled(interpolation: Interpolation, values: Vec<f32>, time: f32) -> f32 {
        let channel = Channel::new(
            ChannelTarget::Morphs(1..2),
            interpolation,
            vec![1.0, 3.0],
            values,
        )
        .unwrap();
        let mut pose = pose();
        Clip::new("", vec![channel]).apply(&mut pose, time, 1.0);
        assert_eq!(pose.morphs[0], 0.0);
        pose.morphs[1]
    }

    #[test]
    fn keys_hold_at_the_ends_and_follow_their_interpolation_between() {
        let line = || vec![2.0, 4.0];
        assert_eq!(sampled(Interpolation::Linear, line(), 0.0), 2.0);
        assert_eq!(sampled(Interpolation::Linear, line(), 2.0), 3.0);
        assert_eq!(sampled(Interpolation::Linear, line(), 9.0), 4.0);
        assert_eq!(sampled(Interpolation::Step, line(), 2.9), 2.0);
        assert_eq!(sampled(Interpolation::Step, line(), 3.0), 4.0);
        let curve = || vec![0.0, 2.0, 1.0, 1.0, 4.0, 0.0];
        assert_eq!(sampled(Interpolation::Cubic, curve(), 1.0), 2.0);
        assert_eq!(sampled(Interpolation::Cubic, curve(), 2.0), 3.0);
        assert_eq!(sampled(Interpolation::Cubic, curve(), 3.0), 4.0);
    }

    #[test]
    fn rotations_take_the_short_way_round() {
        let turn = |angle: f32| Quat::from_rotation_z(angle);
        let to = -turn(1.0);
        let channel = Channel::new(
            ChannelTarget::Rotation(0),
            Interpolation::Linear,
            vec![0.0, 1.0],
            [turn(0.0).to_array(), to.to_array()].concat(),
        );
        let mut pose = pose();
        Clip::new("", vec![channel.unwrap()]).apply(&mut pose, 0.5, 1.0);
        let made = Quat::from_array(pose.nodes[0].rotation);
        assert!(made.angle_between(turn(0.5)) < 1.0e-3);
    }

    #[test]
    fn a_cross_fade_goes_straight_from_one_clip_to_the_next() {
        let mut mixer = Mixer::default();
        mixer.play(slide(10.0), Playback::default());
        mixer.play(
            slide(20.0),
            Playback {
                fade: 1.0,
                ..Default::default()
            },
        );
        let mut seen = Vec::new();
        for _ in 0..4 {
            mixer.advance(0.25);
            let mut pose = pose();
            mixer.apply(&mut pose);
            seen.push(pose.nodes[0].translation[0]);
        }
        assert_eq!(seen, [12.5, 15.0, 17.5, 20.0]);
        assert_eq!(mixer.playing(), 1);
        mixer.stop(0.5);
        mixer.advance(0.25);
        let mut pose = pose();
        mixer.apply(&mut pose);
        assert_eq!(pose.nodes[0].translation[0], 10.0);
        mixer.advance(0.25);
        assert_eq!(mixer.playing(), 0);
    }

    #[test]
    fn a_clip_played_once_holds_its_end_and_says_it_finished() {
        let mut mixer = Mixer::default();
        let once = Playback {
            looped: false,
            ..Default::default()
        };
        mixer.play(slide(3.0), once);
        mixer.advance(1.0);
        assert!(!mixer.finished());
        mixer.advance(5.0);
        assert!(mixer.finished());
        let mut pose = pose();
        mixer.apply(&mut pose);
        assert_eq!(pose.nodes[0].translation[0], 3.0);
    }

    fn both(to: f32) -> Arc<Clip> {
        let channel = |node| {
            Channel::new(
                ChannelTarget::Translation(node),
                Interpolation::Step,
                vec![0.0],
                vec![to, 0.0, 0.0],
            )
            .unwrap()
        };
        Arc::new(Clip::new("both", vec![channel(0), channel(1)]))
    }

    fn two_bones(mixer: &Mixer) -> [f32; 2] {
        let mut pose = pose();
        pose.nodes.push(Transform::default());
        mixer.apply(&mut pose);
        [pose.nodes[0].translation[0], pose.nodes[1].translation[0]]
    }

    #[test]
    fn a_masked_layer_moves_only_its_bones_and_outlasts_a_change_of_base() {
        let arm = BoneMask::new([1]);
        let fading = Playback {
            fade: 1.0,
            ..Default::default()
        };
        let mut mixer = Mixer::default();
        mixer.play(both(2.0), Playback::default());
        mixer.layer_on(arm.clone(), both(8.0), Playback::default());
        assert_eq!(two_bones(&mixer), [2.0, 8.0]);
        mixer.play(both(4.0), Playback::default());
        assert_eq!(two_bones(&mixer), [4.0, 8.0]);
        mixer.layer_on(arm.clone(), both(10.0), fading);
        mixer.advance(0.5);
        assert_eq!(two_bones(&mixer), [4.0, 9.0]);
        mixer.advance(0.5);
        mixer.stop_on(&arm, 1.0);
        mixer.advance(0.5);
        assert_eq!(two_bones(&mixer), [4.0, 7.0]);
        mixer.advance(0.5);
        assert_eq!(mixer.playing(), 1);
    }

    #[test]
    fn held_clips_blend_by_weight_at_their_own_times() {
        let mut mixer = Mixer::default();
        mixer.layer_on(BoneMask::new([1]), both(8.0), Playback::default());
        mixer.hold([(both(2.0), 0.0, 0.75), (both(6.0), 0.0, 0.25)]);
        mixer.advance(3.0);
        assert_eq!(two_bones(&mixer), [3.0, 8.0]);
        mixer.hold([(slide(5.0), 1.0, 1.0)]);
        assert_eq!(two_bones(&mixer), [5.0, 8.0]);
        assert_eq!(mixer.playing(), 2);
    }

    #[test]
    fn a_channel_with_missing_or_unordered_keys_is_refused() {
        let make = |times: Vec<f32>, count: usize| {
            Channel::new(
                ChannelTarget::Scale(0),
                Interpolation::Cubic,
                times,
                vec![0.0; count],
            )
        };
        assert!(make(vec![0.0, 1.0], 18).is_ok());
        assert!(make(vec![0.0, 1.0], 6).is_err());
        assert!(make(vec![1.0, 0.0], 18).is_err());
        assert!(make(vec![], 0).is_err());
    }
}
