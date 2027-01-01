use super::*;
use crate::blend_order_tests::{Triangle, pane, surface};
use crate::gpu_tests::renderer;

const SIZE: u32 = 64;
const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);

fn square(x: f32, y: f32) -> Vec<Triangle> {
    pane([0.1, 0.6, 0.2], 1, |_| 0.0)
        .into_iter()
        .map(|mut t| {
            for p in &mut t.0 {
                *p = [p[0] * 0.5 + x, y, p[1]];
            }
            t
        })
        .collect()
}

fn viewer(surfaces: Vec<Surface<ModelMaterial>>) -> Viewer<ModelMaterial> {
    let scene = Scene {
        surfaces,
        radius: 4.0,
        ..Default::default()
    };
    let camera = Camera {
        yaw: 0.0,
        pitch: 0.0,
        ..Default::default()
    };
    Viewer::new(Arc::new(scene), camera).edges(false)
}

fn fog() -> Fog {
    Fog {
        colour: RED,
        density: 0.07,
        start: 0.0,
        falloff: 0.0,
    }
}

fn draw(viewer: &Viewer<ModelMaterial>) -> Vec<u8> {
    renderer().render_rgba(viewer, SIZE, SIZE).unwrap()
}

fn at(image: &[u8], x: u32, y: u32) -> [i32; 3] {
    let i = ((y * SIZE + x) * 4) as usize;
    [0, 1, 2].map(|c| i32::from(image[i + c]))
}

fn columns(image: &[u8]) -> Vec<u32> {
    let background = at(image, 0, 0);
    (0..SIZE)
        .filter(|x| at(image, *x, SIZE / 2) != background)
        .collect()
}

fn near_and_far() -> Viewer<ModelMaterial> {
    let opaque = Pbr::default();
    viewer(vec![
        surface(&square(-0.7, -2.5), opaque),
        surface(&square(0.7, 2.5), opaque),
    ])
}

fn two_sides(image: &[u8], placed: &[u8]) -> ([i32; 3], [i32; 3]) {
    let seen = columns(placed);
    let middle = |left: bool| {
        let side: Vec<u32> = seen
            .iter()
            .copied()
            .filter(|x| (*x < SIZE / 2) == left)
            .collect();
        at(image, side[side.len() / 2], SIZE / 2)
    };
    (middle(true), middle(false))
}

#[test]
fn a_far_surface_takes_more_fog_than_a_near_one() {
    let clear = draw(&near_and_far());
    let fogged = draw(&near_and_far().fog(Some(fog())));
    let (a, b) = two_sides(&fogged, &clear);
    let (near, far) = if a[0] < b[0] { (a, b) } else { (b, a) };
    assert!(far[0] > near[0] + 20, "{near:?} {far:?}");
    assert!(far[1] < near[1], "{near:?} {far:?}");
    let (bare, _) = two_sides(&clear, &clear);
    assert!(near[0] > bare[0], "{bare:?} {near:?}");
}

#[test]
fn the_background_turns_the_fog_colour_and_a_climbing_falloff_thins_it() {
    let thick = draw(&near_and_far().fog(Some(fog())));
    let corner = at(&thick, 0, 0);
    assert!(corner[0] > 240 && corner[1] < 50, "{corner:?}");
    let mut seen = near_and_far().fog(Some(Fog {
        falloff: 4.0,
        ..fog()
    }));
    seen.camera.ortho = false;
    let low = draw(&seen);
    let (above, below) = (at(&low, 32, 1), at(&low, 32, SIZE - 2));
    assert!(below[0] > above[0] + 100, "{above:?} {below:?}");
}

#[test]
fn fog_that_starts_past_the_scene_leaves_its_surfaces_alone() {
    let clear = draw(&near_and_far());
    let late = draw(&near_and_far().fog(Some(Fog {
        start: 1.0e4,
        ..fog()
    })));
    assert_eq!(two_sides(&clear, &clear), two_sides(&late, &clear));
}

#[test]
fn fog_off_or_without_density_changes_no_pixel() {
    let clear = draw(&near_and_far());
    for fog in [
        None,
        Some(Fog::default()),
        Some(Fog {
            density: f32::NAN,
            ..fog()
        }),
    ] {
        assert!(draw(&near_and_far().fog(fog)) == clear, "{fog:?}");
    }
}

#[test]
fn glass_in_front_of_a_far_wall_keeps_its_own_distance() {
    let glass = Pbr {
        alpha: AlphaMode::Blend,
        base_alpha: 0.5,
        ..Default::default()
    };
    let wall = || surface(&square(0.0, 3.0), Pbr::default());
    let front = || {
        let mut pane = square(0.0, -3.0);
        for t in &mut pane {
            t.1 = [0.1, 0.2, 0.9];
        }
        surface(&pane, glass)
    };
    let both = || viewer(vec![wall(), front()]);
    let red = |v: Viewer<ModelMaterial>| at(&draw(&v.fog(Some(fog()))), 32, 32)[0];
    let seen_through = red(both());
    let wall_alone = red(viewer(vec![wall()]));
    assert!(seen_through < wall_alone - 5, "{seen_through} {wall_alone}");
    assert_ne!(
        at(&draw(&both()), 32, 32),
        at(&draw(&viewer(vec![wall()])), 32, 32)
    );
}

#[test]
fn lines_take_fog_by_their_own_distance() {
    let lines = |y: f32| {
        let mut v = viewer(Vec::new());
        v.scene = Arc::new(Scene {
            lines: vec![Lines {
                segments: vec![[[-2.0, y, 0.0], [2.0, y, 0.0]]],
                colour: [0.0, 1.0, 0.0],
                material: ModelMaterial::default(),
                group: 0,
                width: 8.0,
            }],
            radius: 4.0,
            ..Default::default()
        });
        v.edges(true).fog(Some(fog()))
    };
    let near = at(&draw(&lines(-3.0)), 32, 32);
    let far = at(&draw(&lines(3.0)), 32, 32);
    assert!(
        far[0] > near[0] + 20 && far[1] < near[1],
        "{near:?} {far:?}"
    );
}

#[test]
fn a_traced_frame_is_fogged_by_distance_too() {
    let mut r = renderer();
    if !r.traces() {
        return;
    }
    let traced = |v: Viewer<ModelMaterial>| v.trace(Some(Trace::default()));
    let clear = r.render_rgba(&traced(near_and_far()), SIZE, SIZE).unwrap();
    let fogged = r
        .render_rgba(&traced(near_and_far().fog(Some(fog()))), SIZE, SIZE)
        .unwrap();
    let (a, b) = two_sides(&fogged, &clear);
    assert!((a[0] - b[0]).abs() > 20, "{a:?} {b:?}");
    let corner = at(&fogged, 0, 0);
    assert!(corner[0] > 240 && corner[1] < 50, "{corner:?}");
}
