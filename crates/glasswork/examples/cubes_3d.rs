use glasswork_3d::{
    Camera, Environment, EnvironmentLight, Material, Pbr, Renderer3d, Scene, Surface, Vantage,
    Viewer,
};
use glasswork_game::glam::{Quat, Vec3, Vec3Swizzles};
use glasswork_game::physics::{Body, Physics, Pose};
use std::sync::Arc;

const HALF: Vec3 = Vec3::splat(0.5);
const FLOOR: Vec3 = Vec3::new(12.0, 0.5, 12.0);
const ROWS: usize = 4;
const SECONDS: u32 = 3;
const FRAMES_PER_SECOND: u32 = 60;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Matte;

impl Material for Matte {
    fn pbr(&self) -> Pbr {
        Pbr {
            roughness: 0.45,
            ..Pbr::default()
        }
    }
}

fn settle(world: &mut Physics) -> Vec<Body> {
    world.add_static(Vec3::new(0.0, -FLOOR.y, 0.0), Quat::IDENTITY, FLOOR);
    let mut cubes = Vec::new();
    for row in 0..ROWS {
        for column in 0..ROWS - row {
            let x = column as f32 * 1.05 + row as f32 * 0.525 - (ROWS - 1) as f32 * 0.525;
            let at = Vec3::new(x, 0.5 + row as f32, 0.0);
            cubes.push(world.add_box(at, Quat::IDENTITY, HALF));
        }
    }
    let ball = world.add_box(Vec3::new(-5.0, 1.6, 0.2), Quat::IDENTITY, HALF * 0.6);
    world.set_velocity(ball, Vec3::new(16.0, 2.0, 0.0));
    cubes.push(ball);
    cubes
}

fn cuboid(pose: Pose, half: Vec3, colour: [f32; 3]) -> Surface<Matte> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    for normal in [Vec3::X, Vec3::Y, Vec3::Z].iter().flat_map(|a| [*a, -*a]) {
        let across = normal.zxy().abs();
        let up = normal.cross(across);
        for (s, t) in [
            (-1., -1.),
            (1., -1.),
            (1., 1.),
            (-1., -1.),
            (1., 1.),
            (-1., 1.),
        ] {
            let corner = (normal + across * s + up * t) * half;
            positions.push((pose.rotation * corner + pose.translation).to_array());
            normals.push((pose.rotation * normal).to_array());
        }
    }
    Surface {
        positions,
        normals,
        colour,
        ..Default::default()
    }
}

fn scene(world: &Physics, cubes: &[Body]) -> Scene<Matte> {
    let mut surfaces = vec![cuboid(
        Pose::from_translation(Vec3::new(0.0, -FLOOR.y, 0.0)),
        FLOOR,
        [0.18, 0.19, 0.22],
    )];
    for (i, cube) in cubes.iter().enumerate() {
        let along = i as f32 / cubes.len() as f32;
        let half = if i + 1 == cubes.len() {
            HALF * 0.6
        } else {
            HALF
        };
        if let Some(pose) = world.pose(*cube) {
            let colour = [0.25 + 0.7 * along, 0.4, 0.95 - 0.7 * along];
            surfaces.push(cuboid(pose, half, colour));
        }
    }
    Scene {
        surfaces,
        ..Default::default()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args().nth(1).map(std::path::PathBuf::from);
    let mut world = Physics::default();
    let cubes = settle(&mut world);
    for _ in 0..SECONDS * FRAMES_PER_SECOND {
        world.advance(1.0 / FRAMES_PER_SECOND as f32);
    }
    println!("steps {}", world.steps());
    for (i, cube) in cubes.iter().enumerate() {
        if let Some(pose) = world.current(*cube) {
            let p = pose.translation;
            println!("body {i} x {:.3} y {:.3} z {:.3}", p.x, p.y, p.z);
        }
    }
    let Some(out) = out else {
        return Ok(());
    };
    std::fs::create_dir_all(&out)?;
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let mut renderer = Renderer3d::new(&adapter, &device, &queue);
    let light = EnvironmentLight {
        backdrop: false,
        ..EnvironmentLight::new(Arc::new(Environment::studio()))
    };
    let scene = Arc::new(scene(&world, &cubes));
    for [width, height] in [[1280, 720], [1920, 1080], [390, 844], [412, 900]] {
        let back = (height as f32 / width as f32).max(1.0);
        let vantage = Vantage {
            eye: [3.0 * back, 2.0 + 3.0 * back, 9.0 * back],
            target: [0.5, 1.0, 0.0],
            up: [0.0, 1.0, 0.0],
            fov_y: 0.8,
            near: 0.1,
            far: 100.0,
        };
        let viewer = Viewer::new(scene.clone(), Camera::default())
            .vantage(Some(vantage))
            .environment(Some(light.clone()));
        let image = renderer.render_rgba(&viewer, width, height)?;
        let path = out.join(format!("cubes-{width}x{height}.png"));
        glasswork_render::image_out::write_png(&path, width, height, &image)?;
        println!("{}", path.display());
    }
    Ok(())
}
