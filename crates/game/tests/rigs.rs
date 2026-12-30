use glasswork_game::glam::{Quat, Vec3};
use glasswork_game::{
    Camera, FirstPerson, Follow, Orbit, Rig, Shot, Side, Smoothing, Subject, ThirdPerson, TopDown,
    no_collision,
};

const SAMPLES_PER_SECOND: u32 = 6;

fn walk(t: f32) -> Subject {
    Subject {
        position: Vec3::new(8.0 * t, (2.0 * t).sin(), -5.0 * (1.5 * t).sin()),
        rotation: Quat::from_rotation_y(1.5 * t),
    }
}

fn path(rig: &dyn Rig, hz: u32, cast: &dyn Fn(f32, Vec3, Vec3, f32) -> Option<f32>) -> Vec<Shot> {
    let mut camera = Camera::default();
    let dt = 1.0 / hz as f32;
    camera.step(rig, &walk(0.0), 0.0, no_collision);
    let mut samples = Vec::new();
    for i in 1..=hz * 3 {
        let t = i as f32 * dt;
        let shot = camera.step(rig, &walk(t), dt, |a, b, r| cast(t, a, b, r));
        if i % (hz / SAMPLES_PER_SECOND) == 0 {
            samples.push(shot);
        }
    }
    samples
}

fn assert_same_path(name: &str, rig: &dyn Rig) {
    let open = |_: f32, _: Vec3, _: Vec3, _: f32| None;
    for (slow, fast) in path(rig, 30, &open).iter().zip(path(rig, 144, &open)) {
        assert!(
            slow.eye.distance(fast.eye) < 0.02,
            "{name} eye {slow:?} {fast:?}"
        );
        assert!(
            slow.target.distance(fast.target) < 0.02,
            "{name} target {slow:?} {fast:?}"
        );
        assert!(
            slow.up.distance(fast.up) < 0.01,
            "{name} up {slow:?} {fast:?}"
        );
        assert!((slow.fov_y - fast.fov_y).abs() < 1.0e-4, "{name} fov");
    }
}

#[test]
fn orbit_takes_the_same_path_at_30_and_144_hz() {
    assert_same_path("orbit", &Orbit::default());
}

#[test]
fn follow_takes_the_same_path_at_30_and_144_hz() {
    assert_same_path("follow", &Follow::default());
}

#[test]
fn first_person_takes_the_same_path_at_30_and_144_hz() {
    assert_same_path("first person", &FirstPerson::default());
}

#[test]
fn third_person_takes_the_same_path_at_30_and_144_hz() {
    assert_same_path("third person", &ThirdPerson::default());
}

#[test]
fn side_takes_the_same_path_at_30_and_144_hz() {
    assert_same_path("side", &Side::default());
}

#[test]
fn top_down_takes_the_same_path_at_30_and_144_hz() {
    let rig = TopDown {
        turn_with_subject: true,
        ..TopDown::default()
    };
    assert_same_path("top down", &rig);
}

fn rigs_with_an_arm() -> [(&'static str, Box<dyn Rig>); 5] {
    [
        ("orbit", Box::new(Orbit::default())),
        ("follow", Box::new(Follow::default())),
        ("third person", Box::new(ThirdPerson::default())),
        ("side", Box::new(Side::default())),
        ("top down", Box::new(TopDown::default())),
    ]
}

#[test]
fn a_cast_hit_pulls_the_eye_in_at_once_and_releases_it_gradually() {
    for (name, rig) in rigs_with_an_arm() {
        let subject = Subject::default();
        let mut camera = Camera::default();
        let open = camera.step(rig.as_ref(), &subject, 0.0, no_collision);
        let pivot = rig.goal(&subject).pivot;
        let full = pivot.distance(open.eye);
        let mut asked = None;
        let held = camera.step(rig.as_ref(), &subject, 1.0 / 60.0, |from, to, radius| {
            asked = Some((from, to, radius));
            Some(1.5)
        });
        assert_eq!(asked, Some((pivot, open.eye, camera.radius)), "{name}");
        assert!((pivot.distance(held.eye) - 1.5).abs() < 1.0e-4, "{name}");
        let view = |s: &Shot| (s.target - s.eye).normalize();
        assert!(view(&held).distance(view(&open)) < 1.0e-4, "{name}");
        let next = camera.step(rig.as_ref(), &subject, 1.0 / 60.0, no_collision);
        let part = pivot.distance(next.eye);
        assert!(part > 1.5 && part < 2.5, "{name} {part} of {full}");
        let mut last = next;
        for _ in 0..300 {
            last = camera.step(rig.as_ref(), &subject, 1.0 / 60.0, no_collision);
        }
        assert!(last.eye.distance(open.eye) < 1.0e-3, "{name}");
    }
}

#[test]
fn collision_pulls_and_releases_the_same_at_30_and_144_hz() {
    let wall = |t: f32, _: Vec3, _: Vec3, _: f32| (t <= 1.0).then_some(1.0);
    for (name, rig) in rigs_with_an_arm() {
        let slow = path(rig.as_ref(), 30, &wall);
        let fast = path(rig.as_ref(), 144, &wall);
        for (a, b) in slow.iter().zip(fast) {
            assert!(a.eye.distance(b.eye) < 0.1, "{name} {a:?} {b:?}");
        }
    }
}

#[test]
fn a_hit_at_the_pivot_still_looks_forward() {
    for (name, rig) in rigs_with_an_arm() {
        let mut camera = Camera::default();
        let shot = camera.step(rig.as_ref(), &Subject::default(), 0.0, |_, _, _| Some(0.0));
        assert!(shot.eye.distance(shot.target) > 0.5, "{name} {shot:?}");
    }
}

#[test]
fn first_person_has_no_arm_to_cast() {
    let mut camera = Camera::default();
    let shot = camera.step(
        &FirstPerson::default(),
        &Subject::default(),
        0.0,
        |_, _, _| panic!("cast"),
    );
    assert_eq!(shot.eye, Vec3::new(0.0, 1.6, 0.0));
    assert_eq!(shot.target, Vec3::new(0.0, 1.6, -1.0));
}

#[test]
fn rigs_place_the_eye_where_their_name_says() {
    let east = Subject {
        position: Vec3::new(10.0, 0.0, 0.0),
        rotation: Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
    };
    let shot = |rig: &dyn Rig| Camera::default().step(rig, &east, 0.0, no_collision);
    let follow = shot(&Follow::default());
    assert!(
        follow.eye.distance(Vec3::new(4.0, 2.5, 0.0)) < 1.0e-4,
        "{follow:?}"
    );
    assert!(
        follow.target.distance(Vec3::new(10.0, 1.0, 0.0)) < 1.0e-4,
        "{follow:?}"
    );
    let top = shot(&TopDown::default());
    assert!(
        top.eye.distance(Vec3::new(10.0, 12.0, 0.0)) < 1.0e-4,
        "{top:?}"
    );
    assert!(top.up.distance(Vec3::NEG_Z) < 1.0e-4, "{top:?}");
    let side = shot(&Side {
        height: Some(3.0),
        ..Side::default()
    });
    assert!(
        side.eye.distance(Vec3::new(10.0, 3.0, 10.0)) < 1.0e-4,
        "{side:?}"
    );
}

#[test]
fn a_cut_and_snap_smoothing_both_land_on_the_goal() {
    let rig = Orbit::default();
    let far = Subject::at(Vec3::splat(100.0));
    let there = Camera::default().step(&rig, &far, 0.0, no_collision);
    let mut camera = Camera::default();
    camera.step(&rig, &Subject::default(), 0.0, no_collision);
    camera.cut();
    assert_eq!(camera.step(&rig, &far, 0.01, no_collision), there);
    let mut snap = Camera::new(Smoothing::SNAP);
    snap.step(&rig, &Subject::default(), 0.0, no_collision);
    assert_eq!(snap.step(&rig, &far, 0.01, no_collision), there);
}

#[test]
fn no_time_or_bad_time_holds_the_camera() {
    let rig = Orbit::default();
    let mut camera = Camera::default();
    let start = camera.step(&rig, &Subject::default(), 0.0, no_collision);
    for dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let held = camera.step(&rig, &Subject::at(Vec3::X), dt, no_collision);
        assert_eq!(held, start, "{dt}");
    }
}
