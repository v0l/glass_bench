use glass_bench_core::Color;
use glass_bench_core::prelude::*;
use glass_bench_paint::{Painter, Quality, SHADOW_REACH_SIGMAS, shadow_sigma};

use crate::theme::{Insets, Palette};

pub const STACK_MAX: usize = 6;
const MIN_ALPHA: f32 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Paper,
    Ink,
    Accent,
    Black,
    White,
    Named(&'static str),
}

impl Tone {
    pub fn name(self) -> &'static str {
        match self {
            Tone::Paper => "paper",
            Tone::Ink => "ink",
            Tone::Accent => "accent",
            Tone::Black => "black",
            Tone::White => "white",
            Tone::Named(name) => name,
        }
    }

    pub fn parse(s: &str) -> Option<Tone> {
        Some(match s {
            "paper" => Tone::Paper,
            "ink" => Tone::Ink,
            "accent" => Tone::Accent,
            "black" => Tone::Black,
            "white" => Tone::White,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub paper: Color,
    pub ink: Color,
    pub accent: Color,
    pub palette: Palette,
}

impl Colors {
    pub fn flipped(&self, k: f32) -> Colors {
        Colors {
            paper: self.paper.mix(self.ink, k),
            ink: self.ink.mix(self.paper, k),
            accent: self.accent,
            palette: self.palette,
        }
    }

    pub fn tone(&self, t: Tone) -> Color {
        match t {
            Tone::Paper => self.paper,
            Tone::Ink => self.ink,
            Tone::Accent => self.accent,
            Tone::Black => Color::BLACK,
            Tone::White => Color::WHITE,
            Tone::Named(name) => self.palette.swatch(name).map_or(self.accent, |s| {
                s.resolve(&Colors {
                    palette: Palette::EMPTY,
                    ..*self
                })
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fx {
    Fill {
        tone: Tone,
        a: f32,
    },
    Gradient {
        from: Tone,
        to: Tone,
        a: f32,
        angle: f32,
    },
    Border {
        tone: Tone,
        w: f32,
        a: f32,
        grow: f32,
    },
    Blur {
        amount: f32,
        tone: Tone,
        tint: f32,
    },
    Shadow {
        tone: Tone,
        a: f32,
        blur: f32,
        dx: f32,
        dy: f32,
    },
    Glow {
        tone: Tone,
        a: f32,
        blur: f32,
        grow: f32,
    },
    Halo {
        tone: Tone,
        a: f32,
        blur: f32,
        grow: f32,
        ring: f32,
    },
    Rim {
        from: Tone,
        to: Tone,
        w: f32,
        from_a: f32,
        to_a: f32,
        angle: f32,
    },
    Inset {
        tone: Tone,
        a: f32,
        blur: f32,
        dx: f32,
        dy: f32,
        spread: f32,
    },
}

impl Stack {
    pub fn outsets(&self, unit: f32) -> Insets {
        let mut out = Insets::all(0.0);
        let spread = |blur: f32| shadow_sigma(blur) * SHADOW_REACH_SIGMAS;
        for fx in &self.fx[..usize::from(self.len)] {
            let (reach, dx, dy) = match *fx {
                Fx::Shadow { blur, dx, dy, .. } => (spread(blur), dx, dy),
                Fx::Glow { blur, grow, .. } | Fx::Halo { blur, grow, .. } => {
                    (grow + spread(blur), 0.0, 0.0)
                }
                Fx::Border { grow, .. } => (grow, 0.0, 0.0),
                Fx::Fill { .. }
                | Fx::Gradient { .. }
                | Fx::Blur { .. }
                | Fx::Rim { .. }
                | Fx::Inset { .. } => continue,
            };
            out.top = out.top.max((reach - dy) * unit);
            out.right = out.right.max((reach + dx) * unit);
            out.bottom = out.bottom.max((reach + dy) * unit);
            out.left = out.left.max((reach - dx) * unit);
        }
        out
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Fx {
    fn kind(&self) -> u8 {
        match self {
            Fx::Fill { .. } => 0,
            Fx::Gradient { .. } => 1,
            Fx::Border { .. } => 2,
            Fx::Blur { .. } => 3,
            Fx::Shadow { .. } => 4,
            Fx::Glow { .. } => 5,
            Fx::Halo { .. } => 6,
            Fx::Rim { .. } => 7,
            Fx::Inset { .. } => 8,
        }
    }

    fn tones(&self) -> (Tone, Tone) {
        match *self {
            Fx::Gradient { from, to, .. } | Fx::Rim { from, to, .. } => (from, to),
            Fx::Fill { tone, .. }
            | Fx::Border { tone, .. }
            | Fx::Blur { tone, .. }
            | Fx::Shadow { tone, .. }
            | Fx::Inset { tone, .. }
            | Fx::Halo { tone, .. }
            | Fx::Glow { tone, .. } => (tone, tone),
        }
    }

    fn blends_with(&self, other: &Fx) -> bool {
        self.kind() == other.kind() && self.tones() == other.tones()
    }

    fn faded(self) -> Fx {
        match self {
            Fx::Fill { tone, .. } => Fx::Fill { tone, a: 0.0 },
            Fx::Gradient {
                from, to, angle, ..
            } => Fx::Gradient {
                from,
                to,
                a: 0.0,
                angle,
            },
            Fx::Border { tone, w, grow, .. } => Fx::Border {
                tone,
                w,
                a: 0.0,
                grow,
            },
            Fx::Blur { amount, tone, .. } => Fx::Blur {
                amount,
                tone,
                tint: 0.0,
            },
            Fx::Shadow {
                tone, blur, dx, dy, ..
            } => Fx::Shadow {
                tone,
                a: 0.0,
                blur,
                dx,
                dy,
            },
            Fx::Glow {
                tone, blur, grow, ..
            } => Fx::Glow {
                tone,
                a: 0.0,
                blur,
                grow,
            },
            Fx::Halo {
                tone,
                blur,
                grow,
                ring,
                ..
            } => Fx::Halo {
                tone,
                a: 0.0,
                blur,
                grow,
                ring,
            },
            Fx::Rim {
                from, to, w, angle, ..
            } => Fx::Rim {
                from,
                to,
                w,
                from_a: 0.0,
                to_a: 0.0,
                angle,
            },
            Fx::Inset {
                tone,
                blur,
                dx,
                dy,
                spread,
                ..
            } => Fx::Inset {
                tone,
                a: 0.0,
                blur,
                dx,
                dy,
                spread,
            },
        }
    }

    fn mix(self, to: Fx, t: f32) -> Fx {
        match (self, to) {
            (Fx::Fill { a: a0, .. }, Fx::Fill { tone, a }) => Fx::Fill {
                tone,
                a: lerp(a0, a, t),
            },
            (Fx::Gradient { a: a0, .. }, Fx::Gradient { from, to, a, angle }) => Fx::Gradient {
                from,
                to,
                a: lerp(a0, a, t),
                angle,
            },
            (
                Fx::Border {
                    w: w0,
                    a: a0,
                    grow: g0,
                    ..
                },
                Fx::Border { tone, w, a, grow },
            ) => Fx::Border {
                tone,
                w: lerp(w0, w, t),
                a: lerp(a0, a, t),
                grow: lerp(g0, grow, t),
            },
            (
                Fx::Blur {
                    amount: m0,
                    tint: t0,
                    ..
                },
                Fx::Blur { amount, tone, tint },
            ) => Fx::Blur {
                amount: lerp(m0, amount, t),
                tone,
                tint: lerp(t0, tint, t),
            },
            (
                Fx::Shadow {
                    a: a0,
                    blur: b0,
                    dx: x0,
                    dy: y0,
                    ..
                },
                Fx::Shadow {
                    tone,
                    a,
                    blur,
                    dx,
                    dy,
                },
            ) => Fx::Shadow {
                tone,
                a: lerp(a0, a, t),
                blur: lerp(b0, blur, t),
                dx: lerp(x0, dx, t),
                dy: lerp(y0, dy, t),
            },
            (
                Fx::Glow {
                    a: a0,
                    blur: b0,
                    grow: g0,
                    ..
                },
                Fx::Glow {
                    tone,
                    a,
                    blur,
                    grow,
                },
            ) => Fx::Glow {
                tone,
                a: lerp(a0, a, t),
                blur: lerp(b0, blur, t),
                grow: lerp(g0, grow, t),
            },
            (
                Fx::Halo { a: a0, .. },
                Fx::Halo {
                    tone,
                    a,
                    blur,
                    grow,
                    ring,
                },
            ) => Fx::Halo {
                tone,
                a: lerp(a0, a, t),
                blur,
                grow,
                ring,
            },
            (
                Fx::Rim {
                    w: w0,
                    from_a: f0,
                    to_a: t0,
                    ..
                },
                Fx::Rim {
                    from,
                    to,
                    w,
                    from_a,
                    to_a,
                    angle,
                },
            ) => Fx::Rim {
                from,
                to,
                w: lerp(w0, w, t),
                from_a: lerp(f0, from_a, t),
                to_a: lerp(t0, to_a, t),
                angle,
            },
            (
                Fx::Inset {
                    a: a0,
                    blur: b0,
                    dx: x0,
                    dy: y0,
                    spread: s0,
                    ..
                },
                Fx::Inset {
                    tone,
                    a,
                    blur,
                    dx,
                    dy,
                    spread,
                },
            ) => Fx::Inset {
                tone,
                a: lerp(a0, a, t),
                blur: lerp(b0, blur, t),
                dx: lerp(x0, dx, t),
                dy: lerp(y0, dy, t),
                spread: lerp(s0, spread, t),
            },
            _ => to,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stack {
    len: u8,
    fx: [Fx; STACK_MAX],
}

const NOTHING: Fx = Fx::Fill {
    tone: Tone::Paper,
    a: 0.0,
};

impl Default for Stack {
    fn default() -> Self {
        Stack::new()
    }
}

impl Stack {
    pub const fn new() -> Stack {
        Stack {
            len: 0,
            fx: [NOTHING; STACK_MAX],
        }
    }

    pub fn with(mut self, fx: Fx) -> Stack {
        self.push(fx);
        self
    }

    pub fn push(&mut self, fx: Fx) {
        if (self.len as usize) < STACK_MAX {
            self.fx[self.len as usize] = fx;
            self.len += 1;
        }
    }

    pub fn as_slice(&self) -> &[Fx] {
        &self.fx[..self.len as usize]
    }

    pub fn len(&self) -> usize {
        self.len as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn is_solid(&self) -> bool {
        let see_through: f32 = self
            .as_slice()
            .iter()
            .map(|f| match f {
                Fx::Fill {
                    tone: Tone::Paper | Tone::Accent,
                    a,
                } => 1.0 - a,
                _ => 1.0,
            })
            .product();
        see_through < 0.5
    }

    pub fn same_shape(&self, other: &Stack) -> bool {
        self.len == other.len
            && self
                .as_slice()
                .iter()
                .zip(other.as_slice())
                .all(|(a, b)| a.kind() == b.kind())
    }

    pub fn blend(&self, to: &Stack, t: f32) -> Stack {
        if t <= 0.0 {
            return *self;
        }
        if t >= 1.0 {
            return *to;
        }
        let src = self.as_slice();
        let dst = to.as_slice();
        let mut out = Stack::new();
        for (i, s) in src.iter().enumerate() {
            let rank = rank_of(src, i);
            if nth_like(dst, s, rank).is_none() {
                out.push(s.mix(s.faded(), t));
            }
        }
        for (j, d) in dst.iter().enumerate() {
            let rank = rank_of(dst, j);
            let from = nth_like(src, d, rank).unwrap_or_else(|| d.faded());
            out.push(from.mix(*d, t));
        }
        out
    }
}

fn rank_of(list: &[Fx], i: usize) -> usize {
    list[..i].iter().filter(|f| f.blends_with(&list[i])).count()
}

fn nth_like(list: &[Fx], fx: &Fx, n: usize) -> Option<Fx> {
    list.iter().filter(|f| f.blends_with(fx)).nth(n).copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SurfaceStyle {
    pub rest: Stack,
    pub hover: Option<Stack>,
    pub focus: Option<Stack>,
    pub pointer_focus: Option<Stack>,
    pub pressed: Option<Stack>,
    pub active: Option<Stack>,
    pub disabled: Option<Stack>,
}

impl SurfaceStyle {
    pub fn active(mut self, s: Stack) -> SurfaceStyle {
        self.active = Some(s);
        self
    }

    pub fn new(rest: Stack) -> SurfaceStyle {
        SurfaceStyle {
            rest,
            ..SurfaceStyle::default()
        }
    }

    pub fn focus(mut self, s: Stack) -> SurfaceStyle {
        self.focus = Some(s);
        self
    }

    pub fn pointer_focus(mut self, s: Stack) -> SurfaceStyle {
        self.pointer_focus = Some(s);
        self
    }

    pub fn hover(mut self, s: Stack) -> SurfaceStyle {
        self.hover = Some(s);
        self
    }

    pub fn pressed(mut self, s: Stack) -> SurfaceStyle {
        self.pressed = Some(s);
        self
    }

    pub fn disabled(mut self, s: Stack) -> SurfaceStyle {
        self.disabled = Some(s);
        self
    }

    fn focus_stack(&self, pointer: bool) -> Option<&Stack> {
        if pointer {
            self.pointer_focus.as_ref().or(self.focus.as_ref())
        } else {
            self.focus.as_ref()
        }
    }

    pub fn solidity(&self, w: &Weights) -> f32 {
        [
            (self.hover.as_ref(), w.hover),
            (self.active.as_ref(), w.active),
            (self.focus_stack(w.pointer), w.focus),
            (self.pressed.as_ref(), w.pressed),
            (self.disabled.as_ref(), w.disabled),
        ]
        .into_iter()
        .filter_map(|(stack, k)| Some((stack?, k.clamp(0.0, 1.0))))
        .fold(0.0, |solid, (stack, k)| {
            lerp(solid, stack.is_solid() as u8 as f32, k)
        })
    }

    pub fn resolve(&self, w: &Weights) -> Stack {
        let mut s = self.rest;
        if w.hover > 0.0
            && let Some(h) = &self.hover
        {
            s = s.blend(h, w.hover.min(1.0));
        }
        if w.active > 0.0
            && let Some(a) = &self.active
        {
            s = s.blend(a, w.active.min(1.0));
        }
        if w.focus > 0.0
            && let Some(f) = self.focus_stack(w.pointer)
        {
            s = s.blend(f, w.focus.min(1.0));
        }
        if w.pressed > 0.0
            && let Some(p) = &self.pressed
        {
            s = s.blend(p, w.pressed.min(1.0));
        }
        if w.disabled > 0.0
            && let Some(d) = &self.disabled
        {
            s = s.blend(d, w.disabled.min(1.0));
        }
        s
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Weights {
    pub hover: f32,
    pub focus: f32,
    pub pressed: f32,
    pub active: f32,
    pub disabled: f32,
    pub pointer: bool,
}

impl Weights {
    pub fn rest() -> Weights {
        Weights::default()
    }

    pub fn focused(f: f32) -> Weights {
        Weights {
            focus: f,
            ..Weights::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Fill {
        rect: glass_bench_core::Rect,
        radius: f32,
        color: Color,
    },
    Gradient {
        rect: glass_bench_core::Rect,
        radius: f32,
        from: Color,
        to: Color,
        angle: f32,
    },
    Ring {
        rect: glass_bench_core::Rect,
        radius: f32,
        width: f32,
        color: Color,
    },
    Blur {
        rect: glass_bench_core::Rect,
        radius: f32,
        amount: f32,
    },
    Shadow {
        rect: glass_bench_core::Rect,
        radius: f32,
        blur: f32,
        color: Color,
        dx: f32,
        dy: f32,
        body: Option<(glass_bench_core::Rect, f32)>,
    },
    Glow {
        rect: glass_bench_core::Rect,
        radius: f32,
        blur: f32,
        color: Color,
        body: Option<(glass_bench_core::Rect, f32)>,
    },
    GlowlessRing {
        rect: glass_bench_core::Rect,
        radius: f32,
        width: f32,
        color: Color,
    },
    RimRing {
        rect: glass_bench_core::Rect,
        radius: f32,
        width: f32,
        from: Color,
        to: Color,
        angle: f32,
    },
    InnerShadow {
        rect: glass_bench_core::Rect,
        radius: f32,
        blur: f32,
        color: Color,
        dx: f32,
        dy: f32,
        spread: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Cost {
    pub blur: u32,
    pub shadow: u32,
    pub glow: u32,
    pub fill: u32,
}

impl Cost {
    pub fn of(cmds: &[Cmd]) -> Cost {
        let mut c = Cost::default();
        for cmd in cmds {
            match cmd {
                Cmd::Blur { .. } => c.blur += 1,
                Cmd::Shadow { .. } | Cmd::InnerShadow { .. } => c.shadow += 1,
                Cmd::Glow { .. } => c.glow += 1,
                _ => c.fill += 1,
            }
        }
        c
    }

    pub fn passes(&self) -> u32 {
        self.blur + self.shadow + self.glow
    }
}

pub fn expand_stack(
    stack: &Stack,
    rect: glass_bench_core::Rect,
    radius: f32,
    unit: f32,
    colors: &Colors,
    quality: Quality,
    out: &mut Vec<Cmd>,
) {
    let body = Some((rect, radius));
    expand_into(stack, rect, radius, unit, colors, quality, body, &mut |c| {
        out.push(c)
    });
}

pub fn paint_stack(
    p: &mut Painter,
    stack: &Stack,
    rect: glass_bench_core::Rect,
    radius: f32,
    unit: f32,
    colors: &Colors,
    quality: Quality,
) {
    expand_into(stack, rect, radius, unit, colors, quality, None, &mut |c| {
        replay(core::slice::from_ref(&c), p)
    });
}

#[allow(clippy::too_many_arguments)]
fn expand_into(
    stack: &Stack,
    rect: glass_bench_core::Rect,
    radius: f32,
    unit: f32,
    colors: &Colors,
    quality: Quality,
    body: Option<(glass_bench_core::Rect, f32)>,
    out: &mut dyn FnMut(Cmd),
) {
    let profile = quality.profile();
    for fx in stack.as_slice() {
        match *fx {
            Fx::Fill { tone, a } => {
                if a > MIN_ALPHA {
                    out(Cmd::Fill {
                        rect,
                        radius,
                        color: colors.tone(tone).alpha(a),
                    });
                }
            }
            Fx::Gradient { from, to, a, angle } => {
                if a > MIN_ALPHA {
                    let c0 = colors.tone(from).alpha(a);
                    out(Cmd::Gradient {
                        rect,
                        radius,
                        from: c0,
                        to: colors.tone(to).alpha(a),
                        angle,
                    });
                }
            }
            Fx::Border { tone, w, a, grow } => {
                if a > MIN_ALPHA && w > 0.0 {
                    let g = grow * unit;
                    out(Cmd::Ring {
                        rect: rect.inflate(g),
                        radius: radius + g,
                        width: w * unit,
                        color: colors.tone(tone).alpha(a),
                    });
                }
            }
            Fx::Blur { amount, tone, tint } => {
                if profile.blur && amount > MIN_ALPHA {
                    out(Cmd::Blur {
                        rect,
                        radius,
                        amount,
                    });
                }
                if tint > MIN_ALPHA {
                    out(Cmd::Fill {
                        rect,
                        radius,
                        color: colors.tone(tone).alpha(tint),
                    });
                }
            }
            Fx::Shadow {
                tone,
                a,
                blur,
                dx,
                dy,
            } => {
                if a > MIN_ALPHA && profile.shadow {
                    out(Cmd::Shadow {
                        rect,
                        radius,
                        blur: blur * unit,
                        color: colors.tone(tone).alpha(a),
                        dx: dx * unit,
                        dy: dy * unit,
                        body,
                    });
                }
            }
            Fx::Glow {
                tone,
                a,
                blur,
                grow,
            } => {
                if a > MIN_ALPHA && profile.glow {
                    let g = grow * unit;
                    out(Cmd::Glow {
                        rect: rect.inflate(g),
                        radius: radius + g,
                        blur: blur * unit,
                        color: colors.tone(tone).alpha(a),
                        body,
                    });
                }
            }
            Fx::Halo {
                tone,
                a,
                blur,
                grow,
                ring,
            } => {
                if a > MIN_ALPHA && profile.glow {
                    let g = grow * unit;
                    out(Cmd::Glow {
                        rect: rect.inflate(g),
                        radius: radius + g,
                        blur: blur * unit,
                        color: colors.tone(tone).alpha(a),
                        body: Some((rect, radius)),
                    });
                }
                if a > MIN_ALPHA {
                    out(Cmd::GlowlessRing {
                        rect,
                        radius,
                        width: ring * unit,
                        color: colors.tone(tone).alpha(a),
                    });
                }
            }
            Fx::Rim {
                from,
                to,
                w,
                from_a,
                to_a,
                angle,
            } => {
                if from_a.max(to_a) > MIN_ALPHA && w > 0.0 {
                    out(Cmd::RimRing {
                        rect,
                        radius,
                        width: w * unit,
                        from: colors.tone(from).alpha(from_a),
                        to: colors.tone(to).alpha(to_a),
                        angle,
                    });
                }
            }
            Fx::Inset {
                tone,
                a,
                blur,
                dx,
                dy,
                spread,
            } => {
                if a > MIN_ALPHA && profile.shadow {
                    out(Cmd::InnerShadow {
                        rect,
                        radius,
                        blur: blur * unit,
                        color: colors.tone(tone).alpha(a),
                        dx: dx * unit,
                        dy: dy * unit,
                        spread: spread * unit,
                    });
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn expand(
    style: &SurfaceStyle,
    weights: &Weights,
    rect: glass_bench_core::Rect,
    radius: f32,
    unit: f32,
    colors: &Colors,
    quality: Quality,
    out: &mut Vec<Cmd>,
) {
    let stack = style.resolve(weights);
    expand_stack(&stack, rect, radius, unit, colors, quality, out);
}

pub fn replay(cmds: &[Cmd], p: &mut Painter) {
    for c in cmds {
        match *c {
            Cmd::Fill {
                rect,
                radius,
                color,
            } => p.fill(rect, radius, color),
            Cmd::Gradient {
                rect,
                radius,
                from,
                to,
                angle,
            } => p.gradient(rect, radius, from, to, angle),
            Cmd::Ring {
                rect,
                radius,
                width,
                color,
            } => p.ring(rect, radius, width, color),
            Cmd::Blur {
                rect,
                radius,
                amount,
            } => p.blurred_backdrop(rect, radius, amount),
            Cmd::Shadow {
                rect,
                radius,
                blur,
                color,
                dx,
                dy,
                body: None,
            } => p.shadow(rect, radius, blur, color, dx, dy),
            Cmd::Shadow {
                blur,
                color,
                dx,
                dy,
                body: Some((face, r)),
                ..
            } => p.outer_shadow(face, r, blur, color, (dx, dy)),
            Cmd::Glow {
                rect,
                radius,
                blur,
                color,
                body: None,
            } => p.glow(rect, radius, blur, color),
            Cmd::Glow {
                rect,
                blur,
                color,
                body: Some((face, r)),
                ..
            } => p.outer_glow(face, r, face.x - rect.x, blur, color),
            Cmd::GlowlessRing {
                rect,
                radius,
                width,
                color,
            } => p.glowless_ring(rect, radius, width, color),
            Cmd::RimRing {
                rect,
                radius,
                width,
                from,
                to,
                angle,
            } => p.gradient_ring(rect, radius, width, from, to, angle),
            Cmd::InnerShadow {
                rect,
                radius,
                blur,
                color,
                dx,
                dy,
                spread,
            } => p.inner_shadow(rect, radius, blur, color, (dx, dy), spread),
        }
    }
}
