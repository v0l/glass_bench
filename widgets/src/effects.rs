use glass_bench_core::Color;
use glass_bench_render::{Painter, Quality};

pub const STACK_MAX: usize = 6;
const MIN_ALPHA: f32 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Paper,
    Ink,
    Accent,
    Black,
    White,
}

impl Tone {
    pub fn name(self) -> &'static str {
        match self {
            Tone::Paper => "paper",
            Tone::Ink => "ink",
            Tone::Accent => "accent",
            Tone::Black => "black",
            Tone::White => "white",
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
}

impl Colors {
    pub fn tone(&self, t: Tone) -> Color {
        match t {
            Tone::Paper => self.paper,
            Tone::Ink => self.ink,
            Tone::Accent => self.accent,
            Tone::Black => Color::BLACK,
            Tone::White => Color::WHITE,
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
        solid: f32,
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
        }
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
                solid: 0.0,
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
        }
    }

    fn mix(self, to: Fx, t: f32) -> Fx {
        match (self, to) {
            (Fx::Fill { a: a0, .. }, Fx::Fill { tone, a }) => Fx::Fill {
                tone,
                a: lerp(a0, a, t),
            },
            (
                Fx::Gradient { a: a0, .. },
                Fx::Gradient {
                    from,
                    to,
                    a,
                    angle,
                },
            ) => Fx::Gradient {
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
                    solid: s0,
                    ..
                },
                Fx::Blur {
                    amount,
                    tone,
                    tint,
                    solid,
                },
            ) => Fx::Blur {
                amount: lerp(m0, amount, t),
                tone,
                tint: lerp(t0, tint, t),
                solid: lerp(s0, solid, t),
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
        for (j, d) in dst.iter().enumerate() {
            let rank = rank_of(dst, j);
            let from = nth_of_kind(src, d.kind(), rank).unwrap_or_else(|| d.faded());
            out.push(from.mix(*d, t));
        }
        for (i, s) in src.iter().enumerate() {
            let rank = rank_of(src, i);
            if nth_of_kind(dst, s.kind(), rank).is_none() {
                out.push(s.mix(s.faded(), t));
            }
        }
        out
    }
}

fn rank_of(list: &[Fx], i: usize) -> usize {
    list[..i]
        .iter()
        .filter(|f| f.kind() == list[i].kind())
        .count()
}

fn nth_of_kind(list: &[Fx], kind: u8, n: usize) -> Option<Fx> {
    list.iter().filter(|f| f.kind() == kind).nth(n).copied()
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

    pub fn resolve(&self, w: &Weights) -> Stack {
        let mut s = self.rest;
        if w.hover > 0.0
            && let Some(h) = &self.hover
        {
            s = s.blend(h, w.hover.min(1.0));
        }
        let focus = if w.pointer {
            self.pointer_focus.as_ref().or(self.focus.as_ref())
        } else {
            self.focus.as_ref()
        };
        if w.focus > 0.0
            && let Some(f) = focus
        {
            s = s.blend(f, w.focus.min(1.0));
        }
        if w.pressed > 0.0
            && let Some(p) = &self.pressed
        {
            s = s.blend(p, w.pressed.min(1.0));
        }
        if w.active > 0.0
            && let Some(a) = &self.active
        {
            s = s.blend(a, w.active.min(1.0));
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
    },
    Glow {
        rect: glass_bench_core::Rect,
        radius: f32,
        blur: f32,
        color: Color,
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
                Cmd::Shadow { .. } => c.shadow += 1,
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
    for fx in stack.as_slice() {
        match *fx {
            Fx::Fill { tone, a } => {
                if a > MIN_ALPHA {
                    out.push(Cmd::Fill {
                        rect,
                        radius,
                        color: colors.tone(tone).alpha(a),
                    });
                }
            }
            Fx::Gradient {
                from,
                to,
                a,
                angle,
            } => {
                if a > MIN_ALPHA {
                    let c0 = colors.tone(from).alpha(a);
                    if quality == Quality::Low {
                        out.push(Cmd::Fill {
                            rect,
                            radius,
                            color: c0,
                        });
                    } else {
                        out.push(Cmd::Gradient {
                            rect,
                            radius,
                            from: c0,
                            to: colors.tone(to).alpha(a),
                            angle,
                        });
                    }
                }
            }
            Fx::Border { tone, w, a, grow } => {
                if a > MIN_ALPHA && w > 0.0 {
                    let g = grow * unit;
                    out.push(Cmd::Ring {
                        rect: rect.inflate(g),
                        radius: radius + g,
                        width: w * unit,
                        color: colors.tone(tone).alpha(a),
                    });
                }
            }
            Fx::Blur {
                amount,
                tone,
                tint,
                solid,
            } => {
                if quality == Quality::Low {
                    if solid > MIN_ALPHA {
                        out.push(Cmd::Fill {
                            rect,
                            radius,
                            color: colors.tone(tone).alpha(solid),
                        });
                    }
                } else {
                    if amount > MIN_ALPHA {
                        out.push(Cmd::Blur {
                            rect,
                            radius,
                            amount,
                        });
                    }
                    if tint > MIN_ALPHA {
                        out.push(Cmd::Fill {
                            rect,
                            radius,
                            color: colors.tone(tone).alpha(tint),
                        });
                    }
                }
            }
            Fx::Shadow {
                tone,
                a,
                blur,
                dx,
                dy,
            } => {
                if a > MIN_ALPHA && quality != Quality::Low {
                    out.push(Cmd::Shadow {
                        rect,
                        radius,
                        blur: blur * unit,
                        color: colors.tone(tone).alpha(a),
                        dx: dx * unit,
                        dy: dy * unit,
                    });
                }
            }
            Fx::Glow {
                tone,
                a,
                blur,
                grow,
            } => {
                if a > MIN_ALPHA && quality != Quality::Low {
                    let g = grow * unit;
                    let k = if quality == Quality::Medium { 0.5 } else { 1.0 };
                    out.push(Cmd::Glow {
                        rect: rect.inflate(g),
                        radius: radius + g,
                        blur: blur * unit * k,
                        color: colors.tone(tone).alpha(a),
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
            } => p.shadow(rect, radius, blur, color, dx, dy),
            Cmd::Glow {
                rect,
                radius,
                blur,
                color,
            } => p.glow(rect, radius, blur, color),
        }
    }
}
