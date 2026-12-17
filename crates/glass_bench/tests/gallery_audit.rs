#[path = "../examples/common/parts.rs"]
#[allow(dead_code)]
mod parts;

use std::sync::Arc;

use glass_bench::check::{FindingKind, Report, Screen};
use glass_bench::core::Scale;
use glass_bench::ui::Theme;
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

const KNOWN: [(&str, FindingKind, &str, &str); 8] = [
    (
        "settings",
        FindingKind::LowContrast,
        "Medium",
        "value text at 60 percent paper is 4.15:1",
    ),
    (
        "settings",
        FindingKind::LowContrast,
        "70",
        "value text at 60 percent paper is 4.15:1",
    ),
    (
        "settings",
        FindingKind::LowContrast,
        ">",
        "chevron at 60 percent ink on daylight",
    ),
    (
        "frames",
        FindingKind::LowContrast,
        "C",
        "disabled looking glyph at 22 percent alpha",
    ),
    (
        "frames",
        FindingKind::LowContrast,
        "Undo",
        "accent action text on its glass row",
    ),
    (
        "epg",
        FindingKind::LowContrast,
        "No guide data",
        "empty block text at 45 percent alpha",
    ),
    (
        "epg",
        FindingKind::LowContrast,
        "20:00 to 21:00",
        "block time at 35 to 60 percent alpha",
    ),
    (
        "transport",
        FindingKind::LowContrast,
        "Audio",
        "open chip label on the accent fill in daylight",
    ),
];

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
                ("keyboard", parts::keyboard_scene(&skin, w, h)),
                ("transport", parts::transport_scene(&skin, w, h)),
                ("epg", parts::epg_scene(&skin, w, h)),
                ("key_hints", parts::key_hints_scene(&mut r, &skin, w, h)),
                ("levels", parts::levels_scene(&mut r, &skin, w, h)),
                ("frames", parts::frames_scene(&mut r, &skin, w, h)),
                ("dialog", parts::dialog_scene(&mut r, &skin, w, h)),
            ];
            for (name, p) in scenes {
                let report = audit(&mut r, &p, w, h, name);
                for line in report.used_allows() {
                    used.insert((name, line));
                }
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
    assert!(dirty.is_empty(), "{}", dirty.join("\n"));
    let unused: Vec<String> = KNOWN
        .iter()
        .filter(|(s, kind, label, reason)| {
            let line = format!("allowed {kind:?} {label:?}: {reason}");
            !used.contains(&(*s, line))
        })
        .map(|(s, kind, label, _)| format!("{s} {kind:?} {label:?}"))
        .collect();
    assert!(unused.is_empty(), "allow never used: {}", unused.join(", "));
}
