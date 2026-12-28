use glass_bench_core::Rect;
use glass_bench_core::flow::{Align, Edges, FlexStyle, Item, Justify, flex};
use glass_bench_core::focus::{Action, FocusGrid, Key, RowSpec};
use glass_bench_core::input::Command;
use glass_bench_core::motion::{Spring, SpringConfig};
use glass_bench_core::prelude::*;
use glass_bench_paint::{Painter, TextAlign, TextMeasurer};

use crate::components::{pill_focus, selected_fill};
use crate::icons::{Icon, icon_fit};
use crate::theme::{SegmentedTokens, SelectedLook, Skin, Theme, corner};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentWidth {
    Equal,
    Content,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overflow {
    Wrap,
    Scroll,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentedConfig {
    pub width: SegmentWidth,
    pub overflow: Overflow,
    pub count_cap: u32,
    pub track: bool,
    pub gap: Option<f32>,
    pub row_gap: Option<f32>,
    pub stacked: bool,
    pub floating: bool,
}

impl Default for SegmentedConfig {
    fn default() -> Self {
        Self {
            width: SegmentWidth::Content,
            overflow: Overflow::Wrap,
            count_cap: 999,
            track: true,
            gap: None,
            row_gap: None,
            stacked: false,
            floating: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment<'a> {
    pub label: &'a str,
    pub count: Option<u32>,
    pub icon: Option<&'a str>,
    pub mark: Option<Icon>,
}

impl<'a> Segment<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            count: None,
            icon: None,
            mark: None,
        }
    }

    pub fn mark(mut self, mark: Icon) -> Self {
        self.mark = Some(mark);
        self
    }

    pub fn count(mut self, count: u32) -> Self {
        self.count = Some(count);
        self
    }

    pub fn icon(mut self, icon: &'a str) -> Self {
        self.icon = Some(icon);
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SegmentMeasure {
    pub icon: f32,
    pub mark: f32,
    pub label: f32,
    pub count: f32,
}

impl SegmentMeasure {
    pub fn inner(&self, t: &SegmentedTokens) -> f32 {
        let mut w = self.label.max(self.mark);
        if self.icon > 0.0 {
            w += self.icon + t.icon_gap;
        }
        if self.count > 0.0 {
            w += self.count + t.count_gap;
        }
        w
    }

    pub fn natural(&self, t: &SegmentedTokens) -> f32 {
        self.inner(t) + t.pad * 2.0
    }
}

fn digits(n: u32) -> usize {
    n.max(1).ilog10() as usize + 1
}

fn measure_text(r: &mut dyn TextMeasurer, s: &Skin, text: &str, size: f32) -> f32 {
    let style = s
        .theme
        .type_scale
        .style(size, s.theme.type_scale.bold, s.theme.paper)
        .width(4000.0)
        .lines(1);
    r.measure_text(text, &style).width.ceil()
}

pub fn measure_segments(
    r: &mut dyn TextMeasurer,
    s: &Skin,
    segments: &[Segment],
    cfg: &SegmentedConfig,
) -> Vec<SegmentMeasure> {
    let t = &s.theme.segmented;
    let count_size = t.text_size * t.count_scale;
    let widest = segments
        .iter()
        .filter_map(|g| g.count)
        .max()
        .map(|c| c.max(cfg.count_cap));
    let reserve = widest.map(|c| measure_text(r, s, &"8".repeat(digits(c)), count_size));
    segments
        .iter()
        .map(|g| SegmentMeasure {
            icon: g
                .icon
                .map(|i| measure_text(r, s, i, t.text_size))
                .unwrap_or(0.0),
            label: measure_text(r, s, g.label, t.text_size),
            mark: if cfg.stacked && g.mark.is_some() {
                t.mark_size
            } else {
                0.0
            },
            count: if g.count.is_some() {
                reserve.unwrap_or(0.0)
            } else {
                0.0
            },
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct SegmentedLayout {
    pub rects: Vec<Rect>,
    pub cell_h: f32,
    pub measures: Vec<SegmentMeasure>,
    pub track: Rect,
    pub viewport: Rect,
    pub rows: usize,
    pub max_scroll: f32,
    gap: f32,
    row_gap: f32,
    track_visible: bool,
    floating: bool,
}

impl SegmentedLayout {
    pub fn is_floating(&self) -> bool {
        self.floating
    }

    pub fn has_track(&self) -> bool {
        self.track_visible
    }

    pub fn is_scrollable(&self) -> bool {
        self.max_scroll > 0.0
    }

    pub fn hit(&self, offset: f32, x: f32, y: f32) -> Option<usize> {
        if !self.viewport.inflate(self.gap).contains(x, y) {
            return None;
        }
        let (hx, hy) = (self.gap * 0.5, self.row_gap * 0.5);
        self.rects.iter().position(|r| {
            let r = r.translate(-offset, 0.0);
            x >= r.x - hx && x < r.right() + hx && y >= r.y - hy && y < r.bottom() + hy
        })
    }
}

pub fn floating_bar(t: &SegmentedTokens, container: Rect, bar: Rect) -> Rect {
    let placed = flex(
        container,
        &FlexStyle::column()
            .justify(Justify::End)
            .align_items(Align::Center),
        &[Item::auto(bar.w, bar.h)
            .shrink(0.0)
            .margin(Edges::all(t.float_inset))],
    );
    placed[0]
}

fn balanced_per_row(n: usize, per_row: usize) -> usize {
    let rows = n.div_ceil(per_row.max(1));
    n.div_ceil(rows.max(1))
}

pub fn layout_segments(
    t: &SegmentedTokens,
    measures: &[SegmentMeasure],
    area: Rect,
    cfg: &SegmentedConfig,
) -> SegmentedLayout {
    let n = measures.len();
    let cell_h = if cfg.stacked {
        t.height + t.mark_size + t.mark_gap
    } else {
        t.height
    };
    let track_pad = if cfg.track { t.track_pad } else { 0.0 };
    let gap = cfg.gap.unwrap_or(t.gap).max(0.0);
    let row_gap = cfg.row_gap.unwrap_or(t.row_gap).max(0.0);
    let inner_w = (area.w - track_pad * 2.0).max(0.0);
    let natural: Vec<f32> = measures.iter().map(|m| m.natural(t)).collect();
    let widest = natural.iter().cloned().fold(0.0_f32, f32::max);
    let gaps = |k: usize| gap * k.saturating_sub(1) as f32;
    let equal = cfg.width == SegmentWidth::Equal;
    let mut widths: Vec<f32> = natural.clone();
    let mut row_of: Vec<usize> = vec![0; n];
    let mut rows = 1;
    let mut max_scroll = 0.0;
    if n > 0 {
        let share = ((inner_w - gaps(n)) / n as f32).floor();
        let needed = if equal {
            widest * n as f32
        } else {
            natural.iter().sum()
        } + gaps(n);
        let beside = measures
            .iter()
            .map(|m| m.inner(t) - m.label.max(m.mark))
            .reduce(f32::max)
            .unwrap_or_default();
        let least = (beside + t.mark_size + t.track_pad * 2.0).max(t.min_cell_w);
        let shared = cfg.floating && needed > inner_w && share >= least;
        match cfg.overflow {
            _ if shared => widths = vec![share; n],
            Overflow::Scroll => {
                if equal {
                    widths = vec![widest; n];
                }
                for w in &mut widths {
                    *w = w.min(inner_w);
                }
                let total: f32 = widths.iter().sum::<f32>() + gaps(n);
                if total > inner_w {
                    max_scroll = total - inner_w;
                }
            }
            Overflow::Wrap if equal => {
                let fits = widest * n as f32 + gaps(n) <= inner_w;
                if fits {
                    widths = vec![widest; n];
                } else {
                    let fit = (((inner_w + gap) / (widest + gap)).floor() as usize).max(1);
                    let per_row = balanced_per_row(n, fit.min(n));
                    let w = ((inner_w - gaps(per_row)) / per_row as f32).max(0.0);
                    widths = vec![w; n];
                    for (i, r) in row_of.iter_mut().enumerate() {
                        *r = i / per_row;
                    }
                    rows = n.div_ceil(per_row);
                }
            }
            Overflow::Wrap => {
                let mut x = 0.0;
                let mut row = 0;
                for i in 0..n {
                    widths[i] = natural[i].min(inner_w);
                    if x > 0.0 && x + gap + widths[i] > inner_w {
                        row += 1;
                        x = 0.0;
                    }
                    row_of[i] = row;
                    x += widths[i] + if x > 0.0 { gap } else { 0.0 };
                }
                rows = row + 1;
            }
        }
    }
    let mut rects = Vec::with_capacity(n);
    let mut cursor = vec![0.0_f32; rows];
    let mut used = 0.0_f32;
    for i in 0..n {
        let row = row_of[i];
        let x = area.x + track_pad + cursor[row];
        let y = area.y + track_pad + row as f32 * (cell_h + row_gap);
        rects.push(Rect::new(x, y, widths[i], cell_h));
        cursor[row] += widths[i] + gap;
        used = used.max(cursor[row] - gap);
    }
    let track_w = if max_scroll > 0.0 || rows > 1 {
        area.w
    } else {
        (used + track_pad * 2.0).min(area.w.max(0.0))
    };
    let track_h = rows as f32 * cell_h + (rows - 1) as f32 * row_gap + track_pad * 2.0;
    let track = Rect::new(area.x, area.y, track_w, track_h);
    let viewport = Rect::new(
        track.x + track_pad,
        track.y,
        (track.w - track_pad * 2.0).max(0.0),
        track.h,
    );
    SegmentedLayout {
        rects,
        cell_h,
        measures: measures.to_vec(),
        track,
        viewport,
        rows,
        max_scroll,
        gap,
        row_gap,
        track_visible: cfg.track,
        floating: cfg.floating,
    }
}

pub fn segmented_row(len: usize, wrap: bool) -> RowSpec {
    if wrap {
        RowSpec::bar(len)
    } else {
        RowSpec::strip(len)
    }
}

#[derive(Clone, Debug)]
pub struct SegmentedState {
    reduced: bool,
    selected: usize,
    focus: Option<usize>,
    pressed: Option<usize>,
    select: Vec<Spring>,
    focus_amt: Vec<Spring>,
    scroll: Spring,
    fitted: bool,
}

impl SegmentedState {
    pub fn new(theme: &Theme, len: usize, selected: usize) -> Self {
        let t = &theme.segmented;
        let select_cfg = SpringConfig {
            stiffness: t.select_stiffness,
            damping: t.select_damping,
        };
        let focus_cfg = SpringConfig {
            stiffness: theme.motion.focus_stiffness,
            damping: theme.motion.focus_damping,
        };
        let selected = selected.min(len.saturating_sub(1));
        let scroll_cfg = SpringConfig {
            stiffness: t.scroll_stiffness,
            damping: t.scroll_damping,
        };
        let mut s = Self {
            reduced: theme.reduced_motion,
            selected,
            focus: None,
            pressed: None,
            select: Vec::new(),
            focus_amt: Vec::new(),
            scroll: Spring::new(0.0, scroll_cfg),
            fitted: false,
        };
        s.select = (0..len)
            .map(|i| Spring::new((i == selected) as u8 as f32, select_cfg))
            .collect();
        s.focus_amt = (0..len).map(|_| Spring::new(0.0, focus_cfg)).collect();
        s
    }

    pub fn len(&self) -> usize {
        self.select.len()
    }

    pub fn is_empty(&self) -> bool {
        self.select.is_empty()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn pressed(&self) -> Option<usize> {
        self.pressed
    }

    pub fn offset(&self) -> f32 {
        self.scroll.value
    }

    pub fn select_amount(&self, i: usize) -> f32 {
        self.select.get(i).map(|s| s.value).unwrap_or(0.0)
    }

    pub fn focus_amount(&self, i: usize) -> f32 {
        self.focus_amt.get(i).map(|s| s.value).unwrap_or(0.0)
    }

    pub fn is_settled(&self) -> bool {
        self.scroll.is_settled()
            && self.select.iter().all(|s| s.is_settled())
            && self.focus_amt.iter().all(|s| s.is_settled())
    }

    pub fn set_selected(&mut self, i: usize) -> bool {
        if self.select.is_empty() {
            return false;
        }
        let i = i.min(self.select.len() - 1);
        if i == self.selected {
            return false;
        }
        self.selected = i;
        for (k, s) in self.select.iter_mut().enumerate() {
            s.set_target((k == i) as u8 as f32);
            if self.reduced {
                s.snap((k == i) as u8 as f32);
            }
        }
        true
    }

    pub fn sync_focus(&mut self, focus: Option<usize>) {
        self.focus = focus.filter(|i| *i < self.focus_amt.len());
        for (k, s) in self.focus_amt.iter_mut().enumerate() {
            let on = self.focus == Some(k);
            s.set_target(on as u8 as f32);
            if self.reduced {
                s.snap(on as u8 as f32);
            }
        }
    }

    pub fn key(&mut self, grid: &mut FocusGrid, row: usize, key: Key) -> Option<usize> {
        if grid.focus().row != row {
            return None;
        }
        let action = grid.press(key);
        let col = grid.focus().col;
        self.sync_focus(Some(col));
        match action {
            Action::Select if self.set_selected(col) => Some(col),
            _ => None,
        }
    }

    pub fn pointer(&mut self, layout: &SegmentedLayout, cmd: &Command) -> Option<usize> {
        let offset = self.offset();
        match cmd {
            Command::Press { at, .. } | Command::Drag(at) => {
                self.pressed = layout.hit(offset, at.x, at.y);
                None
            }
            Command::Release { at } => {
                let hit = layout.hit(offset, at.x, at.y);
                self.pressed = None;
                match hit {
                    Some(i) if self.set_selected(i) => Some(i),
                    _ => None,
                }
            }
            Command::Scroll { at, dx, dy, .. }
                if layout.is_scrollable() && layout.track.contains(at.x, at.y) =>
            {
                let d = if *dx != 0.0 { *dx } else { *dy };
                let v = (self.scroll.value + d).clamp(0.0, layout.max_scroll);
                self.scroll.snap(v);
                None
            }
            _ => None,
        }
    }

    pub fn fit(&mut self, layout: &SegmentedLayout) {
        if !layout.is_scrollable() {
            self.scroll.snap(0.0);
            self.fitted = true;
            return;
        }
        let mut target = self.scroll.target.clamp(0.0, layout.max_scroll);
        let view = layout.viewport.w;
        for i in [Some(self.selected), self.focus].into_iter().flatten() {
            if let Some(r) = layout.rects.get(i) {
                let left = r.x - layout.viewport.x;
                if left < target {
                    target = left;
                } else if left + r.w > target + view {
                    target = left + r.w - view;
                }
            }
        }
        let target = target.clamp(0.0, layout.max_scroll);
        if !self.fitted || self.reduced {
            self.scroll.snap(target);
        } else {
            self.scroll.set_target(target);
        }
        self.fitted = true;
    }

    pub fn step(&mut self, dt: f32) {
        if self.reduced {
            let t = self.scroll.target;
            self.scroll.snap(t);
            for s in self.select.iter_mut().chain(self.focus_amt.iter_mut()) {
                let t = s.target;
                s.snap(t);
            }
            return;
        }
        self.scroll.step(dt);
        for s in self.select.iter_mut().chain(self.focus_amt.iter_mut()) {
            s.step(dt);
        }
    }
}

pub fn segmented_control(
    p: &mut Painter,
    s: &Skin,
    segments: &[Segment],
    layout: &SegmentedLayout,
    state: &SegmentedState,
) {
    let th = &s.theme;
    let t = &th.segmented;
    if layout.has_track() {
        let radius = corner(t.radius, layout.cell_h * 0.5) + t.track_pad;
        if layout.is_floating() {
            p.shadow(
                layout.track,
                radius,
                t.float_shadow_blur,
                th.card.shadow_color.alpha(t.float_shadow_alpha),
                0.0,
                t.float_shadow_dy,
            );
        }
        p.fill(layout.track, radius, s.ink(t.track_dark));
        p.ring(layout.track, radius, t.border, s.paper(t.track_ring_alpha));
    }
    let scrolling = layout.is_scrollable();
    let offset = state.offset();
    if scrolling {
        p.push_clip(layout.viewport);
        p.push_translate(-offset, 0.0);
    }
    let cell_radius = corner(t.radius, layout.cell_h * 0.5);
    let text_size = t.text_size;
    let count_size = text_size * t.count_scale;
    for (i, seg) in segments.iter().enumerate() {
        let (Some(rect), Some(m)) = (layout.rects.get(i), layout.measures.get(i)) else {
            continue;
        };
        let sel = state.select_amount(i).clamp(0.0, 1.0);
        let mut f = state.focus_amount(i).clamp(0.0, 1.0);
        if state.pressed() == Some(i) {
            p.fill(*rect, cell_radius, s.paper(t.press_alpha));
            f = 1.0;
        }
        if sel > t.select_min {
            let look = SelectedLook {
                fill: t.selected_alpha,
                ring: t.selected_ring_alpha,
            };
            selected_fill(p, s, *rect, cell_radius, look, sel);
        }
        let glow = if scrolling { 0.0 } else { t.focus_glow };
        let fx = pill_focus(p, s, *rect, cell_radius, f, 0.0, glow);
        let lit = if s.pointer { 0.0 } else { fx };
        let rest = t.label_alpha + (t.selected_label_alpha - t.label_alpha) * sel;
        let label_c = s.paper(rest).mix(th.ink, lit);
        let count_a = t.count_alpha + (t.selected_label_alpha - t.count_alpha) * sel;
        let count_c = s.paper(count_a).mix(th.ink.alpha(t.count_lit_alpha), lit);
        let weight = if sel > 0.5 {
            th.type_scale.bold
        } else {
            th.type_scale.medium
        };
        let extra = m.inner(t) - m.label.max(m.mark);
        let room = (rect.w - t.track_pad * 2.0 - extra).max(0.0);
        let cut = m.label > room;
        let label_w = m.label.min(room);
        let inner = if cut { label_w + extra } else { m.inner(t) };
        let mut x = rect.x + ((rect.w - inner) * 0.5).max(0.0);
        let mut label_y = rect.y + (rect.h - text_size * th.type_scale.line_height) * 0.5;
        if let (Some(mark), true) = (seg.mark, m.mark > 0.0) {
            let stack_h = t.mark_size + t.mark_gap + text_size * th.type_scale.line_height;
            let top = rect.y + (rect.h - stack_h) * 0.5;
            let box_ = Rect::new(
                rect.center().0 - t.mark_size * 0.5,
                top,
                t.mark_size,
                t.mark_size,
            );
            icon_fit(p, box_, mark, label_c);
            label_y = top + t.mark_size + t.mark_gap;
            x = rect.center().0 - (label_w + extra) * 0.5;
        }
        let ty = |size: f32| {
            if size == text_size {
                label_y
            } else {
                rect.y + (rect.h - size * th.type_scale.line_height) * 0.5
            }
        };
        if let Some(icon) = seg.icon {
            p.text(
                x,
                ty(text_size),
                icon,
                s.theme
                    .type_scale
                    .style(text_size, weight, label_c)
                    .width(m.icon + t.text_slack)
                    .lines(1),
            );
            x += m.icon + t.icon_gap;
        }
        let style = s
            .theme
            .type_scale
            .style(text_size, weight, label_c)
            .lines(1);
        let style = if cut {
            style.width(label_w).align(TextAlign::Center)
        } else {
            style.width(m.label + t.text_slack)
        };
        p.text(x, ty(text_size), seg.label, style);
        if let Some(c) = seg.count {
            x += label_w + t.count_gap;
            p.text(
                x,
                ty(count_size),
                &c.to_string(),
                th.type_scale
                    .style(count_size, th.type_scale.medium, count_c)
                    .width(m.count + t.text_slack)
                    .lines(1),
            );
        }
    }
    if scrolling {
        p.pop_transform();
        p.pop_clip();
    }
}
