use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    clip: String,
    seconds: f32,
    cues: Vec<(String, f32)>,
}

impl Motion {
    pub fn new(clip: impl Into<String>, seconds: f32) -> Motion {
        Motion {
            clip: clip.into(),
            seconds,
            cues: Vec::new(),
        }
    }

    pub fn cue(mut self, name: impl Into<String>, at: f32) -> Motion {
        self.cues.push((name.into(), at));
        self
    }

    fn sound(&self) -> bool {
        self.seconds > 0.0
            && self.seconds.is_finite()
            && self
                .cues
                .iter()
                .all(|(_, at)| (0.0..=self.seconds).contains(at))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Play {
    Once(Motion),
    Loop(Motion),
    Blend {
        by: String,
        points: Vec<(f32, Motion)>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    name: String,
    play: Play,
    rate: f32,
}

impl State {
    pub fn new(name: impl Into<String>, play: Play) -> State {
        State {
            name: name.into(),
            play,
            rate: 1.0,
        }
    }

    pub fn rate(mut self, rate: f32) -> State {
        self.rate = rate;
        self
    }

    fn sound(&self) -> bool {
        self.rate >= 0.0
            && match &self.play {
                Play::Once(motion) | Play::Loop(motion) => motion.sound(),
                Play::Blend { points, .. } => {
                    !points.is_empty()
                        && points.iter().all(|(_, m)| m.sound())
                        && points.is_sorted_by(|a, b| a.0 < b.0)
                }
            }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum When {
    Above(String, f32),
    Below(String, f32),
    After(f32),
    Done,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    from: Option<String>,
    to: String,
    when: Vec<When>,
    fade: f32,
}

impl Transition {
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Transition {
        Transition {
            from: Some(from.into()),
            to: to.into(),
            when: Vec::new(),
            fade: 0.0,
        }
    }

    pub fn any(to: impl Into<String>) -> Transition {
        Transition {
            from: None,
            to: to.into(),
            when: Vec::new(),
            fade: 0.0,
        }
    }

    pub fn when(mut self, when: When) -> Transition {
        self.when.push(when);
        self
    }

    pub fn above(self, input: impl Into<String>, value: f32) -> Transition {
        self.when(When::Above(input.into(), value))
    }

    pub fn below(self, input: impl Into<String>, value: f32) -> Transition {
        self.when(When::Below(input.into(), value))
    }

    pub fn fade(mut self, seconds: f32) -> Transition {
        self.fade = seconds;
        self
    }

    fn leaves(&self, state: &str) -> bool {
        self.to != state && self.from.as_deref().is_none_or(|from| from == state)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError {
    NoStates,
    Repeated(String),
    Unknown(String),
    Invalid(String),
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GraphError::NoStates => write!(f, "a graph needs a state"),
            GraphError::Repeated(name) => write!(f, "two states are called {name}"),
            GraphError::Unknown(name) => write!(f, "no state is called {name}"),
            GraphError::Invalid(name) => write!(
                f,
                "state {name} needs lengths above zero, cues inside them, a rate of zero or more and blend points in rising order"
            ),
        }
    }
}

impl std::error::Error for GraphError {}

#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    states: Vec<State>,
    transitions: Vec<Transition>,
}

impl Graph {
    pub fn new(states: Vec<State>, transitions: Vec<Transition>) -> Result<Graph, GraphError> {
        if states.is_empty() {
            return Err(GraphError::NoStates);
        }
        for (i, state) in states.iter().enumerate() {
            if states[..i].iter().any(|s| s.name == state.name) {
                return Err(GraphError::Repeated(state.name.clone()));
            }
            if !state.sound() {
                return Err(GraphError::Invalid(state.name.clone()));
            }
        }
        let known = |name: &String| states.iter().any(|s| s.name == *name);
        let named = transitions
            .iter()
            .flat_map(|t| t.from.iter().chain([&t.to]));
        if let Some(name) = named.into_iter().find(|name| !known(name)) {
            return Err(GraphError::Unknown(name.clone()));
        }
        Ok(Graph {
            states,
            transitions,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample<'a> {
    pub clip: &'a str,
    pub seconds: f32,
    pub weight: f32,
}

#[derive(Clone, Debug)]
struct Layer {
    state: usize,
    age: f64,
    phase: f64,
    level: f32,
    fade: f32,
}

impl Layer {
    fn new(state: usize, fade: f32) -> Layer {
        Layer {
            state,
            age: 0.0,
            phase: 0.0,
            level: if fade > 0.0 { 0.0 } else { 1.0 },
            fade,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Animator {
    graph: Graph,
    inputs: BTreeMap<String, f32>,
    layers: Vec<Layer>,
}

const SLACK: f64 = 1.0e-6;

fn parts<'a>(play: &'a Play, inputs: &BTreeMap<String, f32>) -> Vec<(&'a Motion, f32)> {
    match play {
        Play::Once(motion) | Play::Loop(motion) => vec![(motion, 1.0)],
        Play::Blend { by, points } => {
            let x = inputs.get(by).copied().unwrap_or(0.0);
            let next = points.partition_point(|(at, _)| *at <= x);
            if next == 0 || next == points.len() {
                let end = next.min(points.len() - 1);
                return vec![(&points[end].1, 1.0)];
            }
            let ((from, a), (to, b)) = (&points[next - 1], &points[next]);
            let t = (x - from) / (to - from);
            vec![(a, 1.0 - t), (b, t)]
        }
    }
}

fn length(parts: &[(&Motion, f32)]) -> f64 {
    parts
        .iter()
        .map(|(motion, weight)| f64::from(motion.seconds) * f64::from(*weight))
        .sum()
}

impl Animator {
    pub fn new(graph: Graph) -> Animator {
        Animator {
            graph,
            inputs: BTreeMap::new(),
            layers: vec![Layer::new(0, 0.0)],
        }
    }

    pub fn set(&mut self, input: &str, value: f32) {
        match self.inputs.get_mut(input) {
            Some(held) => *held = value,
            None => {
                self.inputs.insert(input.to_string(), value);
            }
        }
    }

    pub fn flag(&mut self, input: &str, on: bool) {
        self.set(input, f32::from(u8::from(on)));
    }

    fn current(&self) -> &Layer {
        &self.layers[self.layers.len() - 1]
    }

    pub fn state(&self) -> &str {
        &self.graph.states[self.current().state].name
    }

    pub fn update(&mut self, seconds: f32) -> Vec<String> {
        let mut left = f64::from(seconds.max(0.0));
        let mut cues = Vec::new();
        loop {
            self.change();
            let step = self.next_mark().map_or(left, |mark| mark.min(left));
            self.advance(step, &mut cues);
            left -= step;
            if left <= SLACK {
                return cues;
            }
        }
    }

    fn change(&mut self) {
        let layer = self.current();
        let state = &self.graph.states[layer.state];
        let done = matches!(state.play, Play::Once(_)) && layer.phase >= 1.0;
        let input = |name: &String| self.inputs.get(name).copied().unwrap_or(0.0);
        let holds = |when: &When| match when {
            When::Above(name, value) => input(name) > *value,
            When::Below(name, value) => input(name) < *value,
            When::After(seconds) => layer.age + SLACK >= f64::from(*seconds),
            When::Done => done,
        };
        let taken = self
            .graph
            .transitions
            .iter()
            .find(|t| t.leaves(&state.name) && t.when.iter().all(holds));
        if let Some(taken) = taken
            && let Some(to) = self.graph.states.iter().position(|s| s.name == taken.to)
        {
            let next = Layer::new(to, taken.fade);
            if taken.fade <= 0.0 {
                self.layers.clear();
            }
            self.layers.push(next);
        }
    }

    fn next_mark(&self) -> Option<f64> {
        let layer = self.current();
        let state = &self.graph.states[layer.state];
        let end = match &state.play {
            Play::Once(motion) if layer.phase < 1.0 && state.rate > 0.0 => {
                Some((1.0 - layer.phase) * f64::from(motion.seconds) / f64::from(state.rate))
            }
            _ => None,
        };
        self.graph
            .transitions
            .iter()
            .filter(|t| t.leaves(&state.name))
            .flat_map(|t| &t.when)
            .filter_map(|when| match when {
                When::After(seconds) => Some(f64::from(*seconds) - layer.age),
                _ => None,
            })
            .chain(end)
            .filter(|mark| *mark > SLACK)
            .min_by(f64::total_cmp)
    }

    fn advance(&mut self, seconds: f64, cues: &mut Vec<String>) {
        let newest = self.layers.len() - 1;
        for (i, layer) in self.layers.iter_mut().enumerate() {
            let state = &self.graph.states[layer.state];
            let parts = parts(&state.play, &self.inputs);
            let length = length(&parts);
            let looped = !matches!(state.play, Play::Once(_));
            let from = layer.phase;
            let mut to = from + seconds * f64::from(state.rate) / length;
            if !looped && to + SLACK >= 1.0 {
                to = 1.0;
            }
            if i == newest
                && let Some((lead, _)) = parts.iter().max_by(|a, b| a.1.total_cmp(&b.1))
            {
                let mut due = Vec::new();
                for (name, at) in &lead.cues {
                    let mut at = f64::from(*at / lead.seconds);
                    if looped {
                        at += (from - at).ceil().max(0.0);
                        while at < to {
                            due.push((at, name));
                            at += 1.0;
                        }
                    } else if from <= at && (at < to || (to >= 1.0 && from < 1.0)) {
                        due.push((at, name));
                    }
                }
                due.sort_by(|a, b| a.0.total_cmp(&b.0));
                cues.extend(due.into_iter().map(|(_, name)| name.clone()));
            }
            layer.phase = to;
            layer.age += seconds;
            if layer.fade > 0.0 {
                layer.level = (layer.age / f64::from(layer.fade)).min(1.0) as f32;
            }
        }
        if let Some(full) = self.layers.iter().rposition(|l| l.level >= 1.0) {
            self.layers.drain(..full);
        }
    }

    pub fn samples(&self) -> Vec<Sample<'_>> {
        let mut samples = Vec::new();
        let mut room = 1.0;
        for (i, layer) in self.layers.iter().enumerate().rev() {
            let share = if i == 0 { room } else { room * layer.level };
            room -= share;
            if share <= 0.0 {
                continue;
            }
            let state = &self.graph.states[layer.state];
            let phase = match state.play {
                Play::Once(_) => layer.phase,
                _ => layer.phase.rem_euclid(1.0),
            };
            samples.extend(
                parts(&state.play, &self.inputs)
                    .into_iter()
                    .filter(|(_, weight)| *weight > 0.0)
                    .map(|(motion, weight)| Sample {
                        clip: &motion.clip,
                        seconds: (phase * f64::from(motion.seconds)) as f32,
                        weight: share * weight,
                    }),
            );
        }
        samples
    }
}
