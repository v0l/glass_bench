use crate::point_light::{Kind, PointLight};
use crate::{Up, V3};
use glasswork_core::geom::Color;
use std::f32::consts::{FRAC_PI_4, PI};

const WHITE: Color = Color::WHITE;

fn at(position: V3) -> PointLight {
    PointLight::new(position, WHITE, 4.0).range(4.0)
}

#[test]
fn falloff_fades_with_distance_and_stops_at_range() {
    let light = at([0.0, 0.0, 0.0]);
    let near = light.falloff([1.0, 0.0, 0.0]);
    let far = light.falloff([2.0, 0.0, 0.0]);
    assert!(near > far, "{near} > {far}");
    assert!(near.is_finite() && far.is_finite());
    assert_eq!(light.falloff([4.0, 0.0, 0.0]), 0.0);
    assert_eq!(light.falloff([100.0, 0.0, 0.0]), 0.0);
    assert_eq!(light.falloff([0.0, 0.0, 0.0]), 1.0);
}

#[test]
fn falloff_with_softness_holds_then_fades() {
    let hold = at([0.0, 0.0, 0.0]).softness(0.0);
    assert_eq!(hold.falloff([3.0, 0.0, 0.0]), 0.0625);
    let soft = at([0.0, 0.0, 0.0]).softness(1.0);
    assert!(
        soft.falloff([3.0, 0.0, 0.0]) > hold.falloff([3.0, 0.0, 0.0]),
        "a softer light keeps more at the edge"
    );
}

#[test]
fn a_point_light_is_shining_until_it_goes_out() {
    let light = at([1.0, 2.0, 3.0]);
    assert_eq!(light.kind(), Kind::Point);
    assert!(light.shines());
    assert_eq!(light.cone([5.0, 5.0, 5.0]), 1.0);
    let out = PointLight::new([0.0, 0.0, 0.0], WHITE, 0.0).range(4.0);
    assert!(!out.shines());
    let short = at([0.0, 0.0, 0.0]).range(0.0);
    assert!(!short.shines());
}

#[test]
fn cone_is_full_inside_and_dark_outside() {
    let light = at([0.0, 0.0, 0.0]).spot([0.0, 0.0, 1.0], 0.0, FRAC_PI_4);
    assert_eq!(light.kind(), Kind::Spot);
    assert!(light.shines());
    assert_eq!(light.cone([0.0, 0.0, 1.0]), 1.0);
    assert_eq!(
        light.cone([1.0, 0.0, 0.0]),
        0.0,
        "sideways is outside a 45 degree cone"
    );
    assert_eq!(light.cone([0.0, 0.0, -1.0]), 0.0, "behind the light");
}

#[test]
fn cone_edge_fades_between_inner_and_outer() {
    let light = at([0.0, 0.0, 0.0]).spot([0.0, 0.0, 1.0], 0.2, 0.6);
    let mid = light.cone(norm_([0.0, 0.35, 1.0]));
    assert!(mid > 0.0 && mid < 1.0, "the edge fades, got {mid}");
    let inner = light.cone(norm_([0.0, 0.1, 1.0]));
    let outer = light.cone(norm_([0.0, 0.7, 1.0]));
    assert!(inner > mid, "{inner} > {mid}");
    assert!(mid > outer, "{mid} > {outer}");
    assert_eq!(outer, 0.0);
}

fn norm_(v: V3) -> V3 {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / len, v[1] / len, v[2] / len]
}

#[test]
fn spot_cone_angles_are_clamped_into_order() {
    let light = at([0.0, 0.0, 0.0]).spot([0.0, 0.0, 1.0], 1.0, PI * 4.0);
    let spot = light.spot.unwrap();
    assert!(spot.inner <= spot.outer);
    assert!(spot.outer <= PI);
    let degenerate = at([0.0, 0.0, 0.0]).spot([0.0, 0.0, 1.0], 0.5, 0.5);
    assert_eq!(degenerate.cone([0.0, 0.0, 1.0]), 1.0);
}

#[test]
fn axes_point_along_the_spot() {
    let light = at([1.0, 0.0, 0.0]).spot([1.0, 0.0, 1.0], 0.1, 0.4);
    let [across, up, toward] = light.axes_in(Up::default());
    assert!(toward[2] > 0.99, "{toward:?}");
    assert!(across.iter().all(|v| v.abs() <= 1.0));
    assert!(up.iter().all(|v| v.abs() <= 1.0));
    let point = at([0.0, 0.0, 0.0]);
    let axes = point.axes_in(Up::default());
    assert!(axes[0].iter().all(|v| v.abs() <= 1.0), "{axes:?}");
}

#[test]
fn a_point_light_becomes_an_area_light_of_its_own_size() {
    let light = at([0.0, 1.0, 0.0]).spot([0.0, 1.0, 2.0], 0.1, 0.3);
    let area = light.to_area();
    assert_eq!(area.position, light.position);
    assert_eq!(area.size, [light.range, light.range]);
    assert_eq!(area.target, [0.0, 1.0, 2.0]);
    assert!(area.radiance().iter().any(|v| *v > 0.0));
}
