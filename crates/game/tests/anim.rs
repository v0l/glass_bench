use glasswork_game::anim::{
    Animator, Graph, GraphError, Motion, Play, Sample, State, Transition, When,
};

fn steps(clip: &str, seconds: f32) -> Motion {
    Motion::new(clip, seconds)
        .cue("left", seconds * 0.25)
        .cue("right", seconds * 0.75)
}

fn graph() -> Graph {
    let moving = Play::Blend {
        by: "speed".into(),
        points: vec![(1.0, steps("walk", 0.8)), (5.0, steps("run", 0.4))],
    };
    Graph::new(
        vec![
            State::new("idle", Play::Loop(Motion::new("idle", 1.3))),
            State::new("move", moving),
            State::new(
                "jump",
                Play::Once(Motion::new("jump", 0.5).cue("takeoff", 0.0)),
            ),
            State::new("fall", Play::Loop(Motion::new("fall", 0.3))),
            State::new(
                "land",
                Play::Once(Motion::new("crouch", 0.17).cue("thud", 0.17)),
            ),
        ],
        vec![
            Transition::new("idle", "jump").above("rise", 0.0),
            Transition::new("move", "jump").above("rise", 0.0).fade(0.1),
            Transition::new("land", "jump").above("rise", 0.0),
            Transition::new("jump", "fall")
                .below("grounded", 0.5)
                .below("rise", 0.0)
                .fade(0.1),
            Transition::new("jump", "land")
                .above("grounded", 0.5)
                .when(When::After(0.1)),
            Transition::new("fall", "land").above("grounded", 0.5),
            Transition::new("land", "move")
                .above("speed", 0.5)
                .when(When::After(0.05))
                .fade(0.1),
            Transition::new("land", "idle").when(When::Done).fade(0.1),
            Transition::new("idle", "move")
                .above("speed", 0.5)
                .fade(0.2),
            Transition::new("move", "idle")
                .below("speed", 0.5)
                .fade(0.2),
        ],
    )
    .unwrap()
}

fn script(animator: &mut Animator, time: f32) {
    let (speed, rise, grounded) = match time {
        t if t < 0.5 => (0.0, 0.0, true),
        t if t < 2.0 => (1.0, 0.0, true),
        t if t < 3.0 => (5.0, 0.0, true),
        t if t < 3.5 => (5.0, 4.0, false),
        t if t < 4.0 => (5.0, -4.0, false),
        t if t < 5.0 => (5.0, 0.0, true),
        t if t < 5.5 => (0.0, 4.0, false),
        t if t < 6.0 => (0.0, -4.0, false),
        _ => (0.0, 0.0, true),
    };
    animator.set("speed", speed);
    animator.set("rise", rise);
    animator.flag("grounded", grounded);
}

fn played(rate: u32) -> (Vec<String>, Vec<String>) {
    let mut animator = Animator::new(graph());
    let mut states = vec![animator.state().to_string()];
    let mut cues = Vec::new();
    for frame in 0..rate * 7 {
        script(&mut animator, frame as f32 / rate as f32);
        cues.extend(animator.update(1.0 / rate as f32));
        if states.last().is_some_and(|s| s != animator.state()) {
            states.push(animator.state().to_string());
        }
        let total: f32 = animator.samples().iter().map(|s| s.weight).sum();
        assert!((total - 1.0).abs() < 1.0e-5, "{total}");
    }
    (states, cues)
}

#[test]
fn states_and_cues_are_the_same_at_30_60_and_144_frames_a_second() {
    let at_60 = played(60);
    assert_eq!(
        at_60.0,
        [
            "idle", "move", "jump", "fall", "land", "move", "jump", "fall", "land", "idle"
        ]
    );
    let count = |name: &str| at_60.1.iter().filter(|c| *c == name).count();
    assert_eq!([count("takeoff"), count("thud")], [2, 1]);
    assert!(count("left") > 2 && count("left").abs_diff(count("right")) <= 2);
    assert_eq!(played(30), at_60);
    assert_eq!(played(144), at_60);
}

#[test]
fn a_blend_keeps_walk_and_run_at_the_same_phase() {
    let mut animator = Animator::new(graph());
    animator.flag("grounded", true);
    animator.set("speed", 3.0);
    animator.update(0.5);
    animator.update(0.4);
    let near = |a: f32, b: f32| (a - b).abs() < 1.0e-5;
    let samples = animator.samples();
    let [walk, run] = samples[..] else {
        panic!("{samples:?}");
    };
    assert_eq!((walk.clip, run.clip), ("walk", "run"));
    assert!(near(walk.weight, 0.5) && near(run.weight, 0.5));
    assert!(near(walk.seconds / 0.8, 0.5) && near(run.seconds / 0.4, 0.5));
    animator.set("speed", 1.0);
    let samples = animator.samples();
    assert_eq!(samples.len(), 1);
    assert!(near(samples[0].seconds, 0.4));
}

#[test]
fn a_fade_shares_the_weight_and_a_finished_clip_holds_its_end() {
    let mut animator = Animator::new(graph());
    animator.flag("grounded", true);
    animator.set("speed", 1.0);
    animator.update(0.1);
    let weights: Vec<f32> = animator.samples().iter().map(|s| s.weight).collect();
    assert!((weights[0] - 0.5).abs() < 1.0e-5 && weights.len() == 2);
    animator.set("rise", 1.0);
    animator.flag("grounded", false);
    animator.update(2.0);
    assert_eq!(
        animator.samples(),
        [Sample {
            clip: "jump",
            seconds: 0.5,
            weight: 1.0
        }]
    );
}

#[test]
fn a_long_frame_passes_through_a_finished_state_and_counts_every_cue() {
    let mut animator = Animator::new(graph());
    animator.flag("grounded", false);
    animator.set("rise", 1.0);
    animator.update(0.2);
    animator.set("rise", 0.0);
    animator.flag("grounded", true);
    assert_eq!(animator.update(1.0), ["thud"]);
    assert_eq!(animator.state(), "idle");
    animator.set("speed", 5.0);
    let cues = animator.update(1.0);
    assert_eq!(cues, ["left", "right", "left", "right", "left"]);
}

#[test]
fn a_graph_with_a_missing_state_or_bad_numbers_is_refused() {
    let idle = || State::new("idle", Play::Loop(Motion::new("idle", 1.0)));
    let refused = |states, transitions| Graph::new(states, transitions).unwrap_err();
    assert_eq!(refused(vec![], vec![]), GraphError::NoStates);
    assert_eq!(
        refused(vec![idle(), idle()], vec![]),
        GraphError::Repeated("idle".into())
    );
    assert_eq!(
        refused(vec![idle()], vec![Transition::any("run")]),
        GraphError::Unknown("run".into())
    );
    let late = Play::Once(Motion::new("a", 1.0).cue("x", 2.0));
    let falling = Play::Blend {
        by: "speed".into(),
        points: vec![(2.0, steps("a", 1.0)), (1.0, steps("b", 1.0))],
    };
    for play in [late, falling, Play::Loop(Motion::new("a", 0.0))] {
        assert_eq!(
            refused(vec![State::new("s", play)], vec![]),
            GraphError::Invalid("s".into())
        );
    }
}
