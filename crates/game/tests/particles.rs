use glasswork_game::glam::Vec3;
use glasswork_game::particles::{Burst, Emitter};

fn burst() -> Burst {
    Burst {
        count: 16,
        speed_min: 1.0,
        speed_max: 3.0,
        spread: std::f32::consts::FRAC_PI_3,
        direction: Vec3::Y,
        gravity: Vec3::new(0.0, -11.0, 0.0),
        life_min: 0.4,
        life_max: 0.7,
        size_start: 0.28,
        size_end: 0.05,
        colour_start: [1.0, 0.72, 0.12],
        colour_end: [1.0, 0.95, 0.8],
        kind: 0,
    }
}

#[test]
fn default_burst_is_neutral() {
    let d = Burst::default();
    assert_eq!(d.colour_start, [1.0; 3]);
    assert_eq!(d.colour_end, [1.0; 3]);
    assert_eq!(d.size_start, 1.0);
    assert_eq!(d.size_end, 0.5);
}

#[test]
fn same_seed_repeats() {
    let mut a = Emitter::new(42);
    let mut b = Emitter::new(42);
    a.burst(Vec3::ZERO, burst());
    b.burst(Vec3::ZERO, burst());
    for _ in 0..10 {
        a.step(1.0 / 60.0);
        b.step(1.0 / 60.0);
    }
    assert_eq!(a.particles(), b.particles());
}

#[test]
fn different_seed_differs() {
    let mut a = Emitter::new(1);
    let mut b = Emitter::new(2);
    a.burst(Vec3::ZERO, burst());
    b.burst(Vec3::ZERO, burst());
    assert_ne!(a.particles(), b.particles());
}

#[test]
fn count_and_bounds() {
    let mut e = Emitter::new(7);
    e.burst(Vec3::new(1.0, 2.0, 3.0), burst());
    assert_eq!(e.particles().len(), 16);
    for p in e.particles() {
        assert_eq!(p.at, Vec3::new(1.0, 2.0, 3.0));
        assert!((1.0..=3.0).contains(&p.velocity.length()));
        assert!((0.4..=0.7).contains(&p.life));
        assert_eq!(p.size(), 0.28);
        assert_eq!(p.colour(), [1.0, 0.72, 0.12]);
    }
}

#[test]
fn spread_stays_inside_cone() {
    let mut e = Emitter::new(9);
    e.burst(Vec3::ZERO, burst());
    for p in e.particles() {
        assert!(p.velocity.normalize().y >= (std::f32::consts::FRAC_PI_3).cos() - 1e-5);
    }
}

#[test]
fn step_applies_gravity_and_removes_dead() {
    let mut e = Emitter::new(3);
    let mut b = burst();
    b.count = 1;
    b.speed_min = 0.0;
    b.speed_max = 0.0;
    b.life_min = 0.1;
    b.life_max = 0.1;
    e.burst(Vec3::ZERO, b);
    let before = e.particles()[0].velocity;
    e.step(0.05);
    assert_eq!(e.particles().len(), 1);
    assert!((e.particles()[0].velocity.y - (before.y - 11.0 * 0.05)).abs() < 1e-5);
    assert!((e.particles()[0].fraction() - 0.5).abs() < 1e-5);
    assert!(e.particles()[0].size() < 0.28);
    assert!((e.particles()[0].colour()[1] - (0.72 + (0.95 - 0.72) * 0.5)).abs() < 1e-5);
    e.step(0.1);
    assert!(e.particles().is_empty());
}

#[test]
fn zero_dt_is_noop() {
    let mut e = Emitter::new(5);
    e.burst(Vec3::ZERO, burst());
    let before = e.particles().to_vec();
    e.step(0.0);
    assert_eq!(e.particles(), &before[..]);
}
