use std::sync::Arc;

use glass_bench_render::image_out::diff;
use glass_bench_render::showcase::checker_texture;
use glass_bench_render::{Color, Gpu, Painter, Rect, Renderer, SCENE_FORMAT, TextStyle};

const W: u32 = 320;
const H: u32 = 180;

fn surface(gpu: &Gpu) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("surface"),
        size: wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: SCENE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn read(gpu: &Gpu, t: &wgpu::Texture) -> Vec<u8> {
    let bpr = (W * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (bpr * H) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bpr),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit(Some(enc.finish()));
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    let data = buf.slice(..).get_mapped_range().unwrap();
    data.chunks(bpr as usize)
        .flat_map(|row| row[..(W * 4) as usize].to_vec())
        .collect()
}

fn scene(r: &mut Renderer, glass: bool) -> Painter {
    let art = r.create_texture(64, 64, &checker_texture(64, 64));
    let mut p = Painter::new(W as f32, H as f32);
    p.image(
        art,
        Rect::new(0.0, 0.0, W as f32, H as f32),
        0.0,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Color::WHITE,
    );
    p.fill(
        Rect::new(20.0, 20.0, 120.0, 70.0),
        14.0,
        Color::hex(0x3b82f6),
    );
    p.text(30.0, 40.0, "Title", TextStyle::new(28.0, 700, Color::WHITE));
    if glass {
        p.snapshot_backdrop();
        p.blurred_backdrop(Rect::new(150.0, 60.0, 140.0, 90.0), 12.0, 1.0);
    }
    p
}

fn shown(r: &mut Renderer, direct: bool, glass: bool) -> (Vec<u8>, usize) {
    let gpu = r.gpu.clone();
    let target = surface(&gpu);
    let view = target.create_view(&Default::default());
    let p = scene(r, glass);
    r.direct_present = direct;
    r.render_to(&p, Some((&view, SCENE_FORMAT))).unwrap();
    (read(&gpu, &target), r.stats.passes)
}

#[test]
fn drawing_straight_to_the_surface_shows_the_same_picture_in_one_pass() {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    let (_, copied_passes) = shown(&mut r, false, false);
    let scene_target = r.read_rgba().unwrap().2;
    let (direct, direct_passes) = shown(&mut r, true, false);
    let d = diff(&direct, &scene_target, 0);
    assert_eq!(d.max_channel, 0, "{d:?}");
    assert_eq!((copied_passes, direct_passes), (2, 1));
}

#[test]
fn a_frame_with_frosted_glass_or_a_lower_render_scale_keeps_the_copy() {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    let (copied, _) = shown(&mut r, false, true);
    let (direct, direct_passes) = shown(&mut r, true, true);
    assert_eq!(diff(&direct, &copied, 0).max_channel, 0);
    assert!(direct_passes > 2, "{direct_passes}");
    r.render_scale = 0.5;
    let (_, scaled_passes) = shown(&mut r, true, false);
    assert_eq!(scaled_passes, 2);
}
