#[path = "../examples/common/menu_scene.rs"]
mod menu_scene;
#[path = "../examples/common/parts.rs"]
#[allow(dead_code)]
mod parts;
#[path = "../examples/common/rich_scene.rs"]
mod rich_scene;
#[path = "../examples/common/widgets_scene.rs"]
#[allow(dead_code)]
mod widgets_scene;

use std::sync::Arc;

use glass_bench::check::{FindingKind, Report, Screen};
use glass_bench::core::Scale;
use glass_bench::ui::{Look, Theme};
use glass_bench::{Gpu, Painter, Renderer, Skin};

const SIZES: [(f32, f32); 9] = [
    (1280.0, 720.0),
    (1366.0, 768.0),
    (1920.0, 1080.0),
    (2560.0, 1440.0),
    (3840.0, 2160.0),
    (5120.0, 1440.0),
    (1080.0, 1920.0),
    (1280.0, 800.0),
    (390.0, 844.0),
];

const KNOWN: [(&str, FindingKind, &str, &str); 0] = [];

fn audit(r: &mut Renderer, p: &Painter, w: f32, h: f32, scene: &str) -> Report {
    let scale = Scale::fit(w, h, 1080.0, 1500.0);
    let mut report = glass_bench::check::audit(r, p, &Screen::new(p, scale));
    for (s, kind, label, reason) in KNOWN {
        if s == scene {
            report = report.allow(kind, label, reason);
        }
    }
    report
}

#[test]
fn menu_gallery_audit() {
    let mut r = Renderer::new(Arc::new(Gpu::noop().unwrap())).unwrap();
    let mut dirty = Vec::new();
    for (size, w, h) in widgets_scene::WIDGET_SIZES {
        let (p, controls) = menu_scene::scene(&mut r, w, h);
        let mut screen = Screen::new(&p, Scale::fit(w, h, h, w))
            .min_touch_dp(menu_scene::theme().spacing.min_target)
            .controls(controls);
        screen = screen.base(menu_scene::theme().ink);
        let report = glass_bench::check::audit(&mut r, &p, &screen);
        if !report.is_clean() {
            dirty.push(format!("{size}: {}", report.message()));
        }
    }
    assert!(dirty.is_empty(), "{}", dirty.join("\n"));
}

#[test]
fn components_gallery_audit() {
    let mut r = Renderer::new(Arc::new(Gpu::noop().unwrap())).unwrap();
    let mut dirty = Vec::new();
    for (name, look) in widgets_scene::looks() {
        for (size, w, h) in widgets_scene::WIDGET_SIZES {
            for (view, h) in [("screen", h), ("whole page", h * 4.0)] {
                let p = widgets_scene::components_scene(&mut r, look, w, h);
                let report = audit(&mut r, &p, w, h, "components");
                if !report.is_clean() {
                    dirty.push(format!("{name} {size} {view}: {}", report.message()));
                }
            }
        }
    }
    assert!(dirty.is_empty(), "{}", dirty.join("\n"));
}

#[test]
fn settings_gallery_audit() {
    let mut r = Renderer::new(Arc::new(Gpu::noop().unwrap())).unwrap();
    let mut dirty = Vec::new();
    let mut looks = widgets_scene::looks().to_vec();
    looks.push(("daylight", Look::from_theme(Theme::daylight())));
    for (name, look) in looks {
        for (size, w, h) in widgets_scene::WIDGET_SIZES {
            for view in rich_scene::VIEWS {
                for q in glass_bench::Quality::ALL {
                    let (p, controls) = rich_scene::scene(&mut r, look.with_quality(q), w, h, view);
                    let screen = Screen::new(&p, rich_scene::scale(w, h))
                        .base(look.theme.ink)
                        .quality(q)
                        .controls(controls);
                    let report = glass_bench::check::audit(&mut r, &p, &screen);
                    let at = format!("{} {q:?}", view.name());
                    if at.starts_with("focus") || at.starts_with("custom") {
                        for (c, ratio) in screen.state_ratios(&p) {
                            if !c.state.is_rest() {
                                println!(
                                    "{name} {at} {size}: {} {} {ratio:.2}:1",
                                    c.label, c.state
                                );
                            }
                        }
                    }
                    if !report.is_clean() {
                        dirty.push(format!("{name} {at} {size}: {}", report.message()));
                    }
                }
            }
        }
    }
    assert!(dirty.is_empty(), "{}", dirty.join("\n"));
}

#[test]
fn picture_cards_stay_visible_by_keyboard_and_pointer_on_every_quality() {
    let mut r = Renderer::new(Arc::new(Gpu::noop().unwrap())).unwrap();
    let mut dirty = Vec::new();
    for theme in [Theme::cinema(), Theme::daylight()] {
        for (w, h) in [(1920.0, 1080.0), (390.0, 844.0)] {
            for pointer in [false, true] {
                let skin = Skin::new(theme).with_pointer(pointer);
                let (p, controls) = parts::card_focus_scene(&mut r, &skin, w, h);
                for q in glass_bench::Quality::ALL {
                    let screen = Screen::new(&p, Scale::fit(w, h, 1080.0, 1500.0))
                        .quality(q)
                        .controls(controls.clone());
                    let report = glass_bench::check::audit_states(&mut r, &p, &screen);
                    if !report.is_clean() {
                        let at = format!("{} {w} pointer={pointer} {q:?}", theme.name);
                        dirty.push(format!("{at}: {}", report.message()));
                    }
                }
            }
        }
    }
    assert!(dirty.is_empty(), "{}", dirty.join("\n"));
}

#[test]
fn gallery_audit() {
    let mut r = Renderer::new(Arc::new(Gpu::noop().unwrap())).unwrap();
    let mut dirty = Vec::new();
    let mut used = std::collections::HashSet::new();
    for theme in [Theme::cinema(), Theme::daylight()] {
        let skin = Skin::new(theme);
        for (w, h) in SIZES {
            let scenes = [
                ("scroll", parts::scroll_scene(&mut r, &skin, w, h)),
                ("settings", parts::settings_scene(&skin, w, h)),
                ("keyboard", parts::keyboard_scene(&mut r, &skin, w, h)),
                ("transport", parts::transport_scene(&skin, w, h)),
                ("epg", parts::epg_scene(&mut r, &skin, w, h)),
                ("key_hints", parts::key_hints_scene(&mut r, &skin, w, h)),
                ("levels", parts::levels_scene(&mut r, &skin, w, h)),
                ("frames", parts::frames_scene(&mut r, &skin, w, h)),
                ("dialog", parts::dialog_scene(&mut r, &skin, w, h)),
            ];
            for (name, p) in scenes {
                let report = audit(&mut r, &p, w, h, name);
                used.extend(report.used_allows());
                if !report.is_clean() {
                    dirty.push(format!(
                        "{} {name} {w}x{h}: {}",
                        theme.name,
                        report.message()
                    ));
                }
            }
        }
    }
    for (_, kind, label, reason) in KNOWN {
        let line = format!("allowed {kind:?} {label:?}: {reason}");
        if !used.contains(&line) {
            dirty.push(format!("allow never used: {line}"));
        }
    }
    assert!(dirty.is_empty(), "{}", dirty.join("\n"));
}
