use glasswork_3d::Surface;

fn assert_outward_unit(surface: &Surface, centre: [f32; 3]) {
    assert_eq!(surface.normals.len(), surface.positions.len());
    for (corners, normals) in surface.positions.chunks(3).zip(surface.normals.chunks(3)) {
        let [a, b, c] = [0, 1, 2].map(|i| glam::Vec3::from(corners[i]));
        let face = (b - a).cross(c - a);
        assert!(face.length() > 0.0, "degenerate triangle {a} {b} {c}");
        let normal = glam::Vec3::from(normals[0]);
        assert!(
            (normal.length() - 1.0).abs() < 1e-5,
            "normal {normal} not unit"
        );
        assert!(
            face.dot(normal) > 0.0,
            "normal {normal} against winding {a} {b} {c}"
        );
        let centroid = (a + b + c) / 3.0 - glam::Vec3::from(centre);
        assert!(
            face.dot(centroid) > 0.0,
            "triangle wound inward {a} {b} {c}"
        );
    }
}

const AXES: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 3.0]];

fn coords(position: [f32; 3], centre: [f32; 3], axes: [[f32; 3]; 3]) -> [f32; 3] {
    axes.iter()
        .map(|axis| {
            let unit = glam::Vec3::from(*axis).normalize();
            (glam::Vec3::from(position).dot(unit) - glam::Vec3::from(centre).dot(unit))
                / glam::Vec3::from(*axis).length()
        })
        .collect::<Vec<f32>>()
        .try_into()
        .unwrap()
}

fn assert_within(surface: &Surface, centre: [f32; 3], axes: [[f32; 3]; 3]) {
    for position in &surface.positions {
        for along in coords(*position, centre, axes) {
            assert!(
                along.abs() <= 1.0 + 1e-4,
                "position {position:?} outside asked extents"
            );
        }
    }
}

fn assert_height(surface: &Surface, centre: [f32; 3], axes: [[f32; 3]; 3]) {
    let mut min = f32::MAX;
    let mut max = f32::NEG_INFINITY;
    for position in &surface.positions {
        let along = coords(*position, centre, axes)[2];
        min = min.min(along);
        max = max.max(along);
    }
    assert!((min + 1.0).abs() < 1e-4, "height min {min}");
    assert!((max - 1.0).abs() < 1e-4, "height max {max}");
}

fn assert_on_ellipsoid(surface: &Surface, centre: [f32; 3], axes: [[f32; 3]; 3]) {
    for position in &surface.positions {
        let c = coords(*position, centre, axes);
        assert!(
            (c[0] * c[0] + c[1] * c[1] + c[2] * c[2] - 1.0).abs() < 1e-4,
            "position {position:?} not on asked ellipsoid"
        );
    }
}

fn assert_ring_on_ellipse(surface: &Surface, centre: [f32; 3], axes: [[f32; 3]; 3]) {
    for position in &surface.positions {
        let c = coords(*position, centre, axes);
        if c[0].abs() + c[1].abs() > 1e-4 {
            assert!(
                (c[0] * c[0] + c[1] * c[1] - 1.0).abs() < 1e-4,
                "ring position {position:?} not on asked ellipse"
            );
        }
    }
}

fn assert_flat_cap(
    surface: &Surface,
    centre: [f32; 3],
    axes: [[f32; 3]; 3],
    at: f32,
    minimum: usize,
) {
    let mut found = 0;
    for (corners, normals) in surface.positions.chunks(3).zip(surface.normals.chunks(3)) {
        let along: Vec<f32> = corners
            .iter()
            .map(|p| coords(*p, centre, axes)[2])
            .collect();
        if along.iter().all(|v| (v - at).abs() < 1e-4) {
            found += 1;
            let normal = glam::Vec3::from(normals[0]);
            let axis = glam::Vec3::from(axes[2]).normalize();
            assert!(
                (normal.dot(axis) * at.signum()) > 0.999,
                "cap normal not outward along asked axis"
            );
        }
    }
    assert!(
        found >= minimum,
        "expected at least {minimum} cap triangles at normalized height {at}, found {found}"
    );
}

#[test]
fn wedge_positions_fill_the_asked_extents() {
    let centre = [1.0, -2.0, 0.5];
    let made: Surface = Surface::wedge(centre, AXES, [1.0; 3], ());
    assert_within(&made, centre, AXES);
    assert_height(&made, centre, AXES);
    for axis in 0..2 {
        let mut min = f32::MAX;
        let mut max = f32::NEG_INFINITY;
        for position in &made.positions {
            let along = coords(*position, centre, AXES)[axis];
            min = min.min(along);
            max = max.max(along);
        }
        assert!((min + 1.0).abs() < 1e-4);
        assert!((max - 1.0).abs() < 1e-4);
    }
}

#[test]
fn prism_positions_fill_the_asked_extents_and_have_flat_caps() {
    for sides in [3, 6] {
        let made: Surface = Surface::prism([0.0; 3], AXES, sides, [1.0; 3], ());
        assert_within(&made, [0.0; 3], AXES);
        assert_height(&made, [0.0; 3], AXES);
        assert_ring_on_ellipse(&made, [0.0; 3], AXES);
        assert_flat_cap(&made, [0.0; 3], AXES, 1.0, sides);
        assert_flat_cap(&made, [0.0; 3], AXES, -1.0, sides);
    }
}

#[test]
fn cone_base_is_flat_and_bounds_match_the_asked_size() {
    for sides in [3, 8] {
        let made: Surface = Surface::cone([0.0; 3], AXES, sides, [1.0; 3], ());
        assert_within(&made, [0.0; 3], AXES);
        assert_height(&made, [0.0; 3], AXES);
        assert_ring_on_ellipse(&made, [0.0; 3], AXES);
        assert_flat_cap(&made, [0.0; 3], AXES, -1.0, sides);
    }
}

#[test]
fn cylinder_positions_fill_the_asked_extents_and_have_flat_caps() {
    let centre = [2.0, 1.0, -1.0];
    let made: Surface = Surface::cylinder(centre, AXES, 7, [1.0; 3], ());
    assert_within(&made, centre, AXES);
    assert_height(&made, centre, AXES);
    assert_ring_on_ellipse(&made, centre, AXES);
    assert_flat_cap(&made, centre, AXES, 1.0, 7);
    assert_flat_cap(&made, centre, AXES, -1.0, 7);
}

#[test]
fn icosphere_positions_fill_the_asked_extents() {
    for detail in [0, 1] {
        let made: Surface = Surface::icosphere([0.0; 3], AXES, detail, [1.0; 3], ());
        assert_within(&made, [0.0; 3], AXES);
        assert_on_ellipsoid(&made, [0.0; 3], AXES);
    }
}

#[test]
fn wedge_is_wound_outwards_with_unit_normals() {
    let made: Surface = Surface::wedge([1.0, -2.0, 0.5], AXES, [1.0; 3], ());
    assert_eq!(made.positions.len(), 8 * 3);
    assert_outward_unit(&made, [1.0, -2.0, 0.5]);
}

#[test]
fn prism_honours_side_count_and_winding() {
    for sides in [3, 4, 6, 12] {
        let made: Surface = Surface::prism([0.0; 3], AXES, sides, [1.0; 3], ());
        assert_eq!(made.positions.len(), 4 * sides * 3);
        assert_outward_unit(&made, [0.0; 3]);
    }
}

#[test]
fn cone_honours_side_count_and_winding() {
    for sides in [3, 5, 8] {
        let made: Surface = Surface::cone([0.0; 3], AXES, sides, [1.0; 3], ());
        assert_eq!(made.positions.len(), 2 * sides * 3);
        assert_outward_unit(&made, [0.0; 3]);
    }
}

#[test]
fn cylinder_matches_prism_shape() {
    let made: Surface = Surface::cylinder([2.0, 1.0, -1.0], AXES, 7, [1.0; 3], ());
    let prism: Surface = Surface::prism([2.0, 1.0, -1.0], AXES, 7, [1.0; 3], ());
    assert_eq!(made.positions, prism.positions);
    assert_outward_unit(&made, [2.0, 1.0, -1.0]);
}

#[test]
fn icosphere_subdivides_and_stays_outwards() {
    let base: Surface = Surface::icosphere([0.0; 3], AXES, 0, [1.0; 3], ());
    assert_eq!(base.positions.len(), 20 * 3);
    assert_outward_unit(&base, [0.0; 3]);
    let detail: Surface = Surface::icosphere([0.0; 3], AXES, 1, [1.0; 3], ());
    assert_eq!(detail.positions.len(), 80 * 3);
    assert_outward_unit(&detail, [0.0; 3]);
}

#[test]
fn flat_shade_gives_one_normal_per_face() {
    let smooth: Surface = Surface::ellipsoid([0.0; 3], AXES, [1.0; 3], ());
    let flat = smooth.clone().flat_shade();
    assert_eq!(flat.normals.len(), flat.positions.len());
    for (corners, normals) in flat.positions.chunks(3).zip(flat.normals.chunks(3)) {
        let [a, b, c] = [0, 1, 2].map(|i| glam::Vec3::from(corners[i]));
        let face = (b - a).cross(c - a);
        assert!((glam::Vec3::from(normals[0]) - face.normalize()).length() < 1e-5);
        assert_eq!(normals[0], normals[1]);
        assert_eq!(normals[1], normals[2]);
    }
    assert!(
        smooth
            .normals
            .iter()
            .zip(flat.normals.iter())
            .any(|(a, b)| a != b)
    );
}
