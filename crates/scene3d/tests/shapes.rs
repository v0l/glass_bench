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
