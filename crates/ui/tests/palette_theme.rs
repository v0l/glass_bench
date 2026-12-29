use glass_bench_core::Color;
use glass_bench_ui::look::{Look, PRESETS, Surface};
use glass_bench_ui::theme::{
    FLAT_FRAME, Paint, Palette, Swatch, Theme, default_theme, palette_color, read_default_theme,
    with_default_look, with_default_theme,
};
use glass_bench_ui::{FrameStyleOverride, Framed, Tone};

#[path = "themes/fixtures.rs"]
mod fixtures;

fn mix(from: Paint, to: Paint, t: f32, alpha: Option<f32>) -> Swatch {
    Swatch { from, to, t, alpha }
}

fn resolving() -> Theme {
    let mut t = Theme::cinema();
    t.ink = Color::BLACK;
    let haze = Paint::Color(Color::hex(0x3b4f8a));
    let ink = Paint::Tone(Tone::Ink);
    let p = &mut t.palette;
    p.set("error", Color::hex(0xe0705a));
    p.set("blocked", Color::new(0.55, 0.12, 0.10, 0.82));
    p.set_swatch("text", Swatch::solid(Paint::Tone(Tone::Paper)));
    p.set("glow", Color::hex(0xff0000).alpha(128.0 / 255.0));
    p.set_swatch("shade", mix(ink, Paint::Color(Color::WHITE), 0.5, None));
    p.set_swatch("haze", mix(haze, haze, 0.0, Some(0.26)));
    p.set_swatch("veil", mix(ink, Paint::Tone(Tone::Paper), 0.5, Some(0.25)));
    t
}

#[test]
fn palette_entries_resolve_colours_tones_and_mixes() {
    let t = resolving();
    assert_eq!(t.color("haze"), Some(Color::hex(0x3b4f8a).alpha(0.26)));
    assert_eq!(
        t.color("veil"),
        Some(Color::BLACK.mix(Theme::cinema().paper, 0.5).alpha(0.25))
    );
    assert_eq!(t.color("error"), Some(Color::hex(0xe0705a)));
    assert_eq!(t.color("blocked"), Some(Color::new(0.55, 0.12, 0.10, 0.82)));
    assert_eq!(t.color("text"), Some(Theme::cinema().paper));
    assert_eq!(
        t.color("glow"),
        Some(Color::hex(0xff0000).alpha(128.0 / 255.0))
    );
    assert_eq!(t.color("shade"), Some(Color::BLACK.mix(Color::WHITE, 0.5)));
    assert_eq!(t.color("missing"), None);
}

#[test]
fn palette_tone_entries_follow_the_theme_colours_at_read_time() {
    let mut t = Theme::cinema();
    t.palette.set_swatch(
        "surface",
        mix(
            Paint::Tone(Tone::Ink),
            Paint::Tone(Tone::Accent),
            0.25,
            None,
        ),
    );
    assert_eq!(t.color("surface"), Some(t.ink.mix(t.accent, 0.25)));
    t.ink = Color::WHITE;
    assert_eq!(t.color("surface"), Some(Color::WHITE.mix(t.accent, 0.25)));
}

#[test]
fn palette_set_replaces_by_name_and_keeps_order_and_theme_small() {
    let mut p = Palette::EMPTY;
    for i in 0..80 {
        p.set(&format!("c{i}"), Color::new(i as f32, 0.0, 0.0, 1.0));
    }
    assert_eq!(p.len(), 80);
    p.set("c3", Color::BLACK);
    assert_eq!(p.len(), 80);
    let mut t = Theme::cinema();
    t.palette = p;
    assert_eq!(t.color("c3"), Some(Color::BLACK));
    assert_eq!(p.names().nth(3), Some("c3"));
    assert!(std::mem::size_of::<Palette>() <= 16);
}

#[test]
fn the_global_look_drives_look_default_and_the_theme() {
    let mut flat = Look::flat();
    flat.theme.palette.set("live", Color::hex(0xff6a5a));
    with_default_look(flat, || {
        assert_eq!(Look::default(), flat);
        assert_eq!(default_theme(), flat.theme);
        assert_eq!(palette_color("live"), Some(Color::hex(0xff6a5a)));
        assert_eq!(read_default_theme(|t| t.paper), flat.theme.paper);
        assert_eq!(palette_color("nope"), None);
    });
    with_default_theme(Theme::cinema(), || {
        assert_eq!(Look::default(), Look::from_theme(Theme::cinema()));
        assert_eq!(palette_color("live"), None);
    });
}

#[test]
fn setting_a_theme_inside_a_look_drops_the_look_until_restored() {
    with_default_look(Look::flat(), || {
        with_default_theme(Theme::cinema(), || {
            assert_eq!(Look::default(), Look::from_theme(Theme::cinema()));
        });
        assert_eq!(Look::default(), Look::flat());
    });
}

#[test]
fn the_flat_frame_is_the_flat_fixture() {
    let t = fixtures::flat(Theme::cinema());
    assert_eq!(t.frame, FLAT_FRAME);
}

fn app() -> Theme {
    let mut t = Theme::cinema();
    t.palette.set("brand", Color::hex(0x6b5bd6));
    t.palette
        .set_swatch("base", Swatch::solid(Paint::Tone(Tone::Ink)));
    t.with_frame_override(
        Framed::ListRow,
        FrameStyleOverride {
            radius: Some(24.0),
            ..FrameStyleOverride::NONE
        },
    )
}

#[test]
fn restyle_keeps_the_app_palette_and_takes_the_preset_look() {
    let base = Look::from_theme(app()).with_glass_rows();
    assert_eq!(base.restyle("cinema"), Some(base));
    let flat = base.restyle("flat").unwrap();
    assert_eq!(flat.theme.color("brand"), Some(Color::hex(0x6b5bd6)));
    assert_eq!(flat.theme.paper, Look::flat().theme.paper);
    assert_eq!(flat.theme.color("base"), Some(Look::flat().theme.ink));
    assert_eq!(flat.theme.frame, FLAT_FRAME);
    assert_eq!(flat.theme.list.row_radius, FLAT_FRAME.radius);
    for s in [Surface::Panel, Surface::Row, Surface::Pill, Surface::Raised] {
        assert_eq!(flat.style(s), Look::flat().style(s), "{s:?}");
        assert_ne!(flat.style(s), base.style(s), "{s:?}");
    }
    for name in PRESETS {
        assert!(base.restyle(name).is_some(), "{name}");
    }
    assert_eq!(base.restyle("nope"), None);
}
