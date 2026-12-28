use alloc::vec::Vec;
#[cfg(not(feature = "std"))]
use glass_bench_core::prelude::F32Math;
use glass_bench_core::text_field::{Display, TextField};
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, TextMeasurer, TextStyle};

use crate::components::pill_focus;
use crate::theme::{Skin, TextInputTokens, Theme};

pub trait TextMeasure {
    fn width(&mut self, text: &str, size: f32, weight: u16) -> f32;

    fn width_digits(&mut self, text: &str, size: f32, weight: u16, tabular: bool) -> f32 {
        let _ = tabular;
        self.width(text, size, weight)
    }
}

pub struct TabularMeasure<'a> {
    pub inner: &'a mut dyn TextMeasure,
    pub tabular: bool,
}

impl TextMeasure for TabularMeasure<'_> {
    fn width(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        self.inner.width_digits(text, size, weight, self.tabular)
    }

    fn width_digits(&mut self, text: &str, size: f32, weight: u16, tabular: bool) -> f32 {
        self.inner
            .width_digits(text, size, weight, self.tabular || tabular)
    }
}

impl<T: TextMeasurer + ?Sized> TextMeasure for T {
    fn width(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        self.width_digits(text, size, weight, false)
    }

    fn width_digits(&mut self, text: &str, size: f32, weight: u16, tabular: bool) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let mut style = TextStyle::new(size, weight, glass_bench_core::Color::WHITE)
            .width(100000.0)
            .lines(1)
            .keep_edge_spaces();
        style.tabular = tabular;
        self.measure_text(text, &style).width
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInputLayout {
    pub bounds: Rect,
    pub text: Rect,
    pub size: f32,
    pub line_h: f32,
}

pub fn text_input_layout(theme: &Theme, area: Rect) -> TextInputLayout {
    let t = &theme.text_input;
    let h = area.h.max(t.min_height);
    let bounds = Rect::new(area.x, area.y + (area.h - h) * 0.5, area.w, h);
    let line_h = t.text_size * theme.type_scale.line_height;
    let text = Rect::new(
        bounds.x + t.pad,
        bounds.y + (h - line_h) * 0.5,
        (bounds.w - t.pad * 2.0).max(1.0),
        line_h,
    );
    TextInputLayout {
        bounds,
        text,
        size: t.text_size,
        line_h,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInputGeometry {
    pub text_x: f32,
    pub selection: Option<Rect>,
    pub underline: Option<Rect>,
    pub caret: Rect,
}

#[derive(Clone, Copy, Debug)]
pub struct TextInputState {
    reduced: bool,
    period: f32,
    clock: f32,
    scroll: f32,
    scroll_y: f32,
    tabular: bool,
}

impl TextInputState {
    pub fn new(theme: &Theme) -> Self {
        Self {
            reduced: theme.reduced_motion,
            period: theme.text_input.blink_period.max(0.1),
            clock: 0.0,
            scroll: 0.0,
            scroll_y: 0.0,
            tabular: theme.type_scale.tabular,
        }
    }

    pub fn set_tabular(&mut self, tabular: bool) {
        self.tabular = tabular;
    }

    pub fn scroll(&self) -> f32 {
        self.scroll
    }

    pub fn scroll_y(&self) -> f32 {
        self.scroll_y
    }

    pub fn step(&mut self, dt: f32) {
        self.clock = (self.clock + dt.max(0.0)) % self.period;
    }

    pub fn touch(&mut self) {
        self.clock = 0.0;
    }

    pub fn caret_visible(&self) -> bool {
        self.reduced || self.clock < self.period * 0.5
    }

    pub fn is_animating(&self) -> bool {
        !self.reduced
    }

    pub fn fit(
        &mut self,
        m: &mut dyn TextMeasure,
        t: &TextInputTokens,
        layout: &TextInputLayout,
        display: &Display,
        weight: u16,
    ) {
        let m = &mut TabularMeasure {
            inner: m,
            tabular: self.tabular,
        };
        let total = m.width(&display.text, layout.size, weight);
        let caret = m.width(&display.text[..display.caret], layout.size, weight);
        let view = layout.text.w;
        let reach = t.caret_width + t.caret_margin;
        let mut s = self.scroll;
        if caret - s > view - reach {
            s = caret - (view - reach);
        }
        if caret < s {
            s = caret;
        }
        let max = (total + reach - view).max(0.0);
        self.scroll = s.clamp(0.0, max);
    }

    pub fn fit_wrapped(
        &mut self,
        m: &mut dyn TextMeasure,
        layout: &TextInputLayout,
        display: &Display,
        weight: u16,
    ) {
        let m = &mut TabularMeasure {
            inner: m,
            tabular: self.tabular,
        };
        let lines = text_input_lines(m, &display.text, layout.size, weight, layout.text.w);
        let rows = text_input_rows(layout);
        let caret = text_input_line_at(&lines, display.caret);
        let mut s = self.scroll_y;
        if (caret as f32) < s {
            s = caret as f32;
        }
        if caret >= s as usize + rows {
            s = (caret + 1 - rows) as f32;
        }
        let max = lines.len().saturating_sub(rows) as f32;
        self.scroll_y = s.clamp(0.0, max);
    }
}

pub fn text_input_lines(
    m: &mut dyn TextMeasure,
    text: &str,
    size: f32,
    weight: u16,
    avail: f32,
) -> Vec<core::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut offset = 0;
    for para in text.split('\n') {
        let mut start = 0;
        let mut last_space: Option<usize> = None;
        let mut i = 0;
        while i < para.len() {
            let ch = para[i..].chars().next().unwrap_or(' ');
            let next = i + ch.len_utf8();
            if i > start && m.width(&para[start..next], size, weight) > avail {
                let cut = match last_space {
                    Some(s) if s > start && s <= i => s,
                    _ => i,
                };
                out.push(offset + start..offset + cut);
                start = cut;
                last_space = None;
                continue;
            }
            if ch == ' ' {
                last_space = Some(next);
            }
            i = next;
        }
        out.push(offset + start..offset + para.len());
        offset += para.len() + 1;
    }
    out
}

pub fn text_input_rows(layout: &TextInputLayout) -> usize {
    ((layout.text.h / layout.line_h.max(f32::EPSILON)).round() as usize).max(1)
}

pub fn text_input_line_at(lines: &[core::ops::Range<usize>], at: usize) -> usize {
    let mut k = 0;
    for (i, l) in lines.iter().enumerate() {
        if l.start <= at {
            k = i;
        }
    }
    k
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextInputWrap {
    pub lines: Vec<core::ops::Range<usize>>,
    pub top: f32,
    pub left: f32,
    pub caret: Rect,
    pub selection: Vec<Rect>,
    pub underline: Option<Rect>,
}

pub fn text_input_wrap(
    m: &mut dyn TextMeasure,
    theme: &Theme,
    layout: &TextInputLayout,
    display: &Display,
    state: &TextInputState,
) -> TextInputWrap {
    let m = &mut theme.type_scale.measure(m);
    let t = &theme.text_input;
    let w = theme.type_scale.medium;
    let lines = text_input_lines(m, &display.text, layout.size, w, layout.text.w);
    let top = layout.text.y - state.scroll_y();
    let left = layout.text.x;
    let y_at = |k: usize| top + k as f32 * layout.line_h;
    let x_at = |m: &mut dyn TextMeasure, k: usize, at: usize| -> f32 {
        let l = &lines[k];
        let upto = at.clamp(l.start, l.end);
        left + m.width(&display.text[l.start..upto], layout.size, w)
    };
    let caret_line = text_input_line_at(&lines, display.caret);
    let caret = Rect::new(
        x_at(m, caret_line, display.caret),
        y_at(caret_line),
        t.caret_width,
        layout.line_h,
    );
    let mut selection = Vec::new();
    if let Some((a, b)) = display.selection {
        for (k, l) in lines.iter().enumerate() {
            let lo = a.max(l.start);
            let hi = b.min(l.end);
            if lo > hi || (lo == hi && lines.len() > 1) {
                continue;
            }
            let x0 = x_at(m, k, lo);
            let x1 = if hi == l.end && b > l.end {
                left + m.width(&display.text[l.start..hi], layout.size, w)
            } else {
                x_at(m, k, hi)
            };
            selection.push(Rect::new(x0, y_at(k), (x1 - x0).max(0.0), layout.line_h));
        }
    }
    let underline = display.preedit.map(|(a, b)| {
        let k = text_input_line_at(&lines, a);
        let x0 = x_at(m, k, a);
        let x1 = x_at(m, k, b);
        Rect::new(
            x0,
            y_at(k) + layout.line_h - t.underline_height,
            (x1 - x0).max(0.0),
            t.underline_height,
        )
    });
    TextInputWrap {
        lines,
        top,
        left,
        caret,
        selection,
        underline,
    }
}

pub fn text_input_geometry(
    m: &mut dyn TextMeasure,
    theme: &Theme,
    layout: &TextInputLayout,
    display: &Display,
    state: &TextInputState,
) -> TextInputGeometry {
    let m: &mut dyn TextMeasure = &mut theme.type_scale.measure(m);
    let t = &theme.text_input;
    let w = theme.type_scale.medium;
    let x_at = |m: &mut dyn TextMeasure, i: usize| {
        layout.text.x - state.scroll + m.width(&display.text[..i], layout.size, w)
    };
    let span = |m: &mut dyn TextMeasure, a: usize, b: usize, y: f32, h: f32| {
        let (x0, x1) = (x_at(m, a), x_at(m, b));
        Rect::new(x0, y, (x1 - x0).max(0.0), h)
    };
    let selection = display
        .selection
        .map(|(a, b)| span(m, a, b, layout.text.y, layout.line_h));
    let underline = display.preedit.map(|(a, b)| {
        span(
            m,
            a,
            b,
            layout.text.y + layout.line_h - t.underline_height,
            t.underline_height,
        )
    });
    let cx = x_at(m, display.caret);
    TextInputGeometry {
        text_x: layout.text.x - state.scroll,
        selection,
        underline,
        caret: Rect::new(cx, layout.text.y, t.caret_width, layout.line_h),
    }
}

pub fn text_input_caret_rect(
    m: &mut dyn TextMeasure,
    theme: &Theme,
    layout: &TextInputLayout,
    field: &TextField,
    state: &TextInputState,
) -> Rect {
    let display = field.display();
    let g = text_input_geometry(m, theme, layout, &display, state);
    g.caret.intersect(&layout.bounds).unwrap_or(g.caret)
}

pub fn text_input_index_at(
    m: &mut dyn TextMeasure,
    theme: &Theme,
    layout: &TextInputLayout,
    field: &TextField,
    state: &TextInputState,
    x: f32,
) -> usize {
    let m = &mut theme.type_scale.measure(m);
    let display = field.display();
    let w = theme.type_scale.medium;
    let local = x - layout.text.x + state.scroll;
    let bounds = display.boundaries();
    let mut best = 0;
    let mut best_d = f32::MAX;
    for b in bounds {
        let d = (m.width(&display.text[..b], layout.size, w) - local).abs();
        if d < best_d {
            best_d = d;
            best = b;
        }
    }
    field.index_from_display(best)
}

pub fn register_text_input(hits: &mut glass_bench_core::router::Hits, layout: &TextInputLayout) {
    hits.field(layout.bounds);
}

pub fn text_input_caret_color(theme: &Theme) -> Color {
    let ink = theme.ink.alpha(1.0);
    theme
        .text_input
        .caret
        .resolve(ink, ink, theme.paper.alpha(1.0))
}

pub fn text_input_focused_fill(theme: &Theme) -> Color {
    let f = theme.paper.alpha(1.0);
    theme.ink.alpha(1.0).mix(f, theme.focus.fill)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInputOptions {
    pub fill: bool,
}

impl Default for TextInputOptions {
    fn default() -> Self {
        Self { fill: true }
    }
}

pub fn text_input_visible_range(
    m: &mut dyn TextMeasure,
    layout: &TextInputLayout,
    text: &str,
    weight: u16,
    scroll: f32,
) -> (usize, usize) {
    let mut start = None;
    let mut end = 0;
    let limit = scroll + layout.text.w;
    for (i, c) in text.char_indices().map(|(i, c)| (i, c.len_utf8())) {
        let before = m.width(&text[..i], layout.size, weight);
        let after = m.width(&text[..i + c], layout.size, weight);
        if start.is_none() && before >= scroll - 0.01 {
            start = Some(i);
        }
        if after <= limit + 0.01 {
            end = i + c;
        } else {
            break;
        }
    }
    let start = start.unwrap_or(text.len());
    (start, end.max(start))
}

#[allow(clippy::too_many_arguments)]
pub fn text_input(
    p: &mut Painter,
    s: &Skin,
    m: &mut dyn TextMeasure,
    layout: &TextInputLayout,
    field: &TextField,
    state: &TextInputState,
    focus: f32,
    placeholder: &str,
) {
    text_input_with(
        p,
        s,
        m,
        layout,
        field,
        state,
        focus,
        placeholder,
        TextInputOptions::default(),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn text_input_with(
    p: &mut Painter,
    s: &Skin,
    m: &mut dyn TextMeasure,
    layout: &TextInputLayout,
    field: &TextField,
    state: &TextInputState,
    focus: f32,
    placeholder: &str,
    options: TextInputOptions,
) {
    let m = &mut s.theme.type_scale.measure(m);
    let th = &s.theme;
    let t = &th.text_input;
    let f = focus.clamp(0.0, 1.0);
    let b = layout.bounds;
    if options.fill {
        pill_focus(p, s, b, t.radius, f, t.rest_alpha, t.glow_blur);
    }
    let display = field.display();
    let g = text_input_geometry(m, th, layout, &display, state);
    let clip = Rect::new(layout.text.x, b.y, layout.text.w, b.h);
    p.push_clip(clip);
    if let Some(sel) = g.selection.and_then(|r| r.intersect(&clip)) {
        p.fill(sel, t.selection_radius, th.accent.alpha(t.selection_alpha));
    }
    let lift = if s.pointer || !options.fill { 0.0 } else { f };
    let ink = s.txt(t.text_alpha).mix(th.ink, lift);
    let style = th.type_scale.style(layout.size, th.type_scale.medium, ink);
    if display.text.is_empty() {
        p.text(
            layout.text.x,
            layout.text.y,
            placeholder,
            th.type_scale
                .style(
                    layout.size,
                    th.type_scale.medium,
                    s.txt(t.placeholder_alpha)
                        .mix(th.ink.alpha(t.placeholder_alpha), lift),
                )
                .width(layout.text.w)
                .lines(1),
        );
    } else {
        let (a, z) = text_input_visible_range(
            m,
            layout,
            &display.text,
            th.type_scale.medium,
            state.scroll(),
        );
        let x = layout.text.x - state.scroll()
            + m.width(&display.text[..a], layout.size, th.type_scale.medium);
        let slice = &display.text[a..z];
        let w = m.width(slice, layout.size, th.type_scale.medium) + t.slice_slack;
        p.text(
            x,
            layout.text.y,
            slice,
            style.width(w).lines(1).keep_edge_spaces(),
        );
    }
    if let Some(u) = g.underline {
        p.fill(u, 0.0, ink);
    }
    if f > 0.0 && state.caret_visible() && display.selection.is_none() {
        p.fill(
            g.caret,
            t.caret_width * 0.5,
            text_input_caret_color(th).fade(f.max(t.caret_min_fade)),
        );
    }
    p.pop_clip();
}
