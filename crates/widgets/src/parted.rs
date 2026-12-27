use glass_bench_core::flow::Edges;
use glass_bench_core::prelude::*;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::TextStyle;
use glass_bench_ui::effects::Cmd;
use glass_bench_ui::parts::{PartState, PartStyle};

use crate::Id;
use crate::layout::Measurer;
use crate::tree::{B, FOCUSABLE, Kind, NIL, Node, Rich, RichRun, RichSeg, Tree};
use crate::ui::{DrawOp, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run<'a> {
    pub text: &'a str,
    pub part: Option<&'a str>,
    pub id: Option<Id>,
}

fn edges(v: [f32; 4]) -> Edges {
    Edges {
        left: v[3],
        top: v[0],
        right: v[1],
        bottom: v[2],
    }
}

impl B<'_> {
    pub fn part(mut self, name: &str) -> Self {
        let parts = self.t.parts;
        let Some(name) = parts.names().find(|n| *n == name) else {
            return self;
        };
        let style = parts.get(name).unwrap_or_default();
        self.t.part_names.push(name);
        let slot = self.t.part_names.len() as u32 - 1;
        let n = self.node();
        n.part = slot;
        for (own, set) in [
            (&mut n.w, style.width),
            (&mut n.h, style.height),
            (&mut n.max_w, style.max_width),
            (&mut n.max_h, style.max_height),
        ] {
            if let Some(v) = set {
                *own = v;
            }
        }
        let pad: [f32; 4] = {
            let line = style.edges();
            let pad = style.pad.unwrap_or([0.0; 4]);
            core::array::from_fn(|i| line[i] + pad[i])
        };
        let gap = style.gap.unwrap_or([0.0; 2]);
        let margin = style.margin.unwrap_or([0.0; 4]);
        if pad == [0.0; 4] && gap == [0.0; 2] && margin == [0.0; 4] {
            return self;
        }
        self.boxed(|b| {
            b.pad = edges(pad);
            b.gap = (gap[1], gap[0]);
            b.margin = edges(margin);
        })
    }

    pub fn named(self, name: &str) -> Self {
        if self.t.inspect {
            self.t.names.push((self.n, name.into()));
        }
        self
    }
}

impl Tree {
    pub fn text(&mut self, part: &str, text: &str) -> B<'_> {
        self.label(text).part(part)
    }

    pub fn rich(&mut self, part: &str, runs: &[Run<'_>]) -> B<'_> {
        let joined: String = runs.iter().map(|r| r.text).collect();
        let first = self.rich_runs.len() as u32;
        let mut at = 0u32;
        for r in runs {
            let name = r
                .part
                .and_then(|name| self.parts.names().find(|n| *n == name));
            let slot = match name {
                Some(name) => {
                    self.part_names.push(name);
                    self.part_names.len() as u32 - 1
                }
                None => NIL,
            };
            let len = r.text.len() as u32;
            self.rich_runs.push(RichRun {
                text: (at, len),
                part: slot,
                id: r.id.unwrap_or(Id::NONE),
            });
            at += len;
        }
        let mut b = self.label(&joined);
        b.node().rich = Rich {
            runs: (first, runs.len() as u32),
            segs: (0, 0),
        };
        b.part(part)
    }

    pub fn picture(&mut self, part: &str, source: Option<&str>) -> B<'_> {
        self.media(Kind::Picture, part, source.unwrap_or_default())
    }

    pub fn svg(&mut self, part: &str, name: &str) -> B<'_> {
        self.media(Kind::Svg, part, name)
    }

    fn media(&mut self, kind: Kind, part: &str, source: &str) -> B<'_> {
        let text = self.intern(source);
        let mut b = self.push(kind);
        b.node().text = text;
        b.part(part)
    }

    pub fn part_of(&self, n: &Node) -> Option<&'static str> {
        (n.part != NIL).then(|| self.part_names[n.part as usize])
    }

    pub(crate) fn part_text(&self, n: &Node, color: Color) -> Option<TextStyle> {
        let style = self.parts.get(self.part_of(n)?)?;
        style.text((n.lo > 0.0).then_some(n.lo), color)
    }
}

pub(crate) fn label_size(
    tree: &mut Tree,
    i: u32,
    style: TextStyle,
    avail: f32,
    meas: &mut dyn Measurer,
) -> (f32, f32) {
    let n = tree.nodes[i as usize];
    let text = tree.node_text(&n);
    let line = style.size * style.line_height;
    let ch = tree
        .part_of(&n)
        .and_then(|p| tree.parts.get(p)?.max_ch)
        .map(|count| {
            let zero = style.tracking(0.0).lines(1).width(100_000.0);
            count * meas.measure_styled("0", &zero).width
        });
    let room = avail.min(ch.unwrap_or(f32::INFINITY));
    let full = meas
        .measure_styled(text, &style.lines(1).width(100_000.0))
        .width;
    let rows = if full <= room + 0.01 || style.max_lines <= 1 {
        1
    } else {
        meas.measure_styled(text, &style.width(room))
            .lines
            .clamp(1, style.max_lines)
    };
    if n.rich.runs.1 > 0 {
        rich_segments(tree, i, &style, room, rows, meas);
    }
    if full <= room + 0.01 {
        return (full, line);
    }
    if style.max_lines <= 1 {
        return (room, line);
    }
    (room, rows as f32 * line)
}

fn rich_segments(
    tree: &mut Tree,
    i: u32,
    style: &TextStyle,
    room: f32,
    lines: usize,
    meas: &mut dyn Measurer,
) {
    let n = tree.nodes[i as usize];
    let base = n.text.0 as usize;
    let len = n.text.1 as usize;
    let text = tree.text[base..base + len].to_string();
    let broken = glass_bench_ui::break_lines(
        &mut crate::layout::MeasureAdapter(meas),
        &text,
        style.size,
        style.weight,
        room,
        lines,
    );
    let first =
        if n.rich.segs.1 > 0 && (n.rich.segs.0 + n.rich.segs.1) as usize == tree.rich_segs.len() {
            tree.rich_segs.truncate(n.rich.segs.0 as usize);
            n.rich.segs.0
        } else {
            tree.rich_segs.len() as u32
        };
    let line = style.size * style.line_height;
    for (row, span) in broken.iter().enumerate() {
        let mut x = 0.0f32;
        let mut at = span.start;
        while at < span.end {
            let run = (n.rich.runs.0..n.rich.runs.0 + n.rich.runs.1)
                .map(|r| (r, tree.rich_runs[r as usize]))
                .find(|(_, r)| (r.text.0 as usize) <= at && at < (r.text.0 + r.text.1) as usize);
            let Some((ri, r)) = run else {
                break;
            };
            let end = span.end.min((r.text.0 + r.text.1) as usize);
            if end <= at {
                break;
            }
            let w = meas
                .measure(&text[at..end], style.size, style.weight, f32::INFINITY)
                .0;
            tree.rich_segs.push(RichSeg {
                run: ri,
                text: (at as u32, (end - at) as u32),
                x,
                w,
                y: row as f32 * line,
                h: line,
            });
            x += w;
            at = end;
        }
    }
    tree.nodes[i as usize].rich.segs = (first, tree.rich_segs.len() as u32 - first);
}

impl Ui {
    fn part_state(&self, i: u32) -> PartState {
        let n = &self.tree.nodes[i as usize];
        let mut control = i;
        while control != NIL && self.tree.nodes[control as usize].flags & FOCUSABLE == 0 {
            control = self.tree.nodes[control as usize].parent;
        }
        let mut state = PartState::default();
        if control != NIL {
            let c = &self.tree.nodes[control as usize];
            state.selected = c.kind != Kind::Field && c.value >= 1.0;
            state.focus = control == i && self.keyed && self.focus() == Some(c.id);
        }
        let mut at = control;
        while at != NIL && !state.hover {
            let c = &self.tree.nodes[at as usize];
            state.hover = c.flags & FOCUSABLE != 0 && self.hovered() == c.id;
            at = c.parent;
        }
        let typing = n.container()
            && (i..n.end).any(|k| {
                let c = &self.tree.nodes[k as usize];
                c.kind == Kind::Field && self.text.is_focused(c.id.0 as u64)
            });
        state.focus |= typing;
        state
    }

    pub(crate) fn part_style(&self, i: u32) -> Option<PartStyle> {
        let name = self.tree.part_of(&self.tree.nodes[i as usize])?;
        Some(self.tree.parts.resolve(name, self.part_state(i)))
    }

    pub(crate) fn part_ink(&self, i: u32) -> Color {
        let mut at = i;
        while at != NIL {
            if let Some(c) = self.part_style(at).and_then(|s| s.color) {
                return c;
            }
            at = self.tree.nodes[at as usize].parent;
        }
        self.look.theme.paper
    }

    pub(crate) fn part_box(&mut self, i: u32) {
        let Some(style) = self.part_style(i) else {
            return;
        };
        let n = self.tree.nodes[i as usize];
        let r = n.rect;
        let radius = style.radius.unwrap_or(0.0).min(r.w.min(r.h) * 0.5);
        let alpha = |c: Color| c.fade(style.alpha.unwrap_or(1.0));
        if let (Some(c), Some(w)) = (style.halo, style.halo_width) {
            self.fill_op(r.inflate(w), radius + w, c);
        }
        if let Some(stops) = style.stops {
            self.ops.push(DrawOp::Stops {
                rect: r,
                radius,
                stops,
                angle: style.angle.unwrap_or(180.0),
            });
        }
        if let Some(c) = style.fill.filter(|_| n.kind != Kind::Picture) {
            self.fill_op(r, radius, alpha(c));
        }
        if let Some(c) = style.line {
            if let Some(width) = style.line_width.filter(|w| *w > 0.0) {
                self.ops.push(DrawOp::Fx(Cmd::Ring {
                    rect: r,
                    radius,
                    width,
                    color: c,
                }));
            }
            let [top, right, bottom, left] = style.line_edges.unwrap_or([0.0; 4]);
            for (rect, on) in [
                (Rect::new(r.x, r.y, r.w, top), top),
                (Rect::new(r.right() - right, r.y, right, r.h), right),
                (Rect::new(r.x, r.bottom() - bottom, r.w, bottom), bottom),
                (Rect::new(r.x, r.y, left, r.h), left),
            ] {
                if on > 0.0 {
                    self.fill_op(rect, 0.0, c);
                }
            }
        }
        if let (Some(c), Some(w)) = (style.bar, style.bar_width) {
            self.ops.push(DrawOp::PushClip(Rect::new(r.x, r.y, w, r.h)));
            self.fill_op(Rect::new(r.x, r.y, r.w.min(radius + w), r.h), radius, c);
            self.ops.push(DrawOp::PopClip);
        }
        if let (Some(color), Some(width)) = (style.outline, style.outline_width) {
            let grow = width + style.outline_offset.unwrap_or(0.0);
            self.ops.push(DrawOp::Fx(Cmd::Ring {
                rect: r.inflate(grow),
                radius: radius + grow,
                width,
                color,
            }));
        }
    }

    fn fill_op(&mut self, rect: Rect, radius: f32, color: Color) {
        self.ops.push(DrawOp::Rect {
            rect,
            radius,
            color,
        });
    }

    pub(crate) fn part_label(&mut self, i: u32) -> bool {
        let n = self.tree.nodes[i as usize];
        let ink = self.part_ink(i);
        let Some(style) = self.tree.part_text(&n, ink) else {
            return false;
        };
        self.part_box(i);
        if n.rich.segs.1 > 0 {
            let segs = n.rich.segs.0 as usize;
            for k in segs..segs + n.rich.segs.1 as usize {
                let seg = self.tree.rich_segs[k];
                let run = self.tree.rich_runs[seg.run as usize];
                let st = self.run_style(style, run.part, run.id).lines(1);
                self.tree_text_op(
                    n.rect.x + seg.x,
                    n.rect.y + seg.y,
                    n.text,
                    Some(seg.text),
                    st,
                );
            }
            return true;
        }
        let width = if style.max_lines > 1 {
            n.rect.w
        } else {
            n.rect.w + 1.0
        };
        self.tree_text_op(n.rect.x, n.rect.y, n.text, None, style.width(width));
        true
    }

    fn run_style(&self, base: TextStyle, part: u32, id: Id) -> TextStyle {
        if part == NIL {
            return base;
        }
        let name = self.tree.part_names[part as usize];
        let state = PartState {
            hover: !id.is_none() && self.hovered() == id,
            ..PartState::default()
        };
        let ps = self.tree.parts.resolve(name, state);
        TextStyle {
            weight: ps.weight.unwrap_or(base.weight),
            color: ps.color.unwrap_or(base.color),
            ..base
        }
    }

    pub(crate) fn part_media(&mut self, i: u32) {
        let n = self.tree.nodes[i as usize];
        let style = self.part_style(i).unwrap_or_default();
        let start = self.ops_text.len() as u32;
        let (a, len) = n.text;
        self.ops_text
            .push_str(&self.tree.text[a as usize..(a + len) as usize]);
        let radius = style
            .radius
            .unwrap_or(0.0)
            .min(n.rect.w.min(n.rect.h) * 0.5);
        let s = (start, len);
        self.ops.push(match n.kind {
            Kind::Svg => DrawOp::Svg {
                rect: n.rect,
                radius,
                color: self.part_ink(i),
                s,
            },
            _ => DrawOp::Picture {
                rect: n.rect,
                radius,
                back: style.fill.unwrap_or(Color::TRANSPARENT),
                s,
            },
        });
        self.part_box(i);
    }

    pub fn named_parts(&self) -> impl Iterator<Item = Shown<'_>> {
        self.tree.names.iter().map(|(i, name)| {
            let node = &self.tree.nodes[*i as usize];
            let ink = self.part_ink(*i);
            Shown {
                name,
                node,
                style: self.part_style(*i).unwrap_or_default(),
                ink,
                text: self.tree.part_text(node, ink),
            }
        })
    }
}

pub struct Shown<'a> {
    pub name: &'a str,
    pub node: &'a Node,
    pub style: PartStyle,
    pub ink: Color,
    pub text: Option<TextStyle>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tiles {
    pub first: usize,
    pub end: usize,
    pub before: f32,
    pub after: f32,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TileRows {
    pub id: Id,
    pub cols: usize,
    pub count: usize,
    pub gap: f32,
    pub top: f32,
    pub view: f32,
    pub scroll: Option<Id>,
    pub heights: Vec<Option<f32>>,
    pub built: (usize, usize),
}

impl TileRows {
    fn typical(&self) -> f32 {
        let known: Vec<f32> = self.heights.iter().flatten().copied().collect();
        if known.is_empty() {
            return 240.0;
        }
        known.iter().sum::<f32>() / known.len() as f32
    }

    pub fn window(&self, offset: f32) -> (usize, usize, f32, f32) {
        let rows = self.count.div_ceil(self.cols.max(1));
        let typical = self.typical();
        let height =
            |r: usize| self.heights.get(r).copied().flatten().unwrap_or(typical) + self.gap;
        let (from, to) = (offset - self.view, offset + self.view * 2.0);
        let mut y = self.top;
        let (mut first, mut end, mut before, mut after) = (0, 0, 0.0, 0.0);
        for r in 0..rows {
            let h = height(r);
            if y + h < from && r + 1 < rows {
                first = r + 1;
                before += h;
            } else if y <= to || r == first {
                end = r + 1;
            } else {
                after += h;
            }
            y += h;
        }
        (first, end.max(first), before, after)
    }
}

impl Tree {
    pub fn tiles(&mut self, id: Id, part: &str, count: usize, least: f32, w: Tiles) -> B<'_> {
        let mut b = self.grid(1).id(id).part(part).auto_fill(least);
        b.node().count = 1;
        b.node().hi = count as f32;
        b.node().aux = (w.first as f32, w.end as f32);
        b.boxed(|x| {
            x.pad.top += w.before;
            x.pad.bottom += w.after;
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(count: usize) -> TileRows {
        TileRows {
            cols: 3,
            count,
            gap: 10.0,
            view: 500.0,
            heights: vec![Some(190.0); 4],
            ..TileRows::default()
        }
    }

    #[test]
    fn a_tile_window_is_bounded_and_keeps_the_whole_height() {
        for offset in [0.0, 3000.0] {
            let few = rows(300).window(offset);
            let many = rows(9000).window(offset);
            assert_eq!(few.1 - few.0, many.1 - many.0);
            let shown = (many.1 - many.0) as f32 * 200.0;
            assert!((many.2 + many.3 + shown - 3000.0 * 200.0).abs() < 1.0);
            assert!(few.2 <= offset);
        }
        assert_eq!(rows(2).window(0.0), (0, 1, 0.0, 0.0));
        assert_eq!(rows(0).window(0.0), (0, 0, 0.0, 0.0));
    }
}
