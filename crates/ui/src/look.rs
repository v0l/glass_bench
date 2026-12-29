use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, Quality};

use crate::effects::{Colors, Fx, Stack, SurfaceStyle, Tone};
use crate::theme::{SelectedLook, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Panel,
    Overlay,
    Raised,
    Field,
    Row,
    Pill,
    Track,
    Thumb,
}

pub const SURFACES: [Surface; 8] = [
    Surface::Panel,
    Surface::Overlay,
    Surface::Raised,
    Surface::Field,
    Surface::Row,
    Surface::Pill,
    Surface::Track,
    Surface::Thumb,
];

impl Surface {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Surface::Panel => "panel",
            Surface::Overlay => "overlay",
            Surface::Raised => "raised",
            Surface::Field => "field",
            Surface::Row => "row",
            Surface::Pill => "pill",
            Surface::Track => "track",
            Surface::Thumb => "thumb",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub theme: Theme,
    pub quality: Quality,
    pub unit: f32,
    styles: [SurfaceStyle; 8],
}

fn paper(a: f32) -> Fx {
    Fx::Fill {
        tone: Tone::Paper,
        a,
    }
}

pub fn glass_stack(theme: &Theme, dark: f32) -> Stack {
    let g = &theme.glass;
    let mut stack = Stack::new()
        .with(Fx::Blur {
            amount: g.blur,
            tone: Tone::Ink,
            tint: dark,
        })
        .with(paper(g.tint))
        .with(Fx::Border {
            tone: Tone::Paper,
            w: g.ring_width,
            a: g.ring_alpha,
            grow: 0.0,
        });
    if let Some(rim) = glass_rim(theme) {
        stack.push(rim);
    }
    stack
}

pub fn glass_rim(theme: &Theme) -> Option<Fx> {
    let g = &theme.glass;
    let lit = g.rim_top_alpha > 0.0 || g.rim_bottom_alpha > 0.0;
    (lit && !theme.high_contrast).then_some(Fx::Rim {
        from: Tone::White,
        to: Tone::White,
        w: g.rim_width,
        from_a: g.rim_top_alpha,
        to_a: g.rim_bottom_alpha,
        angle: g.rim_angle,
    })
}

pub fn recessed(theme: &Theme, style: SurfaceStyle) -> SurfaceStyle {
    let g = &theme.glass;
    if g.inner_shadow_alpha <= 0.0 || theme.high_contrast {
        return style;
    }
    let shade = Fx::Inset {
        tone: Tone::Black,
        a: g.inner_shadow_alpha,
        blur: g.inner_shadow_blur,
        dx: 0.0,
        dy: g.inner_shadow_dy,
        spread: 0.0,
    };
    let sink = |s: Stack| s.with(shade);
    SurfaceStyle {
        rest: sink(style.rest),
        hover: style.hover.map(sink),
        focus: style.focus.map(sink),
        pointer_focus: style.pointer_focus.map(sink),
        pressed: style.pressed.map(sink),
        active: style.active.map(sink),
        disabled: style.disabled.map(sink),
    }
}

pub fn selected_stack(theme: &Theme, look: SelectedLook) -> Stack {
    let t = &theme.focus;
    let g = &theme.glass;
    let (fill, w, a) = if theme.high_contrast {
        (
            t.high_contrast_selected_fill,
            g.high_contrast_ring_width,
            g.high_contrast_ring_alpha,
        )
    } else {
        (look.fill, t.selected_ring_width, look.ring)
    };
    let ground = Stack::new();
    let ground = if theme.high_contrast {
        ground.with(Fx::Fill {
            tone: Tone::Ink,
            a: g.high_contrast_fill,
        })
    } else {
        ground
    };
    ground.with(paper(fill)).with(Fx::Border {
        tone: Tone::Paper,
        w,
        a,
        grow: 0.0,
    })
}

fn hover_ring(theme: &Theme) -> Fx {
    let ring = theme.pointer_ring();
    Fx::Border {
        tone: Tone::Paper,
        w: ring.width,
        a: theme.focus.hover_ring_alpha,
        grow: ring.grow,
    }
}

pub fn pill_style(theme: &Theme, rest: f32, glow: f32) -> SurfaceStyle {
    let t = &theme.focus;
    let ring = theme.pointer_ring();
    let mut focus = Stack::new();
    if glow > 0.0 {
        focus.push(Fx::Glow {
            tone: Tone::Paper,
            a: t.glow_alpha,
            blur: glow,
            grow: 0.0,
        });
    }
    focus.push(paper(t.fill));
    SurfaceStyle::new(Stack::new().with(paper(rest)))
        .hover(
            Stack::new()
                .with(paper(theme.pointer_fill(rest)))
                .with(hover_ring(theme)),
        )
        .active(selected_stack(
            theme,
            theme.selected_look(theme.list.selected_alpha),
        ))
        .focus(focus)
        .pointer_focus(
            Stack::new()
                .with(paper(theme.pointer_fill(rest)))
                .with(Fx::Border {
                    tone: Tone::Paper,
                    w: ring.width,
                    a: t.pointer_ring_alpha,
                    grow: ring.grow,
                }),
        )
}

pub fn glass_row_style(theme: &Theme) -> SurfaceStyle {
    let g = &theme.glass;
    let base = pill_style(theme, theme.list.zebra_alpha, theme.list.focus_glow);
    let rest = if theme.high_contrast {
        Stack::new()
            .with(Fx::Fill {
                tone: Tone::Ink,
                a: g.high_contrast_fill,
            })
            .with(Fx::Border {
                tone: Tone::Paper,
                w: g.high_contrast_ring_width,
                a: g.high_contrast_ring_alpha,
                grow: 0.0,
            })
    } else {
        Stack::new().with(paper(g.tint)).with(Fx::Border {
            tone: Tone::Paper,
            w: g.ring_width,
            a: g.ring_alpha,
            grow: 0.0,
        })
    };
    SurfaceStyle { rest, ..base }
}

impl Default for Look {
    fn default() -> Look {
        crate::theme::default_look()
    }
}

pub const PRESETS: [&str; 3] = ["cinema", "flat", "neon"];

impl Look {
    pub fn cinema() -> Look {
        Look::from_theme(Theme::cinema())
    }

    pub fn from_theme(theme: Theme) -> Look {
        let c = &theme.card;
        let rest_shadow = Fx::Shadow {
            tone: Tone::Black,
            a: c.rest_shadow_alpha,
            blur: c.rest_shadow_blur,
            dx: 0.0,
            dy: c.rest_shadow_dy,
        };
        let raised = SurfaceStyle::new(Stack::new().with(rest_shadow))
            .hover(Stack::new().with(rest_shadow).with(hover_ring(&theme)))
            .focus(
                Stack::new()
                    .with(Fx::Shadow {
                        tone: Tone::Black,
                        a: c.focus_shadow_alpha,
                        blur: c.focus_shadow_blur + c.focus_shadow_gain,
                        dx: 0.0,
                        dy: c.focus_shadow_dy + c.focus_shadow_dy_gain,
                    })
                    .with(Fx::Glow {
                        tone: Tone::Accent,
                        a: c.glow_alpha,
                        blur: c.glow_blur + c.glow_blur_gain,
                        grow: c.glow_inflate,
                    })
                    .with(Fx::Halo {
                        tone: Tone::Paper,
                        a: c.halo_alpha,
                        blur: c.halo_blur,
                        grow: c.halo_inflate,
                        ring: c.halo_ring_width,
                    }),
            );
        let field = recessed(
            &theme,
            pill_style(
                &theme,
                theme.text_input.rest_alpha,
                theme.text_input.glow_blur,
            ),
        );
        let row = pill_style(&theme, theme.list.zebra_alpha, theme.list.focus_glow);
        let pill = pill_style(&theme, 0.0, theme.focus.tab_glow_blur);
        let track = SurfaceStyle::new(Stack::new().with(paper(theme.slider.track_alpha)))
            .active(Stack::new().with(paper(theme.slider.fill_alpha)));
        let thumb = SurfaceStyle::new(
            Stack::new()
                .with(Fx::Shadow {
                    tone: Tone::Ink,
                    a: theme.slider.thumb_shadow_alpha,
                    blur: theme.slider.thumb_shadow_blur,
                    dx: 0.0,
                    dy: 2.0,
                })
                .with(paper(theme.slider.thumb_alpha)),
        )
        .focus(
            Stack::new()
                .with(Fx::Glow {
                    tone: Tone::Paper,
                    a: theme.slider.glow_alpha,
                    blur: theme.slider.glow_blur,
                    grow: 0.0,
                })
                .with(Fx::Shadow {
                    tone: Tone::Ink,
                    a: theme.slider.thumb_shadow_alpha,
                    blur: theme.slider.thumb_shadow_blur,
                    dx: 0.0,
                    dy: 2.0,
                })
                .with(paper(theme.slider.thumb_alpha)),
        );
        Look {
            theme,
            quality: Quality::High,
            unit: 1.0,
            styles: [
                SurfaceStyle::new(glass_stack(&theme, 0.3)),
                SurfaceStyle::new(glass_stack(&theme, 0.35)),
                raised,
                field,
                row,
                pill,
                track,
                thumb,
            ],
        }
    }

    pub fn flat() -> Look {
        let day = Theme::daylight();
        let mut theme = Theme::cinema();
        theme.name = "flat";
        theme.paper = day.paper;
        theme.ink = day.ink;
        theme.accent = day.accent;
        theme.on_accent = day.on_accent;
        theme.card.halo_alpha = day.card.halo_alpha;
        theme.focus.hover_ring_alpha = day.focus.hover_ring_alpha;
        theme.focus.selected_ring_alpha = day.focus.selected_ring_alpha;
        let mut look = Look::from_theme(theme);
        let solid = |a: f32| {
            Stack::new()
                .with(Fx::Fill { tone: Tone::Ink, a })
                .with(Fx::Border {
                    tone: Tone::Paper,
                    w: 1.0,
                    a: 0.3,
                    grow: 0.0,
                })
        };
        look.set(Surface::Panel, SurfaceStyle::new(solid(0.96)));
        look.set(Surface::Overlay, SurfaceStyle::new(solid(0.98)));
        look.set(
            Surface::Raised,
            SurfaceStyle::new(solid(0.9))
                .hover(solid(0.9).with(hover_ring(&theme)))
                .focus(
                    Stack::new()
                        .with(Fx::Fill {
                            tone: Tone::Ink,
                            a: 0.9,
                        })
                        .with(Fx::Border {
                            tone: Tone::Accent,
                            w: 3.0,
                            a: 1.0,
                            grow: 0.0,
                        }),
                ),
        );
        let ring = Stack::new().with(paper(0.9)).with(Fx::Border {
            tone: Tone::Accent,
            w: 2.0,
            a: 1.0,
            grow: 0.0,
        });
        for s in [Surface::Row, Surface::Pill, Surface::Field] {
            let base = *look.style(s);
            look.set(s, base.focus(ring).pointer_focus(ring));
        }
        look
    }

    pub fn neon() -> Look {
        let mut theme = Theme::cinema();
        theme.name = "neon";
        theme.accent = glass_bench_core::Color::new(0.2, 0.95, 0.75, 1.0);
        let mut look = Look::from_theme(theme);
        let glow = |a: f32, blur: f32| {
            Stack::new()
                .with(Fx::Glow {
                    tone: Tone::Accent,
                    a,
                    blur,
                    grow: 2.0,
                })
                .with(Fx::Fill {
                    tone: Tone::Accent,
                    a: 0.9,
                })
        };
        for s in [Surface::Row, Surface::Pill, Surface::Field] {
            let base = *look.style(s);
            look.set(
                s,
                base.focus(glow(0.9, 26.0)).pointer_focus(glow(0.9, 26.0)),
            );
        }
        look.set(
            Surface::Panel,
            SurfaceStyle::new(
                Stack::new()
                    .with(Fx::Blur {
                        amount: 1.0,
                        tone: Tone::Ink,
                        tint: 0.55,
                    })
                    .with(Fx::Gradient {
                        from: Tone::Accent,
                        to: Tone::Paper,
                        a: 0.08,
                        angle: 160.0,
                    })
                    .with(Fx::Border {
                        tone: Tone::Accent,
                        w: 1.5,
                        a: 0.5,
                        grow: 0.0,
                    }),
            ),
        );
        look
    }

    pub fn colors(&self) -> Colors {
        self.theme.colors()
    }

    pub fn paint_fx(&self, p: &mut Painter, rect: Rect, radius: f32, fx: &[Fx]) {
        let stack = fx.iter().fold(Stack::new(), |s, f| s.with(*f));
        crate::effects::paint_stack(
            p,
            &stack,
            rect,
            radius,
            self.unit,
            &self.colors(),
            self.quality,
        );
    }

    pub fn wash(&self, p: &mut Painter, rect: Rect, alpha: f32) {
        self.paint_fx(
            p,
            rect,
            0.0,
            &[Fx::Fill {
                tone: Tone::Ink,
                a: alpha,
            }],
        );
    }

    pub fn drop_shadow(&self, p: &mut Painter, rect: Rect, radius: f32, blur: f32, dy: f32) {
        self.paint_fx(
            p,
            rect,
            radius,
            &[Fx::Shadow {
                tone: Tone::Black,
                a: 0.5,
                blur,
                dx: 0.0,
                dy,
            }],
        );
    }

    pub fn ring(&self, p: &mut Painter, rect: Rect, radius: f32, width: f32, color: Color) {
        let look = Look {
            theme: Theme {
                accent: color,
                ..self.theme
            },
            ..*self
        };
        look.paint_fx(
            p,
            rect,
            radius,
            &[Fx::Border {
                tone: Tone::Accent,
                w: width,
                a: color.a,
                grow: 0.0,
            }],
        );
    }

    pub fn fill(&self, p: &mut Painter, rect: Rect, radius: f32, tone: Tone, alpha: f32) {
        self.paint_fx(p, rect, radius, &[Fx::Fill { tone, a: alpha }]);
    }

    pub fn glow(
        &self,
        p: &mut Painter,
        rect: Rect,
        radius: f32,
        blur: f32,
        tone: Tone,
        alpha: f32,
    ) {
        self.paint_fx(
            p,
            rect,
            radius,
            &[Fx::Glow {
                tone,
                a: alpha,
                blur,
                grow: 0.0,
            }],
        );
    }

    pub fn with_accent(&self, accent: Color) -> Look {
        Look {
            theme: Theme {
                accent,
                ..self.theme
            },
            ..*self
        }
    }

    pub fn style(&self, s: Surface) -> &SurfaceStyle {
        &self.styles[s.index()]
    }

    pub fn set(&mut self, s: Surface, style: SurfaceStyle) {
        self.styles[s.index()] = style;
    }

    pub fn with_glass_rows(mut self) -> Look {
        let style = glass_row_style(&self.theme);
        self.set(Surface::Row, style);
        self
    }

    pub fn with_quality(mut self, q: Quality) -> Look {
        self.quality = q;
        self
    }

    pub fn preset(name: &str) -> Option<Look> {
        match name {
            "cinema" => Some(Look::cinema()),
            "flat" => Some(Look::flat()),
            "neon" => Some(Look::neon()),
            _ => None,
        }
    }

    pub fn restyle(&self, name: &str) -> Option<Look> {
        if name == "cinema" {
            return Some(*self);
        }
        let preset = Look::preset(name)?;
        let mut look = *self;
        look.theme.paper = preset.theme.paper;
        look.theme.ink = preset.theme.ink;
        look.theme.accent = preset.theme.accent;
        if name == "flat" {
            look.theme = look.theme.with_frame(crate::theme::FLAT_FRAME);
        }
        let cinema = Look::cinema();
        for s in SURFACES {
            if preset.style(s) != cinema.style(s) {
                look.set(s, *preset.style(s));
            }
        }
        Some(look)
    }
}
