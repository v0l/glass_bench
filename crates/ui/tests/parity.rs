use glass_bench_core::Rect;
use glass_bench_paint::Halo;
use glass_bench_render::{Painter, Quality};
use glass_bench_ui::effects::{Weights, expand_stack, replay};
use glass_bench_ui::look::{Look, Surface};
use glass_bench_ui::{
    Skin, SliderSpec, SliderState, Theme, glass, pill_focus, slider, slider_layout,
};

fn surface(look: &Look, s: Surface, w: &Weights, rect: Rect, radius: f32, p: &mut Painter) {
    let mut cmds = Vec::new();
    let st = look.style(s).resolve(w);
    expand_stack(
        &st,
        rect,
        radius,
        1.0,
        &look.colors(),
        Quality::High,
        &mut cmds,
    );
    replay(&cmds, p);
}

fn items(p: &Painter) -> usize {
    p.item_count()
}

#[test]
fn list_row_matches_pill_focus_with_the_zebra_rest_for_both_pointer_modes() {
    let theme = Theme::cinema();
    let look = Look::from_theme(theme);
    let rect = Rect::new(20.0, 10.0, 600.0, 56.0);
    for pointer in [false, true] {
        for f in [0.0, 0.5, 1.0] {
            let skin = Skin::new(theme).with_pointer(pointer);
            let mut old = Painter::new(900.0, 400.0);
            pill_focus(
                &mut old,
                &skin,
                rect,
                theme.list.row_radius,
                f,
                theme.list.zebra_alpha,
                theme.list.focus_glow,
            );
            let mut new = Painter::new(900.0, 400.0);
            let w = Weights {
                focus: f,
                pointer,
                ..Weights::default()
            };
            surface(
                &look,
                Surface::Row,
                &w,
                rect,
                theme.list.row_radius,
                &mut new,
            );
            assert_eq!(old.dump(), new.dump(), "pointer {pointer} focus {f}");
        }
    }
}

#[test]
fn toast_overlay_matches_glass_with_dark_035() {
    let theme = Theme::cinema();
    let skin = Skin::new(theme);
    let look = Look::from_theme(theme);
    let rect = Rect::new(100.0, 500.0, 360.0, 70.0);
    let mut old = Painter::new(900.0, 700.0);
    glass(&mut old, &skin, rect, 35.0, 0.35);
    let mut new = Painter::new(900.0, 700.0);
    surface(
        &look,
        Surface::Overlay,
        &Weights::rest(),
        rect,
        35.0,
        &mut new,
    );
    assert_eq!(old.dump(), new.dump());
}

#[test]
fn dialog_panel_matches_glass_with_dark_03() {
    let theme = Theme::cinema();
    let skin = Skin::new(theme);
    let look = Look::from_theme(theme);
    let rect = Rect::new(100.0, 100.0, 520.0, 300.0);
    let mut old = Painter::new(900.0, 700.0);
    glass(&mut old, &skin, rect, theme.radii.panel, 0.3);
    let mut new = Painter::new(900.0, 700.0);
    surface(
        &look,
        Surface::Panel,
        &Weights::rest(),
        rect,
        theme.radii.panel,
        &mut new,
    );
    assert_eq!(old.dump(), new.dump());
}

#[test]
fn input_field_matches_pill_focus_with_its_tokens() {
    let theme = Theme::cinema();
    let look = Look::from_theme(theme);
    let t = &theme.text_input;
    let rect = Rect::new(20.0, 10.0, 400.0, 64.0);
    for pointer in [false, true] {
        for f in [0.0, 1.0] {
            let skin = Skin::new(theme).with_pointer(pointer);
            let mut old = Painter::new(900.0, 400.0);
            pill_focus(
                &mut old,
                &skin,
                rect,
                t.radius,
                f,
                t.rest_alpha,
                t.glow_blur,
            );
            let mut new = Painter::new(900.0, 400.0);
            let w = Weights {
                focus: f,
                pointer,
                ..Weights::default()
            };
            surface(&look, Surface::Field, &w, rect, t.radius, &mut new);
            assert_eq!(old.dump(), new.dump(), "pointer {pointer} f {f}");
        }
    }
}

#[test]
fn slider_thumb_shadow_and_glow_match_the_old_thumb_commands() {
    let theme = Theme::cinema();
    let look = Look::from_theme(theme);
    let t = &theme.slider;
    let layout = slider_layout(t, Rect::new(0.0, 0.0, 600.0, 60.0));
    let state = SliderState::new(&theme, SliderSpec::new(0.0, 1.0, 0.1), 0.5);
    let skin = Skin::new(theme);
    let mut old = Painter::new(900.0, 400.0);
    slider(&mut old, &skin, &layout, &state, 0.0, "50");
    let thumb = layout.thumb_rect(0.5);
    let mut new = Painter::new(900.0, 400.0);
    surface(
        &look,
        Surface::Thumb,
        &Weights::rest(),
        thumb,
        thumb.w * 0.5,
        &mut new,
    );
    let dump = old.dump();
    for part in new
        .dump()
        .trim_matches(|c| c == '[' || c == ']')
        .split("Quad(")
        .skip(1)
    {
        let first = part.split("TextureId").next().unwrap_or("");
        assert!(
            dump.contains(first.trim_end_matches(", ")),
            "missing {first}"
        );
    }
    assert!(items(&new) >= 2);
}

#[test]
fn slider_track_fill_matches_track_surface_alpha() {
    let theme = Theme::cinema();
    let look = Look::from_theme(theme);
    let t = &theme.slider;
    let layout = slider_layout(t, Rect::new(0.0, 0.0, 600.0, 60.0));
    let skin = Skin::new(theme);
    let state = SliderState::new(&theme, SliderSpec::new(0.0, 1.0, 0.1), 0.0);
    let mut old = Painter::new(900.0, 400.0);
    slider(&mut old, &skin, &layout, &state, 0.0, "0");
    let mut new = Painter::new(900.0, 400.0);
    surface(
        &look,
        Surface::Track,
        &Weights::rest(),
        layout.track,
        layout.track.h * 0.5,
        &mut new,
    );
    assert!(old.dump().starts_with(new.dump().trim_end_matches(']')));
}

#[test]
fn card_rest_and_focus_shadow_stacks_match_the_card_tokens() {
    let theme = Theme::cinema();
    let look = Look::from_theme(theme);
    let c = &theme.card;
    let rect = Rect::new(40.0, 40.0, 300.0, 180.0);
    let radius = theme.radii.card;
    let mut cmds = Vec::new();
    let st = look.style(Surface::Raised).resolve(&Weights::rest());
    expand_stack(
        &st,
        rect,
        radius,
        1.0,
        &look.colors(),
        Quality::High,
        &mut cmds,
    );
    let mut a = Painter::new(900.0, 400.0);
    replay(&cmds, &mut a);
    let mut b = Painter::new(900.0, 400.0);
    b.outer_shadow(
        rect,
        radius,
        c.rest_shadow_blur,
        c.shadow_color.alpha(c.rest_shadow_alpha),
        (0.0, c.rest_shadow_dy),
    );
    assert_eq!(a.dump(), b.dump());
    cmds.clear();
    let st = look.style(Surface::Raised).resolve(&Weights::focused(1.0));
    expand_stack(
        &st,
        rect,
        radius,
        1.0,
        &look.colors(),
        Quality::High,
        &mut cmds,
    );
    let mut a = Painter::new(900.0, 400.0);
    replay(&cmds, &mut a);
    let mut b = Painter::new(900.0, 400.0);
    b.outer_shadow(
        rect,
        radius,
        c.focus_shadow_blur + c.focus_shadow_gain,
        c.shadow_color.alpha(c.focus_shadow_alpha),
        (0.0, c.focus_shadow_dy + c.focus_shadow_dy_gain),
    );
    b.outer_glow(
        rect,
        radius,
        c.glow_inflate,
        c.glow_blur + c.glow_blur_gain,
        theme.accent.alpha(c.glow_alpha),
    );
    let halo = theme.paper.alpha(c.halo_alpha);
    b.halo(
        rect,
        radius,
        &Halo {
            grow: c.halo_inflate,
            blur: c.halo_blur,
            color: halo,
            ring_width: c.halo_ring_width,
        },
    );
    assert_eq!(a.dump(), b.dump());
}

#[test]
fn segmented_cell_matches_pill_focus_with_zero_rest() {
    let theme = Theme::cinema();
    let look = Look::from_theme(theme);
    let rect = Rect::new(20.0, 10.0, 160.0, theme.segmented.height);
    let radius = theme.segmented.height * 0.5;
    for pointer in [false, true] {
        let skin = Skin::new(theme).with_pointer(pointer);
        let mut old = Painter::new(900.0, 400.0);
        pill_focus(
            &mut old,
            &skin,
            rect,
            radius,
            1.0,
            0.0,
            theme.segmented.focus_glow,
        );
        let mut new = Painter::new(900.0, 400.0);
        let mut look2 = look;
        look2.set(
            Surface::Pill,
            glass_bench_ui::look::pill_style(&theme, 0.0, theme.segmented.focus_glow),
        );
        let w = Weights {
            focus: 1.0,
            pointer,
            ..Weights::default()
        };
        surface(&look2, Surface::Pill, &w, rect, radius, &mut new);
        assert_eq!(old.dump(), new.dump(), "pointer {pointer}");
    }
}
