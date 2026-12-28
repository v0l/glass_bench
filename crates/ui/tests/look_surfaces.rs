use glass_bench_core::Rect;
use glass_bench_render::Quality;
use glass_bench_ui::effects::{Cost, Weights, expand_stack};
use glass_bench_ui::look::{Look, Surface};
use glass_bench_ui::{Fx, Stack, SurfaceStyle, Tone};

fn fill(tone: Tone, a: f32) -> Fx {
    Fx::Fill { tone, a }
}

fn border(tone: Tone, w: f32, a: f32) -> Fx {
    Fx::Border {
        tone,
        w,
        a,
        grow: 0.0,
    }
}

fn look(panel: Stack, focus: Stack) -> Look {
    let mut look = Look::cinema();
    look.set(
        Surface::Panel,
        SurfaceStyle {
            rest: panel,
            ..SurfaceStyle::default()
        },
    );
    look.set(
        Surface::Pill,
        SurfaceStyle {
            rest: Stack::new().with(fill(Tone::Paper, 0.05)),
            focus: Some(focus),
            ..SurfaceStyle::default()
        },
    );
    look
}

fn glass() -> Look {
    look(
        Stack::new()
            .with(Fx::Blur {
                amount: 1.0,
                tone: Tone::Ink,
                tint: 0.4,
            })
            .with(fill(Tone::Paper, 0.06))
            .with(border(Tone::Paper, 1.5, 0.2)),
        Stack::new()
            .with(Fx::Glow {
                tone: Tone::Accent,
                a: 0.6,
                blur: 30.0,
                grow: 0.0,
            })
            .with(fill(Tone::Paper, 0.95)),
    )
}

fn flat() -> Look {
    look(
        Stack::new()
            .with(fill(Tone::Ink, 0.96))
            .with(border(Tone::Paper, 1.0, 0.3)),
        Stack::new()
            .with(fill(Tone::Paper, 0.9))
            .with(border(Tone::Accent, 2.0, 1.0)),
    )
}

fn run(look: &Look, s: Surface, w: &Weights) -> Vec<glass_bench_ui::Cmd> {
    let mut out = Vec::new();
    let st = look.style(s).resolve(w);
    expand_stack(
        &st,
        Rect::new(0.0, 0.0, 200.0, 80.0),
        12.0,
        1.0,
        &look.colors(),
        Quality::High,
        &mut out,
    );
    out
}

#[test]
fn two_looks_render_different_stacks() {
    let a = glass();
    let b = flat();
    let pa = run(&a, Surface::Panel, &Weights::rest());
    let pb = run(&b, Surface::Panel, &Weights::rest());
    assert_ne!(pa, pb);
    assert_eq!(Cost::of(&pa).blur, 1);
    assert_eq!(Cost::of(&pb).blur, 0);
    let fa = run(&a, Surface::Pill, &Weights::focused(1.0));
    let fb = run(&b, Surface::Pill, &Weights::focused(1.0));
    assert_eq!(Cost::of(&fa).glow, 1);
    assert_eq!(Cost::of(&fb).glow, 0);
}

#[test]
fn unlisted_surfaces_keep_the_base_look() {
    let a = glass();
    let base = Look::cinema();
    assert_eq!(
        run(&a, Surface::Raised, &Weights::rest()),
        run(&base, Surface::Raised, &Weights::rest())
    );
}
