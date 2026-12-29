use glass_bench_core::flow::Edges;
use glass_bench_core::prelude::*;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{FLATTEN_TOLERANCE_PX, Item, KIND_FILL, Painter, TextStyle};
use glass_bench_ui::effects::Cmd;
use glass_bench_ui::parts::{PartState, PartStyle, dash_segments, rounded_outline};
use glass_bench_ui::{
    ChartData, ChartKind, ChartLayout, ChartSeries, Skin, bar_chart, chart_cursor, chart_layout,
    chart_slot_at, chart_tip, chart_tip_width,
};
#[cfg(feature = "qr")]
use glass_bench_ui::{QrModules, paint_qr, qr_size};

use crate::Id;
use crate::layout::Measurer;
use crate::tree::{
    B, ChartSeriesSlot, ChartSlot, FOCUSABLE, Kind, NIL, Node, Rich, RichRun, RichSeg, Tree,
};
use crate::ui::{DrawOp, Ui};

#[cfg(feature = "qr")]
pub(crate) struct QrMemo {
    pub(crate) text: String,
    pub(crate) modules: Option<QrModules>,
    pub(crate) used: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run<'a> {
    pub text: &'a str,
    pub part: Option<&'a str>,
    pub id: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    Text(Run<'a>),
    Picture {
        part: &'a str,
        source: Option<&'a str>,
        id: Option<Id>,
    },
    Svg {
        part: &'a str,
        name: &'a str,
        id: Option<Id>,
    },
}

impl<'a> Piece<'a> {
    fn text(&self) -> Option<&'a str> {
        match self {
            Piece::Text(r) => Some(r.text),
            _ => None,
        }
    }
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
        let pieces: Vec<Piece<'_>> = runs.iter().map(|r| Piece::Text(*r)).collect();
        self.inline(part, &pieces)
    }

    pub fn inline(&mut self, part: &str, pieces: &[Piece<'_>]) -> B<'_> {
        let mut joined: String = pieces.iter().filter_map(Piece::text).collect();
        if joined.contains(['\n', '\t', '\r']) {
            joined = joined.replace(['\n', '\t', '\r'], " ");
        }
        let first = self.rich_runs.len() as u32;
        let mut at = 0u32;
        for piece in pieces {
            let (name, id, media, len) = match *piece {
                Piece::Text(r) => (r.part, r.id, None, r.text.len() as u32),
                Piece::Picture { part, source, id } => {
                    let source = self.intern(source.unwrap_or_default());
                    (Some(part), id, Some((Kind::Picture, source)), 0)
                }
                Piece::Svg { part, name, id } => {
                    let source = self.intern(name);
                    (Some(part), id, Some((Kind::Svg, source)), 0)
                }
            };
            let slot = self.part_slot(name);
            self.rich_runs.push(RichRun {
                text: (at, len),
                part: slot,
                id: id.unwrap_or(Id::NONE),
                media,
            });
            at += len;
        }
        let mut b = self.label(&joined);
        b.node().rich = Rich {
            runs: (first, pieces.len() as u32),
            segs: (0, 0),
        };
        b.part(part)
    }

    fn part_slot(&mut self, name: Option<&str>) -> u32 {
        match name.and_then(|name| self.parts.names().find(|n| *n == name)) {
            Some(name) => {
                self.part_names.push(name);
                self.part_names.len() as u32 - 1
            }
            None => NIL,
        }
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

    #[cfg(feature = "qr")]
    pub fn qr(&mut self, part: &str, text: &str) -> B<'_> {
        self.media(Kind::Qr, part, text)
    }

    pub fn chart(&mut self, part: &str, id: Id, data: &ChartData) -> B<'_> {
        let values = (self.chart_values.len() as u32, data.values.len() as u32);
        let labels = (self.chart_labels.len() as u32, data.labels.len() as u32);
        self.chart_values.extend_from_slice(data.values);
        for label in data.labels {
            let at = self.intern(label);
            self.chart_labels.push(at);
        }
        let series = (self.chart_series.len() as u32, data.series.len() as u32);
        for one in data.series {
            let name = self.intern(one.name);
            let values = (self.chart_values.len() as u32, one.values.len() as u32);
            self.chart_values.extend_from_slice(one.values);
            self.chart_series.push(ChartSeriesSlot {
                name,
                values,
                color: one.color,
            });
        }
        let order = (self.chart_order.len() as u32, data.tip_order.len() as u32);
        self.chart_order.extend_from_slice(data.tip_order);
        let slot = self.charts.len() as u32;
        self.charts.push(ChartSlot {
            values,
            labels,
            tight: data.tight,
            series,
            order,
            axis: data.axis,
            tip: data.tip,
            tip_widths: (0, 0),
        });
        let mut b = self.push(Kind::Chart);
        b.node().sel = slot;
        b.id(id).part(part)
    }

    pub fn part_of(&self, n: &Node) -> Option<&'static str> {
        (n.part != NIL).then(|| self.part_names[n.part as usize])
    }

    pub(crate) fn pad_of(&self, n: &Node) -> Edges {
        self.boxes
            .get(n.bx as usize)
            .map_or_else(|| edges([0.0; 4]), |b| b.pad)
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
    if n.rich.runs.1 > 0 {
        return inline_layout(tree, i, &style, room, meas);
    }
    let full = meas
        .measure_styled(text, &style.lines(1).width(100_000.0))
        .width;
    if full <= room + 0.01 {
        return (full, line);
    }
    if style.max_lines <= 1 {
        return (room, line);
    }
    let rows = meas
        .measure_styled(text, &style.width(room))
        .lines
        .clamp(1, style.max_lines);
    (room, rows as f32 * line)
}

struct Placed {
    segs: Vec<RichSeg>,
    row: usize,
    x: f32,
    widest: f32,
    limit: usize,
    room: f32,
    line: f32,
}

impl Placed {
    fn fits(&self, width: f32) -> bool {
        self.x + width <= self.room + 0.01
    }

    fn last_row(&self) -> bool {
        self.row + 1 >= self.limit
    }

    fn wrap(&mut self) {
        if self.x > 0.0 && !self.last_row() {
            self.row += 1;
            self.x = 0.0;
        }
    }

    fn put(&mut self, run: u32, text: (u32, u32), w: f32, h: f32, lead: f32) {
        let y = self.row as f32 * self.line + (self.line - h) * 0.5;
        let x = self.x + lead;
        match self.segs.last_mut() {
            Some(last)
                if text.1 > 0
                    && last.run == run
                    && last.y == y
                    && last.text.0 + last.text.1 == text.0 =>
            {
                last.text.1 += text.1;
                last.w = x + w - last.x;
            }
            _ => self.segs.push(RichSeg {
                run,
                text,
                x,
                w,
                y,
                h,
            }),
        }
        self.x = x + w;
        self.widest = self.widest.max(self.x);
    }
}

fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    text.split_inclusive([' ', '-']).map(move |w| {
        let start = at;
        at += w.len();
        (start, w)
    })
}

fn longest_prefix(text: &str, room: f32, mut width: impl FnMut(&str) -> f32) -> usize {
    let ends: Vec<usize> = text.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
    let fitting = ends.partition_point(|&end| width(&text[..end]) <= room + 0.01);
    fitting.checked_sub(1).map_or(0, |i| ends[i])
}

fn inline_layout(
    tree: &mut Tree,
    i: u32,
    style: &TextStyle,
    room: f32,
    meas: &mut dyn Measurer,
) -> (f32, f32) {
    let n = tree.nodes[i as usize];
    let base = n.text.0 as usize;
    let text = &tree.text[base..base + n.text.1 as usize];
    let line = style.size * style.line_height;
    let mut placed = Placed {
        segs: Vec::new(),
        row: 0,
        x: 0.0,
        widest: 0.0,
        limit: match style.max_lines {
            0 => usize::MAX,
            n => n,
        },
        room,
        line,
    };
    for r in n.rich.runs.0..n.rich.runs.0 + n.rich.runs.1 {
        let run = tree.rich_runs[r as usize];
        let part = (run.part != NIL)
            .then(|| tree.parts.get(tree.part_names[run.part as usize]))
            .flatten()
            .unwrap_or_default();
        if run.media.is_some() {
            let (w, h) = (part.width.unwrap_or(line), part.height.unwrap_or(line));
            let margin = part.margin.unwrap_or([0.0; 4]);
            if !placed.fits(margin[3] + w) {
                placed.wrap();
            }
            placed.put(r, (run.text.0, 0), w, h, margin[3]);
            placed.x += margin[1];
            continue;
        }
        let weight = part.weight.unwrap_or(style.weight);
        let mut width = |s: &str| meas.measure_editing_digits(s, style.size, weight, style.tabular);
        let start = run.text.0 as usize;
        for (at, word) in words(&text[start..start + run.text.1 as usize]) {
            let mut at = start + at;
            let mut word = word;
            if !placed.fits(width(word.trim_end())) {
                placed.wrap();
            }
            while !placed.fits(width(word.trim_end())) && !placed.last_row() {
                let mut cut = longest_prefix(word, placed.room - placed.x, &mut width);
                if cut == 0 && placed.x == 0.0 {
                    cut = word.chars().next().map_or(word.len(), char::len_utf8);
                }
                if cut > 0 {
                    let w = width(&word[..cut]);
                    placed.put(r, (at as u32, cut as u32), w, line, 0.0);
                    at += cut;
                    word = &word[cut..];
                }
                placed.row += 1;
                placed.x = 0.0;
            }
            if placed.x == 0.0 && placed.row > 0 && word.trim().is_empty() {
                continue;
            }
            if !word.is_empty() {
                let w = width(word);
                placed.put(r, (at as u32, word.len() as u32), w, line, 0.0);
            }
        }
    }
    let rows = placed.row + 1;
    let across = if rows > 1 {
        room
    } else {
        placed.widest.min(room)
    };
    let first =
        if n.rich.segs.1 > 0 && (n.rich.segs.0 + n.rich.segs.1) as usize == tree.rich_segs.len() {
            tree.rich_segs.truncate(n.rich.segs.0 as usize);
            n.rich.segs.0
        } else {
            tree.rich_segs.len() as u32
        };
    let pad = tree.pad_of(&n);
    let mut segs = placed.segs;
    for s in &mut segs {
        s.x += pad.left;
        s.y += pad.top;
    }
    tree.rich_segs.extend(segs);
    tree.nodes[i as usize].rich.segs = (first, tree.rich_segs.len() as u32 - first);
    (across, rows as f32 * line)
}

fn with_chart<R>(tree: &Tree, sel: u32, f: impl FnOnce(&ChartData) -> R) -> R {
    let slot = tree.charts[sel as usize];
    let range = |(start, len): (u32, u32)| start as usize..(start + len) as usize;
    let text = |at: (u32, u32)| &tree.text[range(at)];
    let labels: Vec<&str> = tree.chart_labels[range(slot.labels)]
        .iter()
        .map(|&at| text(at))
        .collect();
    let series: Vec<ChartSeries> = tree.chart_series[range(slot.series)]
        .iter()
        .map(|one| ChartSeries {
            name: text(one.name),
            values: &tree.chart_values[range(one.values)],
            color: one.color,
        })
        .collect();
    f(&ChartData {
        values: &tree.chart_values[range(slot.values)],
        labels: &labels,
        tight: slot.tight,
        series: &series,
        axis: slot.axis,
        tip: slot.tip,
        tip_order: &tree.chart_order[range(slot.order)],
        tip_widths: &tree.chart_values[range(slot.tip_widths)],
    })
}

fn hovered_slot(layout: &ChartLayout, at: (f32, f32)) -> Option<(usize, (f32, f32))> {
    chart_slot_at(layout, at.0, at.1).map(|slot| (slot, at))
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

    pub(crate) fn flat_track(&self, i: u32) -> Option<PartStyle> {
        let name = self.tree.part_of(&self.tree.nodes[i as usize])?;
        self.tree.parts.get(&format!("{name}_done"))
    }

    pub(crate) fn paint_flat_track(&mut self, i: u32) {
        let Some(done) = self.flat_track(i) else {
            return;
        };
        let n = self.tree.nodes[i as usize];
        let share = ((n.value - n.lo) / (n.hi - n.lo).max(f32::EPSILON)).clamp(0.0, 1.0);
        let rect = Rect::new(n.rect.x, n.rect.y, n.rect.w * share, n.rect.h);
        if let Some(c) = done.fill
            && rect.w > 0.0
        {
            self.fill_op(rect, done.radius.unwrap_or(0.0).min(rect.w * 0.5), c);
        }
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
            let dash = style.line_dash.filter(|d| d[0] + d[1] > 0.0);
            if let Some(width) = style.line_width.filter(|w| *w > 0.0) {
                match dash {
                    Some(dash) => {
                        let half = width * 0.5;
                        let outline = rounded_outline(
                            r.inflate(-half),
                            (radius - half).max(0.0),
                            FLATTEN_TOLERANCE_PX / self.scale.factor,
                        );
                        self.dash_ops(&outline, true, dash, width, c);
                    }
                    None => self.ops.push(DrawOp::Fx(Cmd::Ring {
                        rect: r,
                        radius,
                        width,
                        color: c,
                    })),
                }
            }
            let [top, right, bottom, left] = style.line_edges.unwrap_or([0.0; 4]);
            for (rect, on) in [
                (Rect::new(r.x, r.y, r.w, top), top),
                (Rect::new(r.right() - right, r.y, right, r.h), right),
                (Rect::new(r.x, r.bottom() - bottom, r.w, bottom), bottom),
                (Rect::new(r.x, r.y, left, r.h), left),
            ] {
                if on > 0.0 {
                    match dash {
                        Some(dash) => {
                            let (cx, cy) = rect.center();
                            let ends = if rect.w >= rect.h {
                                [(rect.x, cy), (rect.right(), cy)]
                            } else {
                                [(cx, rect.y), (cx, rect.bottom())]
                            };
                            self.dash_ops(&ends, false, dash, on, c);
                        }
                        None => self.fill_op(rect, 0.0, c),
                    }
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

    fn dash_ops(
        &mut self,
        path: &[(f32, f32)],
        closed: bool,
        dash: [f32; 2],
        width: f32,
        color: Color,
    ) {
        dash_segments(path, closed, dash, width, |a, b| {
            self.ops.push(DrawOp::Line { a, b, width, color });
        });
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
        let pad = self.tree.pad_of(&n);
        if n.rich.segs.1 > 0 {
            let segs = n.rich.segs.0 as usize;
            for k in segs..segs + n.rich.segs.1 as usize {
                let seg = self.tree.rich_segs[k];
                let run = self.tree.rich_runs[seg.run as usize];
                if let Some((kind, source)) = run.media {
                    let at = Rect::new(n.rect.x + seg.x, n.rect.y + seg.y, seg.w, seg.h);
                    self.inline_media(kind, source, run.part, at, ink);
                    continue;
                }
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
        let inner = (n.rect.w - pad.left - pad.right).max(0.0);
        let width = if style.max_lines > 1 {
            inner
        } else {
            inner + 1.0
        };
        self.tree_text_op(
            n.rect.x + pad.left,
            n.rect.y + pad.top,
            n.text,
            None,
            style.lines(style.max_lines.max(1)).width(width),
        );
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

    #[cfg(feature = "qr")]
    pub(crate) fn part_qr(&mut self, i: u32) {
        self.part_box(i);
        let n = self.tree.nodes[i as usize];
        let text = self.tree.node_text(&n);
        let at = match self.qr_memo.iter().position(|m| m.text == text) {
            Some(at) => at,
            None => {
                self.qr_memo.push(QrMemo {
                    text: text.into(),
                    modules: QrModules::new(text),
                    used: true,
                });
                self.qr_memo.len() - 1
            }
        };
        self.qr_memo[at].used = true;
        let Some(qr) = &self.qr_memo[at].modules else {
            return;
        };
        let (r, k) = (n.rect, self.scale.factor);
        let side = r.w.min(r.h);
        if side <= 0.0 {
            return;
        }
        let shown = qr_size(qr, side, k);
        let origin = (r.x + (r.w - shown) * 0.5, r.y + (r.h - shown) * 0.5);
        let mut p = Painter::new(self.scale.width_dp, self.scale.height_dp);
        p.push_alpha(n.alpha);
        paint_qr(&mut p, qr, origin, side, k);
        self.lift(p);
    }

    pub(crate) fn part_chart(&mut self, i: u32) {
        self.part_box(i);
        let n = self.tree.nodes[i as usize];
        let skin = Skin::new(self.look.theme);
        let hover = self.chart_hover(i);
        let mut p = Painter::new(self.scale.width_dp, self.scale.height_dp);
        p.push_alpha(n.alpha);
        with_chart(&self.tree, n.sel, |data| {
            let layout = chart_layout(&skin.theme, ChartKind::Bar, data, n.rect);
            if let Some((slot, _)) = hover.and_then(|at| hovered_slot(&layout, at)) {
                chart_cursor(&mut p, &layout, data, slot);
            }
            bar_chart(&mut p, &skin, &layout, data, None, 0.0);
        });
        self.lift(p);
    }

    pub(crate) fn measure_chart_tips(&mut self, meas: &mut dyn Measurer) {
        for sel in 0..self.tree.charts.len() {
            let Some(tip) = self.tree.charts[sel].tip else {
                continue;
            };
            let mut style =
                TextStyle::new(tip.text_size, self.look.theme.type_scale.regular, tip.text)
                    .lines(1);
            style.line_height = tip.line_h / tip.text_size;
            let widths: Vec<f32> = with_chart(&self.tree, sel as u32, |data| {
                (0..data.len())
                    .map(|i| {
                        chart_tip_width(data, i, &mut |s| meas.measure_styled(s, &style).width)
                    })
                    .collect()
            });
            let start = self.tree.chart_values.len() as u32;
            self.tree.charts[sel].tip_widths = (start, widths.len() as u32);
            self.tree.chart_values.extend(widths);
        }
    }

    pub(crate) fn part_chart_tip(&mut self, i: u32) {
        let Some(at) = self.chart_hover(i) else {
            return;
        };
        let n = self.tree.nodes[i as usize];
        let skin = Skin::new(self.look.theme);
        let mut p = Painter::new(self.scale.width_dp, self.scale.height_dp);
        p.push_alpha(n.alpha);
        with_chart(&self.tree, n.sel, |data| {
            let layout = chart_layout(&skin.theme, ChartKind::Bar, data, n.rect);
            if let Some((slot, at)) = hovered_slot(&layout, at) {
                chart_tip(&mut p, &skin, &layout, data, slot, at);
            }
        });
        self.lift(p);
    }

    fn lift(&mut self, p: Painter) {
        for item in p.items {
            match item {
                Item::Quad(q, _) => {
                    debug_assert_eq!(q.misc[2], KIND_FILL);
                    let [x, y, w, h] = q.rect;
                    let [r, g, b, a] = q.c0;
                    self.fill_op(Rect::new(x, y, w, h), q.misc[0], Color::new(r, g, b, a));
                }
                Item::Text(t) => self.text_op(t.x, t.y, &t.text, t.style),
                Item::Snapshot => {}
            }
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

    fn inline_media(&mut self, kind: Kind, source: (u32, u32), part: u32, rect: Rect, ink: Color) {
        let style = (part != NIL)
            .then(|| self.tree.parts.get(self.tree.part_names[part as usize]))
            .flatten()
            .unwrap_or_default();
        let start = self.ops_text.len() as u32;
        let (a, len) = source;
        self.ops_text
            .push_str(&self.tree.text[a as usize..(a + len) as usize]);
        let radius = style.radius.unwrap_or(0.0).min(rect.w.min(rect.h) * 0.5);
        let s = (start, len);
        self.ops.push(match kind {
            Kind::Svg => DrawOp::Svg {
                rect,
                radius,
                color: style.color.unwrap_or(ink),
                s,
            },
            _ => DrawOp::Picture {
                rect,
                radius,
                back: style.fill.unwrap_or(Color::TRANSPARENT),
                s,
            },
        });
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
