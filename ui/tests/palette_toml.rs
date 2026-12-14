#![cfg(feature = "toml")]

use glass_bench_core::Color;
use glass_bench_ui::look::{Look, PRESETS, Surface};
use glass_bench_ui::theme::{
    FLAT_FRAME, Palette, Theme, default_theme, palette_color, read_default_theme,
    with_default_look, with_default_theme,
};

fn load(text: &str) -> Theme {
    Theme::from_toml(Theme::cinema(), text).unwrap()
}

#[test]
fn colors_table_sets_the_base_colours() {
    let t = load(
        r##"
[colors]
paper = "#ffffff"
ink = [0.1, 0.2, 0.3]
accent = [0.5, 0.6, 0.7, 0.8]
"##,
    );
    assert_eq!(t.paper, Color::hex(0xffffff));
    assert_eq!(t.ink, Color::new(0.1, 0.2, 0.3, 1.0));
    assert_eq!(t.accent, Color::new(0.5, 0.6, 0.7, 0.8));
}

#[test]
fn palette_entries_resolve_hex_arrays_tones_and_mixes() {
    let t = load(
        r##"
[colors]
ink = "#000000"

[palette]
error = "#e0705a"
blocked = [0.55, 0.12, 0.10, 0.82]
text = "paper"
glow = "#ff000080"
shade = "mix ink #ffffff 0.5"
haze = "#3b4f8a 0.26"
veil = "mix ink paper 0.5 0.25"
"##,
    );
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
    let mut t = load("[palette]\nsurface = \"mix ink accent 0.25\"\n");
    assert_eq!(t.color("surface"), Some(t.ink.mix(t.accent, 0.25)));
    t.ink = Color::WHITE;
    assert_eq!(t.color("surface"), Some(Color::WHITE.mix(t.accent, 0.25)));
}

#[test]
fn bad_palette_values_are_refused_with_the_key() {
    for (text, key) in [
        ("[palette]\nx = \"#12\"\n", "palette.x"),
        ("[palette]\nx = \"purple\"\n", "palette.x"),
        ("[palette]\nx = [1, 2]\n", "palette.x"),
        ("[palette]\nx = \"mix ink paper\"\n", "palette.x"),
        ("[colors]\nmauve = \"#ffffff\"\n", "colors.mauve"),
    ] {
        let err = Theme::from_toml(Theme::cinema(), text).unwrap_err();
        assert!(err.contains(key), "{text}: {err}");
    }
}

#[test]
fn palette_holds_every_entry_up_to_its_capacity() {
    let mut p = Palette::EMPTY;
    for i in 0..Palette::CAPACITY {
        p.set(&format!("c{i}"), Color::new(i as f32, 0.0, 0.0, 1.0))
            .unwrap();
    }
    assert_eq!(p.len(), Palette::CAPACITY);
    assert!(p.set("one_more", Color::WHITE).is_err());
    p.set("c3", Color::BLACK).unwrap();
    let mut t = Theme::cinema();
    t.palette = p;
    assert_eq!(t.color("c3"), Some(Color::BLACK));
    assert_eq!(p.names().count(), Palette::CAPACITY);
    assert!(
        p.set(&"n".repeat(Palette::NAME_MAX + 1), Color::BLACK)
            .is_err()
    );
}

#[test]
fn the_global_look_drives_look_default_and_the_theme() {
    let mut flat = Look::flat();
    flat.theme = Theme::from_toml(flat.theme, "[palette]\nlive = \"#ff6a5a\"\n").unwrap();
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
    let t = load(include_str!("themes/flat.toml"));
    assert_eq!(t.frame, FLAT_FRAME);
}

#[test]
fn restyle_keeps_the_app_palette_and_takes_the_preset_look() {
    let app = Theme::from_toml(
        Theme::cinema(),
        "[palette]\nbrand = \"#6b5bd6\"\nbase = \"ink\"\n[list_row.frame]\nradius = 24\n",
    )
    .unwrap();
    let base = Look::from_theme(app).with_glass_rows();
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

#[test]
fn load_styled_applies_the_style_table_after_the_preset() {
    let text = r##"
[palette]
base = "#161f33"
brand = "#6b5bd6"

[style.flat.palette]
base = "mix ink #3b4f8a 0.1"

[style.flat.look.pill.rest]
fx = ["fill ink 0.5"]
"##;
    let cinema = Look::load_styled(Look::cinema(), text, "cinema").unwrap();
    assert_eq!(cinema.theme.color("base"), Some(Color::hex(0x161f33)));
    assert_eq!(cinema, Look::load_toml(Look::cinema(), text).unwrap());
    let flat = Look::load_styled(Look::cinema(), text, "flat").unwrap();
    let ink = Look::flat().theme.ink;
    assert_eq!(
        flat.theme.color("base"),
        Some(ink.mix(Color::hex(0x3b4f8a), 0.1))
    );
    assert_eq!(flat.theme.color("brand"), Some(Color::hex(0x6b5bd6)));
    assert_eq!(flat.style(Surface::Pill).rest.len(), 1);
    assert_eq!(flat.style(Surface::Panel), Look::flat().style(Surface::Panel));
    let neon = Look::load_styled(Look::cinema(), text, "neon").unwrap();
    assert_eq!(neon.theme.color("base"), Some(Color::hex(0x161f33)));
    assert!(Look::load_styled(Look::cinema(), text, "nope").is_err());
    assert!(Look::load_styled(Look::cinema(), "[style.nope.palette]\nx = \"ink\"\n", "cinema").is_err());
}

#[test]
fn look_toml_reads_the_theme_and_a_look_table_from_one_file() {
    let text = r##"
[palette]
live = "#ff6a5a"

[list_row.frame]
radius = 24

[look.pill.rest]
fx = ["fill paper 0.05"]
"##;
    let look = Look::load_toml(Look::cinema(), text).unwrap();
    assert_eq!(look.theme.color("live"), Some(Color::hex(0xff6a5a)));
    assert_eq!(look.theme.list.row_radius, 24.0);
    assert_eq!(look.style(Surface::Pill).rest.len(), 1);
    assert_eq!(look.style(Surface::Panel), Look::cinema().style(Surface::Panel));
    assert_eq!(load(text).color("live"), Some(Color::hex(0xff6a5a)));
}
