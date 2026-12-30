use glasswork::Renderer;
use glasswork_game::glam::Vec3;
use glasswork_games_demo::app::{Action, App, key_map};
use glasswork_games_demo::headless::{Report, Run, renderer, run};
use glasswork_games_demo::levels;
use glasswork_games_demo::script::Script;
use glasswork_games_demo::world::{Demo, RigKind};

fn play(r: &mut Renderer, demo: Demo, steps: u32, script: &str, size: [u32; 2]) -> Report {
    let script = Script::parse(script).unwrap();
    let report = run(
        r,
        Run {
            demo,
            levels: levels(None).unwrap(),
            script: &script,
            steps,
            every: steps,
            size,
            out: None,
        },
    )
    .unwrap();
    assert_eq!(report.problem, None);
    report
}

fn moved(report: &Report) -> Vec3 {
    let (first, last) = (&report.samples[0], report.samples.last().unwrap());
    Vec3::from(last.player) - Vec3::from(first.player)
}

#[test]
fn keys_and_the_touch_stick_walk_and_walls_stop_the_walker() {
    let r = &mut renderer().unwrap();
    let keys = play(r, Demo::Walk, 40, "0:down=w", [1280, 720]);
    assert!(moved(&keys).z < -2.0, "{:?}", moved(&keys));
    let stick = play(
        r,
        Demo::Walk,
        40,
        "0:touch=1,start,0.22,0.895 1:touch=1,move,0.22,0.80",
        [390, 844],
    );
    assert!(moved(&stick).z < -2.0, "{:?}", moved(&stick));
    let wall = play(r, Demo::Walk, 400, "0:down=a", [320, 240]);
    let x = wall.samples.last().unwrap().player[0];
    assert!((-11.0..-10.0).contains(&x), "{x}");
}

#[test]
fn thrown_cubes_knock_the_piles_down() {
    let r = &mut renderer().unwrap();
    let still = play(r, Demo::Sandbox, 90, "", [640, 480]);
    let thrown = play(
        r,
        Demo::Sandbox,
        90,
        "0:press=space 20:tap=0.5,0.55",
        [640, 480],
    );
    let (before, after) = (&still.samples[1].bodies, &thrown.samples[1].bodies);
    assert_eq!(after.len(), before.len() + 2);
    let shifted = before
        .iter()
        .zip(after)
        .filter(|(a, b)| Vec3::from(**a).distance(Vec3::from(**b)) > 0.3)
        .count();
    assert!(shifted > 0, "nothing moved");
}

#[test]
fn a_tap_on_the_map_walks_there_and_the_camera_cycles_every_rig() {
    let r = &mut renderer().unwrap();
    let tapped = play(r, Demo::Map, 60, "0:tap=0.7,0.5", [1280, 720]);
    assert!(moved(&tapped).x > 1.0, "{:?}", moved(&tapped));
    for (presses, expected) in (0..RigKind::ALL.len()).zip([
        "Third person",
        "Side",
        "Top down",
        "Orbit",
        "Follow",
        "First person",
    ]) {
        let script: String = (0..presses).map(|i| format!("{i}:press=c ")).collect();
        let report = play(r, Demo::Walk, 8, &script, [320, 240]);
        assert_eq!(report.samples[1].camera, expected);
    }
}

#[test]
fn escape_leaves_the_demo_and_the_menu_opens_it_again() {
    let r = &mut renderer().unwrap();
    let report = play(r, Demo::Walk, 3, "0:press=escape", [640, 480]);
    assert_eq!(report.samples.len(), 1);
    let back = play(
        r,
        Demo::Walk,
        30,
        "0:press=escape 3:press=enter",
        [640, 480],
    );
    assert_eq!(back.samples.len(), 2);
}

#[test]
fn every_control_is_on_screen_and_clear_of_the_others() {
    let r = &mut renderer().unwrap();
    for [w, h] in [[1280.0, 720.0], [390.0, 844.0], [412.0, 900.0]] {
        for demo in Demo::ALL {
            let mut app = App::new(levels(None).unwrap());
            app.open(demo);
            for _ in 0..3 {
                app.frame(r, &[], 1.0 / 60.0, w, h);
            }
            let shown = app.controls_shown();
            assert!(shown.len() >= 2, "{demo:?} {w}: {shown:?}");
            for (i, a) in shown.iter().enumerate() {
                let a = a.rect;
                let inside = a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= w && a.y + a.h <= h;
                assert!(inside, "{demo:?} {w}x{h}: {a:?}");
                for b in shown.iter().skip(i + 1).map(|c| c.rect) {
                    let apart = a.x + a.w <= b.x
                        || b.x + b.w <= a.x
                        || a.y + a.h <= b.y
                        || b.y + b.h <= a.y;
                    assert!(apart, "{demo:?} {w}x{h}: {a:?} {b:?}");
                }
            }
        }
    }
}

#[test]
fn every_action_has_a_binding() {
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
        Action::Act,
        Action::Camera,
        Action::Reset,
        Action::Leave,
    ] {
        let found = map.triggers_for(glasswork::core::keymap::Mode::Any, |a| *a == action);
        assert!(!found.is_empty(), "{action:?}");
    }
}

#[test]
fn a_bad_script_and_a_bad_level_are_refused() {
    assert!(Script::parse("0:down=nokey").is_err());
    assert!(Script::parse("x:down=w").is_err());
    let missing = std::path::Path::new("/nonexistent/level.toml");
    assert!(levels(Some((Demo::Map, missing))).is_err());
}
