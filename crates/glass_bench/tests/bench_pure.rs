use std::fs;
use std::path::{Path, PathBuf};

use glass_bench::bench::cli::{Action, parse};
use glass_bench::bench::json::Json;
use glass_bench::bench::ramp::{Load, Ramp};
use glass_bench::bench::record::{FrameRecord, Recorder};
use glass_bench::bench::report::{compare, html, text_report};
use glass_bench::bench::stats::{Dist, percentile};
use glass_bench::bench::sys::SysReader;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gb-bench-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn frame(index: u64, t: f32, ms: f32) -> FrameRecord {
    FrameRecord {
        index,
        t,
        build_ms: ms * 0.2,
        encode_ms: ms * 0.3,
        present_ms: ms * 0.5,
        total_ms: ms,
        quads: 100,
        glyphs: 40,
        draws: 7,
        blur_passes: 3,
        quality: "High",
        phase: "main",
        scene: "",
        step: 0,
        upload_bytes: 1000,
        tex_bytes: 4000,
        tex_count: 4,
    }
}

#[test]
fn percentiles_on_hand_made_lists() {
    let ten: Vec<f32> = (1..=10).map(|v| v as f32).collect();
    assert_eq!(percentile(&ten, 0.5), 5.0);
    assert_eq!(percentile(&ten, 0.95), 10.0);
    assert_eq!(percentile(&ten, 0.99), 10.0);
    let hundred: Vec<f32> = (1..=100).map(|v| v as f32).collect();
    assert_eq!(percentile(&hundred, 0.5), 50.0);
    assert_eq!(percentile(&hundred, 0.95), 95.0);
    assert_eq!(percentile(&hundred, 0.99), 99.0);
    assert_eq!(percentile(&[], 0.5), 0.0);
    assert_eq!(percentile(&[7.0], 0.99), 7.0);
}

#[test]
fn dist_counts_the_share_over_the_interval() {
    let mut v = vec![10.0; 90];
    v.extend(vec![30.0; 10]);
    let d = Dist::of(&v, 16.7);
    assert_eq!(d.n, 100);
    assert_eq!(d.p50, 10.0);
    assert_eq!(d.p95, 30.0);
    assert_eq!(d.max, 30.0);
    assert!((d.over - 0.10).abs() < 1e-6);
    assert!((d.mean - 12.0).abs() < 1e-4);
    let empty = Dist::of(&[], 16.7);
    assert_eq!(empty.n, 0);
    assert_eq!(empty.over, 0.0);
}

#[test]
fn dist_round_trips_through_json() {
    let d = Dist::of(&[1.0, 2.0, 3.0, 40.0], 16.7);
    let back = Dist::from_json(&Json::parse(&d.to_json().to_string()).unwrap()).unwrap();
    assert_eq!(d, back);
}

#[test]
fn json_round_trip_keeps_nulls_and_strings() {
    let doc = Json::obj(vec![
        ("a", Json::Num(1.5)),
        ("b", Json::Null),
        ("c", Json::Str("q\"uote\n".into())),
        ("d", Json::Arr(vec![Json::Bool(true), Json::Num(-2.0)])),
    ]);
    let text = doc.to_string();
    let back = Json::parse(&text).unwrap();
    assert_eq!(doc, back);
    assert!(Json::parse("{\"a\":").is_err());
}

fn cost(load: &Load) -> f32 {
    load.quads as f32 * 0.002
        + load.glyphs as f32 * 0.004
        + load.panels as f32 * 0.05
        + load.textures as f32 * 0.01
}

fn run_ramp(interval: f32, miss_at: Option<f32>) -> Ramp {
    let mut ramp = Ramp::new(interval, 16);
    while !ramp.is_finished() {
        let c = cost(&ramp.load());
        for _ in 0..30 {
            ramp.push(c);
        }
        ramp.end_step();
        if let Some(limit) = miss_at
            && c > limit
        {
            break;
        }
    }
    ramp
}

#[test]
fn ramp_names_the_step_before_the_first_miss() {
    let interval = 16.67;
    let ramp = run_ramp(interval, None);
    let first_miss = ramp.first_miss().expect("a miss on the cost model");
    let sustained = ramp.sustained().expect("a held step");
    assert_eq!(sustained.index + 1, first_miss.index);
    assert!(sustained.p95 <= interval);
    assert!(first_miss.p95 > interval);
    assert!(sustained.met && !first_miss.met);
    assert!(ramp.is_finished());
    assert_eq!(ramp.results().len(), first_miss.index);
}

#[test]
fn ramp_without_a_miss_ends_on_the_last_step() {
    let mut ramp = Ramp::new(10_000.0, 5);
    while !ramp.is_finished() {
        for _ in 0..12 {
            ramp.push(1.0);
        }
        ramp.end_step();
    }
    assert_eq!(ramp.results().len(), 5);
    assert!(ramp.first_miss().is_none());
    assert_eq!(ramp.sustained().unwrap().index, 5);
}

#[test]
fn ramp_that_misses_on_step_one_has_no_sustained_step() {
    let mut ramp = Ramp::new(1.0, 5);
    for _ in 0..12 {
        ramp.push(50.0);
    }
    ramp.end_step();
    assert!(ramp.is_finished());
    assert!(ramp.sustained().is_none());
    assert_eq!(ramp.first_miss().unwrap().index, 1);
}

#[test]
fn load_steps_grow_in_every_variable() {
    let a = Load::step(1);
    let b = Load::step(2);
    assert!(b.quads > a.quads && b.glyphs > a.glyphs && b.panels >= a.panels);
    assert!(b.textures > a.textures);
}

fn desktop(root: &Path, busy: [u64; 2]) {
    put(
        root,
        "proc/stat",
        &format!(
            "cpu  1 1 1 1 0 0 0 0 0 0\ncpu0 {} 0 {} {} 0 0 0 0 0 0\ncpu1 {} 0 {} {} 0 0 0 0 0 0\nintr 5\n",
            busy[0],
            busy[0] / 2,
            busy[0] * 2,
            busy[1],
            busy[1] / 2,
            busy[1] * 3
        ),
    );
    put(root, "sys/class/thermal/thermal_zone0/temp", "45000\n");
    put(root, "sys/class/thermal/thermal_zone1/temp", "61500\n");
    put(
        root,
        "sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq",
        "3600000\n",
    );
    put(
        root,
        "sys/devices/system/cpu/cpu1/cpufreq/scaling_cur_freq",
        "4200000\n",
    );
    put(root, "sys/class/drm/card0/device/gpu_busy_percent", "37\n");
}

#[test]
fn desktop_counters_are_read() {
    let root = temp("desktop");
    desktop(&root, [100, 100]);
    let mut r = SysReader::new(&root);
    let first = r.read();
    assert!(first.cpu_pct.is_none());
    desktop(&root, [200, 400]);
    let s = r.read();
    let cpu = s.cpu_pct.clone().expect("per core");
    assert_eq!(cpu.len(), 2);
    assert!(cpu[0] > cpu[1] && cpu[1] > 0.0 && cpu[0] < 100.0);
    assert_eq!(s.temp_c, Some(61.5));
    assert_eq!(s.clock_mhz, Some(vec![3600.0, 4200.0]));
    assert_eq!(s.gpu_busy, Some(37.0));
    assert!(s.not_read().is_empty());
}

#[test]
fn pi_shaped_tree_marks_missing_fields_not_read() {
    let root = temp("pi");
    put(
        &root,
        "proc/stat",
        "cpu 1 0 1 1 0 0 0 0\ncpu0 1 0 1 1 0 0 0 0\n",
    );
    put(&root, "sys/class/thermal/thermal_zone0/temp", "52100\n");
    put(
        &root,
        "sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq",
        "1800000\n",
    );
    let mut r = SysReader::new(&root);
    r.read();
    put(
        &root,
        "proc/stat",
        "cpu 9 0 9 5 0 0 0 0\ncpu0 9 0 9 5 0 0 0 0\n",
    );
    let s = r.read();
    assert_eq!(s.temp_c, Some(52.1));
    assert_eq!(s.gpu_busy, None);
    assert!(s.not_read().contains(&"gpu_busy"));
    let json = s.to_json().to_string();
    assert!(json.contains("\"gpu_busy\":null"));
}

#[test]
fn empty_tree_reads_nothing_and_never_zero() {
    let root = temp("empty");
    let mut r = SysReader::new(&root);
    let s = r.read();
    assert!(s.cpu_pct.is_none() && s.temp_c.is_none());
    assert!(s.clock_mhz.is_none() && s.gpu_busy.is_none());
    assert_eq!(s.not_read().len(), 4);
}

fn meta() -> Json {
    Json::obj(vec![
        ("scenario", Json::Str("widgets".into())),
        ("adapter", Json::Str("fake".into())),
        ("width", Json::Num(1920.0)),
        ("height", Json::Num(1080.0)),
        ("hz", Json::Num(60.0)),
        ("interval_ms", Json::Num(16.67)),
        ("quality", Json::Str("auto".into())),
    ])
}

#[test]
fn killed_run_reads_back_from_the_checkpoint() {
    let dir = temp("kill");
    let mut rec = Recorder::new(&dir, "bench-test", meta(), 16.67, SysReader::new(&dir));
    rec.set_checkpoint_every(2.0);
    for i in 0..600u64 {
        let t = i as f32 / 60.0;
        rec.push(frame(i, t, 10.0 + (i % 7) as f32)).unwrap();
    }
    let json = dir.join("bench-test.json");
    let csv = dir.join("bench-test.csv");
    assert!(json.exists() && csv.exists());
    drop(rec);
    let doc = Json::parse(&fs::read_to_string(&json).unwrap()).unwrap();
    assert_eq!(doc.get("complete"), Some(&Json::Bool(false)));
    let seconds = doc.get("seconds").and_then(Json::as_arr).unwrap();
    assert!(seconds.len() >= 6);
    let frames = doc
        .get("overall")
        .and_then(|o| o.get("n"))
        .and_then(Json::as_f64)
        .unwrap();
    assert!(frames >= 100.0);
    let lines = fs::read_to_string(&csv).unwrap().lines().count();
    assert!(lines > 100);
}

#[test]
fn finished_run_is_complete_and_the_csv_has_a_header_and_every_frame() {
    let dir = temp("done");
    let mut rec = Recorder::new(&dir, "bench-done", meta(), 16.67, SysReader::new(&dir));
    for i in 0..120u64 {
        rec.push(frame(i, i as f32 / 60.0, 12.0)).unwrap();
    }
    let (json, csv) = rec.finish(vec![]).unwrap();
    let doc = Json::parse(&fs::read_to_string(json).unwrap()).unwrap();
    assert_eq!(doc.get("complete"), Some(&Json::Bool(true)));
    let text = fs::read_to_string(csv).unwrap();
    let mut lines = text.lines();
    let header = lines.next().unwrap();
    assert!(header.starts_with("index,t,build_ms,encode_ms,present_ms,total_ms"));
    assert_eq!(lines.count(), 120);
    let sys = doc.get("system").unwrap();
    assert!(sys.get("not_read").and_then(Json::as_arr).unwrap().len() >= 4);
}

fn sample_doc(dir: &Path, name: &str, ms: f32) -> Json {
    let mut rec = Recorder::new(dir, name, meta(), 16.67, SysReader::new(dir));
    for i in 0..300u64 {
        let mut f = frame(i, i as f32 / 60.0, ms + (i % 5) as f32);
        f.quality = ["High", "Medium", "Low"][(i / 100) as usize];
        rec.push(f).unwrap();
    }
    let mut ramp = Ramp::new(16.67, 16);
    while !ramp.is_finished() {
        let c = cost(&ramp.load());
        for _ in 0..30 {
            ramp.push(c);
        }
        ramp.end_step();
    }
    let (json, _) = rec.finish(vec![("ramp", ramp.to_json(2.0))]).unwrap();
    Json::parse(&fs::read_to_string(json).unwrap()).unwrap()
}

#[test]
fn html_report_has_its_markers_and_no_script_or_network() {
    let dir = temp("html");
    let doc = sample_doc(&dir, "bench-a", 10.0);
    let page = html(&doc);
    for marker in [
        "<!doctype html>",
        "id=\"frame-strip\"",
        "id=\"load-ramp\"",
        "id=\"levels\"",
        "<svg",
        "viewBox",
        "name=\"viewport\"",
        "sustained load",
        "first miss",
    ] {
        assert!(page.contains(marker), "missing {marker}");
    }
    for banned in ["<script", "http://", "https://", "src=", "@import"] {
        assert!(!page.contains(banned), "found {banned}");
    }
}

#[test]
fn text_report_and_compare_name_the_runs_and_the_spread() {
    let dir = temp("cmp");
    let a = sample_doc(&dir, "bench-a", 10.0);
    let b = sample_doc(&dir, "bench-b", 14.0);
    let one = text_report(&a);
    assert!(one.contains("p95") && one.contains("sustained load"));
    let both = compare(&a, &b);
    assert!(both.contains("spread"));
    assert!(both.contains("A") && both.contains("B"));
    assert!(both.contains('%'));
}

#[test]
fn cli_parses_run_report_and_html() {
    let a = |s: &[&str]| s.iter().map(|v| v.to_string()).collect::<Vec<_>>();
    match parse(&a(&[
        "--scenario",
        "ramp",
        "--headless",
        "--size",
        "3840x1080",
        "--hz",
        "30",
        "--quality",
        "low",
        "--out",
        "x",
        "--soak",
        "2",
    ]))
    .unwrap()
    {
        Action::Run(c) => {
            assert_eq!((c.width, c.height), (3840, 1080));
            assert_eq!(c.hz, 30.0);
            assert_eq!(c.soak_minutes, 2.0);
            assert!(c.headless);
        }
        _ => panic!("run"),
    }
    assert!(matches!(
        parse(&a(&["report", "a.json", "b.json"])).unwrap(),
        Action::Report(v) if v.len() == 2
    ));
    assert!(matches!(
        parse(&a(&["html", "a.json"])).unwrap(),
        Action::Html(_, None)
    ));
    assert!(parse(&a(&["--scenario", "nope"])).is_err());
    assert!(parse(&a(&["report"])).is_err());
}
