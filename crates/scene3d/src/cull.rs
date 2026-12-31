use super::{Aabb, EMPTY, V3, View, dot, grow, sub};
use glam::{Mat4, Vec3};
use std::ops::Range;

const ROUNDING: f32 = 1.0e-4;
const BOX_ROOM: f32 = 1.0e-3;
const PREPASS_TRIANGLES_PER_PIXEL: f32 = 0.25;
const LIT_PREPASS_TRIANGLES_PER_PIXEL: f32 = 4.0;
const WORTH_ASKING: u64 = 4096;
const HIDDEN_SHARE: u64 = 4;
const FEWEST_HIDDEN: u64 = 500_000;
pub(super) const FURTHEST_MOVE: usize = 64;
const SMALLEST_OCCLUDER: f32 = 0.002;
const OCCLUDER_SHARE: u64 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum When {
    Never,
    #[default]
    Worthwhile,
    Always,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Culling {
    pub frustum: bool,
    pub back_faces: bool,
    pub front_to_back: bool,
    pub shared_vertices: bool,
    pub levels: bool,
    pub prepass: When,
    pub occlusion: When,
}

impl Default for Culling {
    fn default() -> Self {
        Culling {
            frustum: true,
            back_faces: true,
            front_to_back: true,
            shared_vertices: true,
            levels: true,
            prepass: When::Worthwhile,
            occlusion: When::Worthwhile,
        }
    }
}

impl Culling {
    pub const OFF: Culling = Culling {
        frustum: false,
        back_faces: false,
        front_to_back: false,
        shared_vertices: false,
        levels: false,
        prepass: When::Never,
        occlusion: When::Never,
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Drawn {
    pub batches: u32,
    pub batches_skipped: u32,
    pub triangles: u64,
    pub triangles_skipped: u64,
    pub shadow_batches: u32,
    pub shadow_batches_skipped: u32,
    pub shadow_triangles: u64,
    pub shadow_triangles_skipped: u64,
    pub one_sided: u32,
    pub coarser: u32,
    pub shadow_coarser: u32,
    pub rigs_skipped: u32,
    pub vertices_deformed: u32,
    pub uniforms: u32,
    pub draw_calls: u32,
    pub conditional_draws: u32,
    pub triangles_sorted: u32,
    pub sorted_draws: u32,
    pub prepass: bool,
    pub occlusion: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Seen {
    Outside,
    Partly,
    Whole,
}

pub(super) fn seen(corners: &[V3; 8], matrix: &[[f32; 4]; 4], slack: [f32; 2]) -> Seen {
    let matrix = Mat4::from_cols_array_2d(matrix);
    let clip = corners.map(|p| matrix * Vec3::from(p).extend(1.0));
    let [across, down] = slack.map(|s| 1.0 + s + ROUNDING);
    let inside = [
        clip.map(|p| p.x + p.w * across),
        clip.map(|p| p.w * across - p.x),
        clip.map(|p| p.y + p.w * down),
        clip.map(|p| p.w * down - p.y),
        clip.map(|p| p.z + p.w * ROUNDING),
        clip.map(|p| p.w * (1.0 + ROUNDING) - p.z),
    ];
    if inside.iter().any(|plane| plane.iter().all(|d| *d < 0.0)) {
        Seen::Outside
    } else if inside.iter().flatten().all(|d| *d >= 0.0) {
        Seen::Whole
    } else {
        Seen::Partly
    }
}

pub(super) fn hull(corners: &[V3; 8]) -> Aabb {
    let mut out = EMPTY;
    for p in corners {
        grow(&mut out, *p);
    }
    out
}

pub(super) fn corners_of((lo, hi): &Aabb) -> [V3; 8] {
    std::array::from_fn(|i| std::array::from_fn(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] }))
}

pub(super) fn nearest(corners: &[V3; 8], view: &View) -> f32 {
    corners
        .iter()
        .map(|p| dot(sub(*p, view.eye), view.forward))
        .fold(f32::MAX, f32::min)
}

pub(super) fn grown(corners: &[V3; 8]) -> [V3; 8] {
    let (lo, hi) = hull(corners);
    let room = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max) * BOX_ROOM;
    let far = (0..3).map(|k| lo[k].abs().max(hi[k].abs()));
    let room = room.max(far.fold(0.0, f32::max) * f32::EPSILON * 4.0);
    corners_of(&(lo.map(|v| v - room), hi.map(|v| v + room)))
}

pub(super) fn before_eye(corners: &[V3; 8], matrix: &[[f32; 4]; 4]) -> bool {
    let matrix = Mat4::from_cols_array_2d(matrix);
    corners
        .iter()
        .all(|p| (matrix * Vec3::from(*p).extend(1.0)).z > 0.0)
}

pub(super) struct Shown {
    pub item: usize,
    pub screen: Aabb,
    pub depth: f32,
    pub triangles: u64,
}

impl Shown {
    fn share(&self) -> f32 {
        let (lo, hi) = &self.screen;
        (0..2).map(|k| (hi[k] - lo[k]).max(0.0) * 0.5).product()
    }

    fn may_hide(&self, other: &Shown) -> bool {
        let ((lo, hi), (other_lo, other_hi)) = (&self.screen, &other.screen);
        self.depth < other.depth && (0..2).all(|k| lo[k] <= other_lo[k] && hi[k] >= other_hi[k])
    }
}

pub(super) fn prepass_pays(shown: &[Shown], pixels: f32, lit: bool) -> bool {
    let covered: f32 = shown.iter().map(|s| s.share() * pixels).sum();
    let triangles: u64 = shown.iter().map(|s| s.triangles).sum();
    let most = if lit {
        LIT_PREPASS_TRIANGLES_PER_PIXEL
    } else {
        PREPASS_TRIANGLES_PER_PIXEL
    };
    triangles > 0 && triangles as f32 <= covered * most
}

pub(super) fn worth_asking(shown: &[Shown], occluders: &[usize]) -> Vec<usize> {
    let (front, rest): (Vec<&Shown>, Vec<&Shown>) =
        shown.iter().partition(|s| occluders.contains(&s.item));
    let total: u64 = shown.iter().map(|s| s.triangles).sum();
    let asked: Vec<&Shown> = rest
        .into_iter()
        .filter(|s| s.triangles >= WORTH_ASKING && front.iter().any(|f| f.may_hide(s)))
        .collect();
    let hidden: u64 = asked.iter().map(|s| s.triangles).sum();
    if hidden < FEWEST_HIDDEN || hidden * HIDDEN_SHARE < total {
        return Vec::new();
    }
    asked.iter().map(|s| s.item).collect()
}

pub(super) fn on_screen(corners: &[V3; 8], matrix: &[[f32; 4]; 4]) -> Aabb {
    let matrix = Mat4::from_cols_array_2d(matrix);
    let clip = corners.map(|p| matrix * Vec3::from(p).extend(1.0));
    if clip.iter().any(|p| p.z <= 0.0 || p.w <= 0.0) {
        return ([-1.0; 3], [1.0; 3]);
    }
    hull(&clip.map(|p| {
        (p.truncate() / p.w)
            .clamp(Vec3::NEG_ONE, Vec3::ONE)
            .to_array()
    }))
}

pub(super) fn occluders(offered: &[&Shown], total: u64) -> Vec<usize> {
    let mut best: Vec<_> = offered
        .iter()
        .filter(|s| s.share() >= SMALLEST_OCCLUDER)
        .collect();
    let worth = |s: &Shown| s.share() / s.triangles.max(1) as f32;
    best.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
    let mut spent = 0;
    best.into_iter()
        .take_while(|s| {
            spent += s.triangles;
            spent <= total / OCCLUDER_SHARE
        })
        .map(|s| s.item)
        .collect()
}

fn touching(a: &Aabb, b: &Aabb) -> bool {
    (0..3).all(|k| {
        let room = (a.1[k] - a.0[k]).max(b.1[k] - b.0[k]) * ROUNDING;
        a.0[k] <= b.1[k] + room && b.0[k] <= a.1[k] + room
    })
}

pub(super) fn front_to_back(order: &mut [usize], of: impl Fn(usize) -> (f32, Aabb)) {
    let facts: Vec<(f32, Aabb)> = order.iter().map(|i| of(*i)).collect();
    let mut placed: Vec<usize> = (0..order.len()).collect();
    for from in 1..placed.len() {
        let item = placed[from];
        let mut to = from;
        while to > from.saturating_sub(FURTHEST_MOVE) {
            let (depth, bounds) = &facts[placed[to - 1]];
            if *depth <= facts[item].0 || touching(bounds, &facts[item].1) {
                break;
            }
            to -= 1;
        }
        placed[to..=from].rotate_right(1);
    }
    let sorted: Vec<usize> = placed.iter().map(|k| order[*k]).collect();
    order.copy_from_slice(&sorted);
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Span {
    pub indexed: bool,
    pub range: Range<u32>,
}

impl Span {
    pub fn triangles(&self) -> u64 {
        self.range.len() as u64 / 3
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, instance: u32) {
        let instances = instance..instance + 1;
        if self.indexed {
            pass.draw_indexed(self.range.clone(), 0, instances);
        } else {
            pass.draw(self.range.clone(), instances);
        }
    }
}

pub(super) fn joined(spans: &mut Vec<Span>, next: Span) {
    match spans.last_mut() {
        Some(last) if last.indexed == next.indexed && last.range.end == next.range.start => {
            last.range.end = next.range.end;
        }
        _ => spans.push(next),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, Scene, point};

    fn cube(centre: V3, half: f32) -> [V3; 8] {
        corners_of(&(centre.map(|v| v - half), centre.map(|v| v + half)))
    }

    fn matrix() -> [[f32; 4]; 4] {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, -0.1, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    #[test]
    fn a_box_is_outside_partly_or_wholly_seen_on_every_side() {
        let look = |c| seen(&cube(c, 0.25), &matrix(), [0.0; 2]);
        assert_eq!(look([0.0, 0.0, -5.0]), Seen::Whole);
        for side in [-1.0, 1.0] {
            assert_eq!(look([side * 2.0, 0.0, -5.0]), Seen::Outside);
            assert_eq!(look([0.0, side * 2.0, -5.0]), Seen::Outside);
            assert_eq!(look([side, 0.0, -5.0]), Seen::Partly);
        }
        assert_eq!(look([0.0, 0.0, 5.0]), Seen::Outside);
        assert_eq!(look([0.0, 0.0, -15.0]), Seen::Outside);
    }

    #[test]
    fn a_box_around_the_eye_is_never_outside() {
        let view = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, -1.001, -1.0],
            [0.0, 0.0, -0.1, 0.0],
        ];
        assert_eq!(seen(&cube([0.0; 3], 3.0), &view, [0.0; 2]), Seen::Partly);
        assert_eq!(
            seen(&cube([0.0, 0.0, 9.0], 3.0), &view, [0.0; 2]),
            Seen::Outside
        );
    }

    #[test]
    fn a_wide_line_just_off_screen_is_kept_by_its_slack() {
        let beside = cube([1.3, 0.0, -5.0], 0.25);
        assert_eq!(seen(&beside, &matrix(), [0.0; 2]), Seen::Outside);
        assert_eq!(seen(&beside, &matrix(), [0.1, 0.0]), Seen::Partly);
    }

    #[test]
    fn nearer_boxes_come_first_and_touching_boxes_keep_their_order() {
        let facts = [
            (5.0, hull(&cube([0.0, 0.0, 5.0], 0.4))),
            (3.0, hull(&cube([0.0, 0.0, 3.0], 0.4))),
            (2.5, hull(&cube([0.0, 0.0, 2.5], 0.4))),
            (1.0, hull(&cube([0.0, 0.0, 1.0], 0.4))),
        ];
        let mut order = vec![0, 1, 2, 3];
        front_to_back(&mut order, |i| facts[i]);
        assert_eq!(order, [3, 1, 2, 0]);
    }

    fn shown(item: usize, half: f32, depth: f32, triangles: u64) -> Shown {
        Shown {
            item,
            screen: ([-half; 3], [half; 3]),
            depth,
            triangles,
        }
    }

    #[test]
    fn the_prepass_is_dropped_where_triangles_outnumber_the_pixels_they_save() {
        let pixels = 1.0e6;
        let sparse = [shown(0, 0.5, 1.0, 50_000)];
        let dense = [shown(0, 0.5, 1.0, 600_000)];
        assert!(prepass_pays(&sparse, pixels, false) && prepass_pays(&sparse, pixels, true));
        assert!(!prepass_pays(&dense, pixels, false) && prepass_pays(&dense, pixels, true));
        assert!(!prepass_pays(&[], pixels, true));
    }

    #[test]
    fn only_big_meshes_that_could_be_hidden_are_asked_about() {
        let wall = shown(0, 0.9, 1.0, 12);
        let behind = |triangles| [shown(0, 0.9, 1.0, 12), shown(1, 0.4, 2.0, triangles)];
        assert_eq!(occluders(&[&wall], 100_000), [0]);
        assert_eq!(worth_asking(&behind(600_000), &[0]), [1]);
        assert!(worth_asking(&behind(100_000), &[0]).is_empty());
        let beside = [wall, shown(1, 0.95, 2.0, 600_000)];
        assert!(worth_asking(&beside, &[0]).is_empty());
    }

    #[test]
    fn spans_that_meet_become_one_draw() {
        let span = |indexed, range| Span { indexed, range };
        let mut spans = Vec::new();
        for next in [
            span(false, 0..3),
            span(false, 3..9),
            span(false, 12..15),
            span(true, 15..18),
        ] {
            joined(&mut spans, next);
        }
        assert_eq!(
            spans,
            [span(false, 0..9), span(false, 12..15), span(true, 15..18)]
        );
    }

    #[test]
    fn the_nearest_corner_is_measured_along_the_view() {
        let scene = Scene::<()> {
            radius: 1.0,
            ..Default::default()
        };
        let view = crate::view(&scene, &Camera::default(), point(64.0, 64.0));
        let depth = nearest(&cube(view.target, 0.0), &view);
        assert!((depth - view.dist).abs() < 1.0e-4);
    }
}
