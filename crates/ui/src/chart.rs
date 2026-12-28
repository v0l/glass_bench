use glass_bench_core::focus::{Jump, Key};
use glass_bench_core::input::Command;
use glass_bench_core::prelude::*;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, Polyline, TextAlign, TextStyle};

use crate::theme::{ChartTokens, Skin, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartKind {
    Line,
    Bar,
}

#[derive(Clone, Copy, Debug)]
pub struct ChartData<'a> {
    pub values: &'a [f32],
    pub labels: &'a [&'a str],
    pub tight: bool,
}

impl<'a> ChartData<'a> {
    pub fn new(values: &'a [f32], labels: &'a [&'a str]) -> Self {
        Self {
            values,
            labels,
            tight: false,
        }
    }

    pub fn tight(mut self) -> Self {
        self.tight = true;
        self
    }

    fn label(&self, i: usize) -> &'a str {
        self.labels.get(i).copied().unwrap_or("")
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartAxis {
    pub lo: f32,
    pub hi: f32,
    pub step: f32,
}

impl ChartAxis {
    pub fn fit_tight(values: &[f32], target_ticks: usize) -> ChartAxis {
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for v in values.iter().copied().filter(|v| v.is_finite()) {
            lo = lo.min(v);
            hi = hi.max(v);
        }
        if lo > hi {
            return ChartAxis::fit(values, target_ticks);
        }
        let span = hi - lo;
        let pad = if span > 0.0 {
            span * 0.15
        } else {
            (hi.abs() * 0.05).max(1.0)
        };
        let floor = lo;
        let (lo, hi) = (lo - pad, hi + pad);
        let lo = if floor >= 0.0 { lo.max(0.0) } else { lo };
        let rough = (hi - lo) as f64 / target_ticks.max(1) as f64;
        let mag = 10f64.powf(rough.log10().floor());
        let norm = rough / mag;
        let nice = [1.0, 2.0, 2.5, 5.0, 10.0]
            .into_iter()
            .find(|n| *n >= norm - 1e-9)
            .unwrap_or(10.0);
        let step = (nice * mag) as f32;
        let mut lo = (lo / step).floor() * step;
        let mut hi = (hi / step).ceil() * step;
        if hi <= lo {
            hi = lo + step;
        }
        if lo == hi {
            lo -= step;
        }
        ChartAxis { lo, hi, step }
    }

    pub fn fit(values: &[f32], target_ticks: usize) -> ChartAxis {
        let finite = values.iter().copied().filter(|v| v.is_finite());
        let (mut lo, mut hi) = finite.fold((0.0f32, 0.0f32), |(a, b), v| (a.min(v), b.max(v)));
        if hi <= lo {
            hi = lo + 1.0;
        }
        let rough = (hi - lo) as f64 / target_ticks.max(1) as f64;
        let mag = 10f64.powf(rough.log10().floor());
        let norm = rough / mag;
        let nice = [1.0, 2.0, 2.5, 5.0, 10.0]
            .into_iter()
            .find(|n| *n >= norm - 1e-9)
            .unwrap_or(10.0);
        let step = (nice * mag) as f32;
        lo = (lo / step).floor() * step;
        hi = (hi / step).ceil() * step;
        if hi <= lo {
            hi = lo + step;
        }
        ChartAxis { lo, hi, step }
    }

    pub fn ticks(&self) -> Vec<f32> {
        let n = ((self.hi - self.lo) / self.step + 1e-3).floor() as usize;
        (0..=n)
            .map(|i| {
                let v = self.lo as f64 + i as f64 * self.step as f64;
                ((v * 1e6).round() / 1e6) as f32
            })
            .collect()
    }

    pub fn fraction(&self, v: f32) -> f32 {
        if !v.is_finite() {
            return 0.0;
        }
        ((v - self.lo) / (self.hi - self.lo)).clamp(0.0, 1.0)
    }
}

pub fn format_value(v: f32) -> String {
    let r = (v as f64 * 100.0).round() / 100.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        let s = format!("{:.2}", r);
        s.trim_end_matches('0').to_string()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChartLayout {
    pub kind: ChartKind,
    pub bounds: Rect,
    pub plot: Rect,
    pub readout: Rect,
    pub axis: ChartAxis,
    pub ticks: Vec<(f32, Rect)>,
    pub points: Vec<(f32, f32)>,
    pub bars: Vec<Rect>,
    pub x_labels: Vec<(usize, Rect)>,
    pub baseline_y: f32,
    pub empty: bool,
}

impl ChartLayout {
    pub fn point_rect(&self, i: usize, d: f32) -> Option<Rect> {
        let (x, y) = *self.points.get(i)?;
        Some(Rect::new(x - d * 0.5, y - d * 0.5, d, d))
    }

    pub fn nearest(&self, x: f32) -> Option<usize> {
        let centers: Vec<f32> = match self.kind {
            ChartKind::Line => self.points.iter().map(|p| p.0).collect(),
            ChartKind::Bar => self.bars.iter().map(|b| b.center().0).collect(),
        };
        centers
            .iter()
            .enumerate()
            .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
            .map(|(i, _)| i)
    }

    pub fn focus_rect(&self, i: usize, t: &ChartTokens) -> Option<Rect> {
        match self.kind {
            ChartKind::Line => self.point_rect(i, point_inset(t) * 2.0),
            ChartKind::Bar => self.bars.get(i).map(|b| b.inflate(t.ring_grow)),
        }
    }
}

fn point_inset(t: &ChartTokens) -> f32 {
    t.point_d * t.focus_point_gain * 0.5 + t.ring_grow
}

fn text_w(s: &str, size: f32, char_w: f32) -> f32 {
    s.chars().count() as f32 * size * char_w
}

pub fn chart_layout(theme: &Theme, kind: ChartKind, data: &ChartData, area: Rect) -> ChartLayout {
    let t = &theme.chart;
    let ts = &theme.type_scale;
    let axis_size = ts.hint * t.axis_scale;
    let value_size = ts.hint * t.value_scale;
    let axis_h = axis_size * ts.line_height;
    let header_h = value_size * ts.line_height + t.gap;
    let footer_h = axis_h + t.gap;
    let axis = if data.tight {
        ChartAxis::fit_tight(data.values, t.target_ticks)
    } else {
        ChartAxis::fit(data.values, t.target_ticks)
    };
    let ticks_v = axis.ticks();
    let y_w = ticks_v
        .iter()
        .map(|v| text_w(&format_value(*v), axis_size, t.char_w))
        .fold(0.0f32, f32::max);
    let gutter = y_w + t.gap;
    let plot = Rect::new(
        area.x + gutter,
        area.y + header_h,
        (area.w - gutter).max(1.0),
        (area.h - header_h - footer_h).max(t.min_plot_h),
    );
    let readout = Rect::new(area.x, area.y, area.w, value_size * ts.line_height);
    let y_of = |v: f32| plot.bottom() - axis.fraction(v) * plot.h;
    let ticks = ticks_v
        .iter()
        .map(|v| {
            let y = y_of(*v);
            (*v, Rect::new(area.x, y - axis_h * 0.5, y_w, axis_h))
        })
        .collect();
    let n = data.values.len();
    let baseline_y = y_of(0.0f32.clamp(axis.lo, axis.hi));
    let slot = plot.w / n.max(1) as f32;
    let inset = point_inset(t);
    let centers: Vec<f32> = (0..n)
        .map(|i| match kind {
            ChartKind::Line if n == 1 => plot.x + plot.w * 0.5,
            ChartKind::Line => {
                plot.x + inset + (plot.w - inset * 2.0).max(0.0) * i as f32 / (n - 1) as f32
            }
            ChartKind::Bar => plot.x + slot * (i as f32 + 0.5),
        })
        .collect();
    let points = match kind {
        ChartKind::Line => centers
            .iter()
            .zip(data.values)
            .map(|(x, v)| (*x, y_of(*v)))
            .collect(),
        ChartKind::Bar => Vec::new(),
    };
    let bars = match kind {
        ChartKind::Bar => {
            let w = (slot * (1.0 - t.bar_gap_ratio)).min(t.bar_max_w).max(1.0);
            centers
                .iter()
                .zip(data.values)
                .map(|(x, v)| {
                    let y = y_of(*v);
                    let (top, h) = if y <= baseline_y {
                        (y, baseline_y - y)
                    } else {
                        (baseline_y, y - baseline_y)
                    };
                    Rect::new(x - w * 0.5, top, w, h.max(t.min_bar_h.min(plot.h)))
                })
                .collect()
        }
        ChartKind::Line => Vec::new(),
    };
    let widest = (0..n)
        .map(|i| text_w(data.label(i), axis_size, t.char_w))
        .fold(0.0f32, f32::max);
    let pitch = match kind {
        ChartKind::Line if n > 1 => (plot.w - inset * 2.0) / (n - 1) as f32,
        _ => slot,
    };
    let stride = if n == 0 || widest <= 0.0 {
        1
    } else {
        ((widest + t.gap) / pitch.max(1.0)).ceil().max(1.0) as usize
    };
    let label_w = widest.max(1.0);
    let mut x_labels: Vec<(usize, Rect)> = Vec::new();
    let candidates: Vec<usize> = (0..n)
        .filter(|i| i % stride == 0 && !data.label(*i).is_empty())
        .collect();
    let last = candidates.last().copied();
    for i in candidates {
        let x = (centers[i] - label_w * 0.5)
            .max(area.x)
            .min((area.right() - label_w).max(area.x));
        let r = Rect::new(x, plot.bottom() + t.gap, label_w.min(area.w), axis_h);
        let collides = x_labels
            .last()
            .is_some_and(|(_, prev)| r.x < prev.right() + t.gap * 0.5);
        if !(collides && Some(i) == last) {
            x_labels.push((i, r));
        }
    }
    ChartLayout {
        kind,
        bounds: area,
        plot,
        readout,
        axis,
        ticks,
        points,
        bars,
        x_labels,
        baseline_y,
        empty: n == 0,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChartState {
    focus: Option<usize>,
    len: usize,
}

impl ChartState {
    pub fn new(len: usize) -> Self {
        Self {
            focus: if len > 0 { Some(0) } else { None },
            len,
        }
    }

    pub fn focused(&self) -> Option<usize> {
        self.focus
    }

    pub fn set_len(&mut self, len: usize) {
        self.len = len;
        self.focus = match (len, self.focus) {
            (0, _) => None,
            (_, None) => Some(0),
            (n, Some(i)) => Some(i.min(n - 1)),
        };
    }

    fn go(&mut self, i: usize) -> Option<usize> {
        if self.len == 0 || self.focus == Some(i) {
            return None;
        }
        self.focus = Some(i);
        self.focus
    }

    pub fn apply(&mut self, cmd: &Command, layout: &ChartLayout) -> Option<usize> {
        let cur = self.focus?;
        match cmd {
            Command::Key(Key::Right, true) => self.go((cur + 1).min(self.len - 1)),
            Command::Key(Key::Left, true) => self.go(cur.saturating_sub(1)),
            Command::Jump(Jump::RowEnd | Jump::Last) => self.go(self.len - 1),
            Command::Jump(Jump::RowStart | Jump::First) => self.go(0),
            Command::Press { at, .. } if layout.plot.contains(at.x, at.y) => {
                let i = layout.nearest(at.x)?;
                self.go(i)
            }
            _ => None,
        }
    }
}

pub fn sparkline(p: &mut Painter, rect: Rect, values: &[f32], look: &Sparkline) {
    let points: Vec<(f32, f32)> = sparkline_points(rect, values, look.range).collect();
    sparkline_area(p, points, rect.bottom(), look);
}

pub fn sparkline_points<'a>(
    rect: Rect,
    values: &'a [f32],
    range: Option<(f32, f32)>,
) -> impl Iterator<Item = (f32, f32)> + 'a {
    let axis = range.map_or_else(
        || ChartAxis::fit_tight(values, 1),
        |(lo, hi)| ChartAxis { lo, hi, step: 0.0 },
    );
    let last = values.len().saturating_sub(1).max(1) as f32;
    values.iter().enumerate().map(move |(i, v)| {
        let f = if axis.hi > axis.lo {
            axis.fraction(*v)
        } else {
            0.0
        };
        (
            rect.x + rect.w * i as f32 / last,
            rect.bottom() - rect.h * f,
        )
    })
}

pub fn sparkline_area(p: &mut Painter, points: Vec<(f32, f32)>, bottom: f32, look: &Sparkline) {
    let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) else {
        return;
    };
    let line = Polyline {
        points,
        closed: false,
    };
    let mut area = line.clone();
    area.points.push((last.0, bottom));
    area.points.push((first.0, bottom));
    area.closed = true;
    p.fill_path(&[area], look.color.alpha(look.fill_alpha));
    p.stroke_path(&[line], look.line_w, look.color);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sparkline {
    pub color: Color,
    pub fill_alpha: f32,
    pub line_w: f32,
    pub range: Option<(f32, f32)>,
}

fn grid(p: &mut Painter, s: &Skin, layout: &ChartLayout, data: &ChartData) {
    let th = &s.theme;
    let t = &th.chart;
    let axis_size = th.type_scale.hint * t.axis_scale;
    for (v, r) in &layout.ticks {
        let y = r.center().1;
        let alpha = if *v == 0.0 {
            t.baseline_alpha
        } else {
            t.grid_alpha
        };
        p.fill(
            Rect::new(layout.plot.x, y - t.grid_w * 0.5, layout.plot.w, t.grid_w),
            0.0,
            s.paper(alpha),
        );
        p.text(
            r.x,
            r.y,
            &format_value(*v),
            TextStyle::new(axis_size, th.type_scale.regular, s.txt(t.axis_text_alpha))
                .width(r.w)
                .lines(1)
                .align(TextAlign::Right),
        );
    }
    for (i, r) in &layout.x_labels {
        p.text(
            r.x,
            r.y,
            data.label(*i),
            TextStyle::new(axis_size, th.type_scale.regular, s.txt(t.axis_text_alpha))
                .width(r.w)
                .lines(1)
                .align(TextAlign::Center),
        );
    }
}

fn readout(
    p: &mut Painter,
    s: &Skin,
    layout: &ChartLayout,
    data: &ChartData,
    focus: Option<usize>,
) {
    let th = &s.theme;
    let t = &th.chart;
    let size = th.type_scale.hint * t.value_scale;
    let text = match focus.filter(|i| *i < data.values.len()) {
        Some(i) => {
            let v = format_value(data.values[i]);
            match data.label(i) {
                "" => v,
                l => format!("{l}  {v}"),
            }
        }
        None if layout.empty => "No data".to_string(),
        None => String::new(),
    };
    if text.is_empty() {
        return;
    }
    p.text(
        layout.readout.x,
        layout.readout.y,
        &text,
        TextStyle::new(size, th.type_scale.bold, s.txt(t.readout_alpha))
            .width(layout.readout.w)
            .lines(1)
            .align(TextAlign::Right),
    );
}

fn dot(p: &mut Painter, x: f32, y: f32, d: f32, c: glass_bench_core::Color) {
    p.fill(Rect::new(x - d * 0.5, y - d * 0.5, d, d), d * 0.5, c);
}

fn segment(p: &mut Painter, a: (f32, f32), b: (f32, f32), w: f32, c: glass_bench_core::Color) {
    p.line(a, b, w, c);
}

pub fn line_chart(
    p: &mut Painter,
    s: &Skin,
    layout: &ChartLayout,
    data: &ChartData,
    focus: Option<usize>,
    focus_amount: f32,
) {
    let th = &s.theme;
    let t = &th.chart;
    let f = focus_amount.clamp(0.0, 1.0);
    grid(p, s, layout, data);
    readout(p, s, layout, data, focus);
    let line = th.accent.mix(th.paper, t.line_mix);
    p.push_clip(layout.plot.inflate(point_inset(t)));
    for w in layout.points.windows(2) {
        segment(p, w[0], w[1], t.line_w, line.alpha(t.line_alpha));
    }
    for (i, (x, y)) in layout.points.iter().enumerate() {
        let on = focus == Some(i);
        let d = if on {
            t.point_d * t.focus_point_gain
        } else {
            t.point_d
        };
        if on && f > t.focus_epsilon {
            p.fill(
                Rect::new(
                    *x - t.guide_w * 0.5,
                    layout.plot.y,
                    t.guide_w,
                    layout.plot.h,
                ),
                0.0,
                s.paper(t.guide_alpha * f),
            );
            let r = Rect::new(*x - d * 0.5, *y - d * 0.5, d, d);
            if !s.pointer {
                p.glow(r, d * 0.5, t.glow_blur, th.accent.alpha(t.glow_alpha * f));
            }
            if let Some(ring) = layout.focus_rect(i, t) {
                p.ring(ring, ring.w * 0.5, t.ring_width, s.paper(t.ring_alpha * f));
            }
        }
        dot(p, *x, *y, d, s.paper(t.point_alpha));
    }
    p.pop_clip();
}

pub fn trend_chart(p: &mut Painter, s: &Skin, layout: &ChartLayout, data: &ChartData) {
    let th = &s.theme;
    let t = &th.chart;
    grid(p, s, layout, data);
    readout(p, s, layout, data, None);
    let line = th.accent.mix(th.paper, t.line_mix);
    p.push_clip(layout.plot.inflate(point_inset(t)));
    for w in layout.points.windows(2) {
        segment(p, w[0], w[1], t.line_w, line.alpha(t.line_alpha));
    }
    if let Some((x, y)) = layout.points.last() {
        dot(p, *x, *y, t.point_d, s.paper(t.point_alpha));
    }
    p.pop_clip();
}

pub fn bar_chart(
    p: &mut Painter,
    s: &Skin,
    layout: &ChartLayout,
    data: &ChartData,
    focus: Option<usize>,
    focus_amount: f32,
) {
    let th = &s.theme;
    let t = &th.chart;
    let f = focus_amount.clamp(0.0, 1.0);
    grid(p, s, layout, data);
    readout(p, s, layout, data, focus);
    for (i, b) in layout.bars.iter().enumerate() {
        let on = focus == Some(i);
        let r = t.bar_radius.min(b.w * 0.5).min(b.h * 0.5);
        let base = th.accent.mix(th.paper, t.line_mix);
        let c = if on {
            base.alpha(t.bar_alpha + (1.0 - t.bar_alpha) * f)
        } else {
            base.alpha(t.bar_alpha)
        };
        if on && f > t.focus_epsilon {
            if !s.pointer {
                p.glow(*b, r, t.glow_blur, th.accent.alpha(t.glow_alpha * f));
            }
            if let Some(ring) = layout.focus_rect(i, t) {
                p.ring(
                    ring,
                    r + t.ring_grow,
                    t.ring_width,
                    s.paper(t.ring_alpha * f),
                );
            }
        }
        p.fill(*b, r, c);
    }
}
