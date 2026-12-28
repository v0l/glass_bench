use glass_bench_core::focus::{Jump, Key};
use glass_bench_core::input::Command;
use glass_bench_core::prelude::*;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, Polyline, TextAlign};

use crate::theme::{ChartTokens, Skin, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartKind {
    Line,
    Bar,
}

#[derive(Clone, Copy, Debug)]
pub struct ChartSeries<'a> {
    pub name: &'a str,
    pub values: &'a [f32],
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartAxisStyle {
    pub line: Color,
    pub base: Color,
    pub text_size: f32,
    pub label_h: f32,
    pub width: f32,
    pub footer: f32,
    pub tick_len: f32,
    pub text_gap: f32,
    pub line_w: f32,
    pub bar_gap_ratio: f32,
    pub ticks: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartTipStyle {
    pub fill: Color,
    pub border: Color,
    pub text: Color,
    pub cursor: Color,
    pub text_size: f32,
    pub line_h: f32,
    pub radius: f32,
    pub pad: (f32, f32),
    pub gap: f32,
    pub offset: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ChartData<'a> {
    pub values: &'a [f32],
    pub labels: &'a [&'a str],
    pub tight: bool,
    pub series: &'a [ChartSeries<'a>],
    pub axis: Option<ChartAxisStyle>,
    pub tip: Option<ChartTipStyle>,
    pub tip_order: &'a [usize],
    pub tip_widths: &'a [f32],
}

impl<'a> ChartData<'a> {
    pub fn new(values: &'a [f32], labels: &'a [&'a str]) -> Self {
        Self {
            values,
            labels,
            tight: false,
            series: &[],
            axis: None,
            tip: None,
            tip_order: &[],
            tip_widths: &[],
        }
    }

    pub fn stacked(series: &'a [ChartSeries<'a>], labels: &'a [&'a str]) -> Self {
        Self {
            series,
            ..Self::new(&[], labels)
        }
    }

    pub fn with_axis(mut self, style: ChartAxisStyle) -> Self {
        self.axis = Some(style);
        self
    }

    pub fn with_tip(mut self, style: ChartTipStyle) -> Self {
        self.tip = Some(style);
        self
    }

    pub fn with_tip_order(mut self, order: &'a [usize]) -> Self {
        self.tip_order = order;
        self
    }

    pub fn len(&self) -> usize {
        self.series
            .iter()
            .map(|s| s.values.len())
            .fold(self.values.len(), usize::max)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn total(&self, i: usize) -> f32 {
        if self.series.is_empty() {
            return self.values.get(i).copied().unwrap_or(0.0);
        }
        self.series.iter().map(|s| stack_value(s, i)).sum()
    }

    pub fn tight(mut self) -> Self {
        self.tight = true;
        self
    }

    fn label(&self, i: usize) -> &'a str {
        self.labels.get(i).copied().unwrap_or("")
    }
}

fn stack_value(s: &ChartSeries, i: usize) -> f32 {
    s.values
        .get(i)
        .copied()
        .filter(|v| v.is_finite())
        .map_or(0.0, |v| v.max(0.0))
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

    pub fn counting(max: f32, ticks: usize) -> ChartAxis {
        let parts = ticks.max(2) - 1;
        let max = if max.is_finite() { max.max(0.0) } else { 0.0 };
        let rough = max as f64 / parts as f64;
        let step = if rough <= 1.0 {
            1.0
        } else {
            let digits = rough.log10().floor() as i32 + 1;
            let mag = 10f64.powi(digits);
            let parts_per_one = f64::from(if digits == 1 { 10u8 } else { 20u8 });
            let nice = (rough / mag * parts_per_one - 1e-9).ceil() / parts_per_one;
            (nice * mag - 1e-9).ceil()
        };
        ChartAxis {
            lo: 0.0,
            hi: (step * parts as f64) as f32,
            step: step as f32,
        }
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
    pub segments: Vec<(usize, usize, Rect)>,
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
    let styled = data.axis;
    let axis_size = styled.map_or(ts.hint * t.axis_scale, |a| a.text_size);
    let value_size = ts.hint * t.value_scale;
    let axis_h = axis_size * ts.line_height;
    let header_h = match styled {
        Some(_) => 0.0,
        None => value_size * ts.line_height + t.gap,
    };
    let footer_h = styled.map_or(axis_h + t.gap, |a| a.footer);
    let n = data.len();
    let totals: Vec<f32> = (0..n).map(|i| data.total(i)).collect();
    let axis = match styled {
        Some(a) => ChartAxis::counting(totals.iter().copied().fold(0.0, f32::max), a.ticks),
        None if data.tight => ChartAxis::fit_tight(&totals, t.target_ticks),
        None => ChartAxis::fit(&totals, t.target_ticks),
    };
    let ticks_v = axis.ticks();
    let y_w = ticks_v
        .iter()
        .map(|v| text_w(&format_value(*v), axis_size, t.char_w))
        .fold(0.0f32, f32::max);
    let gutter = styled.map_or(y_w + t.gap, |a| a.width);
    let y_w = styled.map_or(y_w, |a| (a.width - a.tick_len - a.text_gap).max(1.0));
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
            let top = y - axis_h * 0.5;
            let top = match styled {
                Some(a) => top.max(area.y + (a.label_h - axis_h) * 0.5),
                None => top,
            };
            (*v, Rect::new(area.x, top, y_w, axis_h))
        })
        .collect();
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
            .zip(&totals)
            .map(|(x, v)| (*x, y_of(*v)))
            .collect(),
        ChartKind::Bar => Vec::new(),
    };
    let min_bar_h = match styled {
        Some(_) => 0.0,
        None => t.min_bar_h.min(plot.h),
    };
    let bars: Vec<Rect> = match kind {
        ChartKind::Bar => {
            let w = match styled {
                Some(a) => slot * (1.0 - a.bar_gap_ratio),
                None => (slot * (1.0 - t.bar_gap_ratio)).min(t.bar_max_w),
            }
            .max(1.0);
            centers
                .iter()
                .zip(&totals)
                .map(|(x, v)| {
                    let y = y_of(*v);
                    let (top, h) = if y <= baseline_y {
                        (y, baseline_y - y)
                    } else {
                        (baseline_y, y - baseline_y)
                    };
                    Rect::new(x - w * 0.5, top, w, h.max(min_bar_h))
                })
                .collect()
        }
        ChartKind::Line => Vec::new(),
    };
    let mut segments = Vec::new();
    for (i, bar) in bars.iter().enumerate() {
        let mut below = 0.0;
        for (s, series) in data.series.iter().enumerate() {
            let v = stack_value(series, i);
            if v <= 0.0 {
                continue;
            }
            let (top, bottom) = (y_of(below + v), y_of(below));
            segments.push((i, s, Rect::new(bar.x, top, bar.w, bottom - top)));
            below += v;
        }
    }
    let widest = (0..n)
        .filter(|_| styled.is_none())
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
        .filter(|i| styled.is_none() && i % stride == 0 && !data.label(*i).is_empty())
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
        segments,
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
    if let Some(a) = data.axis {
        styled_axis(p, s, layout, &a);
        return;
    }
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
            th.type_scale
                .style(axis_size, th.type_scale.regular, s.txt(t.axis_text_alpha))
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
            th.type_scale
                .style(axis_size, th.type_scale.regular, s.txt(t.axis_text_alpha))
                .width(r.w)
                .lines(1)
                .align(TextAlign::Center),
        );
    }
}

fn styled_axis(p: &mut Painter, s: &Skin, layout: &ChartLayout, a: &ChartAxisStyle) {
    let plot = layout.plot;
    let half = a.line_w * 0.5;
    p.fill(
        Rect::new(plot.x, plot.bottom() - half, plot.w, a.line_w),
        0.0,
        a.base,
    );
    p.fill(
        Rect::new(plot.x - half, plot.y, a.line_w, plot.h),
        0.0,
        a.line,
    );
    for (v, r) in &layout.ticks {
        let y = plot.bottom() - layout.axis.fraction(*v) * plot.h;
        p.fill(
            Rect::new(plot.x - a.tick_len, y - half, a.tick_len, a.line_w),
            0.0,
            a.line,
        );
        p.text(
            r.x,
            r.y,
            &format_value(*v),
            s.theme
                .type_scale
                .style(a.text_size, s.theme.type_scale.regular, a.line)
                .width(r.w)
                .lines(1)
                .align(TextAlign::Right),
        );
    }
}

pub fn chart_slot_at(layout: &ChartLayout, x: f32, y: f32) -> Option<usize> {
    let n = layout.bars.len();
    if n == 0 || !layout.plot.contains(x, y) {
        return None;
    }
    let slot = layout.plot.w / n as f32;
    Some((((x - layout.plot.x) / slot) as usize).min(n - 1))
}

fn tip_rows<'a>(data: &ChartData<'a>, i: usize) -> Vec<(&'a str, String)> {
    if data.series.is_empty() {
        return vec![("", format_value(data.total(i)))];
    }
    let order: Vec<usize> = match data.tip_order {
        [] => (0..data.series.len()).collect(),
        order => order.to_vec(),
    };
    order
        .into_iter()
        .filter_map(|s| data.series.get(s))
        .map(|s| (s.name, format_value(stack_value(s, i))))
        .collect()
}

pub fn chart_tip_width(data: &ChartData, i: usize, width: &mut dyn FnMut(&str) -> f32) -> f32 {
    let gap = data.tip.map_or(0.0, |t| t.text_size);
    let title = width(data.label(i));
    tip_rows(data, i).iter().fold(title, |most, (name, value)| {
        most.max(width(name) + width(value) + gap)
    })
}

pub fn chart_tip_rect(
    theme: &Theme,
    layout: &ChartLayout,
    data: &ChartData,
    i: usize,
    at: (f32, f32),
) -> Option<Rect> {
    let tip = data.tip?;
    let rows = tip_rows(data, i);
    let line_h = tip.line_h;
    let inner = data.tip_widths.get(i).copied().unwrap_or_else(|| {
        chart_tip_width(data, i, &mut |s| {
            text_w(s, tip.text_size, theme.chart.char_w)
        })
    });
    let title = usize::from(!data.label(i).is_empty());
    let lines = (rows.len() + title) as f32;
    let w = inner + tip.pad.0 * 2.0;
    let h = lines * line_h + (lines - 1.0).max(0.0) * tip.gap + tip.pad.1 * 2.0;
    let b = layout.bounds;
    let place = |at: f32, size: f32, lo: f32, hi: f32| {
        let after = at + tip.offset;
        if after + size <= hi {
            after
        } else {
            (at - tip.offset - size).min(hi - size).max(lo)
        }
    };
    Some(Rect::new(
        place(at.0, w, b.x, b.right()),
        place(at.1, h, b.y, b.bottom()),
        w,
        h,
    ))
}

pub fn chart_cursor(p: &mut Painter, layout: &ChartLayout, data: &ChartData, i: usize) {
    let Some(tip) = data.tip else {
        return;
    };
    let slot = layout.plot.w / layout.bars.len().max(1) as f32;
    p.fill(
        Rect::new(
            layout.plot.x + slot * i as f32,
            layout.plot.y,
            slot,
            layout.plot.h,
        ),
        0.0,
        tip.cursor,
    );
}

pub fn chart_tip(
    p: &mut Painter,
    s: &Skin,
    layout: &ChartLayout,
    data: &ChartData,
    i: usize,
    at: (f32, f32),
) {
    let th = &s.theme;
    let (Some(tip), Some(r)) = (data.tip, chart_tip_rect(th, layout, data, i, at)) else {
        return;
    };
    p.fill(r, tip.radius, tip.border);
    p.fill(r.inflate(-1.0), tip.radius - 1.0, tip.fill);
    let line_h = tip.line_h;
    let style = |align: TextAlign| {
        let mut style = th
            .type_scale
            .style(tip.text_size, th.type_scale.regular, tip.text)
            .width(r.w - tip.pad.0 * 2.0)
            .lines(1)
            .align(align);
        style.line_height = line_h / tip.text_size;
        style
    };
    let x = r.x + tip.pad.0;
    let mut y = r.y + tip.pad.1;
    if !data.label(i).is_empty() {
        p.text(x, y, data.label(i), style(TextAlign::Left));
        y += line_h + tip.gap;
    }
    for (name, value) in tip_rows(data, i) {
        p.text(x, y, name, style(TextAlign::Left));
        p.text(x, y, &value, style(TextAlign::Right));
        y += line_h + tip.gap;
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
    if data.axis.is_some() {
        return;
    }
    let text = match focus.filter(|i| *i < data.len()) {
        Some(i) => {
            let v = format_value(data.total(i));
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
        th.type_scale
            .style(size, th.type_scale.bold, s.txt(t.readout_alpha))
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
        if data.series.is_empty() {
            p.fill(*b, r, c);
        }
    }
    for (_, series, rect) in &layout.segments {
        p.fill(*rect, 0.0, data.series[*series].color);
    }
}
