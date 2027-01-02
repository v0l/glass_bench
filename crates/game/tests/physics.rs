#![cfg(feature = "physics")]

use glasswork_game::glam::{Quat, Vec3};
use glasswork_game::physics::{Body, ContactEvent, Physics, TickHook, TriggerEvent};
use glasswork_game::{Camera, Orbit, Smoothing, Subject};

const HALF: Vec3 = Vec3::splat(0.5);

fn floored() -> Physics {
    let mut world = Physics::default();
    world.add_static(
        Vec3::new(0.0, -0.5, 0.0),
        Quat::IDENTITY,
        Vec3::new(20.0, 0.5, 20.0),
    );
    world
}

fn run(world: &mut Physics, seconds: f32) {
    for _ in 0..(seconds * 60.0) as u32 {
        world.advance(world.step());
    }
}

fn at(world: &Physics, body: Body) -> Vec3 {
    world.pose(body).expect("body").translation
}

fn stack(world: &mut Physics, count: u32) -> Vec<Body> {
    (0..count)
        .map(|i| {
            let y = 0.6 + i as f32 * 1.1;
            world.add_box(Vec3::new(0.0, y, 0.0), Quat::IDENTITY, HALF)
        })
        .collect()
}

#[test]
fn a_falling_cube_comes_to_rest_on_the_floor() {
    let mut world = floored();
    let cube = world.add_box(Vec3::new(0.0, 5.0, 0.0), Quat::IDENTITY, HALF);
    run(&mut world, 4.0);
    let rest = at(&world, cube);
    assert!((rest.y - 0.5).abs() < 0.02, "{rest}");
    run(&mut world, 1.0);
    assert!(at(&world, cube).distance(rest) < 0.001);
}

#[test]
fn cubes_stack_and_stay_stacked() {
    let mut world = floored();
    let cubes = stack(&mut world, 6);
    run(&mut world, 6.0);
    for (i, cube) in cubes.iter().enumerate() {
        let p = at(&world, *cube);
        assert!((p.y - (0.5 + i as f32)).abs() < 0.05, "cube {i} {p}");
        assert!(p.x.abs() < 0.05 && p.z.abs() < 0.05, "cube {i} {p}");
    }
}

#[test]
fn a_shoved_cube_slides_pushes_another_and_stops() {
    let mut world = floored();
    let first = world.add_box(Vec3::new(0.0, 0.5, 0.0), Quat::IDENTITY, HALF);
    let second = world.add_box(Vec3::new(2.0, 0.5, 0.0), Quat::IDENTITY, HALF);
    world.set_velocity(first, Vec3::new(7.0, 0.0, 0.0));
    run(&mut world, 3.0);
    let (a, b) = (at(&world, first), at(&world, second));
    assert!(a.x > 0.5, "{a}");
    assert!(b.x > 2.2, "{b}");
    assert!(b.x - a.x > 0.99, "{a} {b}");
}

#[test]
fn a_fast_cube_does_not_pass_through_a_thin_wall() {
    for speed in [10.0, 40.0, 120.0] {
        let mut world = floored();
        world.add_static(
            Vec3::new(5.0, 2.0, 0.0),
            Quat::IDENTITY,
            Vec3::new(0.02, 2.0, 4.0),
        );
        let cube = world.add_box(Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY, Vec3::splat(0.2));
        world.set_velocity(cube, Vec3::new(speed, 0.0, 0.0));
        for _ in 0..120 {
            world.advance(world.step());
            let p = at(&world, cube);
            assert!(p.x < 5.0, "{speed} m/s went through: {p}");
        }
    }
}

#[test]
fn a_fast_fall_does_not_pass_through_a_thin_floor() {
    let mut world = Physics::default();
    world.add_static(Vec3::ZERO, Quat::IDENTITY, Vec3::new(5.0, 0.01, 5.0));
    let cube = world.add_box(Vec3::new(0.0, 60.0, 0.0), Quat::IDENTITY, Vec3::splat(0.25));
    run(&mut world, 6.0);
    assert!(
        (at(&world, cube).y - 0.26).abs() < 0.02,
        "{}",
        at(&world, cube)
    );
}

#[test]
fn a_character_cannot_walk_through_a_wall() {
    for speed in [2.0, 8.0, 200.0] {
        let mut world = floored();
        world.add_static(
            Vec3::new(3.0, 2.0, 0.0),
            Quat::IDENTITY,
            Vec3::new(0.05, 2.0, 4.0),
        );
        let hero = world.add_character(Vec3::new(0.0, 0.91, 0.0), 0.5, 0.4);
        world.walk(hero, Vec3::new(speed, -2.0, 0.0));
        run(&mut world, 3.0);
        let p = at(&world, hero);
        assert!(p.x < 2.56, "{speed} m/s: {p}");
        assert!(p.x > 2.4, "{speed} m/s stopped short: {p}");
        assert!(p.y > 0.85, "{speed} m/s sank: {p}");
        assert!(world.grounded(hero));
    }
}

#[test]
fn a_character_pushes_a_cube_without_entering_it() {
    let mut world = floored();
    let cube = world.add_box(Vec3::new(2.0, 0.5, 0.0), Quat::IDENTITY, HALF);
    let hero = world.add_character(Vec3::new(0.0, 0.91, 0.0), 0.5, 0.4);
    world.walk(hero, Vec3::new(2.0, -2.0, 0.0));
    run(&mut world, 3.0);
    let (h, c) = (at(&world, hero), at(&world, cube));
    assert!(c.x > 2.5, "cube not pushed: {c}");
    assert!(c.x - h.x > 0.85, "{h} {c}");
}

fn outcome(frame_rate: u32) -> Vec<Vec3> {
    let mut world = floored();
    let cubes = stack(&mut world, 4);
    world.set_velocity(cubes[3], Vec3::new(3.0, 0.0, 1.0));
    let dt = 1.0 / frame_rate as f32;
    for _ in 0..frame_rate * 2 {
        world.advance(dt);
    }
    assert_eq!(world.steps(), 120, "{frame_rate} Hz");
    cubes
        .iter()
        .map(|c| world.current(*c).expect("body").translation)
        .collect()
}

#[test]
fn the_result_does_not_depend_on_the_frame_rate() {
    let reference = outcome(60);
    for rate in [20, 30, 60, 90, 144, 240] {
        assert_eq!(outcome(rate), reference, "{rate} Hz");
    }
}

#[test]
fn rendering_interpolates_between_steps() {
    let mut world = Physics::default();
    let cube = world.add_box(Vec3::new(0.0, 10.0, 0.0), Quat::IDENTITY, HALF);
    world.set_velocity(cube, Vec3::new(6.0, 0.0, 0.0));
    let step = world.step();
    world.advance(step);
    let first = world.current(cube).expect("body").translation.x;
    world.advance(step * 1.5);
    let second = world.current(cube).expect("body").translation.x;
    let shown = at(&world, cube).x;
    assert!(
        (shown - (first + second) * 0.5).abs() < 1e-4,
        "{first} {shown} {second}"
    );
}

#[test]
fn a_long_stall_is_bounded() {
    let mut world = floored();
    let most = (world.longest_frame / world.step()).round() as u32;
    assert_eq!(world.advance(100.0), most);
    assert_eq!(world.advance(f32::NAN), 0);
    assert_eq!(world.advance(-1.0), 0);
}

#[test]
fn a_solid_added_mid_run_is_hit_at_once() {
    let mut world = floored();
    let cube = world.add_box(Vec3::new(0.0, 0.5, 0.0), Quat::IDENTITY, HALF);
    run(&mut world, 1.0);
    world.add_static(
        Vec3::new(3.0, 1.0, 0.0),
        Quat::IDENTITY,
        Vec3::new(0.05, 1.0, 2.0),
    );
    let from = Vec3::new(1.0, 1.5, 0.0);
    let free = world.cast(from, from.with_x(5.0), 0.1, None).expect("wall");
    assert!((free - 1.85).abs() < 0.01, "{free}");
    world.set_velocity(cube, Vec3::new(30.0, 0.0, 0.0));
    run(&mut world, 1.0);
    assert!(at(&world, cube).x < 2.5, "{}", at(&world, cube));
}

#[test]
fn an_impulse_moves_a_cube_and_gravity_can_be_changed() {
    let mut world = floored();
    let cube = world.add_box(Vec3::new(0.0, 0.5, 0.0), Quat::IDENTITY, HALF);
    run(&mut world, 3.0);
    world.push(cube, Vec3::X * 5.0);
    run(&mut world, 1.0);
    assert!(at(&world, cube).x > 0.5, "{}", at(&world, cube));
    world.set_gravity(Vec3::Y);
    run(&mut world, 2.0);
    assert!(at(&world, cube).y > 1.5, "{}", at(&world, cube));
}

#[test]
fn only_fixed_solids_block_a_fixed_cast() {
    let mut world = Physics::default();
    let half = Vec3::splat(0.5);
    world.add_box(Vec3::new(0.0, 0.0, 3.0), Quat::IDENTITY, half);
    world.add_static(Vec3::new(0.0, 0.0, 6.0), Quat::IDENTITY, half);
    let to = Vec3::new(0.0, 0.0, 10.0);
    let fixed = world.cast_fixed(Vec3::ZERO, to, 0.1).unwrap();
    assert!((fixed - 5.4).abs() < 0.05, "{fixed}");
    assert!(world.cast(Vec3::ZERO, to, 0.1, None).unwrap() < 2.5);
}

#[test]
fn a_removed_body_is_gone_from_the_world() {
    let mut world = floored();
    let wall = world.add_static(Vec3::new(2.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE);
    assert!(
        world
            .cast(Vec3::ZERO.with_y(0.5), Vec3::new(4.0, 0.5, 0.0), 0.1, None)
            .is_some()
    );
    world.remove(wall);
    assert!(world.pose(wall).is_none());
    assert!(
        world
            .cast(Vec3::ZERO.with_y(0.5), Vec3::new(4.0, 0.5, 0.0), 0.1, None)
            .is_none()
    );
}

#[test]
fn the_camera_stays_in_front_of_solids_in_the_same_world() {
    let mut world = floored();
    world.add_static(
        Vec3::new(0.0, 2.0, 3.0),
        Quat::IDENTITY,
        Vec3::new(5.0, 3.0, 0.1),
    );
    let hero = world.add_character(Vec3::new(0.0, 0.91, 0.0), 0.5, 0.4);
    let subject = Subject::at(at(&world, hero));
    let rig = Orbit {
        pitch: 0.0,
        ..Orbit::default()
    };
    let mut camera = Camera::new(Smoothing::SNAP);
    let radius = camera.radius;
    let open = camera.step(&rig, &subject, 0.0, glasswork_game::no_collision);
    assert!(open.eye.z > 3.0, "{}", open.eye);
    camera.cut();
    let shot = camera.step(&rig, &subject, 0.0, |a, b, r| {
        world.cast(a, b, r, Some(hero))
    });
    assert!((shot.eye.z - (2.9 - radius)).abs() < 0.01, "{}", shot.eye);
}

#[test]
fn a_platform_follows_its_path_and_carries_a_cube() {
    let mut world = Physics::default();
    let half = Vec3::new(3.0, 0.25, 3.0);
    let platform = world.add_platform(Vec3::new(0.0, 0.0, 0.0), half, |t| {
        Vec3::new(
            3.0 * (0.5 - 0.5 * (t / 4.0 * std::f32::consts::TAU).cos()),
            0.0,
            0.0,
        )
    });
    let cube = world.add_box(Vec3::new(0.0, 0.75, 0.0), Quat::IDENTITY, HALF);
    run(&mut world, 1.0);
    let (top, crate_pos) = (
        world.platform_position(platform).expect("platform"),
        at(&world, cube),
    );
    assert!((top.x - 1.5).abs() < 0.05, "{top}");
    assert!((crate_pos.x - top.x).abs() < 0.05, "{crate_pos} {top}");
    assert!(
        (crate_pos.y - (top.y + 0.25 + 0.5)).abs() < 0.05,
        "{crate_pos} {top}"
    );
    assert!(
        world.velocity(cube).is_some_and(|v| v.x.abs() > 0.1),
        "{:?}",
        world.velocity(cube)
    );
    assert!(!world.take_contact_events().is_empty());
}

#[test]
fn a_trigger_reports_enter_and_exit() {
    let mut world = floored();
    let trigger = world.add_trigger(
        Vec3::new(2.0, 0.5, 0.0),
        Quat::IDENTITY,
        Vec3::new(1.0, 1.0, 1.0),
    );
    let cube = world.add_box(Vec3::new(-3.0, 0.5, 0.0), Quat::IDENTITY, HALF);
    world.set_velocity(cube, Vec3::new(6.0, 0.0, 0.0));
    run(&mut world, 1.0);
    let events = world.take_trigger_events();
    assert!(
        events.contains(&TriggerEvent::Entered(trigger, cube)),
        "{events:?}"
    );
    assert!(
        !events.contains(&TriggerEvent::Exited(trigger, cube)),
        "{events:?}"
    );
    world.set_velocity(cube, Vec3::new(-6.0, 0.0, 0.0));
    run(&mut world, 1.0);
    let events = world.take_trigger_events();
    assert!(
        events.contains(&TriggerEvent::Exited(trigger, cube)),
        "{events:?}"
    );
}

#[test]
fn a_contact_reports_begin_once() {
    let mut world = floored();
    let _cube = world.add_box(Vec3::new(0.0, 3.0, 0.0), Quat::IDENTITY, HALF);
    run(&mut world, 1.0);
    assert!(
        world
            .take_contact_events()
            .iter()
            .any(|e| matches!(e, ContactEvent::Began(_, _))),
        "none"
    );
    run(&mut world, 0.5);
    assert!(world.take_contact_events().is_empty());
}

struct CountTicks(u32);

impl TickHook for CountTicks {
    fn tick(&mut self, _physics: &mut Physics, dt: f32) {
        assert!((dt - 1.0 / 60.0).abs() < 1e-6);
        self.0 += 1;
    }
}

#[test]
fn the_tick_hook_runs_once_per_fixed_step_at_any_frame_rate() {
    for rate in [30, 60, 144] {
        let mut world = floored();
        world.set_tick_hook(Box::new(CountTicks(0)));
        let dt = 1.0 / rate as f32;
        for _ in 0..rate * 2 {
            world.advance(dt);
        }
        assert_eq!(world.steps(), 120, "{rate} Hz");
    }
}

#[test]
fn a_platform_path_is_frame_rate_independent() {
    let positions: Vec<Vec3> = [30u32, 60, 144]
        .iter()
        .map(|&rate| {
            let mut world = Physics::default();
            let platform =
                world.add_platform(Vec3::new(0.0, 0.0, 0.0), Vec3::new(2.0, 0.25, 2.0), |t| {
                    Vec3::new(
                        3.0 * (0.5 - 0.5 * (t * std::f32::consts::TAU).cos()),
                        0.0,
                        0.0,
                    )
                });
            let dt = 1.0 / rate as f32;
            for _ in 0..rate * 2 {
                world.advance(dt);
            }
            world.platform_position(platform).expect("platform")
        })
        .collect();
    assert_eq!(positions[0], positions[1]);
    assert_eq!(positions[1], positions[2]);
}

#[test]
fn a_character_at_the_far_end_of_a_long_platform_is_carried() {
    let mut world = Physics::default();
    let platform = world.add_platform(Vec3::new(0.0, 0.0, 0.0), Vec3::new(5.0, 0.25, 1.0), |t| {
        Vec3::new(
            3.0 * (0.5 - 0.5 * (t / 4.0 * std::f32::consts::TAU).cos()),
            0.0,
            0.0,
        )
    });
    let hero = world.add_character(Vec3::new(4.7, 0.75, 0.0), 0.15, 0.3);
    world.walk(hero, Vec3::new(0.0, -1.0, 0.0));
    run(&mut world, 1.0);
    let feet = world.current(hero).expect("hero").translation - Vec3::Y * 0.45;
    let top = world.platform_position(platform).expect("platform");
    assert!(world.grounded(hero), "{feet} {top}");
    assert!((feet.y - (top.y + 0.25)).abs() < 0.05, "{feet} {top}");
    assert!((feet.x - (top.x + 4.7)).abs() < 0.3, "{feet} {top}");
}

#[test]
fn a_character_beside_a_small_platform_is_not_carried() {
    let mut world = Physics::default();
    let platform = world.add_platform(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.25, 1.0), |t| {
        Vec3::new(
            3.0 * (0.5 - 0.5 * (t / 4.0 * std::f32::consts::TAU).cos()),
            0.0,
            0.0,
        )
    });
    let hero = world.add_character(Vec3::new(2.5, 0.75, 0.0), 0.15, 0.3);
    world.walk(hero, Vec3::new(0.0, -1.0, 0.0));
    run(&mut world, 1.0);
    let feet = world.current(hero).expect("hero").translation - Vec3::Y * 0.45;
    let top = world.platform_position(platform).expect("platform");
    assert!((top.x - 1.5).abs() < 0.05, "{top}");
    assert!((feet.x - 2.5).abs() < 0.05, "{feet} {top}");
    assert!((feet.x - top.x).abs() > 1.0, "{feet} {top}");
}

#[test]
fn velocity_reads_dynamic_and_kinematic_bodies() {
    let mut world = floored();
    let cube = world.add_box(Vec3::new(0.0, 0.5, 0.0), Quat::IDENTITY, HALF);
    world.set_velocity(cube, Vec3::new(2.0, 0.0, 0.0));
    assert!((world.velocity(cube).expect("v").x - 2.0).abs() < 0.01);
    let hero = world.add_character(Vec3::new(0.0, 2.0, 0.0), 0.5, 0.4);
    world.walk(hero, Vec3::new(3.0, 0.0, 0.0));
    run(&mut world, 0.2);
    assert!(
        (world.velocity(hero).expect("v").x - 3.0).abs() < 0.01,
        "{:?}",
        world.velocity(hero)
    );
}
