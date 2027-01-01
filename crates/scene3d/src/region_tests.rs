use super::gpu_tests::renderer;
use super::levels::tests::ball;
use super::*;

const WIDTH: u32 = 1024;
const HEIGHT: u32 = 256;
const SHOWN: u32 = WIDTH / 2;
const ROOM: u32 = 64;

fn viewer(region: Option<Rect>, supersample: u32, fog: Option<Fog>) -> Viewer {
    let [a, b, c, d] =
        [[-9.0, -3.0], [9.0, -3.0], [9.0, 3.0], [-9.0, 3.0]].map(|[x, y]: [f32; 2]| [x, y, -0.4]);
    let floor = Surface {
        positions: vec![a, b, c, a, c, d],
        normals: vec![[0.0, 0.0, 1.0]; 6],
        colour: [0.8; 3],
        ..Default::default()
    };
    let balls = (-6..=6).map(|i| Surface {
        colour: [0.9, 0.5, 0.1],
        group: 1,
        ..ball(16, 0.4, [i as f32 * 0.9, 0.0, 0.0])
    });
    let scene = Scene {
        surfaces: std::iter::once(floor).chain(balls).collect(),
        radius: 2.0,
        ..Default::default()
    };
    let camera = Camera {
        yaw: 0.0,
        pitch: 0.4,
        ortho: false,
        ..Camera::default()
    };
    let light = AreaLight {
        position: [2.0, -2.0, 3.0],
        target: [0.0; 3],
        size: [2.0, 2.0],
        power: 400.0,
        colour: Color::WHITE,
    };
    Viewer::new(Arc::new(scene), camera)
        .effects(Effects {
            bloom: 0.3,
            supersample,
            ..Effects::HIGH
        })
        .area_lights(vec![light])
        .fog(fog)
        .region(region)
}

fn worst(a: &[u8], b: &[u8], columns: std::ops::Range<u32>) -> u8 {
    let row = WIDTH as usize * 4;
    let span = columns.start as usize * 4..columns.end as usize * 4;
    a.chunks(row)
        .zip(b.chunks(row))
        .flat_map(|(a, b)| a[span.clone()].iter().zip(&b[span.clone()]))
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

#[test]
fn a_region_keeps_its_picture_and_skips_shadows_away_from_it() {
    let mut r = renderer();
    let region = Rect {
        x: 0.0,
        y: 0.0,
        w: (SHOWN + ROOM) as f32,
        h: HEIGHT as f32,
    };
    let fog = Fog {
        colour: Color::new(1.0, 0.0, 0.0, 1.0),
        density: 0.05,
        start: 0.0,
        falloff: 0.0,
    };
    for supersample in [1, 2] {
        let mut clear = Vec::new();
        for fog in [None, Some(fog)] {
            let case = format!("{supersample} {fog:?}");
            let mut take = |region| {
                r.render_rgba(&viewer(region, supersample, fog), WIDTH, HEIGHT)
                    .unwrap()
            };
            let whole = take(None);
            let part = take(Some(region));
            assert!(worst(&whole, &part, 0..SHOWN) <= 1, "{case}");
            assert!(worst(&whole, &part, SHOWN + ROOM + 1..WIDTH) > 20, "{case}");
            assert_eq!(take(None), whole, "{case}");
            match fog {
                None => clear = whole,
                Some(_) => assert!(worst(&clear, &whole, 0..SHOWN) > 20, "{case}"),
            }
        }
    }
}
