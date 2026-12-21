use glass_bench_core::Rect;
use glass_bench_core::flow;
use glass_bench_core::prelude::*;
use glass_bench_paint::TextMeasurer;
use glass_bench_ui::Theme;

use crate::id::Id;
use crate::tree::{Align, Kind, NIL, Node, Role, Space, Tree, UNSET};

pub trait Measurer {
    fn measure(&mut self, text: &str, size: f32, weight: u16, max_w: f32) -> (f32, f32);

    fn measure_editing(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        self.measure(text, size, weight, f32::INFINITY).0
    }
}

impl<T: TextMeasurer> Measurer for T {
    fn measure(&mut self, text: &str, size: f32, weight: u16, max_w: f32) -> (f32, f32) {
        if text.is_empty() {
            return (0.0, 0.0);
        }
        let mut style =
            glass_bench_paint::TextStyle::new(size, weight, glass_bench_core::Color::WHITE);
        if max_w.is_finite() {
            style = style.width(max_w);
        } else {
            style = style.width(100000.0).lines(1);
        }
        let m = self.measure_text(text, &style);
        (m.width, m.height)
    }

    fn measure_editing(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        glass_bench_ui::TextMeasure::width(self, text, size, weight)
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

impl glass_bench_ui::TextMeasure for MeasureAdapter<'_> {
    fn width(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        self.0.measure_editing(text, size, weight)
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
}

impl Metrics {
    pub fn of(t: &Theme) -> Metrics {
        let min_touch = glass_bench_core::scale::MIN_TOUCH_DP;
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

pub trait Offsets {
    fn offset(&self, id: Id) -> f32;
}

impl Offsets for () {
    fn offset(&self, _: Id) -> f32 {
        0.0
    }
}

#[derive(Default)]
struct FlowEntry {
    valid: bool,
    area: Rect,
    style: Option<flow::FlexStyle>,
    key: Vec<flow::Item>,
    probe: Vec<flow::Item>,
    rects: Vec<Rect>,
}

#[derive(Default)]
pub struct FlowCache {
    entries: Vec<FlowEntry>,
    cursor: usize,
    pub solved: u32,
    pub reused: u32,
}

impl FlowCache {
    pub fn rewind(&mut self) {
        self.cursor = 0;
    }

    pub fn begin_entry(&mut self) -> usize {
        if self.cursor == self.entries.len() {
            self.entries.push(FlowEntry::default());
        }
        self.cursor += 1;
        self.cursor - 1
    }

    pub fn take_probe(&mut self, slot: usize) -> Vec<flow::Item> {
        let mut v = core::mem::take(&mut self.entries[slot].probe);
        v.clear();
        v
    }

    pub fn resolve(
        &mut self,
        slot: usize,
        area: Rect,
        style: flow::FlexStyle,
        probe: Vec<flow::Item>,
    ) {
        let e = &mut self.entries[slot];
        if e.valid && e.area == area && e.style == Some(style) && e.key == probe {
            e.probe = probe;
            self.reused += 1;
            return;
        }
        e.probe = core::mem::replace(&mut e.key, probe);
        e.rects = flow::flex(area, &style, &e.key);
        e.area = area;
        e.style = Some(style);
        e.valid = true;
        self.solved += 1;
    }

    pub fn rect(&self, slot: usize, k: usize) -> Rect {
        self.entries[slot].rects[k]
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

    fn pads(&self, n: &Node) -> (f32, f32) {
        (self.m.space(n.pad_x), self.m.space(n.pad_y))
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
        let (px, py) = self.pads(&n);
        let cap_w = if set(n.w) { n.w } else { aw };
        let cap_h = if set(n.h) { n.h } else { ah };
        let cap_w = clamp_axis(cap_w, UNSET, n.max_w);
        let cap_h = clamp_axis(cap_h, UNSET, n.max_h);
        let iw = (cap_w - px * 2.0).max(0.0);
        let ih = (cap_h - py * 2.0).max(0.0);
        let (cw, ch) = self.content(i, &n, iw, ih);
        let mut w = if set(n.w) { n.w } else { cw + px * 2.0 };
        let mut h = if set(n.h) { n.h } else { ch + py * 2.0 };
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
            Kind::Grid => self.grid(i, n, iw, ih, None),
            Kind::Wrap => self.wrap(i, n, iw, ih, None),
            Kind::Spacer => (0.0, 0.0),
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
                        let (dw, _) = self.meas.measure(" done", size, weight, f32::INFINITY);
                        tw += dw;
                    }
                    w = w.max(tw + self.m.seg_pad * 2.0);
                }
                let w =
                    w * n.count.max(1) as f32 + self.m.seg_gap * n.count.saturating_sub(1) as f32;
                (w, self.m.seg_h)
            }
            Kind::Field => (
                if iw.is_finite() {
                    iw
                } else {
                    self.m.field_h * 8.0
                },
                self.m.field_h,
            ),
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
        let (full, _) = {
            let text = &self.tree.text[orig.0 as usize..(orig.0 + orig.1) as usize];
            self.meas.measure(text, size, weight, f32::INFINITY)
        };
        if full <= avail {
            self.tree.nodes[i as usize].text = orig;
            return ((full / TEXT_FIT + 0.5).min(avail), size * self.m.line);
        }
        let text = self.tree.text[orig.0 as usize..(orig.0 + orig.1) as usize].to_string();
        let lines = glass_bench_ui::break_lines(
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

    fn flow_axis(&mut self, i: u32, n: &Node, iw: f32, ih: f32, place: Option<Rect>) -> (f32, f32) {
        let horizontal = n.kind == Kind::Row;
        let (amain, across) = Self::main_cross(horizontal, iw, ih);
        let gap = self.m.space(n.gap);
        let mut count = 0u32;
        let mut used = 0.0f32;
        let mut flex_total = 0.0f32;
        let mut cross_max = 0.0f32;
        let mut c = n.first;
        let mut shrink = false;
        while c != NIL {
            let cn = self.tree.nodes[c as usize];
            count += 1;
            if horizontal
                && amain.is_finite()
                && cn.kind == Kind::Label
                && cn.flags & crate::tree::WRAP != 0
            {
                shrink = true;
            } else if cn.flex > 0.0 && amain.is_finite() {
                flex_total += cn.flex;
            } else {
                let (cw, ch) = if horizontal {
                    self.measure(c, f32::INFINITY.min(amain), across)
                } else {
                    self.measure(c, across, f32::INFINITY.min(amain))
                };
                let (m, x) = Self::main_cross(horizontal, cw, ch);
                used += m;
                cross_max = cross_max.max(x);
            }
            c = cn.next;
        }
        let gaps = gap * count.saturating_sub(1) as f32;
        if shrink {
            let room = (amain - used - gaps).max(0.0);
            let mut c = n.first;
            while c != NIL {
                let cn = self.tree.nodes[c as usize];
                if cn.kind == Kind::Label && cn.flags & crate::tree::WRAP != 0 {
                    let (cw, ch) = self.measure(c, room, across);
                    used += cw;
                    cross_max = cross_max.max(ch);
                }
                c = cn.next;
            }
        }
        let leftover = if amain.is_finite() {
            (amain - used - gaps).max(0.0)
        } else {
            0.0
        };
        if flex_total > 0.0 {
            let mut c = n.first;
            while c != NIL {
                let cn = self.tree.nodes[c as usize];
                if cn.flex > 0.0 {
                    let share = leftover * cn.flex / flex_total;
                    let (cw, ch) = if horizontal {
                        self.measure(c, share, across)
                    } else {
                        self.measure(c, across, share)
                    };
                    let (_, x) = Self::main_cross(horizontal, cw, ch);
                    cross_max = cross_max.max(x);
                }
                c = cn.next;
            }
        }
        let total_main = if flex_total > 0.0 { amain } else { used + gaps };
        let (w, h) = if horizontal {
            (total_main, cross_max)
        } else {
            (cross_max, total_main)
        };
        if let Some(r) = place {
            let cross_len = if horizontal { r.h } else { r.w };
            let slot = self.tree.flow.begin_entry();
            let mut probe = self.tree.flow.take_probe(slot);
            let mut c = n.first;
            while c != NIL {
                let cn = self.tree.nodes[c as usize];
                let main_len = if cn.flex > 0.0 && flex_total > 0.0 {
                    leftover * cn.flex / flex_total
                } else {
                    let (cw, ch) = self.tree.nodes[c as usize].size;
                    if horizontal { cw } else { ch }
                };
                let align = {
                    let own = if horizontal { cn.self_y } else { cn.self_x };
                    if own == Align::Inherit { n.cross } else { own }
                };
                let (cw, ch) = if horizontal {
                    self.measure(c, main_len, cross_len)
                } else {
                    self.measure(c, cross_len, main_len)
                };
                let nat_cross = if horizontal { ch } else { cw };
                let fixed_cross = if horizontal { set(cn.h) } else { set(cn.w) };
                let main = flow::Dim::Px(main_len);
                let cross = if fixed_cross {
                    flow::Dim::Px(nat_cross)
                } else {
                    flow::Dim::Auto
                };
                let (width, height) = if horizontal {
                    (main, cross)
                } else {
                    (cross, main)
                };
                probe.push(
                    flow::Item::auto(cw, ch)
                        .width(width)
                        .height(height)
                        .shrink(0.0)
                        .align_self(flow_align(align)),
                );
                c = cn.next;
            }
            let style = flow::FlexStyle::row()
                .direction(if horizontal {
                    flow::Direction::Row
                } else {
                    flow::Direction::Column
                })
                .gap(gap);
            self.tree.flow.resolve(slot, r, style, probe);
            let mut c = n.first;
            let mut k = 0;
            while c != NIL {
                let rect = self.tree.flow.rect(slot, k);
                let next = self.next(c);
                self.place(c, rect);
                k += 1;
                c = next;
            }
        }
        let _ = i;
        (w, h)
    }

    fn stack(&mut self, i: u32, n: &Node, iw: f32, ih: f32, place: Option<Rect>) -> (f32, f32) {
        let mut mw = 0.0f32;
        let mut mh = 0.0f32;
        let mut c = n.first;
        while c != NIL {
            let (cw, ch) = self.measure(c, iw, ih);
            mw = mw.max(cw);
            mh = mh.max(ch);
            c = self.next(c);
        }
        if n.kind == Kind::Dialog {
            mw = if iw.is_finite() { iw } else { mw };
            mh = if ih.is_finite() { ih } else { mh };
        }
        if let Some(r) = place {
            let default = if n.kind == Kind::Dialog {
                Align::Center
            } else {
                Align::Stretch
            };
            let mut c = n.first;
            while c != NIL {
                let cn = self.tree.nodes[c as usize];
                let (cw, ch) = self.measure(c, r.w, r.h);
                let ax = if cn.self_x == Align::Inherit {
                    default
                } else {
                    cn.self_x
                };
                let ay = if cn.self_y == Align::Inherit {
                    default
                } else {
                    cn.self_y
                };
                let (x, w) = place_axis(ax, r.x, r.w, cw, set(cn.w));
                let (y, h) = place_axis(ay, r.y, r.h, ch, set(cn.h));
                self.place(c, Rect::new(x, y, w, h));
                c = cn.next;
            }
        }
        let _ = i;
        (mw, mh)
    }

    fn grid(&mut self, i: u32, n: &Node, iw: f32, ih: f32, place: Option<Rect>) -> (f32, f32) {
        let cols = n.count.max(1);
        let gap = self.m.space(n.gap);
        let cell_w = if iw.is_finite() {
            ((iw - gap * (cols - 1) as f32) / cols as f32).max(0.0)
        } else {
            0.0
        };
        let mut total_h = 0.0f32;
        let mut row_h = 0.0f32;
        let mut k = 0u32;
        let mut rows = 0u32;
        let mut c = n.first;
        while c != NIL {
            let (_, ch) = self.measure(c, cell_w, ih);
            row_h = row_h.max(ch);
            k += 1;
            if k.is_multiple_of(cols) {
                total_h += row_h;
                rows += 1;
                row_h = 0.0;
            }
            c = self.next(c);
        }
        if !k.is_multiple_of(cols) {
            total_h += row_h;
            rows += 1;
        }
        total_h += gap * rows.saturating_sub(1) as f32;
        let used_w = cell_w * cols as f32 + gap * (cols - 1) as f32;
        if let Some(r) = place {
            let mut y = r.y;
            let mut c = n.first;
            while c != NIL {
                let mut rh = 0.0f32;
                let mut cc = c;
                let mut j = 0;
                while cc != NIL && j < cols {
                    rh = rh.max(self.tree.nodes[cc as usize].size.1);
                    cc = self.next(cc);
                    j += 1;
                }
                let mut cc = c;
                let mut j = 0;
                while cc != NIL && j < cols {
                    let x = r.x + j as f32 * (cell_w + gap);
                    self.place(cc, Rect::new(x, y, cell_w, rh));
                    cc = self.next(cc);
                    j += 1;
                }
                c = cc;
                y += rh + gap;
            }
        }
        let _ = i;
        (used_w, total_h)
    }

    fn wrap(&mut self, i: u32, n: &Node, iw: f32, ih: f32, place: Option<Rect>) -> (f32, f32) {
        let gap = self.m.space(n.gap);
        let mut x = 0.0f32;
        let mut y = 0.0f32;
        let mut line_h = 0.0f32;
        let mut max_w = 0.0f32;
        let mut c = n.first;
        while c != NIL {
            let (cw, ch) = self.measure(c, iw, ih);
            if x > 0.0 && iw.is_finite() && x + cw > iw {
                y += line_h + gap;
                x = 0.0;
                line_h = 0.0;
            }
            if let Some(r) = place {
                self.place(c, Rect::new(r.x + x, r.y + y, cw, ch));
            }
            x += cw + gap;
            max_w = max_w.max(x - gap);
            line_h = line_h.max(ch);
            c = self.next(c);
        }
        let _ = i;
        (max_w, y + line_h)
    }

    pub fn place(&mut self, i: u32, rect: Rect) {
        let dx = self.tree.nodes[i as usize].dx;
        let rect = Rect::new(rect.x + dx, rect.y, rect.w, rect.h);
        self.tree.nodes[i as usize].rect = rect;
        let n = self.tree.nodes[i as usize];
        let (px, py) = self.pads(&n);
        let inner = Rect::new(
            rect.x + px,
            rect.y + py,
            (rect.w - px * 2.0).max(0.0),
            (rect.h - py * 2.0).max(0.0),
        );
        match n.kind {
            Kind::Col | Kind::Row => {
                self.flow_axis(i, &n, inner.w, inner.h, Some(inner));
            }
            Kind::Stack | Kind::Dialog => {
                self.stack(i, &n, inner.w, inner.h, Some(inner));
            }
            Kind::Grid => {
                self.grid(i, &n, inner.w, inner.h, Some(inner));
            }
            Kind::Wrap => {
                self.wrap(i, &n, inner.w, inner.h, Some(inner));
            }
            Kind::Scroll => {
                if n.first != NIL {
                    let (cw, ch) = self.measure(n.first, inner.w, f32::INFINITY);
                    let off = if n.flags & crate::tree::OFFSET != 0 {
                        n.value
                    } else {
                        self.offsets.offset(n.id)
                    };
                    self.tree.nodes[i as usize].aux = (ch, inner.h);
                    self.place(
                        n.first,
                        Rect::new(inner.x, inner.y - off, inner.w.max(cw), ch),
                    );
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

fn place_axis(a: Align, start: f32, len: f32, natural: f32, fixed: bool) -> (f32, f32) {
    match a {
        Align::Stretch | Align::Inherit => {
            if fixed {
                (start, natural)
            } else {
                (start, len)
            }
        }
        Align::Start => (start, natural),
        Align::Center => (start + (len - natural) * 0.5, natural),
        Align::End => (start + len - natural, natural),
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
