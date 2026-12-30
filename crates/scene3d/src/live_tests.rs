use super::gpu_tests::{device, renderer};
use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Screen {
    blend: bool,
    glows: bool,
}
impl Material for Screen {
    fn pbr(&self) -> Pbr {
        Pbr {
            alpha: if self.blend {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
            emission: if self.glows { [1.; 3] } else { [0.; 3] },
            ..Default::default()
        }
    }
}

const RED: [u8; 4] = [220, 40, 30, 160];
const GREEN: [u8; 4] = [30, 200, 60, 160];

fn quad(z: f32, material: Screen) -> Surface<Screen> {
    Surface {
        positions: [
            [-1., -1.],
            [1., -1.],
            [1., 1.],
            [-1., -1.],
            [1., 1.],
            [-1., 1.],
        ]
        .map(|[x, y]| [x, y, z])
        .to_vec(),
        normals: vec![[0., 0., 1.]; 6],
        uvs: vec![[0., 0.], [1., 0.], [1., 1.], [0., 0.], [1., 1.], [0., 1.]],
        colour: [1.; 3],
        material,
        ..Default::default()
    }
}

fn picture(rgba: [u8; 4]) -> Image {
    Image {
        width: 2,
        height: 2,
        rgba: rgba.repeat(4),
    }
}

fn scene(material: Screen, slot: Image) -> Arc<Scene<Screen>> {
    let mut screen = quad(0., material);
    if material.glows {
        screen.emission_map = Some(0);
        screen.colour = [0.; 3];
    } else {
        screen.texture = Some(0);
    }
    let pane = |z, colour| Surface {
        colour,
        texture: Some(1),
        group: 1,
        ..quad(
            z,
            Screen {
                blend: true,
                glows: false,
            },
        )
    };
    Arc::new(Scene {
        surfaces: vec![screen, pane(0.2, [0.2, 0.3, 1.]), pane(-0.2, [1., 1., 0.2])],
        images: vec![slot, picture([255, 255, 255, 90])],
        radius: 1.5,
        ..Default::default()
    })
}

fn viewer(scene: &Arc<Scene<Screen>>) -> Viewer<Screen> {
    Viewer::new(
        scene.clone(),
        Camera {
            yaw: 0.,
            pitch: std::f32::consts::FRAC_PI_2,
            ..Default::default()
        },
    )
    .edges(false)
}

fn texture(format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device().device.create_texture(&wgpu::TextureDescriptor {
        label: Some("live test picture"),
        size: wgpu::Extent3d {
            width: 2,
            height: 2,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn sampled(format: wgpu::TextureFormat) -> wgpu::Texture {
    texture(
        format,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    )
}

fn paint(texture: &wgpu::Texture, rgba: [u8; 4]) {
    device().queue.write_texture(
        texture.as_image_copy(),
        &rgba.repeat(4),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8),
            rows_per_image: Some(2),
        },
        texture.size(),
    );
}

fn difference(a: &[u8], b: &[u8]) -> u8 {
    a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

#[test]
fn a_repainted_live_picture_shows_with_no_geometry_upload() {
    for (format, encoding) in [
        (wgpu::TextureFormat::Rgba8Unorm, ImageEncoding::Srgb),
        (wgpu::TextureFormat::Rgba8UnormSrgb, ImageEncoding::Srgb),
    ] {
        for material in [(false, false), (true, false), (false, true)]
            .map(|(blend, glows)| Screen { blend, glows })
        {
            let live = scene(material, Image::default());
            let target = sampled(format);
            let shown =
                viewer(&live).live_image(0, target.create_view(&Default::default()), encoding);
            let mut r = renderer();
            let mut frames = Vec::new();
            for rgba in [RED, GREEN] {
                paint(&target, rgba);
                let frame = r.render_rgba(&shown, 64, 64).unwrap();
                let still = viewer(&scene(material, picture(rgba)));
                let expected = renderer().render_rgba(&still, 64, 64).unwrap();
                assert!(
                    difference(&frame, &expected) <= 2,
                    "{format:?}: a live picture draws as the same still picture does"
                );
                frames.push(frame);
            }
            let changed = difference(&frames[0], &frames[1]);
            assert!(
                changed > 20,
                "{format:?} {} {}: {changed}",
                material.blend,
                material.glows
            );
            assert_eq!(r.uploads(), 1);
        }
    }
}

#[test]
fn a_viewer_without_the_live_picture_draws_the_scene_image_again() {
    let shared = scene(Screen::default(), picture(RED));
    let target = sampled(wgpu::TextureFormat::Rgba8Unorm);
    paint(&target, GREEN);
    let mut r = renderer();
    let still = r.render_rgba(&viewer(&shared), 64, 64).unwrap();
    let shown = viewer(&shared).live_image(
        0,
        target.create_view(&Default::default()),
        ImageEncoding::Srgb,
    );
    let live = r.render_rgba(&shown, 64, 64).unwrap();
    assert!(difference(&still, &live) > 40);
    assert_eq!(r.render_rgba(&viewer(&shared), 64, 64).unwrap(), still);
    assert_eq!(r.uploads(), 1);
}

#[test]
fn live_pictures_that_cannot_be_bound_are_refused() {
    let shared = scene(Screen::default(), Image::default());
    let good = sampled(wgpu::TextureFormat::Rgba8Unorm);
    let unsampled = texture(
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let integers = sampled(wgpu::TextureFormat::Rgba8Uint);
    for (slot, target, reason) in [
        (7, &good, "slot"),
        (0, &unsampled, "TEXTURE_BINDING"),
        (0, &integers, "filterable"),
    ] {
        let shown = viewer(&shared).live_image(
            slot,
            target.create_view(&Default::default()),
            ImageEncoding::Srgb,
        );
        let refused = renderer().render_rgba(&shown, 16, 16).unwrap_err();
        assert!(refused.contains(reason), "{refused}");
    }
    let traced = viewer(&shared)
        .live_image(
            0,
            good.create_view(&Default::default()),
            ImageEncoding::Srgb,
        )
        .mode(RenderMode::Traversal);
    assert!(traced.unsupported().unwrap().contains("live"));
}
