use super::gpu_tests::{live_target, renderer};
use super::levels::tests::ball;
use super::*;

const SIZE: u32 = 128;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Paint {
    double_sided: bool,
}

impl Material for Paint {
    fn double_sided(&self) -> bool {
        self.double_sided
    }
}

fn painted(surface: Surface, group: usize) -> Surface<Paint> {
    Surface {
        positions: surface.positions,
        normals: surface.normals,
        colour: surface.colour,
        group,
        ..Default::default()
    }
}

fn floor(half: f32, z: f32) -> Surface<Paint> {
    let [a, b, c, d] = [[-half, -half], [half, -half], [half, half], [-half, half]]
        .map(|[x, y]: [f32; 2]| [x, y, z]);
    Surface {
        positions: vec![a, b, c, a, c, d],
        normals: vec![[0.0, 0.0, 1.0]; 6],
        colour: [0.8; 3],
        ..Default::default()
    }
}

fn scene(surfaces: Vec<Surface<Paint>>, radius: f32) -> Arc<Scene<Paint>> {
    Arc::new(Scene {
        surfaces,
        radius,
        ..Default::default()
    })
}

fn low_sun() -> Style {
    Style {
        lighting: Lighting {
            key: Light {
                azimuth: 0.0,
                elevation: 0.5,
                ..Light::KEY
            },
            follow: false,
            ..Lighting::STUDIO
        },
        ..Style::default()
    }
}

fn from_above(zoom: f32) -> Camera {
    Camera {
        yaw: 0.0,
        pitch: 1.5,
        zoom,
        ..Camera::default()
    }
}

fn shot(viewer: &Viewer<Paint>) -> (Vec<u8>, Drawn, Option<u32>) {
    let mut r = renderer();
    let image = r.render_rgba(viewer, SIZE, SIZE).expect("a frame");
    (image, r.last_drawn(), r.occluded_batches())
}

fn furthest(a: &[u8], b: &[u8]) -> u8 {
    let pairs = a.iter().zip(b);
    pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

fn only(change: impl FnOnce(&mut Culling)) -> Culling {
    let mut rules = Culling::OFF;
    change(&mut rules);
    rules
}

#[test]
fn a_mesh_off_camera_is_not_drawn_but_its_shadow_stays() {
    let light = low_sun();
    let toward = {
        let bare = scene(vec![floor(4.0, 0.0)], 1.0);
        let view = view(&*bare, &from_above(2.0), point(SIZE as f32, SIZE as f32));
        light.lighting.direction(&light.lighting.key, &view)
    };
    let away = scale(toward, 1.2 / toward[2].max(0.1));
    let caster = painted(ball(16, 0.25, away), 1);
    let both = scene(vec![floor(4.0, 0.0), caster], 1.0);
    let viewer = Viewer::new(both, from_above(2.0)).style(light);
    let (with, drawn, _) = shot(&viewer);
    assert_eq!((drawn.batches, drawn.batches_skipped), (1, 1), "{drawn:?}");
    assert!(drawn.shadow_batches > 0);
    let (all, _, _) = shot(&viewer.clone().culling(Culling::OFF));
    assert_eq!(furthest(&with, &all), 0);
    let hidden = viewer.looks(vec![Look::default(), Look::HIDDEN]);
    let (without, _, _) = shot(&hidden);
    assert!(furthest(&with, &without) > 30, "the shadow is in view");
}

fn crowd() -> Viewer<Paint> {
    let mut surfaces = vec![floor(3.0, -0.6)];
    for i in 0..5 {
        for j in 0..5 {
            let at = [i as f32 - 2.0, j as f32 - 2.0, 0.0];
            surfaces.push(painted(ball(12, 0.45, at), surfaces.len()));
        }
    }
    let camera = Camera {
        yaw: 0.02,
        pitch: 0.05,
        ortho: false,
        ..Camera::default()
    };
    Viewer::new(scene(surfaces, 2.0), camera).style(low_sun())
}

const TILES: usize = 24;

fn tiled(moved: bool) -> Viewer<Paint> {
    let (mut surfaces, mut lines, mut looks) = (Vec::new(), Vec::new(), Vec::new());
    let shift = |p: V3, at: V3| if moved { p } else { add(p, at) };
    let mut add_look = |at: V3| {
        if moved {
            let mut look = Look::default();
            look.placement[12..15].copy_from_slice(&at);
            looks.push(look);
        }
        looks.len().saturating_sub(1)
    };
    for i in 0..TILES * TILES {
        let [x, y] = [i % TILES, i / TILES].map(|v| (v as f32 - TILES as f32 * 0.5) * 0.125);
        let group = add_look([x, y, 0.0]);
        let mut tile = floor(0.05, 0.0);
        tile.group = group;
        tile.colour = [i % 3, i % 5, i % 7].map(|v| 0.2 + v as f32 * 0.1);
        tile.positions = tile
            .positions
            .iter()
            .map(|p| shift(*p, [x, y, 0.0]))
            .collect();
        surfaces.push(tile);
    }
    for y in [-0.75, 0.75] {
        let at = [0.0, y, 0.25];
        lines.push(Lines {
            segments: vec![[[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]].map(|p| shift(p, at))],
            colour: [0.9, 0.1, 0.1],
            width: 3.0,
            group: add_look(at),
            ..Default::default()
        });
    }
    let scene = Scene {
        surfaces,
        lines,
        radius: 1.6,
        ..Default::default()
    };
    Viewer::new(Arc::new(scene), from_above(1.0)).looks(looks)
}

pub(crate) fn each_of_many_batches_keeps_its_own_look(r: &mut Renderer3d) {
    for effects in [Effects::NONE, Effects::HIGH] {
        let mut shot = |moved| {
            let viewer = tiled(moved).effects(effects);
            let image = r.render_rgba(&viewer, SIZE, SIZE).expect("a frame");
            (image, r.last_drawn())
        };
        let (baked, one) = shot(false);
        let (placed, many) = shot(true);
        assert_eq!((one.batches, many.batches), (1, (TILES * TILES) as u32));
        let off = furthest(&baked, &placed);
        assert!(off <= 2, "{off} off, {many:?}");
    }
}

#[test]
fn batches_in_different_pages_of_the_draw_table_keep_their_own_look() {
    each_of_many_batches_keeps_its_own_look(&mut renderer());
}

#[test]
fn small_batches_that_share_their_state_become_few_draws() {
    let (_, drawn, _) = shot(&tiled(true).effects(Effects::HIGH));
    let asked = drawn.batches + drawn.shadow_batches;
    assert!(drawn.draw_calls * 20 < asked, "{drawn:?}");
}

#[test]
fn an_unseen_batch_between_two_seen_ones_is_left_out_of_their_draw() {
    let viewer = tiled(true).effects(Effects::NONE);
    let mut looks: Vec<Look> = (0..TILES * TILES + 2).map(|i| viewer.look(i)).collect();
    looks[TILES * TILES / 2 + TILES / 2] = Look::HIDDEN;
    let (all, _, _) = shot(&viewer);
    let (holed, drawn, _) = shot(&viewer.looks(looks));
    assert_eq!(drawn.batches as usize, TILES * TILES - 1);
    assert!(furthest(&all, &holed) > 30, "the tile is in view");
}

#[test]
fn every_rule_leaves_the_picture_as_it_was() {
    let viewer = crowd();
    let (plain, _, _) = shot(&viewer.clone().culling(Culling::OFF));
    let rules = [
        ("frustum", only(|r| r.frustum = true)),
        ("back faces", only(|r| r.back_faces = true)),
        ("order", only(|r| r.front_to_back = true)),
        ("shared vertices", only(|r| r.shared_vertices = true)),
        ("prepass", only(|r| r.prepass = When::Always)),
        ("occlusion", only(|r| r.occlusion = When::Always)),
        (
            "all but levels",
            Culling {
                levels: false,
                prepass: When::Always,
                occlusion: When::Always,
                ..Culling::default()
            },
        ),
    ];
    for (name, rules) in rules {
        let (image, drawn, _) = shot(&viewer.clone().culling(rules));
        assert_eq!(furthest(&plain, &image), 0, "{name} {drawn:?}");
    }
}

#[test]
fn meshes_behind_others_are_found_hidden() {
    let rules = only(|r| r.occlusion = When::Always);
    let (_, drawn, hidden) = shot(&crowd().culling(rules));
    assert!(drawn.occlusion, "{drawn:?}");
    assert!(hidden > Some(0), "{hidden:?}");
}

#[test]
fn detail_behind_a_wall_is_skipped_and_the_picture_stays() {
    let wall = {
        let mut wall = painted(ball(4, 1.6, [0.0, -2.0, 0.0]), 0);
        for p in &mut wall.positions {
            p[1] = -2.0 + (p[1] + 2.0) * 0.2;
        }
        wall
    };
    let surfaces = vec![
        wall,
        painted(ball(48, 0.3, [0.0; 3]), 1),
        painted(ball(48, 0.3, [0.3, 1.0, 0.0]), 2),
    ];
    let camera = Camera {
        yaw: 0.0,
        pitch: 0.0,
        ortho: false,
        ..Camera::default()
    };
    let viewer = Viewer::new(scene(surfaces, 2.0), camera);
    assert!(!shot(&viewer).1.occlusion, "too small a scene to pay for");
    let asked = viewer.clone().culling(Culling {
        occlusion: When::Always,
        ..Culling::default()
    });
    let (image, drawn, hidden) = shot(&asked);
    assert!(drawn.occlusion, "{drawn:?}");
    assert_eq!(hidden, Some(2));
    let (plain, _, _) = shot(&viewer.clone().culling(Culling::OFF));
    assert_eq!(furthest(&plain, &image), 0);
    let high = asked.effects(Effects::HIGH);
    let (image, drawn, _) = shot(&high);
    let (main, depth, buffers) = (2, 2, 2);
    assert!(
        drawn.conditional_draws >= main + depth + buffers,
        "{drawn:?}"
    );
    let (plain, _, _) = shot(&high.culling(Culling::OFF));
    assert_eq!(furthest(&plain, &image), 0);
}

#[test]
fn only_meshes_some_pass_draws_get_uniforms_and_each_keeps_its_own() {
    let mut away = painted(ball(12, 0.4, [50.0, 0.0, 0.0]), 0);
    away.colour = [0.0, 1.0, 0.0];
    let surfaces = vec![away, painted(ball(12, 0.8, [0.0; 3]), 1)];
    let viewer = Viewer::new(scene(surfaces, 1.0), Camera::default()).effects(Effects::NONE);
    let (image, drawn, _) = shot(&viewer);
    assert_eq!(drawn.uniforms, 1, "{drawn:?}");
    let (plain, all, _) = shot(&viewer.culling(Culling::OFF));
    assert_eq!(all.uniforms, 2);
    assert_eq!(furthest(&plain, &image), 0);
}

#[test]
fn back_faces_are_dropped_only_where_they_can_never_be_seen() {
    let rules = only(|r| r.back_faces = true);
    let whole = painted(ball(12, 0.8, [0.0; 3]), 0);
    let mut open = whole.clone();
    open.positions.truncate(open.positions.len() / 2 / 3 * 3);
    let two_sided = Surface {
        material: Paint { double_sided: true },
        ..whole.clone()
    };
    let mirror = Look {
        placement: {
            let mut flipped = IDENTITY;
            flipped[0] = -1.0;
            flipped
        },
        ..Look::default()
    };
    let glass = Look {
        opacity: 0.5,
        ..Look::default()
    };
    let cases = [
        ("closed", whole.clone(), Look::default(), 1),
        ("open", open, Look::default(), 0),
        ("double sided", two_sided, Look::default(), 0),
        ("mirrored", whole.clone(), mirror, 0),
        ("see through", whole.clone(), glass, 0),
    ];
    for (name, surface, look, wanted) in cases {
        let viewer = Viewer::new(scene(vec![surface], 1.0), Camera::default()).looks(vec![look]);
        let (image, drawn, _) = shot(&viewer.clone().culling(rules));
        assert_eq!(drawn.one_sided, wanted, "{name}");
        let (plain, _, _) = shot(&viewer.culling(Culling::OFF));
        assert_eq!(furthest(&plain, &image), 0, "{name}");
    }
    let whole = scene(vec![whole], 1.0);
    let cut = Viewer::new(whole, Camera::default()).cut(Some(Cut {
        normal: [0.0, 0.0, 1.0],
        offset: 0.0,
    }));
    assert_eq!(shot(&cut.culling(rules)).1.one_sided, 0);
}

#[test]
fn a_far_mesh_is_drawn_coarser_and_a_near_one_in_full() {
    let detailed = || scene(vec![painted(ball(96, 0.8, [0.0; 3]), 0)], 1.0);
    let at = |zoom| {
        Viewer::new(
            detailed(),
            Camera {
                zoom,
                ..Camera::default()
            },
        )
    };
    let (far, drawn, _) = shot(&at(0.1));
    assert!(drawn.coarser > 0 && drawn.triangles_skipped > drawn.triangles);
    let (plain, _, _) = shot(&at(0.1).culling(Culling::OFF));
    let changed: u64 = far
        .iter()
        .zip(&plain)
        .map(|(a, b)| a.abs_diff(*b) as u64)
        .sum();
    assert!((changed as f64) < plain.len() as f64 * 0.05, "{changed}");
    let (_, close, _) = shot(&at(20.0));
    assert_eq!(close.coarser, 0, "{close:?}");
}

#[test]
fn authored_levels_draw_only_the_picked_mesh() {
    let scene = Scene {
        surfaces: vec![
            painted(ball(32, 0.8, [0.0; 3]), 0),
            painted(ball(8, 0.8, [0.0; 3]), 0),
        ],
        radius: 1.0,
        levels: vec![vec![
            crate::LevelCut {
                surfaces: vec![0],
                cut: 0.5,
            },
            crate::LevelCut {
                surfaces: vec![1],
                cut: 0.01,
            },
        ]],
        ..Default::default()
    };
    let scene = Arc::new(scene);
    let mut r = renderer();
    let target = live_target(SIZE);
    let near = Viewer::new(
        scene.clone(),
        Camera {
            zoom: 1.0,
            ..Camera::default()
        },
    );
    let far = Viewer::new(
        scene,
        Camera {
            zoom: 0.1,
            ..Camera::default()
        },
    );
    let began = std::time::Instant::now();
    loop {
        let near_drawn = r.render(&near, &target, [SIZE; 2]).expect("a frame").drawn;
        let far_drawn = r.render(&far, &target, [SIZE; 2]).expect("a frame").drawn;
        if near_drawn.triangles != far_drawn.triangles {
            assert!(
                near_drawn.triangles > far_drawn.triangles,
                "near {near_drawn:?} far {far_drawn:?}"
            );
            break;
        }
        assert!(
            began.elapsed().as_secs() < 60,
            "levels never arrived: near {near_drawn:?} far {far_drawn:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn a_live_view_draws_full_detail_until_its_levels_are_ready() {
    let mut r = renderer();
    let target = live_target(SIZE);
    let mut live = |viewer: &Viewer<Paint>| {
        let painted = r.render(viewer, &target, [SIZE; 2]);
        painted.expect("a frame").drawn
    };
    let viewer = Viewer::new(
        scene(vec![painted(ball(96, 0.8, [0.0; 3]), 0)], 1.0),
        Camera {
            zoom: 0.1,
            ..Camera::default()
        },
    );
    let first = live(&viewer);
    assert_eq!((first.coarser, first.triangles_skipped), (0, 0));
    let began = std::time::Instant::now();
    while live(&viewer).coarser == 0 {
        assert!(began.elapsed().as_secs() < 60, "levels never arrived");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
