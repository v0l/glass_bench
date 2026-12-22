#![cfg(feature = "toml")]

use glass_bench_core::Rect;
use glass_bench_render::Quality;
use glass_bench_ui::effects::{Cost, Weights, expand_stack};
use glass_bench_ui::look::{Look, Surface};

const GLASS: &str = r#"
[panel.rest]
fx = ["blur 1 ink 0.4", "fill paper 0.06", "border paper 1.5 0.2 0"]

[pill.rest]
fx = ["fill paper 0.05"]

[pill.focus]
fx = ["glow accent 0.6 30 0", "fill paper 0.95"]
"#;

const FLAT: &str = r#"
[panel.rest]
fx = ["fill ink 0.96", "border paper 1 0.3 0"]

[pill.rest]
fx = ["fill paper 0.05"]

[pill.focus]
fx = ["fill paper 0.9", "border accent 2 1 0"]
"#;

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
fn two_toml_themes_load_and_render_different_stacks() {
    let a = Look::from_toml(Look::cinema(), GLASS).unwrap();
    let b = Look::from_toml(Look::cinema(), FLAT).unwrap();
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
fn toml_and_the_line_format_describe_the_same_stack() {
    let toml = Look::from_toml(Look::cinema(), GLASS).unwrap();
    let text =
        "[panel.rest]\nfx = \"blur 1 ink 0.4\" \"fill paper 0.06\" \"border paper 1.5 0.2 0\"\n";
    let line = Look::from_text(Look::cinema(), text).unwrap();
    assert_eq!(
        run(&toml, Surface::Panel, &Weights::rest()),
        run(&line, Surface::Panel, &Weights::rest())
    );
}

#[test]
fn bad_toml_names_the_surface_and_state() {
    let err = Look::from_toml(Look::cinema(), "[nope.rest]\nfx = []\n").unwrap_err();
    assert!(err.contains("nope"), "{err}");
    let err = Look::from_toml(Look::cinema(), "[panel.rest]\nfx = [\"bogus 1\"]\n").unwrap_err();
    assert!(err.contains("panel.rest"), "{err}");
    let err = Look::from_toml(Look::cinema(), "[panel.sleeping]\nfx = []\n").unwrap_err();
    assert!(err.contains("sleeping"), "{err}");
}

#[test]
fn unlisted_surfaces_keep_the_base_look() {
    let a = Look::from_toml(Look::cinema(), GLASS).unwrap();
    let base = Look::cinema();
    assert_eq!(
        run(&a, Surface::Raised, &Weights::rest()),
        run(&base, Surface::Raised, &Weights::rest())
    );
}
