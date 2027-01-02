use glasswork::core::keymap::Mode;
use glasswork::{Renderer, Scale};
use glasswork_games_demo::app::{Action, App, Screen, key_map, scale_for, time_text};
use glasswork_games_demo::course::Course;
use glasswork_games_demo::headless::{Report, Run, renderer, run};
use glasswork_games_demo::script::Script;

const SIZES: [[u32; 2]; 3] = [[1280, 720], [390, 844], [412, 900]];

fn play(
    r: &mut Renderer,
    open: Option<usize>,
    steps: u32,
    script: &str,
    bot: bool,
    size: [u32; 2],
) -> Report {
    let script = Script::parse(script).unwrap();
    let report = run(
        r,
        Run {
            courses: Course::all().unwrap(),
            open,
            script: &script,
            bot,
            steps,
            every: steps,
            size,
            out: None,
            assets: None,
        },
    )
    .unwrap();
    assert_eq!(report.problem, None);
    report
}

fn last_screen(report: &Report) -> &str {
    &report.samples.last().unwrap().screen
}

#[test]
fn the_hero_idles_runs_with_footsteps_jumps_and_lands() {
    let r = &mut renderer().unwrap();
    let seen = |r: &mut Renderer, script: &str, steps| {
        play(r, Some(0), steps, script, false, [640, 480])
            .samples
            .pop()
            .unwrap()
            .animation
    };
    assert_eq!(seen(r, "", 30).state, "idle");
    let run = seen(r, "1:down=up", 40);
    assert_eq!(run.state, "run");
    assert!(run.footsteps >= 2, "{run:?}");
    assert_eq!(seen(r, "10:press=space", 20).state, "jump");
    let down = seen(r, "10:press=space", 100);
    assert_eq!((down.state.as_str(), down.landings), ("idle", 1));
}

#[test]
fn keys_go_from_the_title_into_a_course_and_pause_restart_and_leave_work() {
    let r = &mut renderer().unwrap();
    let small = [640, 480];
    let first = play(r, None, 20, "5:press=enter", false, small);
    assert_eq!(last_screen(&first), "Course(0)");
    let second = play(r, None, 40, "5:press=right 25:press=enter", false, small);
    assert_eq!(last_screen(&second), "Course(1)");

    let paused = play(r, Some(0), 60, "20:press=escape", false, small);
    assert_eq!(last_screen(&paused), "Paused(0)");
    let stopped = paused.samples.last().unwrap().seconds;
    assert!(stopped < 0.4, "the clock ran on while paused: {stopped}");
    let resumed = play(
        r,
        Some(0),
        60,
        "20:press=escape 40:press=escape",
        false,
        small,
    );
    assert_eq!(last_screen(&resumed), "Course(0)");
    let again = play(r, Some(0), 60, "0:down=w 40:press=r", false, small);
    assert!(again.samples.last().unwrap().seconds < 0.4);
    let left = play(
        r,
        Some(0),
        80,
        "20:press=escape 40:press=down 44:press=down 48:press=down 54:press=enter",
        false,
        small,
    );
    assert_eq!(last_screen(&left), "Title");
}

#[test]
fn touch_starts_a_course_runs_and_jumps() {
    let r = &mut renderer().unwrap();
    let size = [390, 844];
    let opened = play(
        r,
        None,
        30,
        "5:touch=1,start,0.3,0.645 8:touch=1,end,0.3,0.645",
        false,
        size,
    );
    assert_eq!(last_screen(&opened), "Course(0)");
    let ran = play(
        r,
        Some(0),
        40,
        "0:touch=1,start,0.25,0.88 1:touch=1,move,0.25,0.78",
        false,
        size,
    );
    let (from, to) = (ran.samples[0].hero, ran.samples[1].hero);
    assert!(to[2] < from[2] - 2.0, "{from:?} {to:?}");
    let jumped = play(r, Some(0), 18, "0:touch=2,start,0.78,0.88", false, size);
    assert!(jumped.samples[1].hero[1] > 1.8, "{:?}", jumped.samples[1]);
}

#[test]
fn a_finished_course_shows_the_result_and_leads_to_the_next() {
    let r = &mut renderer().unwrap();
    let done = play(r, Some(0), 1000, "", true, [320, 240]);
    let end = done.samples.last().unwrap();
    assert_eq!((end.outcome.as_str(), end.stars), ("Won", 3));
    let onward = play(r, Some(0), 1010, "1000:press=enter", true, [320, 240]);
    assert_eq!(last_screen(&onward), "Course(1)");
}

#[test]
fn every_control_is_on_screen_and_clear_of_the_others_at_every_size() {
    let r = &mut renderer().unwrap();
    for [w, h] in SIZES.map(|s| s.map(|v| v as f32)) {
        for screen in ["title", "course", "paused", "result"] {
            let mut app = App::new(Course::all().unwrap()).unwrap();
            let mut script = "";
            if screen != "title" {
                app.open(0);
            }
            if screen == "paused" {
                script = "2:press=escape";
            }
            if screen == "result" {
                app.world.put(app.world.goal);
            }
            let script = Script::parse(script).unwrap();
            for step in 0..120 {
                app.frame(r, &script.events(step, w, h), 1.0 / 60.0, w, h);
            }
            let expected = match screen {
                "title" => 5,
                "paused" => 4,
                "result" => 3,
                _ => 1,
            };
            let shown = app.controls_shown();
            assert!(shown.len() >= expected, "{screen} {w}: {shown:?}");
            for (i, a) in shown.iter().map(|c| c.rect).enumerate() {
                let inside = a.x >= 0.0 && a.y >= 0.0 && a.right() <= w && a.bottom() <= h;
                assert!(inside, "{screen} {w}x{h}: {a:?}");
                for b in shown.iter().skip(i + 1).map(|c| c.rect) {
                    let apart = a.right() <= b.x
                        || b.right() <= a.x
                        || a.bottom() <= b.y
                        || b.bottom() <= a.y;
                    assert!(apart, "{screen} {w}x{h}: {a:?} {b:?}");
                }
            }
        }
    }
}

#[test]
fn the_camera_button_goes_round_every_view() {
    let r = &mut renderer().unwrap();
    let mut app = App::new(Course::all().unwrap()).unwrap();
    app.open(0);
    let mut seen = vec![app.world.view];
    let script = Script::parse("0:press=c").unwrap();
    for _ in 0..3 {
        app.frame(r, &script.events(0, 320.0, 240.0), 0.016, 320.0, 240.0);
        seen.push(app.world.view);
    }
    assert_eq!(seen[0], seen[3]);
    assert!(seen[0] != seen[1] && seen[1] != seen[2] && seen[2] != seen[0]);
    assert_eq!(app.screen(), Screen::Course(0));
}

#[test]
fn every_action_has_a_binding_and_times_read_as_minutes() {
    let map = key_map();
    for action in [
        Action::Left,
        Action::Right,
        Action::Forward,
        Action::Back,
        Action::TurnLeft,
        Action::TurnRight,
        Action::TiltUp,
        Action::TiltDown,
        Action::Jump,
        Action::Camera,
        Action::Restart,
        Action::Pause,
        Action::Leave,
    ] {
        let found = map.triggers_for(Mode::Any, |a| *a == action);
        assert!(!found.is_empty(), "{action:?}");
    }
    assert_eq!(time_text(75.26), "1:15.2");
    let Scale { width_dp, .. } = scale_for(390.0, 844.0, 1.0);
    assert!(width_dp >= 390.0);
}

#[test]
fn a_bad_script_is_refused() {
    assert!(Script::parse("0:down=nokey").is_err());
    assert!(Script::parse("x:down=w").is_err());
}

#[test]
fn headless_run_lists_triggered_sounds_and_music() {
    let r = &mut renderer().unwrap();
    let report = play(r, Some(0), 40, "1:down=up", false, [640, 480]);
    assert!(
        report.sounds.iter().any(|s| s == "Rolling"),
        "{:?}",
        report.sounds
    );
    assert!(report.music_started);
    let jump = play(r, Some(0), 30, "10:press=space", false, [640, 480]);
    assert!(jump.sounds.iter().any(|s| s == "Jump"), "{:?}", jump.sounds);
}

#[test]
fn headless_run_triggers_every_named_sound() {
    let r = &mut renderer().unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for (open, steps, script, bot) in [
        (Some(0), 40, "1:down=up", false),
        (Some(0), 30, "10:press=space", false),
        (Some(0), 60, "1:down=up", false),
        (Some(2), 240, "", true),
        (Some(0), 3600, "", true),
    ] {
        let report = play(r, open, steps, script, bot, [640, 480]);
        seen.extend(report.sounds.into_iter().map(|s| s.to_string()));
        if seen.contains("Finish") {
            break;
        }
    }
    for want in ["Rolling", "Jump", "Pickup", "Bumper", "Finish"] {
        assert!(seen.contains(want), "missing {want}, seen {seen:?}");
    }
}
