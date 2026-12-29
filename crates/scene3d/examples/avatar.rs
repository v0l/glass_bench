use glasswork_3d::{
    Camera, Effects, Environment, EnvironmentLight, FORMAT, Light, Lighting, LoadOptions, Mixer,
    Model, ModelMaterial, Playback, Pose, Renderer3d, SpringSim, Style, Tone, Viewer, view,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

const TIMED_FRAMES: usize = 120;
const SETTLE_SECONDS: f32 = 2.0;
const TURN_SECONDS: f32 = 0.2;
const STILLS: [[u32; 2]; 4] = [[1280, 720], [1920, 1080], [390, 844], [412, 900]];
const USAGE: &str = "avatar MODEL [--out DIR] [--expression NAME=WEIGHT]... [--clip NAME] [--at SECONDS] [--span METRES] [--view full|studio|close] [--quality low|medium|high] [--without EFFECT]... [--plain] [--stills-only] [--aperture METRES] [--yaw RADIANS] [--relight] [--cpu] [--turn DEGREES [--after SECONDS] [--reduced]]

Loads a glTF, GLB or VRM model without a window, prints what was read, writes stills to DIR
and times frames with and without the rig, then each quality and each effect.
--plain draws with the old key light and default effects. The camera and lights go to DIR/view.json.";

#[derive(Default)]
struct Args {
    model: PathBuf,
    out: Option<PathBuf>,
    expressions: Vec<(String, f32)>,
    clip: Option<String>,
    at: f32,
    span: Option<f32>,
    relight: bool,
    cpu: bool,
    framing: Option<String>,
    quality: Option<String>,
    without: Vec<String>,
    plain: bool,
    stills_only: bool,
    aperture: f32,
    yaw: Option<f32>,
    turn: Option<f32>,
    after: f32,
    reduced: bool,
}

fn parsed() -> Result<Option<Args>, String> {
    let mut args = Args::default();
    let mut given = std::env::args().skip(1);
    while let Some(word) = given.next() {
        let mut value = || given.next().ok_or(format!("{word} needs a value"));
        let number = |text: &str| text.parse::<f32>().map_err(|e| format!("{text}: {e}"));
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--out" => args.out = Some(value()?.into()),
            "--clip" => args.clip = Some(value()?),
            "--at" => args.at = number(&value()?)?,
            "--span" => args.span = Some(number(&value()?)?),
            "--relight" => args.relight = true,
            "--cpu" => args.cpu = true,
            "--view" => args.framing = Some(value()?),
            "--quality" => args.quality = Some(value()?),
            "--without" => args.without.push(value()?),
            "--stills-only" => args.stills_only = true,
            "--plain" => args.plain = true,
            "--aperture" => args.aperture = number(&value()?)?,
            "--yaw" => args.yaw = Some(number(&value()?)?),
            "--turn" => args.turn = Some(number(&value()?)?.to_radians()),
            "--after" => args.after = number(&value()?)?,
            "--reduced" => args.reduced = true,
            "--expression" => {
                let text = value()?;
                let (name, weight) = text.split_once('=').ok_or("expected NAME=WEIGHT")?;
                args.expressions.push((name.into(), number(weight)?));
            }
            other if other.starts_with('-') => return Err(format!("unknown argument {other}")),
            other => args.model = other.into(),
        }
    }
    if args.model.as_os_str().is_empty() {
        return Err("no model given".into());
    }
    Ok(Some(args))
}

fn posed(model: &Model, args: &Args) -> Result<Pose, String> {
    let mut pose = model.rig.rest();
    if let Some(name) = &args.clip {
        let clip = model.clip(name).ok_or(format!("no clip {name:?}"))?;
        let mut mixer = Mixer::default();
        mixer.play(clip.clone(), Playback::default());
        mixer.advance(args.at);
        mixer.apply(&mut pose);
    } else {
        for (bone, name, angle) in [
            ("leftUpperArm", "LeftArm", 1.2),
            ("rightUpperArm", "RightArm", -1.2),
        ] {
            let node = model.bones.get(bone).copied();
            if let Some(node) = node.or_else(|| model.rig.node(name)) {
                pose.turn(&model.rig, node, [0.0, 1.0, 0.0], angle);
            }
        }
    }
    for (name, weight) in &args.expressions {
        match model.expression(name) {
            Some(expression) => expression.apply(&mut pose, *weight),
            None if pose.set_morph(&model.rig, name, *weight) => {}
            None => return Err(format!("no expression or morph {name:?}")),
        }
    }
    Ok(pose)
}

fn swung(model: &Model, pose: Pose, args: &Args) -> Result<Pose, String> {
    let Some(angle) = args.turn else {
        return Ok(pose);
    };
    let head = *model
        .bones
        .get("head")
        .ok_or("the model has no head bone")?;
    let rate = 60.0;
    let dt = 1.0 / rate;
    let mut sim = SpringSim::new(&model.rig);
    for _ in 0..(SETTLE_SECONDS * rate) as u32 {
        sim.step(&mut pose.clone(), dt, args.reduced);
    }
    let turning = (TURN_SECONDS * rate) as u32;
    let frames = turning + (args.after.max(0.0) * rate) as u32;
    let mut spent = Vec::new();
    let (mut rigid, mut sprung) = (pose.clone(), pose.clone());
    for frame in 1..=frames {
        rigid = pose.clone();
        let share = (frame as f32 / turning as f32).min(1.0);
        rigid.turn(&model.rig, head, [0.0, 0.0, 1.0], angle * share);
        sprung = rigid.clone();
        let began = Instant::now();
        sim.step(&mut sprung, dt, args.reduced);
        spent.push(began.elapsed().as_secs_f64() * 1.0e3);
    }
    let (a, b) = (model.rig.solve(&rigid), model.rig.solve(&sprung));
    let lag = model
        .rig
        .springs()
        .chains
        .iter()
        .flat_map(|chain| &chain.links)
        .filter_map(|link| {
            let tip = |m: [f32; 16]| {
                let [x, y, z] = link.tail;
                [0, 1, 2].map(|r| m[r] * x + m[4 + r] * y + m[8 + r] * z + m[12 + r])
            };
            let (a, b) = (tip(a.node(link.node)?), tip(b.node(link.node)?));
            Some((0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt())
        })
        .fold(0.0, f32::max);
    println!(
        "head turned {:.0} degrees: spring tips up to {:.3} m from rigid, {:.3} ms a step",
        angle.to_degrees(),
        lag,
        median(spent)
    );
    Ok(sprung)
}

fn describe(model: &Model) {
    let rig = &model.rig;
    println!(
        "read: {} surfaces, {} triangles, {} joints, {} morphs, {} images",
        rig.surfaces(),
        rig.triangles(),
        rig.joints(),
        rig.morphs().len(),
        model.images.len()
    );
    println!("bounds: {:?}", model.bounds());
    for (name, surface) in model.materials.iter().zip(&model.surfaces) {
        println!(
            "material {name:?}: {:?}, {:?}, normal map {}",
            surface.material.finish,
            surface.material.pbr.alpha,
            surface.normal_map.is_some()
        );
    }
    println!("bones: {}", model.bones.len());
    let springs = rig.springs();
    println!(
        "springs: {} chains, {} joints, {} colliders",
        springs.chains.len(),
        springs.chains.iter().map(|c| c.links.len()).sum::<usize>(),
        springs.colliders.len()
    );
    let names: Vec<_> = model.expressions.iter().map(|e| &e.name).collect();
    println!("expressions: {names:?}");
    for clip in &model.clips {
        println!(
            "clip {:?}: {:.2} s, {} channels",
            clip.name,
            clip.duration(),
            clip.channels()
        );
    }
    for note in &model.notes {
        println!("note: {note}");
    }
}

type Switch = (&'static str, fn(&mut Effects));

const SWITCHES: [Switch; 11] = [
    ("supersample", |e| e.supersample = 1),
    ("fill_shadows", |e| e.fill_shadows = false),
    ("shadows", |e| e.shadows = false),
    ("soft_shadows", |e| e.soft_shadows = false),
    ("contact_shadows", |e| e.contact_shadows = 0.0),
    ("occlusion", |e| e.occlusion = false),
    ("scatter", |e| e.scatter = 0),
    ("detail", |e| e.detail = false),
    ("reflections", |e| e.reflections = false),
    ("bloom", |e| e.bloom = 0.0),
    ("focus", |e| e.aperture = 0.0),
];

fn chosen(args: &Args, focus: f32) -> Result<Effects, String> {
    let name = args.quality.as_deref().unwrap_or("high");
    let mut effects = if args.plain {
        Effects {
            scatter: 0,
            detail: false,
            ..Effects::default()
        }
    } else {
        let level = Effects::LEVELS.iter().find(|(level, _)| *level == name);
        level.ok_or(format!("no quality {name:?}"))?.1
    };
    if args.aperture > 0.0 {
        effects = effects.focused(args.aperture, focus);
    }
    for name in &args.without {
        match SWITCHES.iter().find(|(effect, _)| effect == name) {
            Some((_, off)) => off(&mut effects),
            None if name == "tone" => effects.tone = Tone::Neutral,
            None => return Err(format!("no effect {name:?}")),
        }
    }
    Ok(effects)
}

fn eye_height(model: &Model) -> Option<[f32; 3]> {
    let named = |wanted: &[&str]| {
        model
            .materials
            .iter()
            .zip(&model.surfaces)
            .filter(move |(name, _)| {
                let name = name.to_lowercase();
                wanted.iter().any(|w| name.contains(w)) && !name.contains("brow")
            })
            .flat_map(|(_, s)| &s.positions)
            .fold(None, |held: Option<([f32; 3], [f32; 3])>, p| {
                let (low, high) = held.unwrap_or((*p, *p));
                Some((
                    [0, 1, 2].map(|k| low[k].min(p[k])),
                    [0, 1, 2].map(|k| high[k].max(p[k])),
                ))
            })
            .map(|(low, high)| [0, 1, 2].map(|k| (low[k] + high[k]) * 0.5))
    };
    named(&["eye", "lash"])
}

struct Clock {
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    period: f64,
}

impl Clock {
    fn features() -> wgpu::Features {
        wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
    }

    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Clock> {
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("clock"),
                size: 2 * wgpu::QUERY_SIZE as u64,
                usage,
                mapped_at_creation: false,
            })
        };
        device
            .features()
            .contains(Clock::features())
            .then(|| Clock {
                queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("clock"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 2,
                }),
                resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
                read: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
                period: queue.get_timestamp_period() as f64,
            })
    }

    fn mark(&self, device: &wgpu::Device, queue: &wgpu::Queue, index: u32) {
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.write_timestamp(&self.queries, index);
        if index == 1 {
            encoder.resolve_query_set(&self.queries, 0..2, &self.resolved, 0);
            encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.read, 0, self.read.size());
        }
        queue.submit([encoder.finish()]);
    }

    fn milliseconds(&self, device: &wgpu::Device) -> Result<f64, Box<dyn std::error::Error>> {
        self.read.slice(..).map_async(wgpu::MapMode::Read, |_| ());
        device.poll(wgpu::PollType::wait_indefinitely())?;
        let ticks: Vec<u64> = {
            let view = self.read.slice(..).get_mapped_range()?;
            view.as_chunks::<8>()
                .0
                .iter()
                .map(|b| u64::from_le_bytes(*b))
                .collect()
        };
        self.read.unmap();
        Ok(ticks[1].saturating_sub(ticks[0]) as f64 * self.period / 1.0e6)
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let args = match parsed() {
        Ok(Some(args)) => args,
        Ok(None) => {
            println!("{USAGE}");
            return Ok(());
        }
        Err(error) => {
            eprintln!("{error}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    let began = Instant::now();
    let options = LoadOptions {
        relight_unlit: args.relight,
    };
    let model = Model::open(&args.model, options)?;
    println!("loaded in {:?}", began.elapsed());
    describe(&model);
    let pose = swung(&model, posed(&model, &args)?, &args)?;

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: adapter.features() & Clock::features(),
        ..Default::default()
    }))?;
    let mut renderer = Renderer3d::new(&adapter, &device, &queue);
    renderer.allow_compute_deform(!args.cpu);
    println!("adapter: {}", adapter.get_info().name);

    let scene = Arc::new(model.scene());
    let (low, high) = model.bounds();
    let head = || {
        let node = model.bones.get("head").copied();
        let node = node.or_else(|| ["Head", "head"].iter().find_map(|n| model.rig.node(n)))?;
        let m = model.rig.solve(&pose).node(node)?;
        Some([m[12], m[13], m[14]])
    };
    let eyes = || eye_height(&model).or_else(head).unwrap_or(scene.centre);
    let (focus, span) = match args.framing.as_deref() {
        Some("close") => (eyes(), 0.3),
        Some("studio") => {
            let [x, y, z] = eyes();
            ([x, y, z - 0.16], 0.72)
        }
        None if args.span.is_some() => (head().unwrap_or(scene.centre), 0.42),
        None | Some("full") => (scene.centre, (high[2] - low[2]) * 1.15),
        Some(other) => return Err(format!("no view {other:?}").into()),
    };
    let camera = Camera {
        yaw: args.yaw.unwrap_or(0.25),
        pitch: 0.05,
        ortho: args.framing.is_none(),
        ..Camera::default()
    }
    .framed(&scene, focus, args.span.unwrap_or(span));
    let lighting = if args.plain {
        Lighting {
            key: Light {
                azimuth: -2.2,
                elevation: 0.7,
                intensity: 1.0,
                ..Light::KEY
            },
            follow: false,
            ..Lighting::STUDIO
        }
    } else {
        Lighting::PORTRAIT
    };
    let environment = (!args.plain).then(|| EnvironmentLight {
        strength: 0.45,
        backdrop: args.aperture > 0.0,
        ..EnvironmentLight::new(Arc::new(Environment::portrait()))
    });
    let seen = view(&*scene, &camera, glasswork_core::input::Point { x: 1920.0, y: 1080.0 });
    let effects = chosen(&args, seen.dist)?;
    println!("effects: {effects:?}");
    if let Some(out) = &args.out {
        std::fs::create_dir_all(out)?;
        let light = |l: &Light| {
            serde_json::json!({"toward": lighting.direction(l, &seen), "radiance": l.radiance(), "spread": l.spread})
        };
        let sky = environment.as_ref().map(|e| {
            serde_json::json!({"width": e.map.width(), "strength": e.strength, "rgb": e.map.rgb()})
        });
        let written = serde_json::json!({
            "eye": seen.eye, "target": seen.target, "ortho": camera.ortho, "dist": seen.dist,
            "focal_1080": seen.focal, "aperture": effects.aperture,
            "key": light(&lighting.key), "fill": light(&lighting.fill),
            "ambient": lighting.sky(), "sky": sky, "exposure": lighting.exposure,
        });
        std::fs::write(out.join("view.json"), written.to_string())?;
    }
    let still: Viewer<ModelMaterial> = Viewer::new(scene, camera)
        .style(Style {
            lighting,
            ..Style::default()
        })
        .environment(environment)
        .effects(effects);
    let live = still.clone().rigs([model.rig.solve(&pose)]);
    if let Some(out) = &args.out {
        std::fs::create_dir_all(out)?;
        let name = args.model.file_stem().unwrap_or_default().to_string_lossy();
        for [width, height] in STILLS {
            let image = renderer.render_rgba(&live, width, height)?;
            let path = out.join(format!("{name}-{width}x{height}.png"));
            glasswork_render::image_out::write_png(&path, width, height, &image)?;
            println!("wrote {}", path.display());
        }
    }

    if args.stills_only {
        return Ok(());
    }
    let clock = Clock::new(&device, &queue);
    for size @ [width, height] in [[1280, 720], [1920, 1080]] {
        let target = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("timed"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let mut runs = vec![
            ("no effects".to_string(), Effects::NONE, false),
            ("no effects".to_string(), Effects::NONE, true),
            ("chosen effects".to_string(), effects, false),
            ("chosen effects".to_string(), effects, true),
        ];
        for (name, level) in Effects::LEVELS {
            runs.push((format!("quality {name}"), level, true));
        }
        for (name, off) in SWITCHES {
            let mut without = effects;
            off(&mut without);
            if without != effects {
                runs.push((format!("without {name}"), without, true));
            }
        }
        let mut whole = 0.0;
        for (effect, effects, rigged) in runs {
            {
                let (mut gpu, mut cpu) = (Vec::new(), Vec::new());
                for frame in 0..TIMED_FRAMES {
                    let began = Instant::now();
                    let viewer = if rigged {
                        let mut moved = pose.clone();
                        if let Some(first) = moved.morphs.first_mut() {
                            *first = frame as f32 / TIMED_FRAMES as f32;
                        }
                        still.clone().rigs([model.rig.solve(&moved)])
                    } else {
                        still.clone()
                    }
                    .effects(effects);
                    if let Some(clock) = &clock {
                        clock.mark(&device, &queue, 0);
                    }
                    renderer.render(&viewer, &target, size)?;
                    if let Some(clock) = &clock {
                        clock.mark(&device, &queue, 1);
                    }
                    cpu.push(began.elapsed().as_secs_f64() * 1.0e3);
                    match &clock {
                        Some(clock) => gpu.push(clock.milliseconds(&device)?),
                        None => {
                            device.poll(wgpu::PollType::wait_indefinitely())?;
                            gpu.push(began.elapsed().as_secs_f64() * 1.0e3);
                        }
                    }
                }
                let spent = median(gpu);
                if effect == "chosen effects" {
                    whole = spent;
                }
                let cost = if effect.starts_with("without") {
                    format!(", so it costs {:.3} ms", whole - spent)
                } else {
                    String::new()
                };
                println!(
                    "{width}x{height} {effect}, {}: gpu {spent:.3} ms, cpu {:.3} ms ({}){cost}",
                    if rigged { "rigged" } else { "still" },
                    median(cpu),
                    if clock.is_some() {
                        "timestamps"
                    } else {
                        "gpu is frame wall time"
                    }
                );
            }
        }
    }
    println!("deform route: {:?}", renderer.deform_route(live.scene()));
    Ok(())
}
