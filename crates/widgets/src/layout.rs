use glasswork_core::flow;
use glasswork_core::prelude::*;
use glasswork_core::{Color, Rect};
use glasswork_paint::{TextMeasurer, TextMetrics, TextStyle};
use glasswork_ui::{HeaderBarMetrics, Theme};

use crate::boxes::{BoxStyle, auto_fill_columns};
use crate::id::Id;
use crate::tree::{Align, Kind, NIL, Node, Role, Space, Tree, UNSET};

pub trait Measurer {
    fn measure(&mut self, text: &str, size: f32, weight: u16, max_w: f32) -> (f32, f32);

    fn measure_editing(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        self.measure(text, size, weight, f32::INFINITY).0
    }

    fn measure_editing_digits(&mut self, text: &str, size: f32, weight: u16, tabular: bool) -> f32 {
        let _ = tabular;
        self.measure_editing(text, size, weight)
    }

    fn lines_of(&mut self, text: &str, style: &TextStyle, height: f32) -> usize {
        let one = self
            .measure(text, style.size, style.weight, f32::INFINITY)
            .1;
        (height / one.max(1.0)).round().max(1.0) as usize
    }

    fn measure_styled(&mut self, text: &str, style: &TextStyle) -> TextMetrics {
        let max_w = style.max_width.unwrap_or(f32::INFINITY);
        let (width, height) = self.measure(text, style.size, style.weight, max_w);
        TextMetrics {
            width,
            height,
            lines: self.lines_of(text, style, height),
            truncated: false,
        }
    }
}

pub(crate) fn plain_style(size: f32, weight: u16, max_w: f32) -> TextStyle {
    let style = TextStyle::new(size, weight, glasswork_core::Color::WHITE);
    if max_w.is_finite() {
        style.width(max_w)
    } else {
        style.width(100000.0).lines(1)
    }
}

impl<T: TextMeasurer> Measurer for T {
    fn measure(&mut self, text: &str, size: f32, weight: u16, max_w: f32) -> (f32, f32) {
        if text.is_empty() {
            return (0.0, 0.0);
        }
        let m = self.measure_text(text, &plain_style(size, weight, max_w));
        (m.width, m.height)
    }

    fn measure_editing(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        glasswork_ui::TextMeasure::width(self, text, size, weight)
    }

    fn measure_editing_digits(&mut self, text: &str, size: f32, weight: u16, tabular: bool) -> f32 {
        glasswork_ui::TextMeasure::width_digits(self, text, size, weight, tabular)
    }

    fn measure_styled(&mut self, text: &str, style: &TextStyle) -> TextMetrics {
        self.measure_text(text, style)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FixedMeasure {
    pub advance: f32,
    pub line_height: f32,
}

impl Default for FixedMeasure {
    fn default() -> Self {
        FixedMeasure {
            advance: 0.5,
            line_height: 1.25,
        }
    }
}

impl Measurer for FixedMeasure {
    fn measure(&mut self, text: &str, size: f32, _weight: u16, max_w: f32) -> (f32, f32) {
        let chars = text.chars().count() as f32;
        let full = chars * size * self.advance;
        if !max_w.is_finite() || full <= max_w || max_w <= 0.0 {
            return (full, size * self.line_height);
        }
        let per = (max_w / (size * self.advance)).floor().max(1.0);
        let lines = (chars / per).ceil();
        (per * size * self.advance, lines * size * self.line_height)
    }
}

pub struct MeasureAdapter<'a>(pub &'a mut dyn Measurer);

impl glasswork_ui::TextMeasure for MeasureAdapter<'_> {
    fn width(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        self.0.measure_editing(text, size, weight)
    }

    fn width_digits(&mut self, text: &str, size: f32, weight: u16, tabular: bool) -> f32 {
        self.0.measure_editing_digits(text, size, weight, tabular)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub button_h: f32,
    pub button_pad: f32,
    pub control_h: f32,
    pub thumb: f32,
    pub track: f32,
    pub field_h: f32,
    pub seg_h: f32,
    pub char_w: f32,
    pub seg_pad: f32,
    pub seg_gap: f32,
    pub inset: f32,
    pub small_radius: f32,
    pub value_slider_w: f32,
    pub value_slider_narrow_w: f32,
    pub progress_h: f32,
    pub row_h: f32,
    pub text_body: f32,
    pub text_title: f32,
    pub text_hint: f32,
    pub text_button: f32,
    pub text_display: f32,
    pub text_caption: f32,
    pub line: f32,
    pub bold: u16,
    pub medium: u16,
    pub regular: u16,
    pub header: HeaderBarMetrics,
    pub mark_stack: f32,
    pub float_inset: f32,
    pub min_target: f32,
    pub menu_row_h: f32,
    pub menu_column_w: f32,
    pub menu_dim: f32,
    pub mark_size: f32,
    pub separator_h: f32,
}

impl Metrics {
    pub fn of(t: &Theme) -> Metrics {
        let min_touch = t.spacing.min_target;
        Metrics {
            xs: t.spacing.pill_gap * 0.5,
            sm: t.spacing.pill_gap,
            md: t.spacing.tab_pad * 0.5,
            lg: t.spacing.tab_pad,
            button_h: t.spacing.button_height.max(min_touch),
            button_pad: t.spacing.button_pad,
            control_h: t.slider.min_height.max(min_touch),
            thumb: t.slider.thumb_d,
            track: t.slider.track_h,
            field_h: t.text_input.min_height.max(min_touch),
            seg_h: t.segmented.height.max(min_touch),
            char_w: t.settings.char_w,
            seg_pad: t.segmented.pad,
            seg_gap: t.segmented.gap,
            inset: t.spacing.control_inset,
            small_radius: t.spacing.small_radius,
            value_slider_w: t.spacing.value_slider_w,
            value_slider_narrow_w: t.spacing.value_slider_narrow_w,
            progress_h: t.card.progress_height,
            row_h: t.spacing.tab_height.max(min_touch),
            text_body: t.type_scale.hint,
            text_title: t.type_scale.title,
            text_hint: t.type_scale.hint * 0.8,
            text_button: t.type_scale.button,
            text_display: t.type_scale.display,
            text_caption: t.type_scale.caption,
            line: t.type_scale.line_height,
            bold: t.type_scale.bold,
            medium: t.type_scale.medium,
            regular: t.type_scale.regular,
            header: t.header_bar_metrics(),
            mark_stack: t.segmented.mark_size + t.segmented.mark_gap,
            float_inset: t.segmented.float_inset,
            min_target: min_touch,
            menu_row_h: t.menu.row_h.max(min_touch),
            menu_column_w: t.menu.column_w,
            menu_dim: t.text.dim,
            mark_size: t.menu.mark_size,
            separator_h: t.menu.separator_h,
        }
    }

    pub fn space(&self, s: Space) -> f32 {
        match s {
            Space::None => 0.0,
            Space::Xs => self.xs,
            Space::Sm => self.sm,
            Space::Md => self.md,
            Space::Lg => self.lg,
        }
    }

    pub fn text_width(&self, chars: usize, role: Role) -> f32 {
        chars as f32 * self.text(role).0 * self.char_w
    }

    pub fn text(&self, role: Role) -> (f32, u16) {
        match role {
            Role::Body => (self.text_body, self.regular),
            Role::Title => (self.text_title, self.bold),
            Role::Hint => (self.text_hint, self.regular),
            Role::Button => (self.text_button, self.medium),
            Role::Display => (self.text_display, self.bold),
            Role::Caption => (self.text_caption, self.regular),
        }
    }
}

pub(crate) fn field_text(tree: &Tree, m: &Metrics, n: &Node) -> (f32, f32, f32) {
    let dressed = tree.part_text(n, glasswork_core::Color::WHITE);
    let size = dressed.map_or(if n.lo > 0.0 { n.lo } else { m.text_body }, |d| d.size);
    let line_h = size * dressed.map_or(m.line, |d| d.line_height);
    let pad = if dressed.is_some() { 0.0 } else { m.md };
    (size, line_h, pad)
}

pub(crate) fn field_style(tree: &Tree, m: &Metrics, n: &Node, color: Color) -> TextStyle {
    let (size, _, _) = field_text(tree, m, n);
    let (_, weight) = m.text(Role::Body);
    let mut style = TextStyle::new(size, weight, color)
        .lines(1)
        .keep_edge_spaces();
    if let Some(d) = tree.part_text(n, color) {
        style.family = d.family;
        style.line_height = d.line_height;
    }
    style
}

pub(crate) struct FieldMeasure<'a> {
    pub meas: &'a mut dyn Measurer,
    pub style: TextStyle,
}

impl glasswork_ui::TextMeasure for FieldMeasure<'_> {
    fn width(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        self.width_digits(text, size, weight, false)
    }

    fn width_digits(&mut self, text: &str, _size: f32, _weight: u16, tabular: bool) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let mut style = self.style.width(100_000.0);
        style.tabular |= tabular;
        self.meas.measure_styled(text, &style).width
    }
}

pub trait Offsets {
    fn offset(&self, id: Id) -> f32;

    fn at_end(&self, _id: Id) -> bool {
        true
    }
}

impl Offsets for () {
    fn offset(&self, _: Id) -> f32 {
        0.0
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Main {
    Fixed,
    Shrinks,
    Grows(f32),
    Basis(f32),
}

impl Main {
    fn same_kind(self, other: Main) -> bool {
        core::mem::discriminant(&self) == core::mem::discriminant(&other)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Flex(flow::FlexStyle),
    Grid { cols: usize, gap: (f32, f32) },
    Stack,
    Wrap { gap: (f32, f32) },
}

impl Shape {
    fn stack() -> Self {
        Shape::Stack
    }

    fn grid(cols: usize, gap: (f32, f32)) -> Self {
        Shape::Grid { cols, gap }
    }

    fn wrap(gap: (f32, f32)) -> Self {
        Shape::Wrap { gap }
    }

    fn run(self, area: flow::Area, items: &[flow::Item]) -> (Vec<Rect>, (f32, f32)) {
        match self {
            Shape::Flex(style) => flow::flex_fit(area, &style, items),
            Shape::Wrap { gap } => flow::flex_fit(
                area,
                &flow::FlexStyle::row()
                    .wrap()
                    .gaps(gap.0, gap.1)
                    .align_items(flow::Align::Start),
                items,
            ),
            Shape::Stack => {
                let style = flow::GridStyle::new(vec![flow::Track::MinFr(0.0, 1.0)])
                    .rows(vec![flow::Track::MinFr(0.0, 1.0)]);
                let cells: Vec<_> = items
                    .iter()
                    .map(|it| flow::GridItem::new(*it, flow::Placement::at(0, 0)))
                    .collect();
                flow::grid_fit(area, &style, &cells)
            }
            Shape::Grid { cols, gap } => {
                let style = flow::GridStyle::new(flow::repeat(cols, flow::Track::MinFr(0.0, 1.0)))
                    .gap(gap.0, gap.1);
                let cells: Vec<_> = items
                    .iter()
                    .map(|it| flow::GridItem::new(*it, flow::Placement::auto()))
                    .collect();
                flow::grid_fit(area, &style, &cells)
            }
        }
    }
}

fn fixed_dim(fixed: bool, len: f32) -> flow::Dim {
    if fixed {
        flow::Dim::Px(len)
    } else {
        flow::Dim::Auto
    }
}

struct FlowEntry {
    valid: bool,
    area: flow::Area,
    style: Shape,
    key: Vec<flow::Item>,
    rects: Vec<Rect>,
    size: (f32, f32),
}

impl Default for FlowEntry {
    fn default() -> Self {
        Self {
            valid: false,
            area: flow::Area::from(Rect::default()),
            style: Shape::Stack,
            key: Vec::new(),
            rects: Vec::new(),
            size: (0.0, 0.0),
        }
    }
}

#[derive(Default)]
pub struct FlowCache {
    entries: Vec<FlowEntry>,
    pool: Vec<Vec<flow::Item>>,
    mode_pool: Vec<Vec<Main>>,
    cursor: usize,
    pub solved: u32,
    pub reused: u32,
}

impl FlowCache {
    pub fn rewind(&mut self) {
        self.cursor = 0;
    }

    fn take_items(&mut self) -> Vec<flow::Item> {
        let mut v = self.pool.pop().unwrap_or_default();
        v.clear();
        v
    }

    fn give_items(&mut self, v: Vec<flow::Item>) {
        self.pool.push(v);
    }

    fn take_modes(&mut self) -> Vec<Main> {
        let mut v = self.mode_pool.pop().unwrap_or_default();
        v.clear();
        v
    }

    fn give_modes(&mut self, v: Vec<Main>) {
        self.mode_pool.push(v);
    }

    fn solve(&mut self, area: flow::Area, style: impl Into<Shape>, items: &[flow::Item]) -> usize {
        let style = style.into();
        if self.cursor == self.entries.len() {
            self.entries.push(FlowEntry::default());
        }
        let slot = self.cursor;
        self.cursor += 1;
        let e = &mut self.entries[slot];
        if e.valid && e.area == area && e.style == style && e.key == items {
            self.reused += 1;
            return slot;
        }
        e.key.clear();
        e.key.extend_from_slice(items);
        let (rects, size) = style.run(area, &e.key);
        e.rects = rects;
        e.size = size;
        e.area = area;
        e.style = style;
        e.valid = true;
        self.solved += 1;
        slot
    }

    fn rect(&self, slot: usize, k: usize) -> Rect {
        self.entries[slot].rects[k]
    }

    fn size(&self, slot: usize) -> (f32, f32) {
        self.entries[slot].size
    }

    fn extent(&self, slot: usize, x: f32, y: f32) -> (f32, f32) {
        let rects = &self.entries[slot].rects;
        let right = rects.iter().map(|r| r.x + r.w).fold(x, f32::max);
        let bottom = rects.iter().map(|r| r.y + r.h).fold(y, f32::max);
        (right - x, bottom - y)
    }
}

impl From<flow::FlexStyle> for Shape {
    fn from(s: flow::FlexStyle) -> Self {
        Shape::Flex(s)
    }
}

pub struct Layout<'a> {
    pub tree: &'a mut Tree,
    pub m: &'a Metrics,
    pub meas: &'a mut dyn Measurer,
    pub offsets: &'a dyn Offsets,
}

const TEXT_FIT: f32 = 0.98;

fn set(v: f32) -> bool {
    v != UNSET
}

fn clamp_axis(v: f32, lo: f32, hi: f32) -> f32 {
    let mut v = v;
    if set(hi) {
        v = v.min(hi);
    }
    if set(lo) {
        v = v.max(lo);
    }
    v
}

impl<'a> Layout<'a> {
    pub fn run(&mut self) {
        if self.tree.nodes.is_empty() {
            return;
        }
        self.tree.flow.rewind();
        let inset = self.tree.inset;
        let (w, h) = (self.tree.width, self.tree.height);
        let rw = (w - inset[0] - inset[2]).max(0.0);
        let rh = (h - inset[1] - inset[3]).max(0.0);
        self.measure(0, rw, rh);
        self.place(0, Rect::new(inset[0], inset[1], rw, rh));
    }

    fn child_ids(&self, i: u32) -> (u32, u32) {
        (self.tree.nodes[i as usize].first, i)
    }

    fn boxed(&self, n: &Node) -> Option<BoxStyle> {
        (n.bx != NIL).then(|| self.tree.boxes[n.bx as usize])
    }

    fn pads(&self, n: &Node) -> flow::Edges {
        if n.flags & crate::tree::HEADER != 0 {
            return flow::Edges::xy(self.m.header.pad, 0.0);
        }
        if n.flags & crate::tree::FLOATING != 0 {
            return flow::Edges::all(self.m.float_inset);
        }
        let own = flow::Edges::xy(self.m.space(n.pad_x), self.m.space(n.pad_y));
        match self.boxed(n) {
            Some(b) => flow::Edges {
                left: own.left + b.pad.left,
                top: own.top + b.pad.top,
                right: own.right + b.pad.right,
                bottom: own.bottom + b.pad.bottom,
            },
            None => own,
        }
    }

    fn gaps(&self, n: &Node) -> (f32, f32) {
        let own = self.m.space(n.gap);
        self.boxed(n)
            .map_or((own, own), |b| (own + b.gap.0, own + b.gap.1))
    }

    fn next(&self, c: u32) -> u32 {
        self.tree.nodes[c as usize].next
    }

    pub fn measure(&mut self, i: u32, aw: f32, ah: f32) -> (f32, f32) {
        {
            let n = &self.tree.nodes[i as usize];
            if n.memo_ok && n.memo == (aw, ah) {
                return n.size;
            }
        }
        let n = self.tree.nodes[i as usize];
        let pad = self.pads(&n);
        let (px, py) = (pad.left + pad.right, pad.top + pad.bottom);
        let cap_w = if set(n.w) { n.w } else { aw };
        let fixed_h = if n.flags & crate::tree::HEADER != 0 {
            self.m.header.height
        } else {
            n.h
        };
        let cap_h = if set(fixed_h) { fixed_h } else { ah };
        let cap_w = clamp_axis(cap_w, UNSET, n.max_w);
        let cap_h = clamp_axis(cap_h, UNSET, n.max_h);
        let iw = (cap_w - px).max(0.0);
        let ih = (cap_h - py).max(0.0);
        let (cw, ch) = self.content(i, &n, iw, ih);
        let mut w = if set(n.w) { n.w } else { cw + px };
        let mut h = if set(fixed_h) { fixed_h } else { ch + py };
        if let Some(ratio) = self.boxed(&n).and_then(|b| b.aspect)
            && !set(fixed_h)
        {
            if !set(n.w) && aw.is_finite() {
                w = clamp_axis(aw, n.min_w, n.max_w);
            }
            h = w / ratio;
        }
        w = clamp_axis(w, n.min_w, n.max_w);
        h = clamp_axis(h, n.min_h, n.max_h);
        let node = &mut self.tree.nodes[i as usize];
        node.size = (w, h);
        node.memo = (aw, ah);
        node.memo_ok = true;
        (w, h)
    }

    fn content(&mut self, i: u32, n: &Node, iw: f32, ih: f32) -> (f32, f32) {
        match n.kind {
            Kind::Col | Kind::Row => self.flow_axis(i, n, iw, ih, None),
            Kind::Stack | Kind::Dialog => self.stack(i, n, iw, ih, None),
            Kind::Menu => {
                if n.first == NIL {
                    (0.0, 0.0)
                } else {
                    self.measure(n.first, iw, ih)
                }
            }
            Kind::Grid => self.grid(n, iw, ih, None),
            Kind::Wrap => self.wrap(i, n, iw, ih, None),
            Kind::Spacer => (0.0, 0.0),
            Kind::Picture | Kind::Svg | Kind::Qr => (0.0, 0.0),
            Kind::Chart => (if iw.is_finite() { iw } else { 0.0 }, 0.0),
            Kind::Label
                if self
                    .tree
                    .part_text(n, glasswork_core::Color::WHITE)
                    .is_some() =>
            {
                let style = self
                    .tree
                    .part_text(n, glasswork_core::Color::WHITE)
                    .expect("checked");
                crate::parted::label_size(self.tree, i, style, iw, self.meas)
            }
            Kind::Label => {
                let (role_size, weight) = self.m.text(n.role);
                let size = if n.lo > 0.0 { n.lo } else { role_size };
                if n.flags & crate::tree::WRAP != 0 && iw.is_finite() {
                    return self.wrapped_label(i, n, iw, size, weight);
                }
                let text = &self.tree.text[n.text.0 as usize..(n.text.0 + n.text.1) as usize];
                let (w, h) = self.meas.measure(text, size, weight, iw);
                if n.flags & crate::tree::BADGE != 0 {
                    return (
                        w + self.m.md * 2.0,
                        h.max(size * self.m.line) + self.m.xs * 2.0,
                    );
                }
                (w, h.max(size * self.m.line))
            }
            Kind::Button => {
                let text = &self.tree.text[n.text.0 as usize..(n.text.0 + n.text.1) as usize];
                let (size, weight) = self.m.text(Role::Button);
                let (w, _) = self.meas.measure(text, size, weight, f32::INFINITY);
                (w + self.m.button_pad * 2.0, self.m.button_h)
            }
            Kind::Toggle => (self.m.thumb * 2.4, self.m.thumb * 1.4),
            Kind::Slider => (
                if iw.is_finite() {
                    iw
                } else {
                    self.m.control_h * 8.0
                },
                self.m.control_h,
            ),
            Kind::Segmented => {
                let text = &self.tree.text[n.text.0 as usize..(n.text.0 + n.text.1) as usize];
                let (size, weight) = self.m.text(Role::Button);
                let mut w = 0.0f32;
                for part in text.split('\n') {
                    let (mut tw, _) = self.meas.measure(part, size, weight, f32::INFINITY);
                    if n.flags & crate::tree::STEPPER != 0 {
                        tw += size + self.m.xs;
                    }
                    w = w.max(tw + self.m.seg_pad * 2.0);
                }
                let w =
                    w * n.count.max(1) as f32 + self.m.seg_gap * n.count.saturating_sub(1) as f32;
                let marks = if n.flags & crate::tree::MARKS != 0 {
                    self.m.mark_stack
                } else {
                    0.0
                };
                (w, self.m.seg_h + marks)
            }
            Kind::Field => {
                let (_, line_h, pad) = field_text(self.tree, self.m, n);
                (
                    if iw.is_finite() {
                        iw
                    } else {
                        self.m.field_h * 8.0
                    },
                    if n.count > 0 {
                        n.count as f32 * line_h + pad * 2.0
                    } else {
                        self.m.field_h
                    },
                )
            }
            Kind::Progress => (
                if iw.is_finite() {
                    iw
                } else {
                    self.m.control_h * 4.0
                },
                self.m.progress_h,
            ),
            Kind::Custom | Kind::ScrollIndicator => (0.0, 0.0),
            Kind::Glyph => match n.sel {
                crate::tree::GLYPH_SPARK => (self.m.control_h * 4.0, self.m.control_h * 0.5),
                crate::tree::GLYPH_RULE => (0.0, self.m.separator_h),
                crate::tree::GLYPH_CHECK | crate::tree::GLYPH_RADIO | crate::tree::GLYPH_ICON => {
                    (self.m.menu_column_w, self.m.mark_size)
                }
                crate::tree::GLYPH_CHEVRON => (self.m.thumb * 0.4, self.m.thumb * 0.7),
                crate::tree::GLYPH_DOT => (self.m.thumb * 0.5, self.m.thumb * 0.5),
                crate::tree::GLYPH_METER => (self.m.thumb * 2.0, self.m.thumb),
                crate::tree::GLYPH_BUSY => (self.m.thumb * 2.4, self.m.thumb * 0.6),
                crate::tree::GLYPH_MARK => match crate::tree::Mark::of(n.count) {
                    crate::tree::Mark::Lock => (18.0, 22.0),
                    crate::tree::Mark::Hd => (38.0, 24.0),
                    crate::tree::Mark::Star => (26.0, 26.0),
                },
                _ => (self.m.thumb * 1.4, self.m.thumb * 1.4),
            },
            Kind::Scroll => {
                let first = n.first;
                let (cw, ch) = if first == NIL {
                    (0.0, 0.0)
                } else {
                    self.measure(first, iw, f32::INFINITY)
                };
                (cw, if ih.is_finite() { ih } else { ch })
            }
            Kind::VGrid => {
                let rows = (n.value / n.aux.1).ceil();
                let total = (rows * n.aux.0 - self.m.space(n.gap)).max(0.0);
                (if iw.is_finite() { iw } else { 0.0 }, total)
            }
            Kind::VList => {
                let total = n.value * n.aux.0;
                (
                    if iw.is_finite() { iw } else { 0.0 },
                    if ih.is_finite() { ih.min(total) } else { total },
                )
            }
        }
    }

    fn main_cross(horizontal: bool, w: f32, h: f32) -> (f32, f32) {
        if horizontal { (w, h) } else { (h, w) }
    }

    fn wrapped_label(
        &mut self,
        i: u32,
        n: &Node,
        avail: f32,
        size: f32,
        weight: u16,
    ) -> (f32, f32) {
        let orig = if n.aux.1 > 0.0 {
            (n.aux.0 as u32, n.aux.1 as u32)
        } else {
            self.tree.nodes[i as usize].aux = (n.text.0 as f32, n.text.1 as f32);
            n.text
        };
        let (full, hard) = {
            let text = &self.tree.text[orig.0 as usize..(orig.0 + orig.1) as usize];
            (
                self.meas.measure(text, size, weight, f32::INFINITY).0,
                text.contains('\n'),
            )
        };
        if !hard && full <= avail {
            self.tree.nodes[i as usize].text = orig;
            return ((full / TEXT_FIT + 0.5).min(avail), size * self.m.line);
        }
        let text = self.tree.text[orig.0 as usize..(orig.0 + orig.1) as usize].to_string();
        let lines = glasswork_ui::break_lines(
            &mut MeasureAdapter(self.meas),
            &text,
            size,
            weight,
            avail,
            n.count.max(1) as usize,
        );
        let mut widest = 0.0f32;
        for l in &lines {
            widest = widest.max(
                self.meas
                    .measure(&text[l.clone()], size, weight, f32::INFINITY)
                    .0,
            );
        }
        let start = self.tree.text.len() as u32;
        for (k, l) in lines.iter().enumerate() {
            if k > 0 {
                self.tree.text.push('\n');
            }
            self.tree.text.push_str(&text[l.clone()]);
        }
        let joined_len = self.tree.text.len() as u32 - start;
        self.tree.nodes[i as usize].text = (start, joined_len);
        (widest.min(avail), lines.len() as f32 * size * self.m.line)
    }

    fn flow_item(
        horizontal: bool,
        cn: &Node,
        size: (f32, f32),
        parent: &Node,
        mode: Main,
        own_box: Option<BoxStyle>,
    ) -> flow::Item {
        let (cw, ch) = size;
        let nat_cross = if horizontal { ch } else { cw };
        let fixed_cross = if horizontal { set(cn.h) } else { set(cn.w) };
        let own = if horizontal { cn.self_y } else { cn.self_x };
        let align = if own == Align::Inherit {
            parent.cross
        } else {
            own
        };
        let cross = if fixed_cross {
            flow::Dim::Px(nat_cross)
        } else {
            flow::Dim::Auto
        };
        let (main_dim, grow, shrink) = match mode {
            Main::Fixed => (flow::Dim::Px(if horizontal { cw } else { ch }), 0.0, 0.0),
            Main::Shrinks => (flow::Dim::Auto, 0.0, 1.0),
            Main::Grows(share) => (flow::Dim::Px(0.0), share, 0.0),
            Main::Basis(share) => (flow::Dim::Px(cn.w), share, 1.0),
        };
        let (width, height) = if horizontal {
            (main_dim, cross)
        } else {
            (cross, main_dim)
        };
        let mut item = flow::Item::auto(cw, ch);
        let boxed = parent.bx != NIL || own_box.is_some();
        if (boxed || parent.flags & crate::tree::HEADER != 0) && set(cn.max_w) {
            item.max.0 = cn.max_w;
        }
        if let Some(b) = own_box {
            item = item.margin(b.margin);
        }
        item.width(width)
            .height(height)
            .grow(grow)
            .shrink(shrink)
            .align_self(flow_align(align))
    }

    fn measure_axis(&mut self, c: u32, horizontal: bool, main: f32, cross: f32) -> (f32, f32) {
        if horizontal {
            self.measure(c, main, cross)
        } else {
            self.measure(c, cross, main)
        }
    }

    fn flow_axis(&mut self, i: u32, n: &Node, iw: f32, ih: f32, place: Option<Rect>) -> (f32, f32) {
        let horizontal = n.kind == Kind::Row;
        let (amain, across) = Self::main_cross(horizontal, iw, ih);
        let bounded = amain.is_finite();
        let gap = if n.flags & crate::tree::HEADER != 0 {
            self.m.header.gap
        } else {
            let (x, y) = self.gaps(n);
            if horizontal { x } else { y }
        };
        let justify = self.boxed(n).map_or(flow::Justify::Start, |b| b.justify);
        let style = flow::FlexStyle::row()
            .direction(if horizontal {
                flow::Direction::Row
            } else {
                flow::Direction::Column
            })
            .justify(justify)
            .gap(gap);
        let mut flex_total = 0.0f32;
        let mut c = n.first;
        while c != NIL {
            let cn = &self.tree.nodes[c as usize];
            if cn.flex > 0.0 && bounded {
                flex_total += cn.flex;
            }
            c = cn.next;
        }
        let mut items = self.tree.flow.take_items();
        let mut modes = self.tree.flow.take_modes();
        let mut c = n.first;
        while c != NIL {
            let cn = self.tree.nodes[c as usize];
            let shrinks = horizontal
                && bounded
                && (cn.kind == Kind::Label && cn.flags & crate::tree::WRAP != 0
                    || self.boxed(&cn).is_some_and(|b| b.shrink));
            let share = if n.flags & crate::tree::HEADER != 0 {
                cn.flex
            } else {
                cn.flex / flex_total
            };
            let basis = shrinks && set(cn.w);
            let (mode, size) = if cn.flex > 0.0 && basis {
                let size = self.measure_axis(c, horizontal, amain, across);
                (Main::Basis(share), size)
            } else if cn.flex > 0.0 && bounded {
                (Main::Grows(share), (0.0, 0.0))
            } else {
                let size = self.measure_axis(c, horizontal, amain, across);
                (if shrinks { Main::Shrinks } else { Main::Fixed }, size)
            };
            let own = self.boxed(&cn);
            items.push(Self::flow_item(horizontal, &cn, size, n, mode, own));
            modes.push(mode);
            c = cn.next;
        }
        let main_area = |main: Option<f32>, cross: Option<f32>| {
            let (w, h) = if horizontal {
                (main, cross)
            } else {
                (cross, main)
            };
            flow::Area::fit(0.0, 0.0, w, h)
        };
        let phase_area = main_area(bounded.then_some(amain), None);
        for pass in [Main::Shrinks, Main::Grows(0.0)] {
            if !modes.iter().any(|m| m.same_kind(pass)) {
                continue;
            }
            let slot = self.tree.flow.solve(phase_area, style, &items);
            let mut c = n.first;
            let mut k = 0;
            while c != NIL {
                let next = self.next(c);
                if modes[k].same_kind(pass) {
                    let rect = self.tree.flow.rect(slot, k);
                    let main = if horizontal { rect.w } else { rect.h };
                    let size = self.measure_axis(c, horizontal, main, across);
                    let cn = self.tree.nodes[c as usize];
                    let own = self.boxed(&cn);
                    items[k] = match pass {
                        Main::Shrinks => {
                            let size = if set(cn.w) { (main, size.1) } else { size };
                            Self::flow_item(horizontal, &cn, size, n, Main::Fixed, own)
                        }
                        _ => Self::flow_item(
                            horizontal,
                            &cn,
                            if horizontal {
                                (0.0, size.1)
                            } else {
                                (size.0, 0.0)
                            },
                            n,
                            modes[k],
                            own,
                        ),
                    };
                    if matches!(pass, Main::Shrinks) {
                        modes[k] = Main::Fixed;
                    }
                }
                k += 1;
                c = next;
            }
        }
        let has_grow = flex_total > 0.0 || (bounded && justify != flow::Justify::Start);
        let area = match place {
            Some(r) => flow::Area::from(r),
            None => main_area(has_grow.then_some(amain), None),
        };
        let slot = self.tree.flow.solve(area, style, &items);
        let size = self.tree.flow.size(slot);
        if let Some(r) = place {
            let cross_len = if horizontal { r.h } else { r.w };
            let mut c = n.first;
            let mut k = 0;
            while c != NIL {
                let rect = self.tree.flow.rect(slot, k);
                let next = self.next(c);
                if horizontal {
                    self.measure(c, rect.w, cross_len);
                } else {
                    self.measure(c, cross_len, rect.h);
                }
                self.place(c, rect);
                k += 1;
                c = next;
            }
        }
        self.tree.flow.give_items(items);
        self.tree.flow.give_modes(modes);
        let _ = i;
        size
    }

    fn stack(&mut self, i: u32, n: &Node, iw: f32, ih: f32, place: Option<Rect>) -> (f32, f32) {
        let dialog = n.kind == Kind::Dialog;
        let default = if dialog {
            Align::Center
        } else {
            Align::Stretch
        };
        let mut items = self.tree.flow.take_items();
        let mut c = n.first;
        while c != NIL {
            let cn = self.tree.nodes[c as usize];
            let own = self.boxed(&cn);
            let inset = own.and_then(|b| b.inset);
            let room = |avail: f32, a: Option<f32>, b: Option<f32>| {
                (avail - a.unwrap_or(0.0) - b.unwrap_or(0.0)).max(0.0)
            };
            let (cw, ch) = match inset {
                Some(i) => self.measure(c, room(iw, i.left, i.right), room(ih, i.top, i.bottom)),
                None => self.measure(c, iw, ih),
            };
            let pick = |own: Align| flow_align(if own == Align::Inherit { default } else { own });
            let mut item = flow::Item::auto(cw, ch);
            if let Some(i) = inset {
                item = item.absolute(i);
            }
            if let Some(b) = own {
                item = item.margin(b.margin);
            }
            items.push(
                item.width(fixed_dim(set(cn.w), cw))
                    .height(fixed_dim(set(cn.h), ch))
                    .shrink(0.0)
                    .justify_self(pick(cn.self_x))
                    .align_self(pick(cn.self_y)),
            );
            c = cn.next;
        }
        let area = match place {
            Some(r) => flow::Area::from(r),
            None => flow::Area::fit(
                0.0,
                0.0,
                (dialog && iw.is_finite()).then_some(iw),
                (dialog && ih.is_finite()).then_some(ih),
            ),
        };
        let slot = self.tree.flow.solve(area, Shape::stack(), &items);
        self.tree.flow.give_items(items);
        self.place_slot(n, slot, place.is_some());
        let _ = i;
        self.tree.flow.size(slot)
    }

    fn menu(&mut self, i: u32, n: &Node, win: Rect) {
        if n.first == NIL {
            self.tree.nodes[i as usize].rect = Rect::new(win.x, win.y, 0.0, 0.0);
            return;
        }
        let (cw, ch) = self.measure(n.first, win.w, win.h);
        let gap = if self.tree.nodes[n.first as usize].square_top {
            0.0
        } else {
            self.m.xs
        };
        let anchor = self
            .tree
            .nodes
            .get(n.anchor as usize)
            .map_or(win, |a| a.rect);
        let mut y = anchor.bottom() + gap;
        if y + ch > win.bottom() {
            y = anchor.y - gap - ch;
        }
        let y = y.clamp(win.y, (win.bottom() - ch).max(win.y));
        let x = (anchor.right() - cw).min(win.right() - cw).max(win.x);
        let panel = Rect::new(x, y, cw, ch);
        self.tree.nodes[i as usize].rect = panel;
        self.place(n.first, panel);
    }

    fn place_slot(&mut self, n: &Node, slot: usize, placing: bool) {
        if !placing {
            return;
        }
        let mut c = n.first;
        let mut k = 0;
        while c != NIL {
            let next = self.next(c);
            let rect = self.tree.flow.rect(slot, k);
            self.place(c, rect);
            k += 1;
            c = next;
        }
    }

    fn grid(&mut self, n: &Node, iw: f32, ih: f32, place: Option<Rect>) -> (f32, f32) {
        let gap = self.gaps(n);
        let cols = match self.boxed(n).and_then(|b| b.least_column(iw)) {
            Some(least) if iw.is_finite() => auto_fill_columns(iw, least, gap.0) as u32,
            _ => n.count.max(1),
        };
        let width = if iw.is_finite() {
            iw
        } else {
            gap.0 * (cols - 1) as f32
        };
        let (x, y) = place.map_or((0.0, 0.0), |r| (r.x, r.y));
        let area = flow::Area::fit(x, y, Some(width), None);
        let shape = Shape::grid(cols as usize, gap);
        let mut items = self.tree.flow.take_items();
        let mut c = n.first;
        while c != NIL {
            items.push(flow::Item::auto(0.0, 0.0).shrink(0.0));
            c = self.next(c);
        }
        let slot = self.tree.flow.solve(area, shape, &items);
        let mut c = n.first;
        let mut k = 0;
        while c != NIL {
            let cell_w = self.tree.flow.rect(slot, k).w;
            let (cw, ch) = self.measure(c, cell_w, ih);
            items[k] = flow::Item::auto(cw, ch).shrink(0.0);
            let own = self.tree.nodes[c as usize].self_y;
            if own != Align::Inherit {
                items[k] = items[k].align_self(flow_align(own));
            }
            k += 1;
            c = self.next(c);
        }
        let slot = self.tree.flow.solve(area, shape, &items);
        self.tree.flow.give_items(items);
        self.place_slot(n, slot, place.is_some());
        self.tree.flow.size(slot)
    }

    fn wrap(&mut self, i: u32, n: &Node, iw: f32, ih: f32, place: Option<Rect>) -> (f32, f32) {
        let gap = self.gaps(n);
        let mut items = self.tree.flow.take_items();
        let mut c = n.first;
        while c != NIL {
            let (cw, ch) = self.measure(c, iw, ih);
            items.push(
                flow::Item::auto(cw, ch)
                    .width(flow::Dim::Px(cw))
                    .height(flow::Dim::Px(ch))
                    .shrink(0.0),
            );
            c = self.next(c);
        }
        let (x, y) = place.map_or((0.0, 0.0), |r| (r.x, r.y));
        let area = flow::Area::fit(x, y, iw.is_finite().then_some(iw), None);
        let slot = self.tree.flow.solve(area, Shape::wrap(gap), &items);
        self.tree.flow.give_items(items);
        self.place_slot(n, slot, place.is_some());
        let _ = i;
        self.tree.flow.extent(slot, x, y)
    }

    pub fn place(&mut self, i: u32, rect: Rect) {
        let dx = self.tree.nodes[i as usize].dx;
        let rect = Rect::new(rect.x + dx, rect.y, rect.w, rect.h);
        self.tree.nodes[i as usize].rect = rect;
        let n = self.tree.nodes[i as usize];
        let pad = self.pads(&n);
        let inner = Rect::new(
            rect.x + pad.left,
            rect.y + pad.top,
            (rect.w - pad.left - pad.right).max(0.0),
            (rect.h - pad.top - pad.bottom).max(0.0),
        );
        match n.kind {
            Kind::Col | Kind::Row => {
                self.flow_axis(i, &n, inner.w, inner.h, Some(inner));
            }
            Kind::Stack | Kind::Dialog => {
                self.stack(i, &n, inner.w, inner.h, Some(inner));
            }
            Kind::Menu => {
                self.menu(i, &n, inner);
            }
            Kind::Grid => {
                self.grid(&n, inner.w, inner.h, Some(inner));
            }
            Kind::Wrap => {
                self.wrap(i, &n, inner.w, inner.h, Some(inner));
            }
            Kind::Scroll => {
                if n.first != NIL {
                    let across = n.count == 1;
                    let (cw, ch) = if across {
                        self.measure(n.first, f32::INFINITY, inner.h)
                    } else {
                        self.measure(n.first, inner.w, f32::INFINITY)
                    };
                    let from_end = !across && self.boxed(&n).is_some_and(|b| b.from_end);
                    let off = if n.flags & crate::tree::OFFSET != 0 {
                        n.value
                    } else if from_end && self.offsets.at_end(n.id) {
                        (ch - inner.h).max(0.0)
                    } else {
                        self.offsets.offset(n.id)
                    };
                    let short = if from_end {
                        (inner.h - ch).max(0.0)
                    } else {
                        0.0
                    };
                    let (aux, at) = if across {
                        (
                            (cw, inner.w),
                            Rect::new(inner.x - off, inner.y, cw, inner.h),
                        )
                    } else {
                        (
                            (ch, inner.h),
                            Rect::new(inner.x, inner.y + short - off, inner.w.max(cw), ch),
                        )
                    };
                    self.tree.nodes[i as usize].aux = aux;
                    self.place(n.first, at);
                }
            }
            Kind::VGrid => {
                let (pitch, cols) = (n.aux.0, n.aux.1 as u32);
                let gap = self.m.space(n.gap);
                let w = ((inner.w - gap * (cols - 1) as f32) / cols as f32).max(0.0);
                let h = (pitch - gap).max(0.0);
                let mut k = n.count;
                let mut c = n.first;
                while c != NIL {
                    let x = inner.x + (k % cols) as f32 * (w + gap);
                    let y = inner.y + (k / cols) as f32 * pitch;
                    let next = self.next(c);
                    self.measure(c, w, h);
                    self.place(c, Rect::new(x, y, w, h));
                    k += 1;
                    c = next;
                }
            }
            Kind::VList => {
                let row = n.aux.0;
                let h = (row - n.step).max(0.0);
                let off = self.offsets.offset(n.id);
                let mut k = n.count;
                let mut c = n.first;
                while c != NIL {
                    let y = inner.y + k as f32 * row - off;
                    let next = self.next(c);
                    self.measure(c, inner.w, h);
                    self.place(c, Rect::new(inner.x, y, inner.w, h));
                    k += 1;
                    c = next;
                }
            }
            _ => {}
        }
    }
}

fn flow_align(a: Align) -> flow::Align {
    match a {
        Align::Start => flow::Align::Start,
        Align::Center => flow::Align::Center,
        Align::End => flow::Align::End,
        Align::Stretch | Align::Inherit => flow::Align::Stretch,
    }
}

pub fn first_child(t: &Tree, i: u32) -> u32 {
    t.nodes[i as usize].first
}

pub fn subtree_end(t: &Tree, i: u32) -> u32 {
    t.nodes[i as usize].end
}

#[allow(dead_code)]
fn unused(l: &Layout, i: u32) -> (u32, u32) {
    l.child_ids(i)
}

struct BoldMeasure<'a> {
    inner: &'a mut dyn Measurer,
    weight: u16,
}

impl Measurer for BoldMeasure<'_> {
    fn measure(&mut self, text: &str, size: f32, _weight: u16, max_w: f32) -> (f32, f32) {
        self.inner.measure(text, size, self.weight, max_w)
    }
}

pub fn wrap_buttons(
    theme: &Theme,
    labels: &[&str],
    max_w: f32,
    meas: &mut dyn Measurer,
) -> Vec<Rect> {
    let m = Metrics::of(theme);
    let mut bold = BoldMeasure {
        inner: meas,
        weight: m.bold,
    };
    let meas: &mut dyn Measurer = &mut bold;
    let mut t = Tree::new();
    t.begin(max_w, f32::INFINITY, [0.0; 4]);
    t.wrap().gap(Space::Sm);
    let ids: Vec<Id> = (0..labels.len())
        .map(|i| Id::new("wrap_button").index(i as u32))
        .collect();
    for (id, label) in ids.iter().zip(labels) {
        t.button(*id, label);
    }
    t.end();
    t.finish();
    Layout {
        tree: &mut t,
        m: &m,
        meas,
        offsets: &(),
    }
    .run();
    ids.iter()
        .map(|id| t.nodes[t.find(*id).unwrap() as usize].rect)
        .collect()
}

#[cfg(test)]
mod at_tests {
    use super::*;

    #[test]
    fn a_sideways_scroll_keeps_its_content_width_and_moves_it_left() {
        let mut t = Tree::new();
        let (area, item) = (Id::new("area"), Id::new("item"));
        t.begin(200.0, 100.0, [0.0; 4]);
        t.col();
        t.scroll_x(area).w(200.0).h(40.0).scroll_offset(30.0);
        t.stack().w(500.0).h(40.0);
        t.custom(item, 50.0, 40.0).inset(flow::Inset {
            left: Some(100.0),
            top: Some(0.0),
            right: None,
            bottom: None,
        });
        t.end();
        t.end();
        t.end();
        t.finish();
        let theme = glasswork_ui::Theme::cinema();
        Layout {
            tree: &mut t,
            m: &Metrics::of(&theme),
            meas: &mut FixedMeasure::default(),
            offsets: &(),
        }
        .run();
        let node = |id| t.nodes[t.find(id).unwrap() as usize];
        assert_eq!(node(item).rect.x, 70.0);
        assert_eq!(node(area).aux, (500.0, 200.0));
    }
}
