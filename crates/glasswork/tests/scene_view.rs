mod common;

use common::{FullAbove, renderer};
use glasswork::scene_view::SceneView;
use glasswork::{Color, Painter, Rect, Renderer};
use glasswork_3d::{Camera, OUT_OF_MEMORY, Scene, Surface, Vantage, Viewer};
use std::sync::Arc;

const RED: [f32; 3] = [0.9, 0.1, 0.1];

fn viewer() -> Viewer {
    let wall: Surface = Surface {
        positions: vec![[-9.0, -9.0, 0.0], [9.0, -9.0, 0.0], [0.0, 9.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        colour: RED,
        ..Default::default()
    };
    let scene = Scene {
        surfaces: vec![wall],
        radius: 1.5,
        ..Default::default()
    };
    Viewer::new(
        Arc::new(scene),
        Camera {
            pitch: 1.5699,
            yaw: 0.0,
            ..Camera::default()
        },
    )
}

fn broken() -> Viewer {
    viewer().vantage(Some(Vantage {
        eye: [0.0; 3],
        target: [0.0; 3],
        up: [0.0, 0.0, 1.0],
        fov_y: 1.0,
        near: 0.1,
        far: 10.0,
    }))
}

fn screen(r: &mut Renderer, [w, h]: [u32; 2]) -> Vec<u8> {
    let mut p = Painter::new(w as f32, h as f32);
    p.fill(Rect::new(0.0, 0.0, 8.0, 8.0), 0.0, Color::WHITE);
    r.render(&p).unwrap();
    r.read_rgba().unwrap().2
}

fn middle_is_red(rgba: &[u8], [w, h]: [u32; 2]) -> bool {
    let at = ((h / 2 * w + w / 2) * 4) as usize;
    rgba[at] > 60 && rgba[at] > rgba[at + 1].saturating_mul(2)
}

#[test]
fn the_scene_is_drawn_under_the_ui_at_every_window_size() {
    let mut r = renderer();
    let mut view = SceneView::new(&r);
    for size in [[1280, 720], [1920, 1080], [390, 844], [412, 900]] {
        view.draw(&mut r, &viewer(), size).unwrap();
        let shot = screen(&mut r, size);
        assert!(middle_is_red(&shot, size), "{size:?}");
        assert!(shot[..3].iter().all(|c| *c > 240), "{size:?}");
        assert_eq!(view.detail(), 1.0);
    }
}

#[test]
fn a_window_of_no_size_draws() {
    let mut r = renderer();
    let mut view = SceneView::new(&r);
    assert!(view.draw(&mut r, &viewer(), [0, 0]).is_ok());
}

#[test]
fn a_full_gpu_gets_a_smaller_scene_and_a_smaller_window_gets_it_whole() {
    let mut r = renderer();
    let mut view = SceneView::new(&r);
    let stages = view.renderer_mut().stages_mut();
    stages.display.push(Box::new(FullAbove(400)));
    view.draw(&mut r, &viewer(), [640, 360]).unwrap();
    let short = view.detail();
    assert!(short < 1.0 && short > 0.5, "{short}");
    view.renderer_mut().stages_mut().display.pop();
    view.draw(&mut r, &viewer(), [640, 360]).unwrap();
    assert_eq!(view.detail(), short);
    assert!(middle_is_red(&screen(&mut r, [640, 360]), [640, 360]));
    view.draw(&mut r, &viewer(), [320, 180]).unwrap();
    assert_eq!(view.detail(), 1.0);
    assert!(middle_is_red(&screen(&mut r, [320, 180]), [320, 180]));
}

#[test]
fn a_gpu_too_full_for_any_size_says_so_shows_no_scene_and_recovers() {
    let mut r = renderer();
    let mut view = SceneView::new(&r);
    let size = [320, 180];
    view.draw(&mut r, &viewer(), size).unwrap();
    let stages = view.renderer_mut().stages_mut();
    stages.display.push(Box::new(FullAbove(0)));
    assert_eq!(view.draw(&mut r, &viewer(), size), Err(OUT_OF_MEMORY));
    assert!(!middle_is_red(&screen(&mut r, size), size));
    view.renderer_mut().stages_mut().display.pop();
    view.reset_detail();
    view.draw(&mut r, &viewer(), size).unwrap();
    assert!(middle_is_red(&screen(&mut r, size), size));
}

#[test]
fn a_refused_view_keeps_its_size_and_leaves_no_stale_scene() {
    let mut r = renderer();
    let mut view = SceneView::new(&r);
    let size = [320, 180];
    view.draw(&mut r, &viewer(), size).unwrap();
    let refused = view.draw(&mut r, &broken(), size);
    assert!(refused.is_err_and(|e| e != OUT_OF_MEMORY));
    assert_eq!(view.detail(), 1.0);
    assert!(!middle_is_red(&screen(&mut r, size), size));
    view.draw(&mut r, &viewer(), size).unwrap();
    assert!(middle_is_red(&screen(&mut r, size), size));
}

#[test]
fn a_released_view_shows_nothing_and_draws_again() {
    let mut r = renderer();
    let mut view = SceneView::new(&r);
    let size = [320, 180];
    view.draw(&mut r, &viewer(), size).unwrap();
    view.release(&mut r);
    assert!(!middle_is_red(&screen(&mut r, size), size));
    view.draw(&mut r, &viewer(), size).unwrap();
    assert!(middle_is_red(&screen(&mut r, size), size));
}
