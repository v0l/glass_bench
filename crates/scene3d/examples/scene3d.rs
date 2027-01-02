mod common;

use common::{Report, median, quality, timed_target};
use glasswork_3d::{
    Camera, Effects, Environment, EnvironmentLight, Finish as Coat, Light, Lighting, Material, Pbr,
    PointLight, Renderer3d, Scene, Style, Surface, Trace, Viewer,
};
use std::sync::Arc;
use std::time::Instant;

const BARS: usize = 24;
const ROWS: usize = 8;
const TIMED_FRAMES: usize = 60;
const USAGE: &str = "scene3d [DIR] [--scene landscape|skin] [--passes FRAMES [--quality none|low|medium|high|ultra]... [--size WxH]... [--traced] [--json]] [--lights N [--spots]]

Draws a small scene without a window, writes stills to DIR (default out) and times each effect.
--passes writes nothing and times each GPU pass over FRAMES frames, for every quality at 1280x720
and 1920x1080 or only for those given, as text or JSON. --traced path traces instead.
--lights adds N point lights, or spot lights with --spots, round the scene.
It exits with 3 when the adapter cannot time.";

struct Args {
    out: std::path::PathBuf,
    scene: String,
    passes: Option<usize>,
    qualities: Vec<(String, Effects)>,
    sizes: Vec<[u32; 2]>,
    traced: bool,
    json: bool,
    lights: usize,
    spots: bool,
}

fn dimensions(text: &str) -> Option<[u32; 2]> {
    let (width, height) = text.split_once('x')?;
    let size = [width.parse().ok()?, height.parse().ok()?];
    (!size.contains(&0)).then_some(size)
}

fn parsed() -> Result<Option<Args>, String> {
    let mut args = Args {
        out: "out".into(),
        scene: "landscape".into(),
        passes: None,
        qualities: Vec::new(),
        sizes: Vec::new(),
        traced: false,
        json: false,
        lights: 0,
        spots: false,
    };
    let mut given = std::env::args().skip(1);
    let mut timing = None;
    while let Some(word) = given.next() {
        if matches!(
            word.as_str(),
            "--quality" | "--size" | "--traced" | "--json"
        ) {
            timing = Some(word.clone());
        }
        let mut value = || given.next().ok_or(format!("{word} needs a value"));
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--scene" => args.scene = value()?,
            "--passes" => {
                let frames = value()?.parse().ok().filter(|frames| *frames > 0);
                args.passes = Some(frames.ok_or("--passes needs a frame count")?);
            }
            "--quality" => {
                let name = value()?;
                let effects = quality(&name)?;
                args.qualities.push((name, effects));
            }
            "--size" => {
                let text = value()?;
                let size = dimensions(&text).ok_or(format!("{text}: not a size"))?;
                args.sizes.push(size);
            }
            "--traced" => args.traced = true,
            "--json" => args.json = true,
            "--lights" => {
                args.lights = value()?.parse().map_err(|_| "--lights needs a count")?;
            }
            "--spots" => args.spots = true,
            other if other.starts_with('-') => return Err(format!("unknown argument {other}")),
            other => args.out = other.into(),
        }
    }
    if let Some(word) = timing.filter(|_| args.passes.is_none()) {
        return Err(format!("{word} needs --passes"));
    }
    if args.qualities.is_empty() {
        args.qualities = Effects::LEVELS.map(|(n, e)| (n.into(), e)).into();
    }
    if args.sizes.is_empty() {
        args.sizes = vec![[1280, 720], [1920, 1080]];
    }
    Ok(Some(args))
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Finish {
    #[default]
    Plastic,
    Metal,
    Floor,
    Glow([u8; 3]),
    Skin,
}

impl Material for Finish {
    fn finish(&self) -> Coat {
        match self {
            Finish::Skin => Coat::SKIN,
            _ => Coat::Plain,
        }
    }

    fn pbr(&self) -> Pbr {
        match self {
            Finish::Plastic | Finish::Skin => Pbr {
                roughness: 0.35,
                ..Pbr::default()
            },
            Finish::Metal => Pbr {
                roughness: 0.22,
                metallic: 1.0,
                ..Pbr::default()
            },
            Finish::Floor => Pbr {
                roughness: 0.18,
                ..Pbr::default()
            },
            Finish::Glow(c) => Pbr {
                emission: c.map(|v| v as f32 / 255.0 * 5.0),
                ..Pbr::default()
            },
        }
    }
}

type Quad = Surface<Finish>;

fn quad(corners: [[f32; 3]; 4], normal: [f32; 3], colour: [f32; 3], material: Finish) -> Quad {
    let [a, b, c, d] = corners;
    Surface {
        positions: vec![a, b, c, a, c, d],
        normals: vec![normal; 6],
        colour,
        material,
        ..Default::default()
    }
}

fn block(x: f32, y: f32, (low, h): (f32, f32), colour: [f32; 3], finish: Finish) -> [Quad; 5] {
    let (x1, y1) = (x + 0.7, y + 0.7);
    [
        quad(
            [[x, y, h], [x1, y, h], [x1, y1, h], [x, y1, h]],
            [0.0, 0.0, 1.0],
            colour,
            finish,
        ),
        quad(
            [[x, y, low], [x1, y, low], [x1, y, h], [x, y, h]],
            [0.0, -1.0, 0.0],
            colour,
            finish,
        ),
        quad(
            [[x1, y1, low], [x, y1, low], [x, y1, h], [x1, y1, h]],
            [0.0, 1.0, 0.0],
            colour,
            finish,
        ),
        quad(
            [[x, y1, low], [x, y, low], [x, y, h], [x, y1, h]],
            [-1.0, 0.0, 0.0],
            colour,
            finish,
        ),
        quad(
            [[x1, y, low], [x1, y1, low], [x1, y1, h], [x1, y, h]],
            [1.0, 0.0, 0.0],
            colour,
            finish,
        ),
    ]
}

fn skin() -> Scene<Finish> {
    let half_axes = [[5.0, 0.0, 0.0], [0.0, 5.0, 0.0], [0.0, 0.0, 6.5]];
    let head = Surface::ellipsoid([0.0; 3], half_axes, [0.8, 0.55, 0.45], Finish::Skin);
    Scene {
        surfaces: vec![head],
        radius: 8.0,
        ..Default::default()
    }
}

fn landscape() -> Scene<Finish> {
    let floor = [
        [-60.0, -60.0, 0.0],
        [60.0, -60.0, 0.0],
        [60.0, 60.0, 0.0],
        [-60.0, 60.0, 0.0],
    ];
    let mut surfaces = vec![quad(
        floor,
        [0.0, 0.0, 1.0],
        [0.16, 0.17, 0.2],
        Finish::Floor,
    )];
    for row in 0..ROWS {
        for bar in 0..BARS {
            let along = bar as f32 / BARS as f32;
            let height =
                0.4 + 4.0 * ((along * 9.0 + row as f32 * 0.6).sin().abs()) * (1.0 - along * 0.6);
            let colour = [0.25 + 0.7 * along, 0.35, 0.95 - 0.6 * along];
            let (x, y) = (
                bar as f32 - BARS as f32 / 2.0,
                row as f32 - ROWS as f32 / 2.0,
            );
            let finish = if row % 2 == 0 {
                Finish::Plastic
            } else {
                Finish::Metal
            };
            surfaces.extend(block(x, y, (0.0, height), colour, finish));
            if height > 3.0 {
                let glow = Finish::Glow(colour.map(|v| (v * 255.0) as u8));
                surfaces.extend(block(x, y, (height, height + 0.15), colour, glow));
            }
        }
    }
    Scene {
        surfaces,
        centre: [0.0, 0.0, 1.0],
        radius: 14.0,
        ..Default::default()
    }
}

fn lowpoly() -> Scene<Finish> {
    let unit = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let surfaces = vec![
        Surface::wedge([-4.0, -3.0, 1.0], unit, [0.9, 0.45, 0.3], Finish::Plastic),
        Surface::prism([-2.0, 3.0, 1.0], unit, 6, [0.3, 0.8, 0.4], Finish::Plastic),
        Surface::cone(
            [0.0, -3.0, 1.0],
            unit,
            8,
            [0.95, 0.8, 0.25],
            Finish::Plastic,
        ),
        Surface::cylinder([2.0, 3.0, 1.0], unit, 10, [0.35, 0.5, 0.95], Finish::Metal),
        Surface::icosphere([4.0, -3.0, 1.0], unit, 1, [0.8, 0.4, 0.8], Finish::Plastic),
        Surface::ellipsoid([0.0, 3.0, 1.0], unit, [0.7, 0.9, 0.9], Finish::Plastic).flat_shade(),
    ];
    Scene {
        surfaces,
        radius: 9.0,
        ..Default::default()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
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
    let scene = match args.scene.as_str() {
        "landscape" => landscape(),
        "skin" => skin(),
        "lowpoly" => lowpoly(),
        other => return Err(format!("no scene {other:?}").into()),
    };
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    glasswork_3d::gpu_timer::check_adapter(&adapter)?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: glasswork_3d::gpu_timer::block_textures(&adapter)
            | adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
        ..Default::default()
    }))?;
    let mut renderer = Renderer3d::new(&adapter, &device, &queue);
    let camera = Camera {
        yaw: 0.35,
        pitch: 0.45,
        zoom: 1.5,
        ..Camera::default()
    };
    let light = EnvironmentLight {
        backdrop: false,
        strength: 0.6,
        ..EnvironmentLight::new(Arc::new(Environment::studio()))
    };
    let key = Light {
        azimuth: -2.2,
        elevation: 0.7,
        intensity: 1.0,
        ..Light::KEY
    };
    let lighting = Lighting {
        key,
        follow: false,
        ..Lighting::STUDIO
    };
    let raster = Viewer::new(Arc::new(scene), camera)
        .style(Style {
            lighting,
            ..Style::default()
        })
        .environment(Some(light));
    let reach = raster.scene().radius;
    let lamps: Vec<PointLight> = (0..args.lights)
        .map(|i| {
            let turn = i as f32 / args.lights as f32 * std::f32::consts::TAU;
            let at = [
                turn.cos() * reach * 0.6,
                turn.sin() * reach * 0.6,
                reach * 0.6,
            ];
            let light =
                PointLight::new(at, glasswork_core::geom::Color::WHITE, 1.0).range(reach * 2.0);
            if args.spots {
                light.spot([0.0; 3], 0.4, 0.8)
            } else {
                light
            }
        })
        .collect();
    let raster = raster.point_lights(lamps);
    let trace = Trace {
        samples: 64,
        bounces: 3,
        per_frame: 4,
    };
    if let Some(frames) = args.passes {
        if args.traced && !renderer.traces() {
            return Err("this adapter cannot path trace".into());
        }
        let name = adapter.get_info().name;
        let mut report = Report::new(&name, &args.scene, &mut renderer);
        for size in args.sizes {
            for (name, effects) in &args.qualities {
                let viewer = |_| {
                    let viewer = raster.clone().effects(*effects);
                    if args.traced {
                        viewer.trace(Some(Trace {
                            samples: u32::MAX,
                            ..trace
                        }))
                    } else {
                        viewer
                    }
                };
                report.time(&device, &mut renderer, size, name, frames, viewer)?;
            }
        }
        print!("{}", report.shown(args.json));
        std::process::exit(report.exit_code());
    }
    let out = args.out;
    std::fs::create_dir_all(&out)?;
    let write = |name: &str, [w, h]: [u32; 2], image: &[u8]| {
        glasswork_render::image_out::write_png(
            &out.join(format!("scene3d-{name}.png")),
            w,
            h,
            image,
        )
    };
    for size @ [width, height] in [[1280, 720], [1920, 1080], [390, 844], [412, 900]] {
        let zoom = if width < height { 1.0 } else { camera.zoom };
        let image = renderer.render_rgba(
            &raster.clone().camera_at(Camera { zoom, ..camera }),
            width,
            height,
        )?;
        write(&format!("{width}x{height}"), size, &image)?;
    }
    let plain = renderer.render_rgba(&raster.clone().effects(Effects::NONE), 1280, 720)?;
    write("no-effects", [1280, 720], &plain)?;
    if renderer.traces() {
        let traced = raster.clone().trace(Some(trace));
        write(
            "traced",
            [640, 360],
            &renderer.render_rgba(&traced, 640, 360)?,
        )?;
    }
    println!("adapter: {}", adapter.get_info().name);
    let size = [1920, 1080];
    let target = timed_target(&device, size);
    for (name, effects) in [
        ("no effects", Effects::NONE),
        (
            "shadows",
            Effects {
                shadows: true,
                ..Effects::NONE
            },
        ),
        (
            "occlusion",
            Effects {
                occlusion: true,
                ..Effects::NONE
            },
        ),
        (
            "bloom",
            Effects {
                bloom: 0.8,
                ..Effects::NONE
            },
        ),
        (
            "reflections",
            Effects {
                reflections: true,
                ..Effects::NONE
            },
        ),
        ("all", Effects::default()),
    ] {
        let viewer = raster.clone().effects(effects);
        let mut frames = Vec::new();
        for _ in 0..TIMED_FRAMES {
            let began = Instant::now();
            renderer.render(&viewer, &target, size)?;
            device.poll(wgpu::PollType::wait_indefinitely())?;
            frames.push(began.elapsed().as_secs_f64() * 1000.0);
        }
        println!("1920x1080 {name}: median {:.2} ms", median(frames));
    }
    Ok(())
}
