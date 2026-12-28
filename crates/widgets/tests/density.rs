use std::fs;
use std::path::Path;

use glass_bench_core::Color;
use glass_bench_ui::Theme;
use glass_bench_ui::effects::{Cmd, Fx, Stack, SurfaceStyle, Tone};
use glass_bench_widgets::{
    Align, DrawOp, Harness, Id, Look, MenuMark, MenuRow, Query, Responses, Surface, Tree,
};

const ROW: Id = Id::new("row");

fn compact() -> Theme {
    let mut t = Theme::cinema();
    t.spacing.min_target = 18.0;
    t.spacing.button_height = 20.0;
    t.spacing.tab_height = 20.0;
    t.slider.min_height = 18.0;
    t.text_input.min_height = 22.0;
    t.segmented.height = 20.0;
    t.menu.row_h = 22.0;
    t.type_scale.hint = 13.0;
    t.type_scale.button = 13.0;
    t
}

fn run(theme: Theme, mut build: impl FnMut(&mut Tree)) -> Harness {
    let mut h = Harness::new(Look::from_theme(theme), 600.0, 400.0);
    let mut b = |t: &mut Tree, _: &Responses, _: &Query| build(t);
    h.settle(&mut b);
    h.ui.paint_ops();
    h
}

fn heights(theme: Theme) -> Vec<f32> {
    let ids = ["button", "slider", "field", "segmented", "menu"].map(Id::new);
    let h = run(theme, |t| {
        t.col().align(Align::Start);
        t.button(ids[0], "Go");
        t.slider(ids[1], 0.5, 0.0, 1.0, 0.1);
        t.field(ids[2], "Name");
        t.segmented(ids[3], "A\nB", 0);
        t.menu_row(ids[4], MenuRow::new("Open"));
        t.end();
    });
    ids.iter().map(|id| h.rect(*id).h).collect()
}

#[test]
fn control_heights_follow_the_theme_minimum_target() {
    let low = heights(compact());
    assert_eq!(low, [20.0, 18.0, 22.0, 20.0, 22.0]);
    let mut floored = compact();
    floored.spacing.min_target = Theme::cinema().spacing.min_target;
    assert!(heights(floored).iter().all(|h| *h >= 44.0));
}

#[test]
fn no_component_floors_a_size_at_the_touch_constant() {
    let allowed = ["theme.rs", "settings_list.rs", "room_tile.rs"];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    for dir in ["ui/src", "widgets/src"] {
        for entry in fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let src = fs::read_to_string(&path).unwrap();
            let code = src.split("#[cfg(test)]").next().unwrap();
            let uses = code.contains("MIN_TOUCH_DP") || code.contains(".min_touch()");
            if uses && !allowed.contains(&name.as_str()) {
                found.push(name);
            }
        }
    }
    assert!(found.is_empty(), "{found:?}");
}

fn radii(h: &Harness) -> Vec<f32> {
    h.ui.ops
        .iter()
        .filter_map(|o| match o {
            DrawOp::Fx(Cmd::Fill { radius, .. }) => Some(*radius),
            _ => None,
        })
        .collect()
}

#[test]
fn pill_track_and_thumb_radius_come_from_the_theme() {
    let build = |t: &mut Tree| {
        t.button(Id::new("b"), "Go");
        t.toggle(Id::new("t"), true);
        t.slider(Id::new("s"), 0.5, 0.0, 1.0, 0.1);
        t.progress(0.5);
    };
    let mut square = compact();
    square.radii.pill = 0.0;
    square.radii.track = 0.0;
    square.radii.thumb = 0.0;
    let flat = radii(&run(square, build));
    assert!(
        !flat.is_empty() && flat.iter().all(|r| *r == 0.0),
        "{flat:?}"
    );
    assert!(radii(&run(compact(), build)).iter().all(|r| *r > 0.0));
}

fn texts(h: &Harness) -> Vec<(String, f32, f32, bool)> {
    h.ui.ops
        .iter()
        .filter_map(|o| match o {
            DrawOp::Text { x, y, style, s } => Some((
                h.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize].to_string(),
                *x,
                *y,
                style.tabular,
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn tabular_digits_come_from_the_theme() {
    let build = |t: &mut Tree| {
        t.label("12:30");
        t.button(Id::new("b"), "100");
    };
    let mut theme = compact();
    assert!(texts(&run(theme, build)).iter().all(|t| !t.3));
    theme.type_scale.tabular = true;
    let drawn = texts(&run(theme, build));
    assert_eq!(drawn.len(), 2);
    assert!(drawn.iter().all(|t| t.3));
}

#[test]
fn menu_rows_keep_one_mark_column_and_right_aligned_accelerators() {
    let ids = [0, 1, 2, 3].map(|i| ROW.index(i));
    let h = run(compact(), |t| {
        t.col().w(240.0);
        t.menu_title("Output");
        t.menu_row(ids[0], MenuRow::new("Plain").accel("Ctrl+P"));
        t.menu_row(ids[1], MenuRow::new("Check").mark(MenuMark::Check(true)));
        t.menu_row(ids[2], MenuRow::new("Radio").mark(MenuMark::Radio(true)));
        t.separator();
        t.menu_row(ids[3], MenuRow::new("More").submenu());
        t.end();
    });
    let drawn = texts(&h);
    let at = |s: &str| drawn.iter().find(|t| t.0 == s).unwrap().1;
    for name in ["Plain", "Check", "Radio", "More"] {
        assert_eq!(at(name), at("Output"), "{name}");
    }
    assert!(at("Ctrl+P") > 170.0);
    assert_eq!(h.rect(ids[3]).h, 22.0);
}

#[test]
fn a_square_topped_panel_is_clipped_at_its_top_edge_and_meets_its_anchor() {
    let anchor = Id::new("anchor");
    let panel = |square: bool| {
        let h = run(compact(), |t| {
            t.col().align(Align::Start);
            t.button(anchor, "File").w(80.0);
            t.end();
            t.menu(Id::new("menu"), anchor);
            let p = t.panel().id(Id::new("panel"));
            if square {
                p.square_top();
            }
            t.menu_row(ROW, MenuRow::new("Open"));
            t.end();
            t.end();
        });
        let clips: Vec<f32> =
            h.ui.ops
                .iter()
                .filter_map(|o| match o {
                    DrawOp::PushClip(r) => Some(r.y),
                    _ => None,
                })
                .collect();
        (h.rect(Id::new("panel")).y, h.rect(anchor).bottom(), clips)
    };
    let (y, bottom, clips) = panel(true);
    assert_eq!(y, bottom);
    assert!(clips.contains(&y));
    let (y, bottom, clips) = panel(false);
    assert!(y > bottom);
    assert!(clips.is_empty());
}

#[test]
fn shadow_outsets_cover_the_offset_and_blur() {
    let stack = Stack::new().with(Fx::Shadow {
        tone: Tone::Black,
        a: 0.3,
        blur: 10.0,
        dx: 0.0,
        dy: 4.0,
    });
    let out = stack.outsets(2.0);
    assert_eq!(
        (out.top, out.right, out.bottom, out.left),
        (22.0, 30.0, 38.0, 30.0)
    );
}

type Area = (Color, f32, Option<(f32, f32)>);

fn areas(h: &Harness) -> Vec<Area> {
    h.ui.ops
        .iter()
        .filter_map(|o| match o {
            DrawOp::Area { look, .. } => Some((look.color, look.fill_alpha, look.range)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_sparkline_takes_values_tone_fill_alpha_and_a_fixed_range() {
    let mut theme = compact();
    let warning = Color::hex(0xc06000);
    theme.palette.set("warning", warning);
    let h = run(theme, |t| {
        t.sparkline(&[0.0, 50.0, 100.0], Some((0.0, 200.0)))
            .size(100.0, 20.0)
            .tone(Tone::Named("warning"))
            .fill_alpha(0.5);
    });
    assert_eq!(areas(&h), [(warning, 0.5, Some((0.0, 200.0)))]);
    let ys: Vec<f32> =
        h.ui.ops
            .iter()
            .filter_map(|o| match o {
                DrawOp::Point { y, .. } => Some(*y),
                _ => None,
            })
            .collect();
    assert_eq!(ys.len(), 3);
    assert!((ys[0] - ys[1] - 5.0).abs() < 1e-3 && (ys[1] - ys[2] - 5.0).abs() < 1e-3);
}

#[test]
fn a_meter_has_a_set_width_and_lights_whole_cells_in_a_named_tone() {
    let mut theme = compact();
    let critical = Color::hex(0xc00020);
    theme.palette.set("critical", critical);
    let h = run(theme, |t| {
        t.progress(0.5)
            .id(Id::new("m"))
            .w(120.0)
            .cells(8)
            .tone(Tone::Named("critical"));
    });
    let lit =
        h.ui.ops
            .iter()
            .filter(|o| matches!(o, DrawOp::Rect { color, .. } if *color == critical))
            .count();
    assert_eq!(lit, 4);
    assert_eq!(radii(&h).len(), 4);
}

#[test]
fn an_effect_takes_a_named_palette_colour() {
    let mut theme = compact();
    let series = Color::hex(0x207050);
    theme.palette.set("series", series);
    let h = run(theme, |t| {
        t.col()
            .size(40.0, 40.0)
            .surface(Surface::Panel)
            .effects(SurfaceStyle::new(Stack::new().with(Fx::Fill {
                tone: Tone::Named("series"),
                a: 1.0,
            })));
        t.end();
    });
    assert!(
        h.ui.ops
            .iter()
            .any(|o| matches!(o, DrawOp::Fx(Cmd::Fill { color, .. }) if *color == series))
    );
    let look = Look::from_text(
        Look::from_theme(theme),
        "[panel.rest]\nfx = [\"fill series 1\"]",
    );
    assert!(look.is_ok(), "{:?}", look.err());
    let unknown = Look::from_text(
        Look::from_theme(theme),
        "[panel.rest]\nfx = [\"fill nope 1\"]",
    );
    assert!(unknown.is_err());
}
