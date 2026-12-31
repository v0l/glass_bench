use super::cull::FURTHEST_MOVE;
use super::{V3, View, cross, dot, sub};
use std::cmp::Ordering;
use std::ops::Range;

pub(super) const MOST_SORTED: usize = 65_536;
const MOST_RUNS: usize = 1024;
const TOUCHING: f32 = 1.0e-5;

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

pub(super) struct Eye<'a> {
    pub view: &'a View,
    pub ortho: bool,
}

#[derive(Clone, Copy)]
struct Depths {
    middle: f32,
    near: f32,
    far: f32,
}

impl Eye<'_> {
    fn depths(&self, piece: &Piece) -> Depths {
        let [a, b, c] = piece
            .corners
            .map(|p| dot(sub(p, self.view.eye), self.view.forward));
        Depths {
            middle: (a + b + c) / 3.0,
            near: a.min(b).min(c),
            far: a.max(b).max(c),
        }
    }

    fn flat(&self, piece: &Piece, far: f32) -> [[f32; 2]; 3] {
        piece.corners.map(|p| {
            let from = sub(p, self.view.eye);
            let depth = dot(from, self.view.forward).max(far.abs() * TOUCHING);
            let shrink = if self.ortho { 1.0 } else { depth };
            [self.view.right, self.view.up].map(|axis| dot(from, axis) / shrink)
        })
    }

    fn heights(&self, plane: &Piece, of: &Piece) -> Option<[f32; 3]> {
        let [a, b, c] = plane.corners;
        let normal = cross(sub(b, a), sub(c, a));
        let long = dot(normal, normal).sqrt();
        let toward = if self.ortho {
            -dot(normal, self.view.forward)
        } else {
            dot(normal, sub(self.view.eye, a))
        };
        (long > 0.0 && toward != 0.0).then(|| {
            of.corners
                .map(|p| dot(sub(p, a), normal) / long * toward.signum())
        })
    }

    fn first(&self, (a, b): (&Piece, &Piece), far: f32, authored: Ordering) -> Ordering {
        if !overlapping(&self.flat(a, far), &self.flat(b, far)) {
            return Ordering::Equal;
        }
        let (Some(of_a), Some(of_b)) = (self.heights(b, a), self.heights(a, b)) else {
            return Ordering::Equal;
        };
        let slack = far.abs() * TOUCHING;
        let under = |heights: &[f32; 3]| heights.iter().all(|h| *h <= slack);
        let over = |heights: &[f32; 3]| heights.iter().all(|h| *h >= -slack);
        if under(&of_a) && over(&of_a) {
            return authored;
        }
        match (under(&of_a) || over(&of_b), under(&of_b) || over(&of_a)) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => Ordering::Equal,
        }
    }

    fn back_to_front(&self, pieces: &[Piece]) -> Vec<usize> {
        let depths: Vec<Depths> = pieces.iter().map(|p| self.depths(p)).collect();
        let mut order: Vec<usize> = (0..pieces.len()).collect();
        order.sort_unstable_by(|a, b| {
            let (one, two) = (&depths[*a], &depths[*b]);
            let deeper = two.middle.total_cmp(&one.middle);
            let deeper = deeper.then_with(|| two.far.total_cmp(&one.far));
            let deeper = deeper.then_with(|| two.near.total_cmp(&one.near));
            let slanted = one.near != one.far;
            let placed = || by_place(&pieces[*a], &pieces[*b]);
            let deeper = deeper.then_with(|| if slanted { placed() } else { Ordering::Equal });
            deeper.then(a.cmp(b))
        });
        let reach = |d: &Depths| d.middle - d.near;
        let widest = depths.iter().map(reach).fold(0.0, f32::max);
        for from in 1..order.len() {
            let own = order[from];
            let far = depths[own].far;
            let mut to = from;
            for at in (from.saturating_sub(FURTHEST_MOVE)..from).rev() {
                let other = order[at];
                if depths[other].middle > far + widest {
                    break;
                }
                let pair = (&pieces[own], &pieces[other]);
                match self.first(pair, far.max(depths[other].far), own.cmp(&other)) {
                    Ordering::Less => to = at,
                    Ordering::Greater => break,
                    Ordering::Equal => {}
                }
            }
            order[to..=from].rotate_right(1);
        }
        order
    }

    pub fn arrange(&self, behind: &[usize], pieces: &[Piece]) -> (Vec<Step>, Vec<u32>) {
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

fn overlapping(a: &[[f32; 2]; 3], b: &[[f32; 2]; 3]) -> bool {
    let apart = |axis: [f32; 2]| {
        let along = |t: &[[f32; 2]; 3]| {
            let on = t.map(|p| p[0] * axis[0] + p[1] * axis[1]);
            [on[0].min(on[1]).min(on[2]), on[0].max(on[1]).max(on[2])]
        };
        let ([a_low, a_high], [b_low, b_high]) = (along(a), along(b));
        let slack = (a_high - a_low).max(b_high - b_low) * TOUCHING;
        a_high <= b_low + slack || b_high <= a_low + slack
    };
    let across = |t: &[[f32; 2]; 3], k: usize| {
        let (p, q) = (t[k], t[(k + 1) % 3]);
        [p[1] - q[1], q[0] - p[0]]
    };
    !apart([1.0, 0.0])
        && !apart([0.0, 1.0])
        && !(0..3).any(|k| apart(across(a, k)) || apart(across(b, k)))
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
            let (steps, indices) = Eye { view: &view, ortho }.arrange(behind, pieces);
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
        let view = sight();
        let eye = Eye {
            view: &view,
            ortho: false,
        };
        let (_, indices) = eye.arrange(&[0, 1, 2], pieces);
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
