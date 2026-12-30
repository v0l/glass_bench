use glasswork_3d::{Camera, Effects, Image, Renderer3d, Scene, Surface, Viewer};
use std::sync::Arc;

const SIDE: u32 = 128;

#[test]
fn a_face_coloured_by_one_texel_of_a_palette_is_drawn_whole() {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .unwrap();
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let mut cube: Surface = Surface::cuboid([0.0; 3], axes, [1.0; 3], ());
    cube.uvs = vec![[0.371_093_75, 0.628_906_25]; cube.positions.len()];
    cube.texture = Some(0);
    let palette = Image {
        width: 512,
        height: 512,
        rgba: [240, 240, 240, 255].repeat(512 * 512),
    };
    let scene = Arc::new(Scene {
        surfaces: vec![cube],
        images: vec![palette],
        radius: 1.8,
        ..Scene::default()
    });
    let mut renderer = Renderer3d::new(&adapter, &device, &queue);
    let mut black = |bloom: f32| {
        let viewer = Viewer::new(scene.clone(), Camera::default()).effects(Effects {
            bloom,
            ..Effects::NONE
        });
        let pixels = renderer.render_rgba(&viewer, SIDE, SIDE).unwrap();
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[..3] == [0, 0, 0])
            .count()
    };
    assert_eq!(black(0.0), 0, "holes in a flat coloured face");
    assert_eq!(black(0.5), 0, "bloom spread the holes");
}
