use super::*;
use crate::blend_order::MOST_SORTED;
use crate::finish_tests::{lamp, viewer};
use crate::gpu_tests::renderer;

const SIZE: u32 = 128;
const RED: V3 = [0.9, 0.05, 0.05];
const BLUE: V3 = [0.05, 0.05, 0.9];

pub(crate) type Triangle = ([V3; 3], V3);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Glass {
    Blended,
    Faded,
    TwoMaterials,
}

pub(crate) fn pane(colour: V3, columns: usize, height: impl Fn(f32) -> f32) -> Vec<Triangle> {
    let edge = |i: usize| i as f32 / columns as f32 * 2.0 - 1.0;
    (0..columns)
        .flat_map(|i| {
            let corners = [
                (edge(i), -1.0),
                (edge(i + 1), -1.0),
                (edge(i + 1), 1.0),
                (edge(i), 1.0),
            ]
            .map(|(x, y): (f32, f32)| [x, y, height(x)]);
            [[0, 1, 2], [0, 2, 3]].map(|t| (t.map(|k| corners[k]), colour))
        })
        .collect()
}

fn crossing(columns: usize) -> Vec<Triangle> {
    let mut all = pane(RED, columns, |x| x * 0.5);
    all.extend(pane(BLUE, columns, |x| x * -0.5));
    all
}

fn nested() -> Vec<Triangle> {
    let mut all = pane(RED, 1, |_| 0.4);
    all.extend(pane(BLUE, 1, |_| 0.2));
    all.extend(pane(RED, 1, |_| -0.2));
    all.extend(pane(BLUE, 1, |_| -0.4));
    all
}

pub(crate) fn surface(triangles: &[Triangle], pbr: Pbr) -> Surface<ModelMaterial> {
    Surface {
        positions: triangles.iter().flat_map(|t| t.0).collect(),
        normals: vec![[0.0, 0.0, 1.0]; triangles.len() * 3],
        colours: triangles.iter().flat_map(|t| [t.1; 3]).collect(),
        material: ModelMaterial {
            pbr,
            tinted: true,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn glass(kind: Glass, triangles: &[Triangle]) -> Viewer<ModelMaterial> {
    let blended = |roughness| Pbr {
        alpha: AlphaMode::Blend,
        base_alpha: 0.5,
        roughness,
        ..Default::default()
    };
    let (red, blue): (Vec<Triangle>, Vec<Triangle>) =
        triangles.iter().partition(|(_, colour)| *colour == RED);
    let surfaces = match kind {
        Glass::Blended => vec![surface(triangles, blended(0.5))],
        Glass::Faded => vec![surface(triangles, Pbr::default())],
        Glass::TwoMaterials if triangles[0].1 == RED => {
            vec![surface(&red, blended(0.5)), surface(&blue, blended(0.6))]
        }
        Glass::TwoMaterials => vec![surface(&blue, blended(0.6)), surface(&red, blended(0.5))],
    };
    let opacity = if kind == Glass::Faded { 0.5 } else { 1.0 };
    viewer(surfaces, Vec::new())
        .style(lamp(1.2, 0.05))
        .effects(Effects::NONE)
        .looks(vec![Look {
            opacity,
            ..Look::default()
        }])
}

fn shuffles(triangles: &[Triangle]) -> [Vec<Triangle>; 3] {
    let count = triangles.len();
    let stride = (count / 2 + 1..)
        .find(|s| (2..=count).all(|d| !s.is_multiple_of(d) || !count.is_multiple_of(d)))
        .unwrap();
    [
        triangles.to_vec(),
        triangles.iter().rev().copied().collect(),
        (0..count)
            .map(|i| triangles[(i * stride + 1) % count])
            .collect(),
    ]
}

fn redness(image: &[u8], x: u32) -> i32 {
    let at = ((SIZE / 2 * SIZE + x) * 4) as usize;
    image[at] as i32 - image[at + 2] as i32
}

pub(crate) fn glass_without_uvs_looks_like_glass_with_them(renderer: &mut Renderer3d) {
    let pbr = Pbr {
        alpha: AlphaMode::Blend,
        base_alpha: 0.5,
        ..Default::default()
    };
    let bare = surface(&pane(RED, 1, |_| 0.0), pbr);
    let mut mapped = bare.clone();
    mapped.uvs = bare.positions.iter().map(|p| [p[0], p[1]]).collect();
    let [bare, mapped] = [bare, mapped].map(|one| {
        let viewer = viewer(vec![one], Vec::new()).effects(Effects::NONE);
        renderer.render_rgba(&viewer, SIZE, SIZE).unwrap()
    });
    let most = bare.iter().zip(&mapped).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(most <= Some(1), "channels differ by up to {most:?}");
}

#[test]
fn a_surface_without_uvs_samples_its_maps_like_one_with_them() {
    glass_without_uvs_looks_like_glass_with_them(&mut renderer());
}

pub(crate) fn glass_ignores_triangle_order(renderer: &mut Renderer3d) {
    for kind in [Glass::Blended, Glass::Faded, Glass::TwoMaterials] {
        for culling in [Culling::default(), Culling::OFF] {
            let mut drawn = |triangles: &[Triangle]| {
                let viewer = glass(kind, triangles).culling(culling);
                renderer.render_rgba(&viewer, SIZE, SIZE).unwrap()
            };
            for scene in [crossing(1), crossing(2), crossing(8), nested()] {
                let count = scene.len();
                let [first, others @ ..] = shuffles(&scene).map(|order| drawn(&order));
                for other in others {
                    let off = first.iter().zip(&other).filter(|(a, b)| a != b).count();
                    let most = first.iter().zip(&other).map(|(a, b)| a.abs_diff(*b)).max();
                    assert_eq!(
                        off, 0,
                        "{kind:?}, {count} triangles, most {most:?}, {culling:?}"
                    );
                }
            }
            for order in shuffles(&crossing(8)) {
                let image = drawn(&order);
                let (left, right) = (redness(&image, SIZE * 3 / 8), redness(&image, SIZE * 5 / 8));
                assert!(
                    left < -20 && right > 20,
                    "{kind:?}: the near pane shows {left} and {right}"
                );
            }
            for order in shuffles(&nested()) {
                let near = redness(&drawn(&order), SIZE / 2);
                assert!(near > 20, "{kind:?}: the near pane shows {near}");
            }
        }
    }
}

#[test]
fn a_mesh_over_the_limit_keeps_batch_order_and_the_small_panes_are_still_sorted() {
    let small = crossing(8);
    let large = pane(BLUE, MOST_SORTED / 2 + 1, |_| -0.6);
    let blended = |roughness| Pbr {
        alpha: AlphaMode::Blend,
        base_alpha: 0.5,
        roughness,
        ..Default::default()
    };
    let mut renderer = renderer();
    let mut drawn = |small: &[Triangle]| {
        let surfaces = vec![surface(small, blended(0.5)), surface(&large, blended(0.6))];
        let both = viewer(surfaces, Vec::new())
            .effects(Effects::NONE)
            .culling(Culling::OFF);
        let image = renderer.render_rgba(&both, SIZE, SIZE).unwrap();
        assert_eq!(renderer.last_drawn().triangles_sorted, small.len() as u32);
        image
    };
    let [first, others @ ..] = shuffles(&small).map(|order| drawn(&order));
    assert!(others.iter().all(|other| *other == first));
}

#[test]
fn crossing_and_nested_glass_looks_the_same_whatever_order_its_triangles_are_in() {
    glass_ignores_triangle_order(&mut renderer());
}
