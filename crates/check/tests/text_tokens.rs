use glass_bench_check::{ContrastKind, Fill, contrast, effective_background};
use glass_bench_core::Color;
use glass_bench_ui::{Skin, Theme};

fn themes() -> [Theme; 2] {
    [Theme::cinema(), Theme::daylight()]
}

fn panels(t: &Theme) -> Vec<(&'static str, Color)> {
    let base = Fill::flat(t.ink);
    let backdrop = Fill::gradient(t.ink, t.accent.alpha(0.35));
    let glass = Fill::flat(t.paper.alpha(t.glass.tint));
    let plain = effective_background(&[base, backdrop]);
    let glassy = effective_background(&[base, backdrop, Fill::flat(t.ink.alpha(0.35)), glass]);
    let accent_card = t.accent.mix(t.ink, 0.5).alpha(1.0);
    vec![
        ("backdrop", plain),
        ("glass", glassy),
        ("card", accent_card),
    ]
}

#[test]
fn secondary_and_dim_text_pass_normal_text_over_every_panel_in_every_theme() {
    for theme in themes() {
        let skin = Skin::new(theme);
        for (panel, bg) in panels(&theme) {
            for (token, fg) in [("secondary", skin.secondary()), ("dim", skin.dim())] {
                let ratio = contrast(fg, bg);
                assert!(
                    ratio >= ContrastKind::Normal.needed(),
                    "{} {token} over {panel}: {ratio:.2}",
                    theme.name
                );
            }
        }
    }
}

#[test]
fn on_accent_ink_is_the_higher_contrast_of_ink_and_paper() {
    for theme in themes() {
        let skin = Skin::new(theme);
        let fill = theme.accent;
        let chosen = skin.on_accent(fill);
        let other = if chosen == theme.ink {
            theme.paper
        } else {
            theme.ink
        };
        assert!(contrast(chosen, fill) >= contrast(other, fill));
        assert!(contrast(chosen, fill) >= ContrastKind::Normal.needed());
    }
}

#[test]
fn accent_text_passes_normal_text_over_glass_in_every_theme() {
    for theme in themes() {
        let skin = Skin::new(theme);
        let glass = panels(&theme)[1].1;
        assert!(
            contrast(skin.accent_text(), glass) >= ContrastKind::Normal.needed(),
            "{}",
            theme.name
        );
    }
}
