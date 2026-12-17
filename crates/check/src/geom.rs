use glass_bench_core::Rect;

#[derive(Clone, Debug, PartialEq)]
pub struct Labelled<T> {
    pub label: String,
    pub value: T,
}

impl<T> Labelled<T> {
    pub fn new(label: impl Into<String>, value: T) -> Self {
        Self {
            label: label.into(),
            value,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OverlapPair {
    pub a: Labelled<Rect>,
    pub b: Labelled<Rect>,
    pub area: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Overshoot {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

fn penetration(a: Rect, b: Rect) -> (f32, f32) {
    let w = a.right().min(b.right()) - a.x.max(b.x);
    let h = a.bottom().min(b.bottom()) - a.y.max(b.y);
    (w, h)
}

pub fn overlaps(a: Rect, b: Rect, tolerance: f32) -> bool {
    let (w, h) = penetration(a, b);
    w > tolerance && h > tolerance
}

pub fn overlap_area(a: Rect, b: Rect) -> f32 {
    let (w, h) = penetration(a, b);
    w.max(0.0) * h.max(0.0)
}

pub fn overlapping_pairs(items: &[Labelled<Rect>], tolerance: f32) -> Vec<OverlapPair> {
    let mut out = Vec::new();
    for (i, a) in items.iter().enumerate() {
        for b in &items[i + 1..] {
            if overlaps(a.value, b.value, tolerance) {
                out.push(OverlapPair {
                    a: a.clone(),
                    b: b.clone(),
                    area: overlap_area(a.value, b.value),
                });
            }
        }
    }
    out
}

pub fn outside(inner: Rect, outer: Rect, tolerance: f32) -> Option<Overshoot> {
    let o = Overshoot {
        left: (outer.x - inner.x).max(0.0),
        top: (outer.y - inner.y).max(0.0),
        right: (inner.right() - outer.right()).max(0.0),
        bottom: (inner.bottom() - outer.bottom()).max(0.0),
    };
    let worst = o.left.max(o.top).max(o.right).max(o.bottom);
    (worst > tolerance).then_some(o)
}

pub fn target_dp(rect: Rect, dp_scale: f32) -> f32 {
    rect.w.min(rect.h) / dp_scale
}

pub fn tap_target_ok(rect: Rect, dp_scale: f32, min_dp: f32) -> bool {
    target_dp(rect, dp_scale) >= min_dp
}
