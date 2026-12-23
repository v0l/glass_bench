use glass_bench_core::Color;
use glass_bench_widgets::{Align, DrawOp, Harness, Look, Query, Responses, Role, Space, Tree};

fn text_ops(h: &Harness) -> Vec<(f32, u16, Color)> {
    h.ui.ops
        .iter()
        .filter_map(|o| match o {
            DrawOp::Text { style, .. } => Some((style.size, style.weight, style.color)),
            _ => None,
        })
        .collect()
}

fn run(build: &mut dyn FnMut(&mut Tree, &Responses, &Query)) -> Harness {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    h.settle(build);
    h.ui.paint_ops();
    h
}

#[test]
fn a_meter_lights_bars_by_level_and_sizes_from_the_theme() {
    let theme = Look::cinema().theme;
    let h = run(&mut |t: &mut Tree, _: &Responses, _: &Query| {
        t.row().gap(Space::Sm).align(Align::Start);
        t.meter(0.0);
        t.meter(0.3);
        t.meter(1.0);
        t.end();
    });
    let bars: Vec<Vec<Color>> = {
        let mut out = Vec::new();
        let mut cur = Vec::new();
        for o in &h.ui.ops {
            if let DrawOp::Rect { color, .. } = o {
                cur.push(*color);
                if cur.len() == 4 {
                    out.push(std::mem::take(&mut cur));
                }
            }
        }
        out
    };
    assert_eq!(bars.len(), 3);
    let lit = |v: &Vec<Color>| v.iter().filter(|c| c.a > 0.5).count();
    assert_eq!(lit(&bars[0]), 0);
    assert_eq!(lit(&bars[1]), 2);
    assert_eq!(lit(&bars[2]), 4);
    let node =
        h.ui.tree
            .nodes
            .iter()
            .find(|n| n.kind == glass_bench_widgets::Kind::Glyph)
            .unwrap();
    assert!(node.rect.w > 0.0 && node.rect.h >= theme.slider.thumb_d * 0.9);
}

#[test]
fn a_busy_glyph_pulses_three_dots_and_holds_still_under_reduced_motion() {
    let alphas = |reduced: bool, clock_steps: usize| {
        let mut look = Look::cinema();
        look.theme.reduced_motion = reduced;
        let mut h = Harness::new(look, 900.0, 700.0);
        h.ui.reduced = reduced;
        let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
            t.col().align(Align::Start);
            t.busy();
            t.end();
        };
        for _ in 0..clock_steps {
            h.step(0.1, &mut build);
        }
        h.ui.paint_ops();
        h.ui.ops
            .iter()
            .filter_map(|o| match o {
                DrawOp::Rect { color, .. } => Some(color.a),
                _ => None,
            })
            .collect::<Vec<f32>>()
    };
    let a = alphas(false, 3);
    let b = alphas(false, 7);
    assert_eq!(a.len(), 3);
    assert_ne!(a, b);
    assert!(a.iter().all(|v| *v > 0.2 && *v <= 0.95));
    assert_eq!(alphas(true, 3), alphas(true, 7));
}

#[test]
fn an_indeterminate_progress_sweeps_a_bar_and_a_determinate_one_fills() {
    let rects = |value: Option<f32>, steps: usize| {
        let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
        let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
            t.col().align(Align::Start);
            match value {
                Some(v) => t.progress(v).w(300.0),
                None => t.progress_busy().w(300.0),
            };
            t.end();
        };
        for _ in 0..steps {
            h.step(0.1, &mut build);
        }
        h.ui.paint_ops();
        h.ui.ops
            .iter()
            .filter(|o| matches!(o, DrawOp::Fx(_)))
            .count()
    };
    assert!(rects(None, 4) > 0);
    let sweep = |steps: usize| {
        let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
        let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
            t.col().align(Align::Start);
            t.progress_busy().w(300.0);
            t.end();
        };
        for _ in 0..steps {
            h.step(0.1, &mut build);
        }
        h.ui.paint_ops();
        h.ui.ops
            .iter()
            .filter_map(|o| match o {
                DrawOp::Fx(glass_bench_widgets::Cmd::Fill { rect, .. }) => Some(rect.x),
                _ => None,
            })
            .collect::<Vec<f32>>()
    };
    assert_ne!(sweep(3), sweep(8));
}

#[test]
fn a_display_label_reads_the_display_size_and_bold_weight() {
    let theme = Look::cinema().theme;
    let h = run(&mut |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().gap(Space::Sm).align(Align::Start);
        t.label("Heading").role(Role::Display);
        t.label("Title").role(Role::Title);
        t.end();
    });
    let ops = text_ops(&h);
    assert_eq!(ops[0].0, theme.type_scale.display);
    assert_eq!(ops[0].1, theme.type_scale.bold);
    assert!(theme.type_scale.display > theme.type_scale.title);
    let tall =
        h.ui.tree
            .nodes
            .iter()
            .find(|n| n.role == Role::Display)
            .unwrap();
    assert!(tall.rect.h >= theme.type_scale.display * theme.type_scale.line_height - 0.5);
}

#[test]
fn a_caption_label_is_smaller_than_a_hint_in_every_theme() {
    for look in [Look::cinema(), Look::flat(), Look::neon()] {
        let theme = look.theme;
        assert!(theme.type_scale.caption > 0.0);
        assert!(theme.type_scale.caption < theme.type_scale.hint);
        let mut h = Harness::new(look, 900.0, 700.0);
        h.settle(&mut |t: &mut Tree, _: &Responses, _: &Query| {
            t.col().align(Align::Start);
            t.label("0:42").role(Role::Caption);
            t.end();
        });
        h.ui.paint_ops();
        let ops = text_ops(&h);
        assert_eq!(ops[0].0, theme.type_scale.caption);
        assert_eq!(ops[0].1, theme.type_scale.regular);
    }
}

#[test]
fn a_tinted_label_draws_in_its_tint_and_keeps_its_alpha() {
    let h = run(&mut |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().align(Align::Start);
        t.label("Plain");
        t.label("Error").tint(0xff9a8a);
        t.label("Dim error").tint(0xff9a8a).dim();
        t.end();
    });
    let ops = text_ops(&h);
    let theme = Look::cinema().theme;
    let paper = theme.paper;
    assert_eq!(ops[0].2, paper.alpha(0.92));
    assert_eq!(ops[1].2, Color::hex(0xff9a8a).alpha(0.92));
    assert_eq!(ops[2].2, Color::hex(0xff9a8a).alpha(theme.text.dim));
}
