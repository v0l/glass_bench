use crate::world::{Outcome, RUN, World};
use glasswork_game::anim::{Animator, Graph, GraphError, Motion, Play, State, Transition};

const MOVING: f32 = 0.6;
const AMBLE: f32 = 0.35;
const SPRINT_RATE: f32 = 1.1;
const SHORTEST_JUMP: f32 = 0.1;
const SHORTEST_LAND: f32 = 0.06;

pub const FOOTSTEPS: [&str; 2] = ["step-left", "step-right"];
pub const LANDED: &str = "landed";

pub fn graph(seconds: impl Fn(&str) -> f32) -> Result<Graph, GraphError> {
    let motion = |clip: &str| Motion::new(clip, seconds(clip));
    let stride = |clip: &str| {
        motion(clip)
            .cue(FOOTSTEPS[0], 0.0)
            .cue(FOOTSTEPS[1], seconds(clip) * 0.5)
    };
    let run = Play::Blend {
        by: "speed".into(),
        points: vec![(RUN * AMBLE, stride("walk")), (RUN, stride("sprint"))],
    };
    let states = vec![
        State::new("idle", Play::Loop(motion("idle"))),
        State::new("run", run).rate(SPRINT_RATE),
        State::new("jump", Play::Once(motion("jump"))),
        State::new("fall", Play::Loop(motion("fall"))),
        State::new("land", Play::Once(motion("crouch").cue(LANDED, 0.0))),
        State::new("won", Play::Loop(motion("emote-yes"))),
        State::new("lost", Play::Once(motion("die"))),
    ];
    let mut transitions = vec![
        Transition::any("won").above("won", 0.5).fade(0.12),
        Transition::any("lost").above("lost", 0.5).fade(0.12),
    ];
    for from in ["idle", "run", "fall", "land"] {
        transitions.push(
            Transition::new(from, "jump")
                .below("grounded", 0.5)
                .above("rise", 0.0)
                .fade(0.08),
        );
    }
    for from in ["idle", "run", "land"] {
        transitions.push(
            Transition::new(from, "fall")
                .below("grounded", 0.5)
                .fade(0.12),
        );
    }
    transitions.extend([
        Transition::new("jump", "fall")
            .below("grounded", 0.5)
            .below("rise", 0.0)
            .fade(0.12),
        Transition::new("jump", "land")
            .above("grounded", 0.5)
            .when(glasswork_game::anim::When::After(SHORTEST_JUMP))
            .fade(0.05),
        Transition::new("fall", "land")
            .above("grounded", 0.5)
            .fade(0.05),
        Transition::new("land", "run")
            .above("speed", MOVING)
            .when(glasswork_game::anim::When::After(SHORTEST_LAND))
            .fade(0.12),
        Transition::new("land", "idle")
            .when(glasswork_game::anim::When::Done)
            .fade(0.12),
        Transition::new("idle", "run")
            .above("speed", MOVING)
            .fade(0.12),
        Transition::new("run", "idle")
            .below("speed", MOVING)
            .fade(0.12),
    ]);
    Graph::new(states, transitions)
}

pub fn feed(animator: &mut Animator, world: &World) {
    animator.set("speed", world.pace());
    animator.set("rise", world.rise);
    animator.flag("grounded", world.grounded());
    animator.flag("won", world.outcome == Outcome::Won);
    animator.flag("lost", world.outcome == Outcome::Lost);
}
