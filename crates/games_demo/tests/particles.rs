use glasswork_games_demo::course::Course;
use glasswork_games_demo::world::{Intent, World, spark_burst};

const DT: f32 = 1.0 / 60.0;

fn world() -> World {
    World::new(Course::all().unwrap().swap_remove(0))
}

#[test]
fn pickup_burst_appears_then_fades() {
    let mut w = world();
    assert!(w.emitter.particles().is_empty());
    w.burst(w.hero(), 0, 8);
    assert_eq!(w.emitter.particles().len(), 8);
    assert_eq!(
        w.emitter.particles()[0].colour(),
        spark_burst(0, 8).colour_start
    );
    for _ in 0..50 {
        w.step(Intent::default(), DT, 1.6);
    }
    assert!(w.emitter.particles().is_empty());
}

#[test]
fn spark_colours_fade_over_life() {
    let b = spark_burst(1, 4);
    assert_ne!(b.colour_start, b.colour_end);
    assert!(b.colour_end.iter().all(|c| *c < 1.0));
}

#[test]
fn same_seed_worlds_repeat_burst() {
    let mut a = world();
    let mut b = world();
    a.burst(a.hero(), 1, 16);
    b.burst(b.hero(), 1, 16);
    for _ in 0..10 {
        a.step(Intent::default(), DT, 1.6);
        b.step(Intent::default(), DT, 1.6);
    }
    assert_eq!(a.emitter.particles(), b.emitter.particles());
}
