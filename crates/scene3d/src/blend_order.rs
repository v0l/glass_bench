use super::cull::FURTHEST_MOVE;
use super::{V3, View, cross, dot, scale, sub};
use std::cmp::Ordering;
use std::ops::Range;

pub(super) const MOST_SORTED: usize = 16_384;
const MOST_RUNS: usize = 1024;
const TOUCHING: f32 = 1.0e-5;

#[derive(Clone, PartialEq)]
pub(super) struct Piece {
    pub item: usize,
    pub corners: [V3; 3],
    pub indices: [u32; 3],
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Step {
    Whole(usize),
    Run(usize, Range<u32>),
}

#[derive(Clone, PartialEq)]
pub(super) struct Eye {
    pub eye: V3,
    pub axes: [V3; 3],
    pub ortho: bool,
}

#[derive(Clone, Copy)]
struct Depths {
    middle: f32,
    near: f32,
    far: f32,
}

#[derive(Clone, Copy)]
struct Screen {
    low: [f32; 2],
    high: [f32; 2],
}

struct Facet {
    corners: [V3; 3],
    flat: [[f32; 2]; 3],
    normal: Option<V3>,
}

impl Screen {
    fn of(flat: &[[f32; 2]; 3]) -> Screen {
        let ends = |pick: fn(f32, f32) -> f32| {
            [0, 1].map(|k| pick(pick(flat[0][k], flat[1][k]), flat[2][k]))
        };
        Screen {
            low: ends(f32::min),
            high: ends(f32::max),
        }
    }

    fn meets(&self, other: &Screen) -> bool {
        let along = |k: usize| {
            let own = [self.low[k], self.high[k]];
            !apart(own, [other.low[k], other.high[k]])
        };
        along(0) & along(1)
    }
}

struct Drawn {
    middle: Vec<f32>,
    low: [Vec<f32>; 2],
    high: [Vec<f32>; 2],
}

impl Drawn {
    fn of(depths: &[Depths], screens: &[Screen]) -> Drawn {
        let lane = |empty: f32, own: &dyn Fn(usize) -> f32| {
            let ahead = std::iter::repeat_n(empty, FURTHEST_MOVE);
            ahead.chain((0..screens.len()).map(own)).collect()
        };
        Drawn {
            middle: lane(f32::NEG_INFINITY, &|at| depths[at].middle),
            low: [0, 1].map(|k| lane(f32::INFINITY, &|at| screens[at].low[k])),
            high: [0, 1].map(|k| lane(f32::NEG_INFINITY, &|at| screens[at].high[k])),
        }
    }

    fn lanes(&mut self) -> [&mut Vec<f32>; 5] {
        let ([left, bottom], [right, top]) = (&mut self.low, &mut self.high);
        [&mut self.middle, left, bottom, right, top]
    }

    fn reached(&self, own: usize, screen: &Screen, beyond: f32) -> u64 {
        fn window(lane: &[f32], from: usize) -> &[f32; FURTHEST_MOVE] {
            lane[from..].first_chunk().expect("a padded lane")
        }
        let middle = window(&self.middle, own);
        let [left, bottom] = [0, 1].map(|k| window(&self.low[k], own));
        let [right, top] = [0, 1].map(|k| window(&self.high[k], own));
        let mut met = [0u8; FURTHEST_MOVE];
        let mut deep = [0u8; FURTHEST_MOVE];
        for k in 0..FURTHEST_MOVE {
            let other = Screen {
                low: [left[k], bottom[k]],
                high: [right[k], top[k]],
            };
            met[k] = u8::from(screen.meets(&other));
            deep[k] = u8::from(middle[k] > beyond);
        }
        let (met, deep) = (bits(&met), bits(&deep));
        let nearer = u64::MAX
            .checked_shl(u64::BITS - deep.leading_zeros())
            .unwrap_or(0);
        let drawn = u64::MAX << FURTHEST_MOVE.saturating_sub(own);
        met & nearer & drawn
    }

    fn move_back(&mut self, to: usize, own: usize) {
        for lane in self.lanes() {
            lane[FURTHEST_MOVE + to..=FURTHEST_MOVE + own].rotate_right(1);
        }
    }
}

fn bits(flags: &[u8; FURTHEST_MOVE]) -> u64 {
    const GATHER: u64 = 0x0102_0408_1020_4080;
    let eights = flags.as_chunks::<8>().0.iter().rev();
    eights.fold(0, |all, eight| {
        all << 8 | u64::from_le_bytes(*eight).wrapping_mul(GATHER) >> 56
    })
}

const _: () = assert!(FURTHEST_MOVE == u64::BITS as usize);

impl Facet {
    fn heights(&self, of: &Facet) -> Option<[f32; 3]> {
        let normal = self.normal?;
        Some(of.corners.map(|p| dot(sub(p, self.corners[0]), normal)))
    }

    fn first(&self, other: &Facet, far: f32, authored: Ordering) -> Ordering {
        if !overlapping(&self.flat, &other.flat) {
            return Ordering::Equal;
        }
        let (Some(own), Some(others)) = (other.heights(self), self.heights(other)) else {
            return Ordering::Equal;
        };
        let slack = far.abs() * TOUCHING;
        let under = |heights: &[f32; 3]| heights.iter().all(|h| *h <= slack);
        let over = |heights: &[f32; 3]| heights.iter().all(|h| *h >= -slack);
        if under(&own) && over(&own) {
            return authored;
        }
        match (under(&own) || over(&others), under(&others) || over(&own)) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => Ordering::Equal,
        }
    }
}

impl Eye {
    pub fn of(view: &View, ortho: bool) -> Eye {
        Eye {
            eye: view.eye,
            axes: [view.right, view.up, view.forward],
            ortho,
        }
    }

    fn depths(&self, piece: &Piece) -> Depths {
        let [a, b, c] = piece.corners.map(|p| dot(sub(p, self.eye), self.axes[2]));
        Depths {
            middle: (a + b + c) / 3.0,
            near: a.min(b).min(c),
            far: a.max(b).max(c),
        }
    }

    fn facet(&self, piece: &Piece, far: f32) -> Facet {
        let [right, up, forward] = self.axes;
        let flat = piece.corners.map(|p| {
            let from = sub(p, self.eye);
            let depth = dot(from, forward).max(far.abs() * TOUCHING);
            let shrink = if self.ortho { 1.0 } else { 1.0 / depth };
            [right, up].map(|axis| dot(from, axis) * shrink)
        });
        let [a, b, c] = piece.corners;
        let normal = cross(sub(b, a), sub(c, a));
        let long = dot(normal, normal).sqrt();
        let toward = if self.ortho {
            -dot(normal, forward)
        } else {
            dot(normal, sub(self.eye, a))
        };
        let faces = long > 0.0 && toward != 0.0;
        Facet {
            corners: piece.corners,
            flat,
            normal: faces.then(|| scale(normal, toward.signum() / long)),
        }
    }

    fn back_to_front(&self, pieces: &[Piece]) -> Vec<usize> {
        let depths: Vec<Depths> = pieces.iter().map(|p| self.depths(p)).collect();
        let mut sorted: Vec<(f32, u32)> = depths.iter().map(|d| d.middle).zip(0..).collect();
        sorted.sort_unstable_by(|(deep, a), (other, b)| {
            other.total_cmp(deep).then_with(|| {
                let (a, b) = (*a as usize, *b as usize);
                let (one, two) = (&depths[a], &depths[b]);
                let deeper = two.far.total_cmp(&one.far);
                let deeper = deeper.then_with(|| two.near.total_cmp(&one.near));
                let slanted = one.near != one.far;
                let placed = || by_place(&pieces[a], &pieces[b]);
                let deeper = deeper.then_with(|| if slanted { placed() } else { Ordering::Equal });
                deeper.then(a.cmp(&b))
            })
        });
        let source = |at: usize| sorted[at].1 as usize;
        let depths: Vec<Depths> = (0..sorted.len()).map(|at| depths[source(at)]).collect();
        let facets: Vec<Facet> = (0..sorted.len())
            .map(|at| self.facet(&pieces[source(at)], depths[at].far))
            .collect();
        let screens: Vec<Screen> = facets.iter().map(|f| Screen::of(&f.flat)).collect();
        let reach = |d: &Depths| d.middle - d.near;
        let widest = depths.iter().map(reach).fold(0.0, f32::max);
        let mut order: Vec<usize> = (0..sorted.len()).collect();
        let mut drawn = Drawn::of(&depths, &screens);
        for own in 1..order.len() {
            let (far, screen) = (depths[own].far, screens[own]);
            let mut to = own;
            let mut reached = drawn.reached(own, &screen, far + widest);
            while reached != 0 {
                let bit = u64::BITS - 1 - reached.leading_zeros();
                reached ^= 1 << bit;
                let at = own + bit as usize - FURTHEST_MOVE;
                let other = order[at];
                let deepest = far.max(depths[other].far);
                let authored = source(own).cmp(&source(other));
                match facets[own].first(&facets[other], deepest, authored) {
                    Ordering::Less => to = at,
                    Ordering::Greater => break,
                    Ordering::Equal => {}
                }
            }
            if to < own {
                order[to..=own].rotate_right(1);
                drawn.move_back(to, own);
            }
        }
        order.into_iter().map(source).collect()
    }

    fn arrange(&self, behind: &[usize], pieces: &[Piece]) -> (Vec<Step>, Vec<u32>) {
        let mut ranks = vec![0; behind.iter().max().map_or(0, |most| most + 1)];
        for (rank, item) in behind.iter().enumerate() {
            ranks[*item] = rank;
        }
        let rank = |piece: usize| ranks[pieces[piece].item];
        let mut order = self.back_to_front(pieces);
        let changes = order.windows(2).filter(|w| rank(w[0]) != rank(w[1]));
        if changes.count() >= MOST_RUNS {
            let slab = order.len().div_ceil((MOST_RUNS / behind.len()).max(1));
            for near in order.chunks_mut(slab) {
                near.sort_by_key(|piece| rank(*piece));
            }
        }
        let mut last = vec![None; behind.len()];
        for (at, piece) in order.iter().enumerate() {
            last[rank(*piece)] = Some(at);
        }
        let mut wholes = Vec::new();
        let mut after = 0;
        for (item, last) in behind.iter().zip(last) {
            match last {
                Some(at) => after = after.max(at + 1),
                None => wholes.push((after, *item)),
            }
        }
        let mut wholes = wholes.into_iter().peekable();
        let mut steps: Vec<Step> = Vec::new();
        for at in 0..=order.len() {
            while let Some((_, item)) = wholes.next_if(|(after, _)| *after == at) {
                steps.push(Step::Whole(item));
            }
            let Some(piece) = order.get(at) else { break };
            let (item, corner) = (pieces[*piece].item, at as u32 * 3);
            match steps.last_mut() {
                Some(Step::Run(running, range)) if *running == item => range.end = corner + 3,
                _ => steps.push(Step::Run(item, corner..corner + 3)),
            }
        }
        let indices = order.iter().flat_map(|p| pieces[*p].indices).collect();
        (steps, indices)
    }
}

fn by_place(a: &Piece, b: &Piece) -> Ordering {
    let both = a.corners.iter().flatten().zip(b.corners.iter().flatten());
    both.map(|(a, b)| a.total_cmp(b))
        .find(|o| o.is_ne())
        .unwrap_or(Ordering::Equal)
}

fn apart([a_low, a_high]: [f32; 2], [b_low, b_high]: [f32; 2]) -> bool {
    let slack = (a_high - a_low).max(b_high - b_low) * TOUCHING;
    a_high <= b_low + slack || b_high <= a_low + slack
}

fn overlapping(a: &[[f32; 2]; 3], b: &[[f32; 2]; 3]) -> bool {
    let along = |t: &[[f32; 2]; 3], axis: [f32; 2]| {
        let on = t.map(|p| p[0] * axis[0] + p[1] * axis[1]);
        [on[0].min(on[1]).min(on[2]), on[0].max(on[1]).max(on[2])]
    };
    let across = |t: &[[f32; 2]; 3], k: usize| {
        let (p, q) = (t[k], t[(k + 1) % 3]);
        [p[1] - q[1], q[0] - p[0]]
    };
    let split = |axis: [f32; 2]| apart(along(a, axis), along(b, axis));
    !(0..3).any(|k| split(across(a, k)) || split(across(b, k)))
}

#[derive(Default)]
pub(super) struct Sorted {
    of: Option<(Eye, Vec<usize>, Vec<Piece>)>,
    pub steps: Vec<Step>,
    pub indices: Vec<u32>,
    pub buffer: Option<wgpu::Buffer>,
}

impl Sorted {
    pub fn update(&mut self, eye: Eye, behind: &[usize], pieces: Vec<Piece>) -> bool {
        let of = Some((eye, behind.to_vec(), pieces));
        if self.of == of {
            return false;
        }
        if let Some((eye, behind, pieces)) = &of {
            (self.steps, self.indices) = eye.arrange(behind, pieces);
        }
        self.of = of;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, ModelMaterial, Scene, Viewer, point};
    use std::sync::Arc;

    fn sight() -> View {
        let scene: Scene<ModelMaterial> = Scene {
            radius: 1.0,
            ..Scene::default()
        };
        let camera = Camera {
            pitch: 1.5699,
            yaw: 0.0,
            ..Camera::default()
        };
        Viewer::new(Arc::new(scene), camera).view(point(100.0, 100.0))
    }

    fn piece(item: usize, corners: [V3; 3]) -> Piece {
        Piece {
            item,
            corners,
            indices: [0, 1, 2],
        }
    }

    fn quad(item: usize, half: f32, height: impl Fn(f32) -> f32) -> [Piece; 2] {
        let at = |x: f32, y: f32| [x * half, y * half, height(x * half)];
        let [a, b, c, d] = [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
        [piece(item, [a, b, c]), piece(item, [a, c, d])]
    }

    fn items(behind: &[usize], pieces: &[Piece]) -> Vec<usize> {
        let mut seen = Vec::new();
        for ortho in [false, true] {
            let view = sight();
            let (steps, indices) = Eye::of(&view, ortho).arrange(behind, pieces);
            assert_eq!(indices.len(), pieces.len() * 3);
            let own = steps.iter().map(|s| match s {
                Step::Whole(item) | Step::Run(item, _) => *item,
            });
            let own: Vec<usize> = own.collect();
            assert!(seen.is_empty() || seen == own, "{seen:?} {own:?}");
            seen = own;
        }
        seen
    }

    fn laid(pieces: &mut [Piece]) -> Vec<[usize; 2]> {
        for (at, piece) in pieces.iter_mut().enumerate() {
            piece.indices = [at as u32; 3];
        }
        let (_, indices) = Eye::of(&sight(), false).arrange(&[0, 1, 2], pieces);
        let order = indices.iter().step_by(3).map(|i| *i as usize);
        order
            .map(|at| {
                let [a, b, _] = pieces[at].corners;
                [pieces[at].item, usize::from(a[1] == b[1])]
            })
            .collect()
    }

    fn half(order: &[[usize; 2]], which: usize) -> Vec<usize> {
        let own = order.iter().filter(|[_, half]| *half == which);
        own.map(|[item, _]| *item).collect()
    }

    #[test]
    fn the_wide_look_back_finds_what_one_at_a_time_would() {
        let mut seed = 1u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            match seed >> 24 {
                0..8 => f32::NAN,
                part => (part % 32) as f32 * 0.25,
            }
        };
        let mut depths = Vec::new();
        let mut screens = Vec::new();
        for _ in 0..200 {
            let middle = next();
            depths.push(Depths {
                middle,
                near: middle,
                far: middle,
            });
            screens.push(Screen::of(&[0; 3].map(|_| [next(), next()])));
        }
        screens[3] = Screen::of(&[[f32::NAN; 2]; 3]);
        let mut drawn = Drawn::of(&depths, &screens);
        let mut order: Vec<usize> = (0..depths.len()).collect();
        for own in 1..order.len() {
            for beyond in [next(), 7.0, f32::INFINITY] {
                let mut wanted = 0u64;
                for at in (own.saturating_sub(FURTHEST_MOVE)..own).rev() {
                    if depths[order[at]].middle > beyond {
                        break;
                    }
                    if screens[own].meets(&screens[order[at]]) {
                        wanted |= 1 << (at + FURTHEST_MOVE - own);
                    }
                }
                assert_eq!(drawn.reached(own, &screens[own], beyond), wanted, "{own}");
            }
            let to = own.saturating_sub(own * 7 % FURTHEST_MOVE);
            order[to..=own].rotate_right(1);
            drawn.move_back(to, own);
        }
    }

    #[test]
    fn a_still_view_is_sorted_once_and_a_moved_one_again() {
        let pieces = || Vec::from(quad(0, 1.0, |x| x));
        let mut sorted = Sorted::default();
        let mut view = sight();
        assert!(sorted.update(Eye::of(&view, false), &[0], pieces()));
        assert!(!sorted.update(Eye::of(&view, false), &[0], pieces()));
        view.eye[0] += 0.1;
        assert!(sorted.update(Eye::of(&view, false), &[0], pieces()));
        assert!(sorted.update(Eye::of(&view, false), &[0], Vec::from(quad(0, 0.5, |x| x))));
        assert_eq!(sorted.indices.len(), 6);
    }

    #[test]
    fn a_small_card_on_either_side_of_a_steep_pane_keeps_its_side() {
        for (height, wanted) in [(0.1, [0, 1]), (-0.1, [1, 0])] {
            let mut pieces = Vec::from(quad(0, 1.0, |x| x));
            pieces.extend(quad(1, 0.05, |x| x + height));
            for _ in 0..2 {
                let order = laid(&mut pieces);
                for which in [0, 1] {
                    assert_eq!(half(&order, which), wanted, "card at {height}");
                }
                pieces.reverse();
            }
        }
    }

    #[test]
    fn layers_in_one_plane_keep_the_order_they_were_given_in() {
        for slope in [0.0, 0.7] {
            let mut pieces = Vec::from(quad(0, 1.0, |x| x * slope));
            pieces.extend(quad(1, 0.3, |x| x * slope));
            pieces.extend(quad(2, 0.6, |x| x * slope));
            let order = laid(&mut pieces);
            for which in [0, 1] {
                assert_eq!(half(&order, which), [0, 1, 2], "slope {slope}");
            }
        }
    }

    #[test]
    fn unsorted_items_follow_everything_that_was_farther() {
        let mut pieces = Vec::from(quad(0, 1.0, |_| -0.5));
        pieces.extend(quad(2, 1.0, |_| 0.5));
        assert_eq!(items(&[0, 1, 2, 3], &pieces), [0, 1, 2, 3]);
        assert_eq!(items(&[1, 3], &[]), [1, 3]);
    }

    #[test]
    fn interleaved_meshes_never_need_more_than_the_most_runs() {
        let pieces: Vec<Piece> = (0..MOST_RUNS * 4)
            .flat_map(|i| quad(i % 3, 0.5, move |_| i as f32 * 1.0e-4))
            .collect();
        let runs = items(&[0, 1, 2], &pieces).len();
        assert!((MOST_RUNS / 2..=MOST_RUNS).contains(&runs), "{runs} runs");
    }
}
