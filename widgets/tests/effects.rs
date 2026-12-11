use glass_bench_core::Rect;
use glass_bench_render::{Painter, Quality};
use glass_bench_ui::{Skin, Theme, glass, pill_focus};
use glass_bench_widgets::effects::{Cost, Weights, expand_stack, replay};
use glass_bench_widgets::look::{Look, Surface, glass_stack, pill_style};
use glass_bench_widgets::{Cmd, Fx, Stack, SurfaceStyle, Tone};

fn rect() -> Rect {
    Rect::new(40.0, 30.0, 400.0, 120.0)
}

fn run(look: &Look, s: Surface, w: &Weights, radius: f32) -> Vec<Cmd> {
    let mut out = Vec::new();
    let st = look.style(s).resolve(w);
    expand_stack(
        &st,
        rect(),
        radius,
        1.0,
        &look.colors(),
        look.quality,
        &mut out,
    );
    out
}

#[test]
fn cinema_panel_matches_old_glass_call() {
    let theme = Theme::cinema();
    let skin = Skin::new(theme);
    let mut old = Painter::new(800.0, 600.0);
    glass(&mut old, &skin, rect(), 20.0, 0.3);
    let look = Look::from_theme(theme);
    let cmds = run(&look, Surface::Panel, &Weights::rest(), 20.0);
    let mut new = Painter::new(800.0, 600.0);
    replay(&cmds, &mut new);
    assert_eq!(old.dump(), new.dump());
}

#[test]
fn cinema_overlay_matches_old_glass_dark_35() {
    let theme = Theme::cinema();
    let skin = Skin::new(theme);
    let mut old = Painter::new(800.0, 600.0);
    glass(&mut old, &skin, rect(), 20.0, 0.35);
    let look = Look::from_theme(theme);
    let cmds = run(&look, Surface::Overlay, &Weights::rest(), 20.0);
    let mut new = Painter::new(800.0, 600.0);
    replay(&cmds, &mut new);
    assert_eq!(old.dump(), new.dump());
}

#[test]
fn pill_rest_and_focus_match_old_pill_focus() {
    let theme = Theme::cinema();
    for (rest, glow, f) in [(0.035, 14.0, 0.0), (0.035, 14.0, 1.0), (0.0, 36.0, 1.0)] {
        for pointer in [false, true] {
            let skin = Skin::new(theme).with_pointer(pointer);
            let mut old = Painter::new(800.0, 600.0);
            pill_focus(&mut old, &skin, rect(), 12.0, f, rest, glow);
            let style = pill_style(&theme, rest, glow);
            let w = Weights {
                focus: f,
                pointer,
                ..Weights::default()
            };
            let look = Look::from_theme(theme);
            let mut out = Vec::new();
            expand_stack(
                &style.resolve(&w),
                rect(),
                12.0,
                1.0,
                &look.colors(),
                Quality::High,
                &mut out,
            );
            let mut new = Painter::new(800.0, 600.0);
            replay(&out, &mut new);
            assert_eq!(
                old.dump(),
                new.dump(),
                "rest {rest} glow {glow} f {f} pointer {pointer}"
            );
        }
    }
}

#[test]
fn quality_low_drops_blur_and_keeps_tinted_fill() {
    let high = Look::cinema();
    let low = Look::cinema().with_quality(Quality::Low);
    let h = run(&high, Surface::Panel, &Weights::rest(), 20.0);
    let l = run(&low, Surface::Panel, &Weights::rest(), 20.0);
    assert!(Cost::of(&h).blur == 1);
    assert_eq!(Cost::of(&l).blur, 0);
    assert!(l.iter().any(|c| matches!(c, Cmd::Fill { .. })));
    assert!(l.iter().any(|c| matches!(c, Cmd::Ring { .. })));
}

#[test]
fn expansion_under_every_tier_equals_high_minus_what_the_painter_profile_drops() {
    let w = Weights::focused(1.0);
    for q in [Quality::High, Quality::Medium, Quality::Low] {
        let p = q.profile();
        for s in glass_bench_widgets::look::SURFACES {
            let high = run(&Look::cinema(), s, &w, 12.0);
            let expect: Vec<Cmd> = high
                .into_iter()
                .filter(|c| match c {
                    Cmd::Blur { .. } => p.blur,
                    Cmd::Shadow { .. } => p.shadow,
                    Cmd::Glow { .. } => p.glow,
                    _ => true,
                })
                .collect();
            let got = run(&Look::cinema().with_quality(q), s, &w, 12.0);
            assert_eq!(got, expect, "{q:?} {s:?}");
        }
    }
}

#[test]
fn quality_low_drops_shadow_and_glow_but_keeps_fill() {
    let low = Look::cinema().with_quality(Quality::Low);
    let w = Weights::focused(1.0);
    let raised = run(&low, Surface::Raised, &w, 20.0);
    assert_eq!(Cost::of(&raised).passes(), 0);
    let pill = run(&low, Surface::Pill, &w, 20.0);
    assert_eq!(Cost::of(&pill).glow, 0);
    assert!(pill.iter().any(|c| matches!(c, Cmd::Fill { .. })));
}

#[test]
fn themes_produce_different_stacks_for_the_same_slot() {
    let a = run(&Look::cinema(), Surface::Panel, &Weights::rest(), 20.0);
    let b = run(&Look::flat(), Surface::Panel, &Weights::rest(), 20.0);
    assert_ne!(a, b);
    assert_eq!(Cost::of(&b).blur, 0);
    assert_eq!(Cost::of(&a).blur, 1);
}

#[test]
fn blend_same_shape_interpolates_numbers() {
    let a = Stack::new().with(Fx::Fill {
        tone: Tone::Paper,
        a: 0.0,
    });
    let b = Stack::new().with(Fx::Fill {
        tone: Tone::Paper,
        a: 1.0,
    });
    let m = a.blend(&b, 0.25);
    assert_eq!(
        m.as_slice(),
        &[Fx::Fill {
            tone: Tone::Paper,
            a: 0.25
        }]
    );
}

#[test]
fn blend_different_shape_cross_fades_each_effect() {
    let a = Stack::new().with(Fx::Fill {
        tone: Tone::Paper,
        a: 0.4,
    });
    let b = Stack::new()
        .with(Fx::Fill {
            tone: Tone::Paper,
            a: 0.4,
        })
        .with(Fx::Glow {
            tone: Tone::Accent,
            a: 0.8,
            blur: 20.0,
            grow: 0.0,
        });
    assert!(!a.same_shape(&b));
    let m = a.blend(&b, 0.5);
    assert_eq!(m.len(), 2);
    match m.as_slice()[1] {
        Fx::Glow { a, .. } => assert!((a - 0.4).abs() < 1e-6),
        other => panic!("{other:?}"),
    }
    let gone = b.blend(&a, 0.5);
    match gone.as_slice()[1] {
        Fx::Glow { a, .. } => assert!((a - 0.4).abs() < 1e-6),
        other => panic!("{other:?}"),
    }
}

#[test]
fn state_stacks_inherit_rest_when_missing() {
    let rest = Stack::new().with(Fx::Fill {
        tone: Tone::Ink,
        a: 0.5,
    });
    let s = SurfaceStyle::new(rest);
    assert_eq!(s.resolve(&Weights::focused(1.0)), rest);
}

#[test]
fn theme_text_loads_two_looks_that_differ() {
    let a = "[panel.rest]\nfx = \"fill ink 0.9\" \"border paper 1 0.3 0\"\n";
    let b = "[panel.rest]\nfx = \"blur 1 ink 0.4\" \"fill paper 0.05\"\n";
    let la = Look::from_text(Look::cinema(), a).unwrap();
    let lb = Look::from_text(Look::cinema(), b).unwrap();
    let ca = run(&la, Surface::Panel, &Weights::rest(), 10.0);
    let cb = run(&lb, Surface::Panel, &Weights::rest(), 10.0);
    assert_ne!(ca, cb);
    assert_eq!(Cost::of(&ca).blur, 0);
    assert_eq!(Cost::of(&cb).blur, 1);
    assert!(Look::from_text(Look::cinema(), "[nope.rest]\n").is_err());
    assert!(Look::from_text(Look::cinema(), "[panel.rest]\nfx = \"zap 1\"\n").is_err());
}

#[test]
fn glass_stack_has_blur_fill_border_in_order() {
    let st = glass_stack(&Theme::cinema(), 0.3);
    let kinds: Vec<_> = st
        .as_slice()
        .iter()
        .map(|f| match f {
            Fx::Blur { .. } => "blur",
            Fx::Fill { .. } => "fill",
            Fx::Border { .. } => "border",
            _ => "other",
        })
        .collect();
    assert_eq!(kinds, ["blur", "fill", "border"]);
}
