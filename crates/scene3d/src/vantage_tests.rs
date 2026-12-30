use super::gpu_tests::renderer;
use super::levels::tests::ball;
use super::*;

const SIZE: u32 = 128;

fn floor() -> Surface {
    let [a, b, c, d] =
        [[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]].map(|[x, y]: [f32; 2]| [x, y, -0.5]);
    Surface {
        positions: vec![a, b, c, a, c, d],
        normals: vec![[0.0, 0.0, 1.0]; 6],
        colour: [0.8; 3],
        ..Default::default()
    }
}

fn red_ball(centre: V3) -> Surface {
    Surface {
        colour: [0.9, 0.05, 0.05],
        group: 1,
        ..ball(16, 0.4, centre)
    }
}

fn viewer() -> Viewer {
    let scene = Scene {
        surfaces: vec![floor(), red_ball([0.0; 3]), red_ball([1.2, 1.5, 0.0])],
        radius: 2.0,
        ..Default::default()
    };
    let camera = Camera {
        yaw: 0.4,
        pitch: 0.5,
        ortho: false,
        ..Camera::default()
    };
    Viewer::new(Arc::new(scene), camera)
}

fn size() -> Point {
    point(SIZE as f32, SIZE as f32)
}

fn rect() -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        w: SIZE as f32,
        h: SIZE as f32,
    }
}

fn as_camera(viewer: &Viewer) -> Vantage {
    let view = viewer.view(size());
    Vantage {
        eye: view.eye,
        target: view.target,
        up: [0.0, 0.0, 1.0],
        fov_y: view.fov_y,
        near: view.near,
        far: view.far,
    }
}

fn level() -> Vantage {
    Vantage {
        eye: [0.0, -2.5, 0.0],
        target: [0.0; 3],
        up: [0.0, 0.0, 1.0],
        fov_y: 0.9,
        near: 0.1,
        far: 20.0,
    }
}

fn traced() -> Trace {
    Trace {
        samples: 16,
        ..Trace::default()
    }
}

fn shot(viewer: &Viewer) -> Vec<u8> {
    renderer().render_rgba(viewer, SIZE, SIZE).expect("a frame")
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    let pixels = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
    pixels
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 8))
        .count()
}

fn red(image: &[u8], at: Point) -> bool {
    let start = ((at.y as u32 * SIZE + at.x as u32) * 4) as usize;
    let [r, g, b] = [image[start], image[start + 1], image[start + 2]];
    r > 40 && r > g.saturating_add(30) && r > b.saturating_add(30)
}

fn reds(image: &[u8]) -> usize {
    (0..SIZE * SIZE)
        .filter(|i| {
            red(
                image,
                point((i % SIZE) as f32 + 0.5, (i / SIZE) as f32 + 0.5),
            )
        })
        .count()
}

fn modes() -> [(&'static str, Viewer); 4] {
    [
        ("raster and shadows", viewer()),
        ("no culling", viewer().culling(Culling::OFF)),
        ("traced", viewer().trace(Some(traced()))),
        ("traversal", viewer().mode(RenderMode::Traversal)),
    ]
}

#[test]
fn the_view_is_the_one_placed() {
    let placed = viewer().vantage(Some(level())).view(size());
    assert_eq!(placed.eye, [0.0, -2.5, 0.0]);
    assert_eq!(placed.forward, [0.0, 1.0, 0.0]);
    assert_eq!(placed.right, [1.0, 0.0, 0.0]);
    assert_eq!(placed.up, [0.0, 0.0, 1.0]);
    assert_eq!((placed.near, placed.far, placed.dist), (0.1, 20.0, 2.5));
    assert!((placed.fov_y - 0.9).abs() < 1.0e-6);
    assert!((placed.focal - 64.0 / 0.45f32.tan()).abs() < 1.0e-3);
}

#[test]
fn looking_along_up_still_gives_a_basis() {
    let down = Vantage {
        eye: [0.0, 0.0, 4.0],
        ..level()
    };
    let view = down.view(size());
    assert!((dot(view.right, view.right) - 1.0).abs() < 1.0e-5);
    assert!((dot(view.up, view.up) - 1.0).abs() < 1.0e-5);
    assert!(dot(view.right, view.forward).abs() < 1.0e-5);
}

#[test]
fn an_unusable_vantage_is_refused() {
    let bad = [
        Vantage {
            target: level().eye,
            ..level()
        },
        Vantage {
            fov_y: 0.0,
            ..level()
        },
        Vantage {
            near: 0.0,
            ..level()
        },
        Vantage {
            far: 0.05,
            ..level()
        },
    ];
    for vantage in bad {
        let viewer = viewer().vantage(Some(vantage));
        assert!(viewer.unsupported().is_some(), "{vantage:?}");
        assert!(renderer().render_rgba(&viewer, SIZE, SIZE).is_err());
    }
}

#[test]
fn the_projector_and_pick_use_the_vantage_even_over_an_ortho_camera() {
    let viewer = viewer().camera_at(Camera::default()).vantage(Some(level()));
    let projector = viewer.projector(rect());
    assert!(projector.ortho.is_none());
    assert_eq!(projector.eye, level().eye);
    let at = projector.project([0.0; 3]).unwrap();
    assert!((at.x - 64.0).abs() < 1.0e-3 && (at.y - 64.0).abs() < 1.0e-3);
    let hit = viewer.pick(rect(), at).unwrap();
    assert_eq!(hit.surface, 1);
    assert!((hit.distance - 2.1).abs() < 0.02, "{}", hit.distance);
}

#[test]
fn pick_sees_only_between_near_and_far() {
    let at = point(64.0, 64.0);
    let pick = |near, far| {
        let vantage = Vantage {
            near,
            far,
            ..level()
        };
        viewer()
            .vantage(Some(vantage))
            .pick(rect(), at)
            .map(|hit| hit.distance)
    };
    assert!(pick(0.1, 2.0).is_none());
    assert!((pick(2.5, 20.0).unwrap() - 2.9).abs() < 0.02);
}

#[test]
fn a_vantage_matching_the_camera_draws_the_same_picture_in_every_pass() {
    for (name, viewer) in modes() {
        let placed = viewer.clone().vantage(Some(as_camera(&viewer)));
        let changed = differing(&shot(&viewer), &shot(&placed));
        assert!(changed < 80, "{name}: {changed} pixels differ");
    }
}

#[test]
fn every_pass_draws_from_the_placed_eye() {
    for (name, viewer) in modes() {
        if name == "traversal" {
            continue;
        }
        let viewer = viewer.vantage(Some(level()));
        let image = shot(&viewer);
        let projector = viewer.projector(rect());
        let near = projector.project([0.0; 3]).unwrap();
        let far = projector.project([1.2, 1.5, 0.0]).unwrap();
        assert!(red(&image, near) && red(&image, far), "{name}");
        assert!(!red(&image, point(4.0, 4.0)), "{name}");
    }
}

#[test]
fn every_pass_cuts_at_near_and_far() {
    for (name, viewer) in modes() {
        if name == "traversal" {
            continue;
        }
        let drawn = |near, far| {
            let vantage = Vantage {
                near,
                far,
                ..level()
            };
            reds(&shot(&viewer.clone().vantage(Some(vantage))))
        };
        let both = drawn(0.1, 20.0);
        let close = drawn(0.1, 3.0);
        let distant = drawn(3.0, 20.0);
        assert!(close > 0 && close < both, "{name}: {close} of {both}");
        assert!(distant > 0 && distant < both, "{name}: {distant} of {both}");
        assert!(drawn(0.1, 1.5) < 8, "{name}");
    }
}

#[test]
fn the_traversal_view_stops_at_far() {
    let drawn = |far| {
        let vantage = Vantage { far, ..level() };
        shot(&viewer().mode(RenderMode::Traversal).vantage(Some(vantage)))
    };
    assert!(differing(&drawn(1.5), &drawn(20.0)) > 100);
}

#[test]
fn culling_leaves_a_placed_picture_as_it_was() {
    let inside = Vantage {
        eye: [0.0, -0.8, 0.1],
        target: [1.0, 1.0, 0.0],
        fov_y: 1.3,
        near: 0.05,
        far: 4.0,
        ..level()
    };
    let viewer = viewer().vantage(Some(inside));
    let culled = shot(&viewer);
    let whole = shot(&viewer.clone().culling(Culling::OFF));
    assert!(differing(&culled, &whole) < 8);
}

#[test]
fn a_placed_view_keeps_its_shadows() {
    let above = Vantage {
        eye: [0.0, -2.0, 4.0],
        ..level()
    };
    let lit = viewer().vantage(Some(above));
    let flat = lit.clone().effects(Effects {
        shadows: false,
        ..Effects::default()
    });
    let changed = differing(&shot(&lit), &shot(&flat));
    assert!(changed > 100, "{changed}");
}

#[test]
fn moving_the_vantage_restarts_the_traced_picture() {
    let mut r = renderer();
    let first = viewer().trace(Some(traced())).vantage(Some(level()));
    let moved = first.clone().vantage(Some(Vantage {
        eye: [1.5, -2.5, 0.5],
        ..level()
    }));
    let before = r.render_rgba(&first, SIZE, SIZE).unwrap();
    let after = r.render_rgba(&moved, SIZE, SIZE).unwrap();
    assert!(differing(&before, &after) > 100);
}
