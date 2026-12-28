use core::ops::Range;
use glass_bench_core::prelude::*;

use glass_bench_core::Color;
use glass_bench_core::Rect;
use glass_bench_core::focus::FocusGrid;
use glass_bench_core::input::Command;
use glass_bench_core::motion::{Spring, SpringConfig, Tween};
use glass_bench_core::scroll::TimedGlide;
use glass_bench_paint::{Painter, TextAlign};

use crate::components::{pill_focus, selected_fill};
use crate::scroll_view::ScrollOffset;
use crate::theme::{ListTokens, Skin, Theme};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListMetrics {
    count: usize,
    row_h: f32,
    gap: f32,
    overscan: usize,
}

impl ListMetrics {
    pub fn new(count: usize, row_h: f32, gap: f32, overscan: usize) -> Self {
        Self {
            count,
            row_h: row_h.max(0.0),
            gap: gap.max(0.0),
            overscan,
        }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn row_h(&self) -> f32 {
        self.row_h
    }

    pub fn pitch(&self) -> f32 {
        self.row_h + self.gap
    }

    pub fn row_top(&self, index: usize) -> f32 {
        index as f32 * self.pitch()
    }

    pub fn content_height(&self) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        self.count as f32 * self.pitch() - self.gap
    }

    pub fn max_offset(&self, viewport: f32) -> f32 {
        (self.content_height() - viewport).max(0.0)
    }

    pub fn visible(&self, offset: f32, viewport: f32) -> Range<usize> {
        if self.count == 0 || self.row_h <= 0.0 || viewport <= 0.0 {
            return 0..0;
        }
        let pitch = self.pitch();
        let offset = offset.max(0.0);
        let first = if offset < self.row_h {
            0
        } else {
            ((offset - self.row_h) / pitch).floor() as usize + 1
        };
        let end = (((offset + viewport) / pitch).ceil() as usize).min(self.count);
        let start = first.min(end).saturating_sub(self.overscan);
        start..(end + self.overscan).min(self.count)
    }

    pub fn row_rect(&self, area: Rect, index: usize, offset: f32) -> Rect {
        Rect::new(
            area.x,
            area.y + index as f32 * self.pitch() - offset,
            area.w,
            self.row_h,
        )
    }

    pub fn hit(&self, area: Rect, offset: f32, x: f32, y: f32) -> Option<usize> {
        if !area.contains(x, y) || self.pitch() <= 0.0 {
            return None;
        }
        let rel = y - area.y + offset;
        let index = (rel / self.pitch()).floor() as usize;
        let within = rel - index as f32 * self.pitch();
        (index < self.count && within < self.row_h).then_some(index)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnWidth {
    Fixed(f32),
    Flex(f32),
}

pub fn column_rects(row: Rect, columns: &[ColumnWidth], pad: f32, gap: f32) -> Vec<Rect> {
    if columns.is_empty() {
        return Vec::new();
    }
    let gaps = gap * (columns.len() - 1) as f32;
    let fixed: f32 = columns
        .iter()
        .map(|c| match c {
            ColumnWidth::Fixed(w) => *w,
            ColumnWidth::Flex(_) => 0.0,
        })
        .sum();
    let weights: f32 = columns
        .iter()
        .map(|c| match c {
            ColumnWidth::Fixed(_) => 0.0,
            ColumnWidth::Flex(f) => *f,
        })
        .sum();
    let free = (row.w - pad * 2.0 - gaps - fixed).max(0.0);
    let mut x = row.x + pad;
    columns
        .iter()
        .map(|c| {
            let w = match c {
                ColumnWidth::Fixed(w) => *w,
                ColumnWidth::Flex(f) if weights > 0.0 => free * f / weights,
                ColumnWidth::Flex(_) => 0.0,
            };
            let r = Rect::new(x, row.y, w.max(0.0), row.h);
            x += w + gap;
            r
        })
        .collect()
}

pub fn hit_column(cells: &[Rect], x: f32) -> Option<usize> {
    cells.iter().position(|c| x >= c.x && x < c.right())
}

pub fn scroll_thumb(
    t: &ListTokens,
    area: Rect,
    metrics: &ListMetrics,
    offset: f32,
) -> Option<Rect> {
    let content = metrics.content_height();
    if content <= area.h || area.h <= 0.0 {
        return None;
    }
    let h = (area.h * area.h / content).clamp(t.min_thumb.min(area.h), area.h);
    let travel = content - area.h;
    let frac = (offset / travel).clamp(0.0, 1.0);
    Some(Rect::new(
        area.right() - t.bar_inset - t.bar_width,
        area.y + (area.h - h) * frac,
        t.bar_width,
        h,
    ))
}

pub fn paint_list_scroll_bar(
    p: &mut Painter,
    s: &Skin,
    area: Rect,
    metrics: &ListMetrics,
    offset: f32,
    alpha: f32,
) {
    let t = &s.theme.list;
    if alpha > 0.0
        && let Some(thumb) = scroll_thumb(t, area, metrics, offset)
    {
        p.fill(thumb, thumb.w * 0.5, s.paper(t.bar_alpha * alpha));
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollState {
    tokens: ListTokens,
    reduced: bool,
    offset: f32,
    velocity: f32,
    max: f32,
    glide: Option<Spring>,
    timed: Option<Tween>,
    timed_default: Option<TimedGlide>,
    idle: f32,
}

impl ScrollState {
    pub fn new(theme: &Theme) -> Self {
        Self {
            tokens: theme.list,
            reduced: theme.reduced_motion,
            offset: 0.0,
            velocity: 0.0,
            max: 0.0,
            glide: None,
            timed: None,
            timed_default: None,
            idle: f32::INFINITY,
        }
    }

    pub fn with_timed_glide(mut self, timed: Option<TimedGlide>) -> Self {
        self.timed_default = timed;
        self
    }

    pub fn offset(&self) -> f32 {
        self.offset
    }

    pub fn velocity(&self) -> f32 {
        self.velocity
    }

    pub fn max_offset(&self) -> f32 {
        self.max
    }

    pub fn is_moving(&self) -> bool {
        self.velocity != 0.0 || self.glide.is_some() || self.timed.is_some()
    }

    pub fn target(&self) -> f32 {
        if let Some(t) = &self.timed {
            return t.target();
        }
        self.glide.map(|g| g.target).unwrap_or(self.offset)
    }

    pub fn set_extent(&mut self, content: f32, viewport: f32) {
        self.max = (content - viewport).max(0.0);
        self.offset = self.offset.clamp(0.0, self.max);
        if let Some(g) = &mut self.glide {
            g.target = g.target.clamp(0.0, self.max);
        }
        if let Some(t) = &mut self.timed
            && t.target() > self.max
        {
            t.retarget(self.max, 0.0, glass_bench_core::motion::Ease::Linear);
        }
    }

    fn wake(&mut self) {
        self.idle = 0.0;
    }

    pub fn scroll_by(&mut self, delta: f32) {
        self.glide = None;
        self.timed = None;
        self.velocity = 0.0;
        self.offset = (self.offset + delta).clamp(0.0, self.max);
        self.wake();
    }

    pub fn apply(&mut self, cmd: &Command, area: Rect) -> bool {
        match cmd {
            Command::Scroll { at, dy, .. } if area.contains(at.x, at.y) => {
                self.scroll_by(*dy);
                true
            }
            _ => false,
        }
    }

    pub fn fling(&mut self, velocity: f32) {
        if self.reduced {
            return;
        }
        self.glide = None;
        self.timed = None;
        self.velocity = velocity;
        self.wake();
    }

    pub fn scroll_to(&mut self, target: f32) {
        self.scroll_to_with(target, self.timed_default);
    }

    pub fn scroll_to_with(&mut self, target: f32, timed: Option<TimedGlide>) {
        let target = target.clamp(0.0, self.max);
        self.velocity = 0.0;
        self.wake();
        if self.reduced {
            self.glide = None;
            self.timed = None;
            self.offset = target;
            return;
        }
        if let Some(tg) = timed {
            self.glide = None;
            if target == self.offset && self.timed.is_none() {
                return;
            }
            let mut t = self.timed.unwrap_or_else(|| Tween::new(self.offset));
            t.retarget(target, tg.duration, tg.ease);
            self.timed = Some(t);
            return;
        }
        if let Some(t) = self.timed.take() {
            self.offset = t.value().clamp(0.0, self.max);
        }
        match &mut self.glide {
            Some(g) => g.set_target(target),
            None => {
                let mut g = Spring::new(
                    self.offset,
                    SpringConfig {
                        stiffness: self.tokens.glide_stiffness,
                        damping: self.tokens.glide_damping,
                    },
                );
                g.set_target(target);
                self.glide = Some(g);
            }
        }
    }

    pub fn follow_focus(
        &mut self,
        metrics: &ListMetrics,
        grid: &FocusGrid,
        viewport: f32,
        margin: f32,
    ) {
        let row = grid.focus().row;
        let top = row as f32 * metrics.pitch();
        let bottom = top + metrics.row_h();
        let current = self.target();
        let wanted = if top - margin < current {
            top - margin
        } else if bottom + margin > current + viewport {
            bottom + margin - viewport
        } else {
            return;
        };
        let wanted = wanted.clamp(0.0, self.max);
        if wanted != current {
            self.scroll_to(wanted);
        }
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        if let Some(t) = &mut self.timed {
            t.step(dt);
            self.offset = t.value().clamp(0.0, self.max);
            if t.is_done() {
                self.offset = t.target().clamp(0.0, self.max);
                self.timed = None;
            }
        }
        if let Some(g) = &mut self.glide {
            g.step(dt);
            self.offset = g.value.clamp(0.0, self.max);
            if g.is_settled() {
                self.glide = None;
            }
        } else if self.velocity != 0.0 {
            let decay = self.tokens.fling_decay;
            let k = (-decay * dt).exp();
            self.offset += self.velocity * (1.0 - k) / decay;
            self.velocity *= k;
            if self.offset <= 0.0 || self.offset >= self.max {
                self.offset = self.offset.clamp(0.0, self.max);
                self.velocity = 0.0;
            } else if self.velocity.abs() < self.tokens.fling_stop {
                self.velocity = 0.0;
            }
        }
        if self.is_moving() {
            self.idle = 0.0;
        } else {
            self.idle += dt;
        }
    }

    pub fn bar_alpha(&self) -> f32 {
        if self.max <= 0.0 {
            return 0.0;
        }
        let t = &self.tokens;
        (1.0 - (self.idle - t.bar_hold) / t.bar_fade).clamp(0.0, 1.0)
    }
}

impl ScrollOffset for ScrollState {
    fn offset(&self) -> f32 {
        ScrollState::offset(self)
    }

    fn bar_alpha(&self) -> f32 {
        ScrollState::bar_alpha(self)
    }
}

pub struct ListView<'a> {
    pub area: Rect,
    pub metrics: ListMetrics,
    pub columns: &'a [ColumnWidth],
    pub focus: Option<(usize, f32)>,
    pub selected: Option<usize>,
    pub loading: Option<f32>,
}

pub struct RowCtx {
    pub index: usize,
    pub rect: Rect,
    pub cells: Vec<Rect>,
    pub focus: f32,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListViewOptions {
    pub row_fill: bool,
    pub scroll_bar: bool,
}

impl Default for ListViewOptions {
    fn default() -> Self {
        Self {
            row_fill: true,
            scroll_bar: true,
        }
    }
}

impl ScrollOffset for f32 {
    fn offset(&self) -> f32 {
        *self
    }

    fn bar_alpha(&self) -> f32 {
        0.0
    }
}

pub fn list_view(
    p: &mut Painter,
    s: &Skin,
    view: &ListView,
    scroll: &impl ScrollOffset,
    paint_row: impl FnMut(&mut Painter, &RowCtx),
) -> Range<usize> {
    list_view_with(p, s, view, scroll, ListViewOptions::default(), paint_row)
}

pub fn list_view_with(
    p: &mut Painter,
    s: &Skin,
    view: &ListView,
    scroll: &impl ScrollOffset,
    options: ListViewOptions,
    mut paint_row: impl FnMut(&mut Painter, &RowCtx),
) -> Range<usize> {
    let t = &s.theme.list;
    let range = view.metrics.visible(scroll.offset(), view.area.h);
    p.push_clip(s.theme.ring_room(view.area));
    for index in range.clone() {
        let rect = view.metrics.row_rect(view.area, index, scroll.offset());
        let cells = column_rects(rect, view.columns, t.cell_pad, t.cell_gap);
        if let Some(sweep_t) = view.loading {
            for (i, cell) in cells.iter().enumerate() {
                let bar = Rect::new(cell.x, cell.y + rect.h * 0.28, cell.w, rect.h * 0.44);
                p.fill(bar, t.row_radius, s.paper(t.skeleton_alpha));
                let sweep = ((sweep_t * 0.8 - (index + i) as f32 * 0.12).rem_euclid(2.0)) / 2.0;
                p.push_clip(bar);
                p.shine(bar, t.row_radius, sweep, s.paper(t.skeleton_shine_alpha));
                p.pop_clip();
            }
            continue;
        }
        let selected = view.selected == Some(index);
        let focus = match view.focus {
            Some((row, f)) if row == index => f,
            _ => 0.0,
        };
        let zebra = if index % 2 == 1 { t.zebra_alpha } else { 0.0 };
        if selected {
            let look = s.theme.selected_look(t.selected_alpha);
            selected_fill(p, s, rect, t.row_radius, look, 1.0);
        }
        if options.row_fill {
            pill_focus(p, s, rect, t.row_radius, focus, zebra, t.focus_glow);
        }
        paint_row(
            p,
            &RowCtx {
                index,
                rect,
                cells,
                focus,
                selected,
            },
        );
    }
    p.pop_clip();
    if options.scroll_bar {
        paint_list_scroll_bar(
            p,
            s,
            view.area,
            &view.metrics,
            scroll.offset(),
            scroll.bar_alpha(),
        );
    }
    range
}

pub fn tile_cell(p: &mut Painter, s: &Skin, rect: Rect, fill: Color, label: &str) {
    let size = (rect.h * 0.34).round();
    p.fill(rect, rect.h * 0.22, fill);
    p.text(
        rect.x,
        rect.y + (rect.h - size * s.theme.type_scale.line_height) * 0.5,
        label,
        s.theme
            .type_scale
            .style(size, s.theme.type_scale.bold, s.ink_on(fill, Color::WHITE))
            .width(rect.w)
            .align(TextAlign::Center)
            .lines(1),
    );
}
