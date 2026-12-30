use alloc::vec::Vec;
use core::cmp::Ordering;

use glasswork_core::Rect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub rect: Rect,
    pub least: f32,
    pub end: usize,
    pub index: usize,
    pub layer: usize,
}

impl Target {
    fn nests(&self, other: &Target) -> bool {
        (self.index..self.end).contains(&other.index)
            || (other.index..other.end).contains(&self.index)
    }

    fn half(&self, size: f32) -> f32 {
        (self.least - size).max(0.0) * 0.5
    }

    fn wanted(&self) -> Rect {
        let (x, y) = (self.half(self.rect.w), self.half(self.rect.h));
        Rect::new(
            self.rect.x - x,
            self.rect.y - y,
            self.rect.w + x * 2.0,
            self.rect.h + y * 2.0,
        )
    }
}

fn shares(a: (f32, f32), b: (f32, f32)) -> bool {
    a.0 < b.1 - 0.001 && b.0 < a.1 - 0.001
}

fn along(r: Rect, across: bool) -> (f32, f32) {
    if across {
        (r.x, r.right())
    } else {
        (r.y, r.bottom())
    }
}

pub fn hit_areas(targets: &[Target], hits: &mut Vec<Rect>) {
    hits.clear();
    hits.extend(targets.iter().map(|t| t.rect));
    for across in [true, false] {
        for i in 0..targets.len() {
            let a = targets[i];
            let (start, end) = along(a.rect, across);
            let need = a.half(end - start) * 2.0;
            if need <= 0.0 {
                continue;
            }
            let band = along(if across { a.wanted() } else { hits[i] }, !across);
            let (mut before, mut after) = (f32::INFINITY, f32::INFINITY);
            for (j, b) in targets.iter().enumerate() {
                if j == i || b.layer != a.layer || a.nests(b) {
                    continue;
                }
                let other = if j < i { hits[j] } else { b.wanted() };
                let their = along(if j < i { hits[j] } else { b.rect }, !across);
                if !shares(band, if across { their } else { along(other, !across) }) {
                    continue;
                }
                let held = along(if j < i { hits[j] } else { b.rect }, across);
                let reserve = |gap: f32| {
                    if j < i {
                        0.0
                    } else {
                        b.half(held.1 - held.0).min(gap * 0.5)
                    }
                };
                let (from, to) = along(b.rect, across);
                if to <= start + 0.001 {
                    let gap = (start - held.1).max(0.0);
                    before = before.min(gap - reserve(gap));
                } else if from >= end - 0.001 {
                    let gap = (held.0 - end).max(0.0);
                    after = after.min(gap - reserve(gap));
                }
            }
            let mut low = (need * 0.5).min(before);
            let high = (need - low).min(after);
            low = (need - high).min(before);
            let rest = (need - low - high).max(0.0);
            low += match before.total_cmp(&after) {
                Ordering::Less => rest,
                Ordering::Equal => rest * 0.5,
                Ordering::Greater => 0.0,
            };
            let grown = a.least.max(end - start);
            let r = &mut hits[i];
            if across {
                (r.x, r.w) = (a.rect.x - low, grown);
            } else {
                (r.y, r.h) = (a.rect.y - low, grown);
            }
        }
    }
}

pub fn distance(r: Rect, x: f32, y: f32) -> f32 {
    let dx = (r.x - x).max(x - r.right()).max(0.0);
    let dy = (r.y - y).max(y - r.bottom()).max(0.0);
    dx * dx + dy * dy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grown_area_is_never_a_rounding_step_short_of_its_least_size() {
        for i in 1..4000 {
            let w = i as f32 * 0.011;
            let left = Rect::new(155.87877, 636.0, 66.2, 44.0);
            let own = Rect::new(222.07877, 636.0, w, 44.0);
            assert!(areas(&[left, own])[1].w >= 44.0, "{w}");
        }
    }

    fn areas(rects: &[Rect]) -> Vec<Rect> {
        let targets: Vec<Target> = rects
            .iter()
            .enumerate()
            .map(|(i, rect)| Target {
                rect: *rect,
                least: 44.0,
                index: i,
                end: i + 1,
                layer: 0,
            })
            .collect();
        let mut hits = Vec::new();
        hit_areas(&targets, &mut hits);
        hits
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        shares((a.x, a.right()), (b.x, b.right())) && shares((a.y, a.bottom()), (b.y, b.bottom()))
    }

    #[test]
    fn a_shortfall_goes_to_the_crowded_side_and_not_into_a_far_neighbour() {
        let hits = areas(&[
            Rect::new(56.0, 0.0, 26.0, 44.0),
            Rect::new(82.0, 0.0, 24.0, 44.0),
            Rect::new(122.0, 0.0, 400.0, 100.0),
        ]);
        assert!(!overlap(hits[1], hits[2]), "{:?}", hits[1]);
    }

    #[test]
    fn a_lone_small_control_grows_evenly_to_the_least_size() {
        let hits = areas(&[Rect::new(100.0, 100.0, 36.0, 26.0)]);
        assert_eq!(hits, [Rect::new(96.0, 91.0, 44.0, 44.0)]);
    }

    #[test]
    fn a_neighbour_that_needs_nothing_pushes_the_growth_to_the_free_side() {
        let field = Rect::new(100.0, 0.0, 80.0, 44.0);
        let icon = Rect::new(188.0, 14.0, 16.0, 16.0);
        let hits = areas(&[field, icon]);
        assert_eq!(hits[0], field);
        assert_eq!(hits[1], Rect::new(180.0, 0.0, 44.0, 44.0));
    }

    #[test]
    fn every_area_reaches_the_least_size_and_overlaps_only_under_that_pitch() {
        for count in 1..6 {
            for size in [16.0, 24.0, 40.0, 44.0] {
                for gap in [0.0, 2.0, 8.0, 40.0] {
                    for across in [true, false] {
                        let pitch = size + gap;
                        let rects: Vec<Rect> = (0..count)
                            .map(|i| {
                                let at = 100.0 + pitch * i as f32;
                                if across {
                                    Rect::new(at, 100.0, size, 44.0)
                                } else {
                                    Rect::new(100.0, at, 132.0, size)
                                }
                            })
                            .collect();
                        let hits = areas(&rects);
                        for (i, a) in hits.iter().enumerate() {
                            assert!(a.w >= 44.0 && a.h >= 44.0, "{rects:?}: {a:?}");
                            for (j, b) in hits.iter().enumerate().skip(i + 1) {
                                if overlap(*a, *b) {
                                    assert!(
                                        pitch * (j - i) as f32 <= 44.0 && pitch < 44.0,
                                        "{pitch} {count} {across}: {a:?} {b:?}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
