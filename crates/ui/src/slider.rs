use glass_bench_core::Rect;
use glass_bench_core::flow::{Align, Dim, Edges, FlexStyle, Item, Justify, flex};
use glass_bench_core::focus::{InputConfig, Jump, Key};
use glass_bench_core::input::{Command, LINE_PX};
use glass_bench_core::motion::{Spring, SpringConfig, time};
#[cfg(not(feature = "std"))]
#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use glass_bench_core::prelude::{F32Math, F64Math};
use glass_bench_paint::{Painter, TextAlign};

use crate::theme::{Skin, SliderTokens, Theme, corner};

const MAX_TIER: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderSpec {
    pub min: f32,
    pub max: f32,
    pub step: f32,
}

impl SliderSpec {
    pub fn new(min: f32, max: f32, step: f32) -> Self {
        let (min, max) = if max < min { (max, min) } else { (min, max) };
        Self { min, max, step }
    }

    fn span(&self) -> f64 {
        (self.max as f64 - self.min as f64).max(0.0)
    }

    fn grid_last(&self) -> u32 {
        if self.step <= 0.0 || self.span() <= 0.0 {
            return 0;
        }
        (self.span() / self.step as f64 + 1e-6).floor() as u32
    }

    fn point(&self, i: u32) -> f32 {
        let last = self.grid_last();
        let v = self.min as f64 + i.min(last) as f64 * self.step as f64;
        let v = (v * 1e6).round() / 1e6;
        if i > last || v > self.max as f64 {
            self.max
        } else {
            v as f32
        }
    }

    fn top_index(&self) -> u32 {
        let last = self.grid_last();
        if self.span() > 0.0 && self.point(last) < self.max {
            last + 1
        } else {
            last
        }
    }

    fn at(&self, i: u32) -> f32 {
        if i > self.grid_last() {
            self.max
        } else {
            self.point(i)
        }
    }

    fn nearest_index(&self, v: f32) -> u32 {
        let top = self.top_index();
        if top == 0 || self.step <= 0.0 {
            return 0;
        }
        let guess = ((v as f64 - self.min as f64) / self.step as f64)
            .round()
            .clamp(0.0, top as f64) as u32;
        let lo = guess.saturating_sub(1);
        let hi = (guess + 1).min(top);
        (lo..=hi)
            .min_by(|a, b| {
                let da = (self.at(*a) - v).abs();
                let db = (self.at(*b) - v).abs();
                da.total_cmp(&db)
            })
            .unwrap_or(0)
    }

    pub fn snap(&self, v: f32) -> f32 {
        if self.span() <= 0.0 || self.step <= 0.0 {
            return v.clamp(self.min, self.max);
        }
        self.at(self.nearest_index(v.clamp(self.min, self.max)))
    }

    pub fn nudge(&self, v: f32, steps: i32) -> f32 {
        if self.span() <= 0.0 || self.step <= 0.0 {
            return self.min;
        }
        let top = self.top_index() as i64;
        let i = (self.nearest_index(v) as i64 + steps as i64).clamp(0, top);
        self.at(i as u32)
    }

    pub fn fraction(&self, v: f32) -> f32 {
        if self.span() <= 0.0 {
            return 0.0;
        }
        (((v as f64 - self.min as f64) / self.span()) as f32).clamp(0.0, 1.0)
    }

    pub fn value_at(&self, fraction: f32) -> f32 {
        let f = fraction.clamp(0.0, 1.0) as f64;
        self.snap((self.min as f64 + f * self.span()) as f32)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Repeater {
    cfg: InputConfig,
    active: bool,
    elapsed: f64,
    next: f64,
}

impl Repeater {
    pub fn new(cfg: InputConfig) -> Self {
        Self {
            cfg,
            active: false,
            elapsed: 0.0,
            next: cfg.repeat_delay as f64,
        }
    }

    pub fn start(&mut self) {
        self.active = true;
        self.elapsed = 0.0;
        self.next = self.cfg.repeat_delay as f64;
    }

    pub fn stop(&mut self) {
        self.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn interval_after(&self, held: f32) -> f32 {
        let past = (held - self.cfg.repeat_delay).max(0.0);
        let tier = ((past / time::CROSSFADE).floor() as u32).min(MAX_TIER);
        self.cfg.repeat_interval / (1u32 << tier) as f32
    }

    pub fn advance(&mut self, dt: f32) -> u32 {
        if !self.active {
            return 0;
        }
        self.elapsed += dt.max(0.0) as f64;
        let mut fired = 0;
        while self.next <= self.elapsed {
            fired += 1;
            self.next += self.interval_after(self.next as f32) as f64;
        }
        fired
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderLayout {
    pub hit: Rect,
    pub track: Rect,
    pub label: Rect,
    pub x0: f32,
    pub x1: f32,
    pub thumb_d: f32,
    pub ring_r: f32,
}

impl SliderLayout {
    pub fn thumb_center(&self, fraction: f32) -> (f32, f32) {
        (
            self.x0 + (self.x1 - self.x0) * fraction.clamp(0.0, 1.0),
            self.hit.y + self.hit.h * 0.5,
        )
    }

    pub fn thumb_rect(&self, fraction: f32) -> Rect {
        let (cx, cy) = self.thumb_center(fraction);
        let r = self.thumb_d * 0.5;
        Rect::new(cx - r, cy - r, self.thumb_d, self.thumb_d)
    }

    pub fn focus_rect(&self, fraction: f32) -> Rect {
        let (cx, cy) = self.thumb_center(fraction);
        Rect::new(
            cx - self.ring_r,
            cy - self.ring_r,
            self.ring_r * 2.0,
            self.ring_r * 2.0,
        )
    }

    pub fn track_hit(&self, x: f32, y: f32) -> bool {
        self.hit.contains(x, y) && x < self.label.x
    }

    fn fraction_at(&self, x: f32) -> f32 {
        ((x - self.x0) / (self.x1 - self.x0).max(1.0)).clamp(0.0, 1.0)
    }
}

fn centered(area: Rect, item: Item) -> Rect {
    flex(area, &FlexStyle::column().justify(Justify::Center), &[item])[0]
}

pub fn slider_layout(t: &SliderTokens, area: Rect) -> SliderLayout {
    let ring_r = t.thumb_d * 0.5 + t.ring_grow;
    let h = area.h.max(t.min_height).max(ring_r * 2.0);
    let hit = centered(area, Item::auto(0.0, h).height(Dim::Px(h)).shrink(0.0));
    let row = flex(
        hit,
        &FlexStyle::row().align_items(Align::Center),
        &[
            Item::auto(0.0, t.track_h)
                .height(Dim::Px(t.track_h))
                .grow(1.0)
                .min(1.0, 0.0)
                .margin(Edges {
                    left: ring_r,
                    right: ring_r + t.gap,
                    ..Edges::all(0.0)
                }),
            Item::sized(t.label_w, hit.h).shrink(0.0),
        ],
    );
    let (track, label) = (row[0], row[1]);
    SliderLayout {
        hit,
        track,
        label,
        x0: track.x,
        x1: track.right(),
        thumb_d: t.thumb_d,
        ring_r,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SliderState {
    spec: SliderSpec,
    reduced: bool,
    value: f32,
    thumb: Spring,
    dragging: bool,
    held: Option<i32>,
    repeater: Repeater,
}

impl SliderState {
    pub fn new(theme: &Theme, spec: SliderSpec, value: f32) -> Self {
        let value = spec.snap(value);
        let cfg = SpringConfig {
            stiffness: theme.slider.thumb_stiffness,
            damping: theme.slider.thumb_damping,
        };
        Self {
            spec,
            reduced: theme.reduced_motion,
            value,
            thumb: Spring::new(spec.fraction(value), cfg),
            dragging: false,
            held: None,
            repeater: Repeater::new(InputConfig::default()),
        }
    }

    pub fn spec(&self) -> SliderSpec {
        self.spec
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    pub fn is_holding(&self) -> bool {
        self.held.is_some()
    }

    pub fn thumb_fraction(&self) -> f32 {
        self.thumb.value
    }

    pub fn is_moving(&self) -> bool {
        self.held.is_some() || !self.thumb.is_settled()
    }

    fn commit(&mut self, v: f32, snap: bool) -> Option<f32> {
        if v == self.value {
            return None;
        }
        self.value = v;
        let f = self.spec.fraction(v);
        if snap || self.reduced {
            self.thumb.snap(f);
        } else {
            self.thumb.set_target(f);
        }
        Some(v)
    }

    pub fn set_value(&mut self, v: f32) -> Option<f32> {
        let v = self.spec.snap(v);
        self.commit(v, false)
    }

    pub fn hold(&mut self, key: Key) {
        let dir = match key {
            Key::Left => -1,
            Key::Right => 1,
            _ => return,
        };
        if self.held != Some(dir) {
            self.held = Some(dir);
            self.repeater.start();
        }
    }

    pub fn release(&mut self) {
        self.held = None;
        self.repeater.stop();
    }

    pub fn step(&mut self, dt: f32) -> Option<f32> {
        let dt = dt.max(0.0);
        self.thumb.step(dt);
        if self.reduced {
            self.thumb.snap(self.spec.fraction(self.value));
        }
        let dir = self.held?;
        let n = self.repeater.advance(dt);
        if n == 0 {
            return None;
        }
        let v = self.spec.nudge(self.value, dir * n as i32);
        self.commit(v, false)
    }

    pub fn apply(&mut self, cmd: &Command, layout: &SliderLayout) -> Option<f32> {
        match cmd {
            Command::Press { at, .. } if layout.track_hit(at.x, at.y) => {
                self.dragging = true;
                let v = self.spec.value_at(layout.fraction_at(at.x));
                self.commit(v, false)
            }
            Command::Drag(at) if self.dragging => {
                let v = self.spec.value_at(layout.fraction_at(at.x));
                self.commit(v, true)
            }
            Command::Release { .. } => {
                self.dragging = false;
                None
            }
            Command::Key(Key::Right, true) => {
                let v = self.spec.nudge(self.value, 1);
                self.commit(v, false)
            }
            Command::Key(Key::Left, true) => {
                let v = self.spec.nudge(self.value, -1);
                self.commit(v, false)
            }
            Command::Jump(Jump::RowEnd | Jump::Last) => self.commit(self.spec.max, false),
            Command::Jump(Jump::RowStart | Jump::First) => self.commit(self.spec.min, false),
            Command::Scroll {
                at,
                dy,
                touch: false,
                ..
            } if layout.hit.contains(at.x, at.y) && *dy != 0.0 => {
                let notches = ((dy.abs() / LINE_PX).round() as i32).max(1);
                let dir = if *dy < 0.0 { 1 } else { -1 };
                let v = self.spec.nudge(self.value, dir * notches);
                self.commit(v, false)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepperLayout {
    pub bounds: Rect,
    pub minus: Rect,
    pub plus: Rect,
    pub value: Rect,
}

pub fn stepper_layout(t: &SliderTokens, area: Rect) -> StepperLayout {
    let side = t.stepper_button.max(t.min_height);
    let w = area
        .w
        .min(t.stepper_max_w)
        .max(side * 2.0 + t.stepper_gap * 2.0);
    let h = side.max(area.h.min(side));
    let bounds = centered(area, Item::sized(w, h).shrink(0.0).align_self(Align::Start));
    let cells = flex(
        bounds,
        &FlexStyle::row().gap(t.stepper_gap),
        &[
            Item::sized(side, h),
            Item::auto(0.0, h).grow(1.0),
            Item::sized(side, h),
        ],
    );
    StepperLayout {
        bounds,
        minus: cells[0],
        value: cells[1],
        plus: cells[2],
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StepperState {
    spec: SliderSpec,
    value: f32,
    held: Option<i32>,
    repeater: Repeater,
}

impl StepperState {
    pub fn new(_theme: &Theme, spec: SliderSpec, value: f32) -> Self {
        Self {
            spec,
            value: spec.snap(value),
            held: None,
            repeater: Repeater::new(InputConfig::default()),
        }
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn spec(&self) -> SliderSpec {
        self.spec
    }

    pub fn is_holding(&self) -> bool {
        self.held.is_some()
    }

    pub fn held_direction(&self) -> Option<i32> {
        self.held
    }

    fn commit(&mut self, v: f32) -> Option<f32> {
        if v == self.value {
            return None;
        }
        self.value = v;
        Some(v)
    }

    pub fn set_value(&mut self, v: f32) -> Option<f32> {
        let v = self.spec.snap(v);
        self.commit(v)
    }

    pub fn step(&mut self, dt: f32) -> Option<f32> {
        let dir = self.held?;
        let n = self.repeater.advance(dt);
        if n == 0 {
            return None;
        }
        let v = self.spec.nudge(self.value, dir * n as i32);
        self.commit(v)
    }

    fn begin(&mut self, dir: i32) -> Option<f32> {
        self.held = Some(dir);
        self.repeater.start();
        let v = self.spec.nudge(self.value, dir);
        self.commit(v)
    }

    pub fn apply(&mut self, cmd: &Command, layout: &StepperLayout) -> Option<f32> {
        match cmd {
            Command::Press { at, .. } if layout.plus.contains(at.x, at.y) => self.begin(1),
            Command::Press { at, .. } if layout.minus.contains(at.x, at.y) => self.begin(-1),
            Command::Release { .. } => {
                self.held = None;
                self.repeater.stop();
                None
            }
            Command::Key(Key::Right, true) => {
                let v = self.spec.nudge(self.value, 1);
                self.commit(v)
            }
            Command::Key(Key::Left, true) => {
                let v = self.spec.nudge(self.value, -1);
                self.commit(v)
            }
            Command::Jump(Jump::RowEnd | Jump::Last) => self.commit(self.spec.max),
            Command::Jump(Jump::RowStart | Jump::First) => self.commit(self.spec.min),
            _ => None,
        }
    }
}

pub fn slider(
    p: &mut Painter,
    s: &Skin,
    layout: &SliderLayout,
    state: &SliderState,
    focus: f32,
    label: &str,
) {
    let t = &s.theme.slider;
    let f = focus.clamp(0.0, 1.0);
    let frac = state.thumb_fraction().clamp(0.0, 1.0);
    let track = layout.track;
    let track_r = corner(t.track_radius, track.h * 0.5).min(track.h * 0.5);
    p.fill(track, track_r, s.paper(t.track_alpha));
    let (cx, _) = layout.thumb_center(frac);
    let filled = Rect::new(track.x, track.y, (cx - track.x).max(0.0), track.h);
    if filled.w > 0.0 {
        p.fill(filled, track_r, s.paper(t.fill_alpha));
    }
    let thumb = layout.thumb_rect(frac);
    if f > t.focus_epsilon {
        if !s.pointer {
            p.outer_glow(
                thumb,
                thumb.w * 0.5,
                0.0,
                t.glow_blur,
                s.paper(t.glow_alpha * f),
            );
        }
        p.ring(
            layout.focus_rect(frac),
            layout.ring_r,
            t.ring_width,
            s.paper(t.ring_alpha * f),
        );
    }
    p.outer_shadow(
        thumb,
        thumb.w * 0.5,
        t.thumb_shadow_blur,
        s.theme.ink.alpha(t.thumb_shadow_alpha),
        (0.0, t.thumb_shadow_dy),
    );
    p.fill(thumb, thumb.w * 0.5, s.paper(t.thumb_alpha));
    let size = t.label_size;
    p.text(
        layout.label.x,
        layout.label.y + (layout.label.h - size * s.theme.type_scale.line_height) * 0.5,
        label,
        s.theme
            .type_scale
            .style(size, s.theme.type_scale.medium, s.txt(t.label_alpha))
            .width(layout.label.w)
            .lines(1)
            .align(TextAlign::Right),
    );
}

pub fn stepper(
    p: &mut Painter,
    s: &Skin,
    layout: &StepperLayout,
    state: &StepperState,
    focus: f32,
    label: &str,
) {
    let th = &s.theme;
    let t = &th.slider;
    let f = focus.clamp(0.0, 1.0);
    let b = layout.bounds;
    pill_ring(p, s, b, f);
    let on_pill = s.flipped(if s.pointer { 0.0 } else { f });
    let ink = on_pill.paper(t.ink_alpha);
    for (rect, dir) in [(layout.minus, -1), (layout.plus, 1)] {
        let pressed = state.held_direction() == Some(dir);
        let at_end = if dir < 0 {
            state.value() <= state.spec().min
        } else {
            state.value() >= state.spec().max
        };
        let bg = if pressed {
            t.pressed_alpha
        } else {
            t.button_alpha
        };
        let inner = rect.inflate(-t.button_inset);
        p.fill(inner, inner.h.min(inner.w) * 0.5, on_pill.paper(bg));
        let a = if at_end { t.disabled_alpha } else { 1.0 };
        let (cx, cy) = inner.center();
        let half = t.glyph_len * 0.5;
        p.fill(
            Rect::new(cx - half, cy - t.glyph_w * 0.5, t.glyph_len, t.glyph_w),
            t.glyph_w * 0.5,
            ink.fade(a),
        );
        if dir > 0 {
            p.fill(
                Rect::new(cx - t.glyph_w * 0.5, cy - half, t.glyph_w, t.glyph_len),
                t.glyph_w * 0.5,
                ink.fade(a),
            );
        }
    }
    let size = t.label_size;
    let v = layout.value;
    p.text(
        v.x,
        v.y + (v.h - size * th.type_scale.line_height) * 0.5,
        label,
        th.type_scale
            .style(size, th.type_scale.bold, ink)
            .width(v.w)
            .lines(1)
            .align(TextAlign::Center),
    );
}

fn pill_ring(p: &mut Painter, s: &Skin, rect: Rect, f: f32) {
    let t = &s.theme.slider;
    crate::components::pill_focus(
        p,
        s,
        rect,
        rect.h * 0.5,
        f,
        t.stepper_rest_alpha,
        t.glow_blur,
    );
}
