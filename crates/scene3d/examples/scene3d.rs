use glass_bench_3d::{Camera, Environment, EnvironmentLight, Renderer3d, Scene, Surface, Trace, Viewer};
use std::sync::Arc;

const BARS: usize = 24;
const ROWS: usize = 8;

fn quad(corners: [[f32; 3]; 4], normal: [f32; 3], colour: [f32; 3]) -> Surface {
    let [a, b, c, d] = corners;
    Surface {
        positions: vec![a, b, c, a, c, d],
        normals: vec![normal; 6],
        colour,
        ..Default::default()
    }
}

fn block(x: f32, y: f32, height: f32, colour: [f32; 3]) -> [Surface; 5] {
    let (x1, y1, h) = (x + 0.7, y + 0.7, height);
    [
        quad([[x, y, h], [x1, y, h], [x1, y1, h], [x, y1, h]], [0.0, 0.0, 1.0], colour),
        quad([[x, y, 0.0], [x1, y, 0.0], [x1, y, h], [x, y, h]], [0.0, -1.0, 0.0], colour),
        quad([[x1, y1, 0.0], [x, y1, 0.0], [x, y1, h], [x1, y1, h]], [0.0, 1.0, 0.0], colour),
        quad([[x, y1, 0.0], [x, y, 0.0], [x, y, h], [x, y1, h]], [-1.0, 0.0, 0.0], colour),
        quad([[x1, y, 0.0], [x1, y1, 0.0], [x1, y1, h], [x1, y, h]], [1.0, 0.0, 0.0], colour),
    ]
}

fn landscape() -> Scene {
    let mut surfaces = Vec::new();
    for row in 0..ROWS {
        for bar in 0..BARS {
            let along = bar as f32 / BARS as f32;
            let height = 0.4 + 4.0 * ((along * 9.0 + row as f32 * 0.6).sin().abs()) * (1.0 - along * 0.6);
            let colour = [0.25 + 0.7 * along, 0.35, 0.95 - 0.6 * along];
            surfaces.extend(block(bar as f32 - BARS as f32 / 2.0, row as f32 - ROWS as f32 / 2.0, height, colour));
        }
    }
    Scene { surfaces, centre: [0.0, 0.0, 1.0], radius: 14.0, ..Default::default() }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "out".into()));
    std::fs::create_dir_all(&out)?;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let mut renderer = Renderer3d::new(&adapter, &device, &queue);
    let camera = Camera { yaw: 0.35, pitch: 0.6, zoom: 1.5, ..Camera::default() };
    let scene = Arc::new(landscape());
    let light = EnvironmentLight::new(Arc::new(Environment::studio()));
    let raster = Viewer::new(scene.clone(), camera).environment(Some(light.clone()));
    for (width, height) in [(1280, 720), (1920, 1080), (390, 844), (412, 900)] {
        let zoom = if width < height { 1.0 } else { camera.zoom };
        let framed = Viewer::new(scene.clone(), Camera { zoom, ..camera }).environment(Some(light.clone()));
        let image = renderer.render_rgba(&framed, width, height)?;
        glass_bench_render::image_out::write_png(&out.join(format!("scene3d-{width}x{height}.png")), width, height, &image)?;
    }
    if renderer.traces() {
        let traced = raster.trace(Some(Trace { samples: 64, bounces: 3, per_frame: 4 }));
        let image = renderer.render_rgba(&traced, 640, 360)?;
        glass_bench_render::image_out::write_png(&out.join("scene3d-traced.png"), 640, 360, &image)?;
    }
    Ok(())
}
