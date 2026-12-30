use glasswork_3d::Surface;

#[test]
fn an_ellipsoid_lies_on_its_axes_and_is_wound_outwards() {
    let axes = [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 3.0]];
    let made: Surface = Surface::ellipsoid([0.0; 3], axes, [1.0; 3], ());
    for (corners, normals) in made.positions.chunks(3).zip(made.normals.chunks(3)) {
        let [a, b, c] = [0, 1, 2].map(|i| glam::Vec3::from(corners[i]));
        let out = glam::Vec3::from(normals[0]) + glam::Vec3::from(normals[2]);
        assert!((b - a).cross(c - a).dot(out) > 0.0, "{a} {b} {c}");
        assert!(((a / glam::Vec3::new(1.0, 2.0, 3.0)).length() - 1.0).abs() < 1e-4);
    }
}

#[test]
fn a_cuboid_has_six_faces_wound_outwards() {
    let axes = [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 3.0]];
    let made: Surface = Surface::cuboid([5.0, 0.0, 0.0], axes, [1.0; 3], ());
    assert_eq!(made.positions.len(), 36);
    for (corners, normals) in made.positions.chunks(3).zip(made.normals.chunks(3)) {
        let [a, b, c] = [0, 1, 2].map(|i| glam::Vec3::from(corners[i]));
        let normal = glam::Vec3::from(normals[0]);
        assert!((normal.length() - 1.0).abs() < 1e-5);
        assert!((b - a).cross(c - a).dot(normal) > 0.0);
        assert!((a - glam::Vec3::new(5.0, 0.0, 0.0)).dot(normal) > 0.0);
    }
}
