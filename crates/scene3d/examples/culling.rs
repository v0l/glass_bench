mod common;

use common::{Report, median, quality, timed_target, total};
use glasswork_3d::{
    Camera, Culling, Environment, EnvironmentLight, IDENTITY, LoadOptions, Look, Material, Model,
    Renderer3d, Scene, Style, Surface, Viewer, When,
};
use std::sync::Arc;
use std::time::Instant;

const TIMED_FRAMES: usize = 60;
const SIZE: [u32; 2] = [1920, 1080];
const USAGE: &str = "culling [--model FILE] [--copies N] [--inside] [--close] [--parts N] [--balls N] [--rings N] [--wall] [--fade OPACITY] [--turn] [--far TIMES] [--quality low|medium|high|ultra|none] [--passes FRAMES [--json]]

Draws a scene without a window at 1920x1080 with every culling rule off, then with each one alone,
then with the defaults. Prints GPU and CPU time, what was drawn and skipped, and how far the
picture is from the one with every rule off.
--model draws N by N copies of a rigged model, --inside stands the camera among them and
--close frames the first one's head. --far makes everything that many times smaller.
Without a model it draws N by N by N balls (--balls) of
--rings rings, behind a wall with --wall, or one material split over N small parts (--parts).
--fade draws them see through at that opacity, blended back to front.
--turn moves the camera a little every timed frame, so nothing is kept from the last one.
--passes times each GPU pass with the default rules over FRAMES frames instead,
as text or JSON, and exits with 3 when the adapter cannot time.";

type Failure = Box<dyn std::error::Error>;

struct Args {
    model: Option<String>,
    copies: usize,
    inside: bool,
    close: bool,
    balls: usize,
    parts: usize,
    rings: usize,
    wall: bool,
    fade: f32,
    turn: bool,
    far: f32,
    quality: String,
    passes: Option<usize>,
    json: bool,
}

fn parsed() -> Result<Option<Args>, Failure> {
    let mut args = Args {
        model: None,
        copies: 1,
        inside: false,
        close: false,
        balls: 8,
        parts: 0,
        rings: 24,
        wall: false,
        fade: 1.0,
        turn: false,
        far: 1.0,
        quality: "high".into(),
        passes: None,
        json: false,
    };
    let mut given = std::env::args().skip(1);
    while let Some(word) = given.next() {
        let mut value = || given.next().ok_or(format!("{word} needs a value"));
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--model" => args.model = Some(value()?),
            "--copies" => args.copies = value()?.parse()?,
            "--balls" => args.balls = value()?.parse()?,
            "--parts" => args.parts = value()?.parse()?,
            "--rings" => args.rings = value()?.parse()?,
            "--wall" => args.wall = true,
            "--fade" => args.fade = value()?.parse()?,
            "--turn" => args.turn = true,
            "--far" => args.far = value()?.parse()?,
            "--quality" => args.quality = value()?,
            "--passes" => args.passes = Some(value()?.parse::<std::num::NonZeroUsize>()?.get()),
            "--json" => args.json = true,
            "--inside" => args.inside = true,
            "--close" => args.close = true,
            _ => return Err(format!("unknown argument {word}").into()),
        }
    }
    if args.json && args.passes.is_none() {
        return Err("--json needs --passes".into());
    }
    Ok(Some(args))
}

fn moved(x: f32, y: f32) -> Look {
    let mut placement = IDENTITY;
    placement[12] = x;
    placement[13] = y;
    Look {
        placement,
        ..Look::default()
    }
}

fn ball(rings: usize, radius: f32, centre: [f32; 3], group: usize) -> Surface {
    let turn = std::f32::consts::PI / rings as f32;
    let point = |ring: usize, side: usize| {
        let (down, round) = (ring as f32 * turn, (side % (rings * 2)) as f32 * turn);
        let flat = if ring.is_multiple_of(rings) {
            0.0
        } else {
            down.sin()
        };
        [flat * round.cos(), flat * round.sin(), down.cos()]
    };
    let mut normals = Vec::new();
    for ring in 0..rings {
        for side in 0..rings * 2 {
            let [a, b] = [point(ring, side), point(ring + 1, side)];
            let [c, d] = [point(ring + 1, side + 1), point(ring, side + 1)];
            if ring + 1 < rings {
                normals.extend([a, b, c]);
            }
            if ring > 0 {
                normals.extend([a, c, d]);
            }
        }
    }
    let place = |n: &[f32; 3]| [0, 1, 2].map(|k| centre[k] + n[k] * radius);
    Surface {
        positions: normals.iter().map(place).collect(),
        normals,
        colour: [0.7, 0.45, 0.3],
        group,
        ..Default::default()
    }
}

fn fastest(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 10]
}

fn wall(n: f32, group: usize) -> Surface {
    let at = |i: usize| {
        [
            if i & 1 == 0 { -n * 0.3 } else { n * 1.1 },
            if i & 2 == 0 { -1.2 } else { -1.0 },
            if i & 4 == 0 { -n * 0.3 } else { n * 1.3 },
        ]
    };
    let sides = [
        ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
        ([3, 2, 6, 7], [0.0, 1.0, 0.0]),
        ([2, 0, 4, 6], [-1.0, 0.0, 0.0]),
        ([1, 3, 7, 5], [1.0, 0.0, 0.0]),
        ([4, 5, 7, 6], [0.0, 0.0, 1.0]),
        ([2, 3, 1, 0], [0.0, 0.0, -1.0]),
    ];
    Surface {
        positions: sides
            .iter()
            .flat_map(|([a, b, c, d], _)| [a, b, c, a, c, d].map(|i| at(*i)))
            .collect(),
        normals: sides.iter().flat_map(|(_, normal)| [*normal; 6]).collect(),
        colour: [0.6; 3],
        group,
        ..Default::default()
    }
}

fn rules() -> Vec<(&'static str, Culling)> {
    let one = |change: fn(&mut Culling)| {
        let mut rules = Culling::OFF;
        change(&mut rules);
        rules
    };
    let default = Culling::default();
    vec![
        ("off", Culling::OFF),
        ("frustum", one(|r| r.frustum = true)),
        ("back faces", one(|r| r.back_faces = true)),
        ("front to back", one(|r| r.front_to_back = true)),
        ("shared vertices", one(|r| r.shared_vertices = true)),
        (
            "levels",
            one(|r| (r.levels, r.shared_vertices) = (true, true)),
        ),
        ("prepass", one(|r| r.prepass = When::Always)),
        ("occlusion", one(|r| r.occlusion = When::Always)),
        ("default", default),
        (
            "default, both",
            Culling {
                prepass: When::Always,
                occlusion: When::Always,
                ..default
            },
        ),
        (
            "default, prepass",
            Culling {
                prepass: When::Always,
                occlusion: When::Never,
                ..default
            },
        ),
        (
            "default, occlusion",
            Culling {
                prepass: When::Never,
                occlusion: When::Always,
                ..default
            },
        ),
        (
            "default, neither",
            Culling {
                prepass: When::Never,
                occlusion: When::Never,
                ..default
            },
        ),
    ]
}

fn compare<M: Material>(
    viewer: &Viewer<M>,
    args: &Args,
    mut frame: impl FnMut(usize) -> Viewer<M>,
) -> Result<(), Failure> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    glasswork_3d::gpu_timer::check_adapter(&adapter)?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: glasswork_3d::gpu_timer::block_textures(&adapter)
            | adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
        required_limits: adapter.limits(),
        ..Default::default()
    }))?;
    let mut renderer = Renderer3d::new(&adapter, &device, &queue);
    let name = adapter.get_info().name;
    if let Some(frames) = args.passes {
        let scene = args.model.as_deref().unwrap_or("parts");
        let mut report = Report::new(&name, scene, &mut renderer);
        for size in [[1280, 720], SIZE] {
            report.time(
                &device,
                &mut renderer,
                size,
                &args.quality,
                frames,
                &mut frame,
            )?;
        }
        print!("{}", report.shown(args.json));
        if !args.json {
            println!("drawn: {:?}", renderer.last_drawn());
        }
        std::process::exit(report.exit_code());
    }
    println!("adapter: {name}");
    let [width, height] = SIZE;
    let target = timed_target(&device, SIZE);
    let mut plain = Vec::new();
    let rules = rules();
    let mut stills = Vec::new();
    for (_, rules) in &rules {
        let image = renderer.render_rgba(&viewer.clone().culling(*rules), width, height)?;
        if plain.is_empty() {
            plain.clone_from(&image);
        }
        let off: Vec<u8> = image
            .iter()
            .zip(&plain)
            .map(|(a, b)| a.abs_diff(*b))
            .collect();
        let changed = off.as_chunks::<4>().0.iter().filter(|p| **p != [0; 4]);
        let mean = off.iter().map(|v| *v as f64).sum::<f64>() / off.len() as f64;
        let most = off.iter().max().copied().unwrap_or(0);
        let hidden = renderer.occluded_batches();
        stills.push((changed.count(), most, mean, hidden, renderer.last_drawn()));
    }
    renderer.set_pass_profiling(true);
    let mut times = vec![(Vec::new(), Vec::new()); rules.len()];
    for i in 0..TIMED_FRAMES {
        for k in 0..rules.len() {
            let k = (k + i) % rules.len();
            let (gpu, cpu) = &mut times[k];
            let next = frame(i).culling(rules[k].1);
            let began = Instant::now();
            renderer.render(&next, &target, SIZE)?;
            cpu.push(began.elapsed().as_secs_f64() * 1.0e3);
            if renderer.pass_profiling() {
                gpu.push(total(&renderer.pass_times()));
            } else {
                device.poll(wgpu::PollType::wait_indefinitely())?;
                gpu.push(began.elapsed().as_secs_f64() * 1.0e3);
            }
        }
    }
    for (((name, _), (gpu, cpu)), (changed, most, mean, hidden, d)) in
        rules.iter().zip(times).zip(stills)
    {
        println!(
            "{name:18} gpu {:7.3} ms (fastest tenth {:.3}), cpu {:6.3} ms | main {} of {} batches, {} of {} triangles | shadow {} of {} batches, {} of {} triangles | one sided {}, coarser {}+{}, rigs skipped {}, prepass {}, hidden {} | {changed} pixels differ, most {most}, mean {mean:.5}",
            median(gpu.clone()),
            fastest(gpu),
            median(cpu),
            d.batches,
            d.batches + d.batches_skipped,
            d.triangles,
            d.triangles + d.triangles_skipped,
            d.shadow_batches,
            d.shadow_batches + d.shadow_batches_skipped,
            d.shadow_triangles,
            d.shadow_triangles + d.shadow_triangles_skipped,
            d.one_sided,
            d.coarser,
            d.shadow_coarser,
            d.rigs_skipped,
            d.prepass,
            hidden.map_or("off".into(), |n| n.to_string()),
        );
    }
    Ok(())
}

fn main() -> Result<(), Failure> {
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
    let effects = quality(&args.quality)?;
    let style = Style {
        lighting: glasswork_3d::Lighting::PORTRAIT,
        ..Style::default()
    };
    let light = EnvironmentLight {
        strength: 0.45,
        ..EnvironmentLight::new(Arc::new(Environment::portrait()))
    };
    let Some(path) = &args.model else {
        let n = args.balls;
        let mut surfaces = Vec::new();
        if args.parts > 0 {
            let side = (args.parts as f32).sqrt().ceil() as usize;
            for i in 0..args.parts {
                let at = [(i % side) as f32, (i / side) as f32, 0.0];
                surfaces.push(ball(6, 0.45, at, 0));
            }
        } else {
            for i in 0..n * n * n {
                let at = [i % n, i / n % n, i / n / n].map(|v| v as f32);
                surfaces.push(ball(args.rings, 0.48, at, i));
            }
        }
        if args.wall {
            surfaces.push(wall(n as f32, surfaces.len()));
        }
        let ends = surfaces.iter().flat_map(|s| &s.positions);
        let (low, high) = ends.fold(([f32::MAX; 3], [f32::MIN; 3]), |(low, high), p| {
            (
                [0, 1, 2].map(|k| low[k].min(p[k])),
                [0, 1, 2].map(|k| high[k].max(p[k])),
            )
        });
        let faded = Look {
            opacity: args.fade,
            ..Look::default()
        };
        let looks = vec![faded; surfaces.len()];
        let across = [0, 1, 2].map(|k| (high[k] - low[k]) * 0.5);
        let scene = Scene {
            surfaces,
            centre: [0, 1, 2].map(|k| (high[k] + low[k]) * 0.5),
            radius: across.iter().map(|v| v * v).sum::<f32>().sqrt(),
            ..Default::default()
        };
        let camera = Camera {
            ortho: false,
            pitch: 0.2,
            yaw: 0.3,
            zoom: if args.inside { 3.0 } else { 1.0 } / args.far,
            ..Camera::default()
        };
        let viewer = Viewer::new(Arc::new(scene), camera)
            .style(style)
            .environment(Some(light))
            .effects(effects)
            .looks(looks);
        return compare(&viewer, &args, |i| {
            let mut camera = viewer.camera();
            if args.turn {
                camera.yaw += i as f32 * 0.01;
            }
            viewer.clone().camera_at(camera)
        });
    };
    let model = Model::open(std::path::Path::new(path), LoadOptions::default())?;
    let one = model.scene();
    let groups = one.surfaces.iter().map(|s| s.group + 1).max().unwrap_or(1);
    let (low, high) = model.bounds();
    let tall = high[2] - low[2];
    let n = args.copies;
    let mut looks = Vec::new();
    let mut surfaces = Vec::new();
    for copy in 0..n * n {
        let at = moved(
            (copy % n) as f32 * tall * 0.5,
            (copy / n) as f32 * tall * 0.5,
        );
        looks.extend(std::iter::repeat_n(at, groups));
        surfaces.extend(one.surfaces.iter().cloned().map(|mut s| {
            s.group += copy * groups;
            s
        }));
    }
    let scene = Arc::new(Scene {
        surfaces,
        images: one.images.clone(),
        centre: one.centre,
        radius: one.radius,
        ..Default::default()
    });
    let middle = (n / 2) as f32 * tall * 0.5;
    let [x, y, z] = one.centre;
    let (focus, span) = if args.close {
        ([x, y, high[2] - tall * 0.07], 0.3)
    } else if args.inside {
        ([x + middle, y + middle, z], tall)
    } else {
        ([x + middle, y + middle, z], tall * n as f32 * 0.75)
    };
    let camera = Camera {
        yaw: 0.25,
        pitch: 0.05,
        ortho: false,
        ..Camera::default()
    }
    .framed(&scene, focus, span * args.far);
    let viewer = Viewer::new(scene, camera)
        .style(style)
        .environment(Some(light))
        .effects(effects)
        .looks(looks);
    let parts = one.surfaces.len();
    let posed = |frame: usize| {
        let mut pose = model.rig.rest();
        if let Some(first) = pose.morphs.first_mut() {
            *first = frame as f32 / TIMED_FRAMES as f32;
        }
        let posed = model.rig.solve(&pose);
        let rigs: Vec<_> = (0..n * n)
            .map(|copy| posed.clone().at_surface(copy * parts))
            .collect();
        viewer.clone().rigs(rigs)
    };
    compare(&posed(0), &args, posed)
}
