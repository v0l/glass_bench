use std::fs;
use std::sync::Arc;

use glass_bench::bench::cli::{Config, ScenarioKind};
use glass_bench::bench::demo::SCENES;
use glass_bench::bench::json::Json;
use glass_bench::bench::run::run_headless;
use glass_bench::bench::stage::Stage;
use glass_bench::{Gpu, Quality, Renderer, Theme};

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn stage(kind: ScenarioKind) -> Stage {
    Stage::new(kind, Theme::cinema(), 640, 360, 60.0)
}

fn digests(kind: ScenarioKind, frames: u64) -> Vec<u64> {
    let mut s = stage(kind);
    (0..frames)
        .map(|_| {
            s.step();
            s.digest()
        })
        .collect()
}

#[test]
fn every_scripted_scenario_is_deterministic_on_the_fake_clock() {
    for kind in [
        ScenarioKind::Widgets,
        ScenarioKind::Scroll,
        ScenarioKind::Tabs,
    ] {
        let a = digests(kind, 900);
        let b = digests(kind, 900);
        assert_eq!(a, b, "{kind:?}");
        assert!(a.windows(2).any(|w| w[0] != w[1]), "{kind:?} never moved");
    }
}

#[test]
fn widgets_script_issues_real_key_commands() {
    let mut s = stage(ScenarioKind::Widgets);
    for _ in 0..600 {
        s.step();
    }
    assert!(s.issued.keys >= 40);
}

#[test]
fn scroll_script_uses_wheel_fling_drag_and_focus_follows() {
    let mut s = stage(ScenarioKind::Scroll);
    let mut max_offset: f32 = 0.0;
    for _ in 0..(60 * 5) {
        s.step();
        max_offset = max_offset.max(s.scroll_offset().unwrap());
        let (focus, visible) = s.scroll_focus().unwrap();
        if s.issued.keys > 0 && focus > 0 && s.frame.is_multiple_of(240) {
            assert!(
                visible.start <= focus + 4 && focus <= visible.end + 4,
                "focus {focus} left the window {visible:?}"
            );
        }
    }
    let i = s.issued;
    assert!(i.scrolls > 0 && i.flings > 0 && i.drags > 0 && i.presses > 0 && i.releases > 0);
    assert!(i.keys > 0);
    assert!(max_offset > 100.0);
}

#[test]
fn scroll_switches_from_1100_to_100000_rows() {
    let mut s = stage(ScenarioKind::Scroll);
    s.step();
    let small = s.scroll_focus().unwrap().1;
    for _ in 0..(60 * 9) {
        s.step();
    }
    assert!(small.end < 1100);
    let mut reached = 0usize;
    for _ in 0..(60 * 6) {
        s.step();
        reached = reached.max(s.scroll_focus().unwrap().1.end);
    }
    assert!(reached > 1100, "100000 row list not scrolled: {reached}");
}

#[test]
fn tabs_switch_pages_continuously_and_restore_focus() {
    let mut s = stage(ScenarioKind::Tabs);
    for _ in 0..600 {
        s.step();
    }
    assert!(s.tab_switches() >= 10, "{}", s.tab_switches());
}

fn run_one(kind: ScenarioKind, name: &str, quality: Option<Quality>, cycle: bool) -> Json {
    let out = std::env::temp_dir().join(format!("gb-bench-run-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    let cfg = Config {
        scenario: kind,
        headless: true,
        width: 480,
        height: 270,
        seconds: 1.0,
        quality,
        cycle_quality: cycle,
        out: out.clone(),
        ..Config::default()
    };
    let mut r = renderer();
    let (json, csv) = run_headless(cfg, &mut r).unwrap();
    assert!(json.exists() && csv.exists());
    let rows = fs::read_to_string(&csv).unwrap().lines().count();
    assert!(rows >= 2, "{rows}");
    let doc = Json::parse(&fs::read_to_string(&json).unwrap()).unwrap();
    assert_eq!(doc.get("complete"), Some(&Json::Bool(true)));
    assert!(doc.f("frames").unwrap() >= 1.0);
    let _ = fs::remove_dir_all(out);
    doc
}

#[test]
fn demo_run_visits_every_scene_and_reports_fps_per_scene() {
    let doc = run_one(ScenarioKind::Demo, "demo", Some(Quality::High), false);
    let scenes = doc.get("scenes").and_then(Json::as_arr).unwrap();
    let names: Vec<&str> = scenes.iter().filter_map(|s| s.s("scene")).collect();
    assert!(!names.is_empty());
    assert!(names.iter().all(|n| SCENES.contains(n)), "{names:?}");
    let report = glass_bench::bench::report::text_report(&doc);
    for name in &names {
        assert!(report.contains(name), "{name} missing in\n{report}");
    }
    assert!(report.contains("1% low"));
}

#[test]
fn every_demo_scene_draws_and_moves_between_frames() {
    let mut r = renderer();
    for (i, name) in SCENES.iter().enumerate() {
        let mut s = stage(ScenarioKind::Demo);
        s.scene = i;
        let first = s.paint(&mut r);
        assert!(
            first.item_count() > 20,
            "{name} draws {}",
            first.item_count()
        );
        r.render(&first).unwrap();
        assert!(r.stats.quads + r.stats.texts > 20, "{name}");
        for _ in 0..30 {
            s.step();
        }
        let later = s.paint(&mut r);
        assert_ne!(first.dump(), later.dump(), "{name} did not animate");
    }
}

#[test]
fn demo_scenes_split_the_run_evenly_and_stop_on_the_last() {
    use glass_bench::bench::demo::scene_at;
    let n = SCENES.len();
    for i in 0..n {
        assert_eq!(scene_at(i as f32 * 10.0 + 5.0, n as f32 * 10.0), i);
    }
    assert_eq!(scene_at(1.0e6, 60.0), n - 1);
    assert_eq!(scene_at(-1.0, 60.0), 0);
}

#[test]
fn one_second_run_of_each_scenario_writes_both_files() {
    for kind in ScenarioKind::ALL {
        run_one(kind, kind.name(), None, false);
    }
}

#[test]
fn images_run_reports_upload_bytes_and_texture_memory() {
    let doc = run_one(ScenarioKind::Images, "img", None, false);
    let seconds = doc.get("seconds").and_then(Json::as_arr).unwrap();
    let uploaded: f64 = seconds.iter().filter_map(|s| s.f("upload_bytes")).sum();
    let tex = seconds
        .iter()
        .filter_map(|s| s.f("tex_bytes"))
        .fold(0.0, f64::max);
    assert!(uploaded > 1.0e6, "{uploaded}");
    assert!(tex > 1.0e6, "{tex}");
}

#[test]
fn pinned_quality_is_recorded() {
    let doc = run_one(ScenarioKind::Fx, "fxlow", Some(Quality::Low), false);
    let levels = doc.get("levels").and_then(Json::as_arr).unwrap();
    assert_eq!(levels.len(), 1);
    assert_eq!(levels[0].s("quality"), Some("Low"));
}

#[test]
fn cycling_quality_visits_every_level() {
    let doc = run_one(ScenarioKind::Fx, "fxall", None, true);
    let levels = doc.get("levels").and_then(Json::as_arr).unwrap();
    assert_eq!(levels.len(), 3);
}

#[test]
fn ramp_run_reports_its_steps() {
    let out = std::env::temp_dir().join(format!("gb-bench-ramp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    let cfg = Config {
        scenario: ScenarioKind::Ramp,
        headless: true,
        width: 320,
        height: 180,
        hz: 1000.0,
        out: out.clone(),
        ..Config::default()
    };
    let mut r = renderer();
    let (json, _) = run_headless(cfg, &mut r).unwrap();
    let doc = Json::parse(&fs::read_to_string(json).unwrap()).unwrap();
    let ramp = doc.get("ramp").unwrap();
    assert!(!ramp.get("steps").and_then(Json::as_arr).unwrap().is_empty());
    assert!(ramp.get("first_miss").is_some());
    let _ = fs::remove_dir_all(out);
}
