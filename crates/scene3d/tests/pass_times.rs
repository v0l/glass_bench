#[path = "../examples/common/mod.rs"]
mod common;

use common::{Report, quality};
use glasswork_3d::gpu_timer::merge;
use glasswork_3d::{
    Effects, Environment, EnvironmentLight, Finish, Material, RenderMode, Renderer3d, Scene,
    ShaderStage, Stage, StageContext, Surface, Trace, Viewer,
};
use std::sync::{Arc, Mutex};

const SIZE: [u32; 2] = [64, 64];

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Skin;

impl Material for Skin {
    fn finish(&self) -> Finish {
        Finish::SKIN
    }
}

struct Gpu {
    device: wgpu::Device,
    renderer: Renderer3d,
}

fn gpu(wanted: wgpu::Features) -> Gpu {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: adapter.features() & wanted,
        ..Default::default()
    }))
    .unwrap();
    let renderer = Renderer3d::new(&adapter, &device, &queue);
    Gpu { device, renderer }
}

fn face() -> Viewer<Skin> {
    let half_axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let scene = Scene {
        surfaces: vec![Surface::ellipsoid(
            [0.0; 3],
            half_axes,
            [0.8, 0.5, 0.4],
            Skin,
        )],
        radius: 1.5,
        ..Default::default()
    };
    Viewer::new(Arc::new(scene), Default::default())
}

fn labels(gpu: &Gpu) -> Vec<&'static str> {
    merge(&gpu.renderer.pass_times())
        .iter()
        .map(|t| t.label)
        .collect()
}

#[test]
fn every_marked_pass_is_timed() {
    let mut gpu = gpu(wgpu::Features::TIMESTAMP_QUERY);
    gpu.renderer.set_pass_profiling(true);
    if !gpu.renderer.pass_profiling() {
        eprintln!("no timestamps on this adapter");
        return;
    }
    let seen = Arc::new(Mutex::new(Vec::new()));
    let marks = seen.clone();
    gpu.renderer.mark_passes(Some(Arc::new(move |_, label| {
        let mut marks = marks.lock().unwrap();
        if label != "start" && !marks.contains(&label) {
            marks.push(label);
        }
    })));
    let ultra = face().effects(Effects::ULTRA.focused(0.1, 1.0));
    let mut views = vec![
        ultra.clone(),
        face().effects(Effects::NONE),
        ultra.mode(RenderMode::Normals),
    ];
    views.extend(Effects::LEVELS.map(|(_, level)| face().effects(level)));
    let mut all = Vec::new();
    for viewer in &views {
        gpu.renderer.render_rgba(viewer, SIZE[0], SIZE[1]).unwrap();
        let timed = labels(&gpu);
        assert_eq!(timed, std::mem::take(&mut *seen.lock().unwrap()));
        all.extend(timed);
    }
    for label in [
        "shadow maps",
        "screen shadows and occlusion",
        "skin scatter",
        "reflections",
        "focus",
        "bloom",
        "average",
    ] {
        assert!(all.contains(&label), "no {label} in {all:?}");
    }
    assert!(gpu.renderer.pass_times().iter().any(|t| t.ms > 0.0));
}

#[test]
fn passes_outside_the_frame_encoder_are_timed() {
    let mut gpu = gpu(wgpu::Features::TIMESTAMP_QUERY);
    gpu.renderer.set_pass_profiling(true);
    if !gpu.renderer.pass_profiling() {
        eprintln!("no timestamps on this adapter");
        return;
    }
    let light = EnvironmentLight::new(Arc::new(Environment::studio()));
    let trace = Trace {
        samples: 2,
        bounces: 1,
        per_frame: 1,
    };
    let traced = gpu.renderer.traces();
    let viewer = face().environment(Some(light)).trace(Some(trace));
    gpu.renderer.render_rgba(&viewer, SIZE[0], SIZE[1]).unwrap();
    let first = labels(&gpu);
    assert!(first.contains(&"environment"), "{first:?}");
    assert_eq!(first.contains(&"trace"), traced, "{first:?}");
    gpu.renderer.render_rgba(&viewer, SIZE[0], SIZE[1]).unwrap();
    assert!(!labels(&gpu).contains(&"environment"));
}

struct Plain(ShaderStage);

impl Stage for Plain {
    fn label(&self) -> &'static str {
        "plain"
    }

    fn render(&mut self, context: &mut StageContext) {
        self.0.render(context);
    }
}

#[test]
fn a_custom_stage_is_timed_whole_under_its_own_label() {
    let mut gpu = gpu(wgpu::Features::TIMESTAMP_QUERY);
    let copy = "fn stage(uv: vec2<f32>, px: vec2<f32>) -> vec4<f32> { return colour_at(uv); }";
    let stage = Plain(ShaderStage::new(&gpu.device, "copy", copy, &[]));
    gpu.renderer.stages_mut().hdr.push(Box::new(stage));
    gpu.renderer.set_pass_profiling(true);
    gpu.renderer.render_rgba(&face(), SIZE[0], SIZE[1]).unwrap();
    let mut times = gpu.renderer.pass_times();
    times.retain(|t| t.label == "plain");
    assert_eq!(times.len(), gpu.renderer.pass_profiling() as usize);
    assert!(times.iter().all(|t| t.ms > 0.0), "{times:?}");
}

#[test]
fn passes_are_timed_only_when_asked() {
    let mut gpu = gpu(wgpu::Features::TIMESTAMP_QUERY);
    let mut rendered = |on: Option<bool>| {
        if let Some(on) = on {
            gpu.renderer.set_pass_profiling(on);
        }
        gpu.renderer.render_rgba(&face(), SIZE[0], SIZE[1]).unwrap();
        labels(&gpu).is_empty()
    };
    assert!(rendered(None));
    rendered(Some(true));
    assert!(rendered(Some(false)));
}

#[test]
fn a_device_without_timestamps_answers_empty() {
    let mut gpu = gpu(wgpu::Features::empty());
    gpu.renderer.set_pass_profiling(true);
    assert!(!gpu.renderer.pass_profiling());
    gpu.renderer.render_rgba(&face(), SIZE[0], SIZE[1]).unwrap();
    assert!(gpu.renderer.pass_times().is_empty());

    let mut report = Report::new("an adapter", "face", &mut gpu.renderer);
    report
        .time(&gpu.device, &mut gpu.renderer, SIZE, "high", 1, |_| face())
        .unwrap();
    let json = report.json();
    assert_eq!(json["timestamps"], false);
    assert_eq!(json["runs"], serde_json::json!([]));
    assert!(report.text().contains("cannot time"));
    assert_ne!(report.exit_code(), 0);
}

#[test]
fn a_report_gives_each_pass_in_text_and_json() {
    let mut gpu = gpu(wgpu::Features::TIMESTAMP_QUERY);
    let mut report = Report::new("an adapter", "face", &mut gpu.renderer);
    if !gpu.renderer.pass_profiling() {
        eprintln!("no timestamps on this adapter");
        return;
    }
    let viewer = |_| face().effects(quality("high").unwrap());
    report
        .time(&gpu.device, &mut gpu.renderer, SIZE, "high", 2, viewer)
        .unwrap();
    let (text, json) = (report.shown(false), report.shown(true));
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report.exit_code(), 0);
    assert_eq!(json["timestamps"], true);
    assert_eq!(json["runs"][0]["quality"], "high");
    assert_eq!(json["runs"][0]["frames"], 2);
    let passes = json["runs"][0]["passes"].as_array().unwrap();
    assert!(passes.iter().any(|p| p["label"] == "shadow maps"));
    for pass in passes {
        assert!(pass["ms"].as_f64().unwrap() >= 0.0);
        assert!(text.contains(pass["label"].as_str().unwrap()));
    }
}

#[test]
fn pass_times_add_up_to_no_more_than_the_frame_took() {
    let mut gpu = gpu(wgpu::Features::TIMESTAMP_QUERY);
    let mut report = Report::new("an adapter", "face", &mut gpu.renderer);
    if !gpu.renderer.pass_profiling() {
        eprintln!("no timestamps on this adapter");
        return;
    }
    let viewer = |_| face().effects(Effects::HIGH);
    let size = [1280, 720];
    report
        .time(&gpu.device, &mut gpu.renderer, size, "high", 3, viewer)
        .unwrap();
    let run = &report.json()["runs"][0];
    let [gpu, wall] = ["gpu_ms", "wall_ms"].map(|key| run[key].as_f64().unwrap());
    assert!(gpu > 0.0 && gpu <= wall, "gpu {gpu} ms in {wall} ms");
}

#[test]
fn no_pass_leaves_out_its_timestamps() {
    let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut passes = 0;
    for file in std::fs::read_dir(sources).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        passes += source.matches("PassDescriptor {").count();
        assert!(!source.contains("timestamp_writes: None"), "{path:?}");
    }
    assert!(passes > 0);
}
