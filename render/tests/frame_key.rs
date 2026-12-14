use std::sync::Arc;

use glass_bench_render::{Color, Gpu, Painter, Rect, Renderer, TextStyle, VideoLayer};

fn scene(x: f32, label: &str) -> Painter {
    let mut p = Painter::new(320.0, 180.0);
    p.fill(
        Rect::new(x, 10.0, 40.0, 20.0),
        4.0,
        Color::new(0.2, 0.4, 0.6, 1.0),
    );
    p.text(10.0, 100.0, label, TextStyle::new(14.0, 400, Color::WHITE));
    p
}

struct Layer(bool);

impl VideoLayer for Layer {
    fn draw(&self, _pass: &mut wgpu::RenderPass<'_>, _width: f32, _height: f32) {}
    fn active(&self) -> bool {
        self.0
    }
}

#[test]
fn the_same_scene_has_the_same_frame_key_and_any_change_moves_it() {
    let mut r = Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap();
    let base = r.frame_key(&scene(10.0, "a")).unwrap();
    assert_eq!(r.frame_key(&scene(10.0, "a")), Some(base));
    assert_ne!(r.frame_key(&scene(11.0, "a")), Some(base));
    assert_ne!(r.frame_key(&scene(10.0, "b")), Some(base));
    r.render_scale = 0.5;
    let scaled = r.frame_key(&scene(10.0, "a")).unwrap();
    assert_ne!(scaled, base);
    r.quality = glass_bench_render::Quality::Low;
    let low = r.frame_key(&scene(10.0, "a")).unwrap();
    assert_ne!(low, scaled);
    let tex = r.create_texture(1, 1, &[1, 2, 3, 255]);
    let uploaded = r.frame_key(&scene(10.0, "a")).unwrap();
    assert_ne!(uploaded, low);
    r.remove_texture(tex);
    assert_ne!(r.frame_key(&scene(10.0, "a")), Some(uploaded));
    let before_hole = r.frame_key(&scene(10.0, "a"));
    r.set_holes(&[(0, Rect::new(0.0, 0.0, 10.0, 10.0))]);
    assert_ne!(r.frame_key(&scene(10.0, "a")), before_hole);
}

#[test]
fn a_playing_video_layer_has_no_frame_key_and_an_idle_one_does() {
    let mut r = Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap();
    r.set_video(Some(Arc::new(Layer(true))));
    assert_eq!(r.frame_key(&scene(10.0, "a")), None);
    r.set_video(Some(Arc::new(Layer(false))));
    assert!(r.frame_key(&scene(10.0, "a")).is_some());
}
