use glasswork_game::Shot;
use glasswork_game::glam::{Vec2, Vec3};

#[test]
fn a_ray_through_the_middle_looks_at_the_target_and_edges_follow_the_lens() {
    let shot = Shot {
        eye: Vec3::new(0.0, 0.0, 4.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: std::f32::consts::FRAC_PI_2,
    };
    let (from, ahead) = shot.ray(Vec2::splat(0.5), 2.0);
    assert_eq!(from, shot.eye);
    assert!(ahead.abs_diff_eq(Vec3::NEG_Z, 1e-6));
    let (_, corner) = shot.ray(Vec2::new(1.0, 0.0), 2.0);
    let at_one = corner / -corner.z;
    assert!(at_one.abs_diff_eq(Vec3::new(2.0, 1.0, -1.0), 1e-5));
}
