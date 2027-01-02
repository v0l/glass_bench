use glasswork_game::glam::{Vec2, Vec3};
use glasswork_games_demo::bot::Bot;
use glasswork_games_demo::course::Course;
use glasswork_games_demo::world::{HEARTS, Happened, Intent, Outcome, RUN, World};

const DT: f32 = 1.0 / 60.0;

fn world(course: usize) -> World {
    World::new(Course::all().unwrap().swap_remove(course))
}

fn run(w: &mut World, steps: u32, intent: Intent) {
    for _ in 0..steps {
        w.step(intent, DT, 1.6);
    }
}

fn hold() -> Intent {
    Intent {
        hold: true,
        ..Intent::default()
    }
}

#[test]
fn every_course_can_be_finished_with_all_three_stars_by_pressing_the_controls() {
    let mut failed = Vec::new();
    for course in 0..Course::all().unwrap().len() {
        let mut w = world(course);
        let mut bot = Bot::new(&w, true);
        for _ in 0..60 * 150 {
            let intent = bot.intent(&w);
            w.step(intent, DT, 1.6);
            if !w.playing() {
                break;
            }
        }
        let line = format!(
            "{}: {:?} {:.1} s of {} jewels {}/{} hearts {} at {}",
            w.course.name,
            w.outcome,
            w.clock,
            w.course.par,
            w.jewels_taken(),
            w.jewels.len(),
            w.hearts,
            w.feet()
        );
        println!("{line}");
        if w.stars() != [true; 3] {
            failed.push(line);
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn a_held_jump_goes_higher_than_a_tap_and_a_second_jump_higher_still() {
    let peak = |held: bool, second: bool| {
        let mut w = world(0);
        run(&mut w, 10, Intent::default());
        let floor = w.feet().y;
        let mut top = 0.0f32;
        for i in 0..80 {
            let jump = i == 0 || (second && i == 22);
            w.step(
                Intent {
                    jump,
                    hold: held,
                    ..Intent::default()
                },
                DT,
                1.6,
            );
            top = top.max(w.feet().y - floor);
        }
        top
    };
    let (tap, full, double) = (peak(false, false), peak(true, false), peak(true, true));
    assert!(tap < full - 0.3, "{tap} {full}");
    assert!((1.2..1.6).contains(&full), "{full}");
    assert!(double > full + 0.7, "{double}");
}

#[test]
fn the_run_is_the_same_at_any_frame_rate() {
    let ends: Vec<Vec3> = [30.0, 60.0, 144.0]
        .map(|rate: f32| {
            let mut w = world(0);
            for _ in 0..rate as u32 {
                let walk = Vec2::new(0.6, 0.0);
                w.step(Intent { walk, ..hold() }, 1.0 / rate, 1.6);
            }
            w.feet()
        })
        .to_vec();
    assert!(ends[0].distance(ends[1]) < 0.15, "{ends:?}");
    assert!(ends[2].distance(ends[1]) < 0.15, "{ends:?}");
}

#[test]
fn landing_on_a_foe_flattens_it_and_touching_one_costs_a_heart() {
    let mut w = world(0);
    let above = w.foes[0].at + Vec3::Y * 1.6;
    w.put(above);
    run(&mut w, 30, hold());
    assert!(w.foes[0].flat.is_some());
    assert_eq!(w.hearts, HEARTS);
    assert!(w.happened.contains(&Happened::Stomped));

    let mut w = world(0);
    let beside = w.foes[0].at;
    w.put(beside);
    run(&mut w, 2, hold());
    assert_eq!(w.hearts, HEARTS - 1);
    run(&mut w, 5, hold());
    assert_eq!(w.hearts, HEARTS - 1, "a moment of safety after a hit");
}

#[test]
fn falling_goes_back_to_the_last_flag_and_the_third_fall_ends_the_run() {
    let mut w = world(0);
    let flag = w.flags[0].at;
    w.put(flag);
    run(&mut w, 2, hold());
    assert!(w.flags[0].taken);
    for left in (0..HEARTS).rev() {
        w.put(Vec3::new(40.0, 0.0, 0.0));
        run(&mut w, 90, hold());
        assert_eq!(w.hearts, left);
        if left > 0 {
            assert!(w.feet().distance(flag) < 1.0, "{}", w.feet());
        }
    }
    assert_eq!(w.outcome, Outcome::Lost);
}

#[test]
fn a_moving_platform_carries_whoever_stands_on_it() {
    let mut w = world(3);
    let at = w.movers[0].at;
    w.put(at);
    for _ in 0..200 {
        w.step(hold(), DT, 1.6);
        let away = w.feet() - w.movers[0].at;
        assert!(away.length() < 0.6, "{away} after {}", w.time);
    }
    assert!(w.feet().distance(at) > 4.0);
}

#[test]
fn a_spring_throws_the_hero_up_three_blocks() {
    let mut w = world(2);
    let spring = w.springs[0].0;
    w.put(spring);
    let mut top = 0.0f32;
    for _ in 0..90 {
        w.step(hold(), DT, 1.6);
        top = top.max(w.feet().y - spring.y);
    }
    assert!((3.4..5.0).contains(&top), "{top}");
}

#[test]
fn typed_objects_and_slopes_drive_movers_and_heights_without_mark_parsing() {
    let text = r####"
name = "Typed"
par = 30.0
target_times = [25.0, 35.0]
ground = ["r.1", "r.1", "..."]
things = ["s..", ".c.", "..g"]
[slopes.r]
dir = "south"
rise = 1.0
[[objects]]
at = [1, 1]
kind = "platform"
axis = "x"
distance = 4.0
period = 5.0
top = 2.0
"####;
    let course = Course::parse(text).unwrap();
    assert_eq!(course.ground.metadata.name, "Typed");
    assert_eq!(course.ground.metadata.target_times, [25.0, 35.0]);
    assert_eq!(course.movers.len(), 1);
    assert_eq!(course.movers[0].1.seconds, 5.0);
    assert_eq!(course.movers[0].1.to, [4.0, 0.0, 0.0]);
    assert_eq!(course.movers[0].0, Vec3::new(0.0, 2.0, 0.0));
    assert!((course.height(Vec3::new(-2.9, 0.0, -2.9)) - 0.0).abs() < 0.2);
    assert!((course.height(Vec3::new(-2.9, 0.0, 0.9)) - 1.0).abs() < 0.2);
}

#[test]
fn running_reaches_full_speed_and_a_broken_course_is_refused_with_the_reason() {
    let mut w = world(0);
    let from = w.feet();
    run(
        &mut w,
        60,
        Intent {
            walk: Vec2::Y,
            ..hold()
        },
    );
    assert!(from.distance(w.feet()) > RUN * 0.8);

    let good = include_str!("../courses/1-first-steps.toml");
    for (from, to, why) in [
        ("...s...", ".......", "start"),
        ("..tgt..", "..tzt..", "'z'"),
        ("..222..", "..22..", "shape"),
        ("par =", "pace =", "pace"),
    ] {
        let error = Course::parse(&good.replacen(from, to, 1)).unwrap_err();
        assert!(error.contains(why), "{error}");
    }
}
