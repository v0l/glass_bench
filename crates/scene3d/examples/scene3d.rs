mod common;

use common::{median, print_passes, timed_target};
use glasswork_3d::{
    Camera, Effects, Environment, EnvironmentLight, Light, Lighting, Material, Pbr, Renderer3d,
    Scene, Style, Surface, Trace, Viewer,
};
use std::sync::Arc;
use std::time::Instant;

const BARS: usize = 24;
const ROWS: usize = 8;
const TIMED_FRAMES: usize = 60;
const USAGE: &str = "scene3d [DIR] [--passes FRAMES]

Draws a small landscape without a window, writes stills to DIR (default out) and times each effect.
--passes writes nothing and times each GPU pass of every quality over FRAMES frames.";

fn parsed() -> Result<Option<(std::path::PathBuf, Option<usize>)>, String> {
    let (mut out, mut passes) = ("out".into(), None);
    let mut given = std::env::args().skip(1);
    while let Some(word) = given.next() {
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--passes" => {
                let frames = given.next().and_then(|n| n.parse().ok());
                let frames = frames.filter(|frames| *frames > 0);
                passes = Some(frames.ok_or("--passes needs a frame count")?);
            }
            other if other.starts_with('-') => return Err(format!("unknown argument {other}")),
            other => out = other.into(),
        }
    }
    Ok(Some((out, passes)))
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Finish {
    #[default]
    Plastic,
    Metal,
    Floor,
    Glow([u8; 3]),
}

impl Material for Finish {
    fn pbr(&self) -> Pbr {
        match self {
            Finish::Plastic => Pbr {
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (out, passes) = match parsed() {
        Ok(Some(given)) => given,
        Ok(None) => {
            println!("{USAGE}");
            return Ok(());
        }
        Err(error) => {
            eprintln!("{error}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: adapter.features() & common::Passes::features(),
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
    let raster = Viewer::new(Arc::new(landscape()), camera)
        .style(Style {
            lighting,
            ..Style::default()
        })
        .environment(Some(light));
    if let Some(frames) = passes {
        println!("adapter: {}", adapter.get_info().name);
        for size in [[1280, 720], [1920, 1080]] {
            for (name, effects) in Effects::LEVELS {
                let viewer = |_| raster.clone().effects(effects);
                print_passes((&device, &queue), &mut renderer, size, name, frames, viewer)?;
            }
        }
        return Ok(());
    }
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
        let traced = raster.clone().trace(Some(Trace {
            samples: 64,
            bounces: 3,
            per_frame: 4,
        }));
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
