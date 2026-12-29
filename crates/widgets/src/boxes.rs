use glass_bench_core::flow::{Edges, Inset, Justify};
#[cfg(not(feature = "std"))]
use glass_bench_core::prelude::*;

use crate::tree::{B, NIL};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxStyle {
    pub pad: Edges,
    pub margin: Edges,
    pub gap: (f32, f32),
    pub aspect: Option<f32>,
    pub inset: Option<Inset>,
    pub justify: Justify,
    pub shrink: bool,
    pub min_column: Option<f32>,
    pub min_share: Option<f32>,
    pub from_end: bool,
    pub page: Option<f32>,
}

impl BoxStyle {
    pub fn least_column(&self, width: f32) -> Option<f32> {
        let share = self.min_share.map_or(f32::INFINITY, |s| s * width);
        self.min_column.map(|m| m.min(share))
    }
}

impl Default for BoxStyle {
    fn default() -> Self {
        BoxStyle {
            pad: Edges::all(0.0),
            margin: Edges::all(0.0),
            gap: (0.0, 0.0),
            aspect: None,
            inset: None,
            justify: Justify::Start,
            shrink: false,
            min_column: None,
            min_share: None,
            from_end: false,
            page: None,
        }
    }
}

pub fn auto_fill_columns(width: f32, min_column: f32, gap: f32) -> usize {
    let least = min_column.min(width).max(1.0);
    (((width + gap) / (least + gap)).floor() as usize).max(1)
}

impl B<'_> {
    pub fn boxed(self, edit: impl FnOnce(&mut BoxStyle)) -> Self {
        let slot = self.t.nodes[self.n as usize].bx;
        let slot = if slot == NIL {
            self.t.boxes.push(BoxStyle::default());
            let slot = self.t.boxes.len() as u32 - 1;
            self.t.nodes[self.n as usize].bx = slot;
            slot
        } else {
            slot
        };
        edit(&mut self.t.boxes[slot as usize]);
        self
    }

    pub fn padding(self, edges: Edges) -> Self {
        self.boxed(|b| b.pad = edges)
    }

    pub fn margin(self, edges: Edges) -> Self {
        self.boxed(|b| b.margin = edges)
    }

    pub fn gaps(self, x: f32, y: f32) -> Self {
        self.boxed(|b| b.gap = (x, y))
    }

    pub fn aspect(self, ratio: f32) -> Self {
        self.boxed(|b| b.aspect = Some(ratio))
    }

    pub fn inset(self, inset: Inset) -> Self {
        self.boxed(|b| b.inset = Some(inset))
    }

    pub fn justify(self, justify: Justify) -> Self {
        self.boxed(|b| b.justify = justify)
    }

    pub fn from_end(self) -> Self {
        self.boxed(|b| b.from_end = true)
    }

    pub fn paged(self, pitch_dp: f32) -> Self {
        self.boxed(|b| b.page = Some(pitch_dp))
    }

    pub fn shrinks(self) -> Self {
        self.boxed(|b| b.shrink = true)
    }

    pub fn least_share(self, share: f32) -> Self {
        self.boxed(|b| b.min_share = Some(share))
    }

    pub fn auto_fill(self, min_column: f32) -> Self {
        self.boxed(|b| b.min_column = Some(min_column))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Id;
    use crate::layout::{FixedMeasure, Layout, Metrics};
    use crate::tree::{Align, Tree};
    use glass_bench_core::Rect;

    fn laid(w: f32, h: f32, build: impl FnOnce(&mut Tree)) -> Tree {
        let mut t = Tree::new();
        t.begin(w, h, [0.0; 4]);
        build(&mut t);
        t.finish();
        let theme = glass_bench_ui::Theme::cinema();
        Layout {
            tree: &mut t,
            m: &Metrics::of(&theme),
            meas: &mut FixedMeasure::default(),
            offsets: &(),
        }
        .run();
        t
    }

    fn rect(t: &Tree, name: &str) -> Rect {
        t.nodes[t.find(Id::new(name)).unwrap() as usize].rect
    }

    fn cell(t: &mut Tree, name: &str, w: f32, h: f32) {
        t.custom(Id::new(name), w, h);
    }

    #[test]
    fn padding_gap_and_margin_offset_children_by_exact_edges() {
        let t = laid(300.0, 200.0, |t| {
            t.col().align(Align::Start).gaps(0.0, 7.0).padding(Edges {
                left: 11.0,
                top: 5.0,
                right: 3.0,
                bottom: 2.0,
            });
            cell(t, "a", 40.0, 20.0);
            t.custom(Id::new("b"), 40.0, 20.0).margin(Edges {
                top: 4.0,
                ..Edges::all(0.0)
            });
            t.end();
        });
        assert_eq!(rect(&t, "a"), Rect::new(11.0, 5.0, 40.0, 20.0));
        assert_eq!(rect(&t, "b"), Rect::new(11.0, 36.0, 40.0, 20.0));
    }

    #[test]
    fn space_between_shares_what_a_capped_flexible_item_leaves() {
        let t = laid(1000.0, 50.0, |t| {
            t.row()
                .w(1000.0)
                .h(50.0)
                .gaps(16.0, 0.0)
                .justify(Justify::SpaceBetween);
            cell(t, "left", 100.0, 20.0);
            t.custom(Id::new("mid"), 0.0, 20.0).flex(1.0).max_w(400.0);
            cell(t, "right", 200.0, 20.0);
            t.end();
        });
        assert_eq!(rect(&t, "mid").w, 400.0);
        assert_eq!(rect(&t, "mid").x, 250.0);
        assert_eq!(rect(&t, "right").right(), 1000.0);
    }

    #[test]
    fn an_auto_fill_grid_picks_its_columns_and_keeps_both_gaps() {
        assert_eq!(auto_fill_columns(1008.0, 268.0, 20.0), 3);
        assert_eq!(auto_fill_columns(1496.0, 268.0, 20.0), 5);
        assert_eq!(auto_fill_columns(200.0, 268.0, 20.0), 1);
        let t = laid(620.0, 400.0, |t| {
            t.grid(1).w(620.0).gaps(20.0, 28.0).auto_fill(268.0);
            for name in ["a", "b", "c"] {
                t.custom(Id::new(name), 0.0, 50.0);
            }
            t.end();
        });
        assert_eq!(rect(&t, "a"), Rect::new(0.0, 0.0, 300.0, 50.0));
        assert_eq!(rect(&t, "b").x, 320.0);
        assert_eq!(rect(&t, "c").y, 78.0);
    }

    #[test]
    fn an_inset_child_hangs_off_its_stack_and_adds_no_size() {
        let t = laid(400.0, 400.0, |t| {
            t.col().align(Align::Start);
            t.stack().id(Id::new("card")).w(320.0).aspect(16.0 / 9.0);
            t.row().id(Id::new("over")).inset(Inset {
                left: Some(20.0),
                right: Some(20.0),
                top: None,
                bottom: Some(16.0),
            });
            cell(t, "in", 50.0, 30.0);
            t.end();
            t.end();
            t.end();
        });
        assert_eq!(rect(&t, "card"), Rect::new(0.0, 0.0, 320.0, 180.0));
        assert_eq!(rect(&t, "over"), Rect::new(20.0, 134.0, 280.0, 30.0));
    }
}
