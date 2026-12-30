use glasswork::core::input::{Button, Event, KeyName, Mods, Point, TouchPhase};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Key(KeyName, bool),
    Press(KeyName),
    Tap(f32, f32),
    Drag(f32, f32, f32, f32),
    Touch(u64, TouchPhase, f32, f32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script(Vec<(u32, Step)>);

fn key(name: &str) -> Result<KeyName, String> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Ok(KeyName::of_char(c));
    }
    KeyName::NAMED
        .into_iter()
        .find(|k| format!("{k:?}").eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("unknown key {name:?}"))
}

fn numbers<const N: usize>(text: &str) -> Result<[f32; N], String> {
    let parts: Result<Vec<f32>, _> = text.split(',').map(str::parse).collect();
    parts
        .ok()
        .and_then(|p| p.try_into().ok())
        .ok_or_else(|| format!("{text:?} is not {N} numbers"))
}

fn step(verb: &str, rest: &str) -> Result<Step, String> {
    Ok(match verb {
        "down" => Step::Key(key(rest)?, true),
        "up" => Step::Key(key(rest)?, false),
        "press" => Step::Press(key(rest)?),
        "tap" => {
            let [x, y] = numbers(rest)?;
            Step::Tap(x, y)
        }
        "drag" => {
            let [x, y, a, b] = numbers(rest)?;
            Step::Drag(x, y, a, b)
        }
        "touch" => {
            let mut parts = rest.splitn(3, ',');
            let id = parts.next().and_then(|v| v.parse().ok());
            let phase = match parts.next() {
                Some("start") => Some(TouchPhase::Started),
                Some("move") => Some(TouchPhase::Moved),
                Some("end") => Some(TouchPhase::Ended),
                _ => None,
            };
            let [x, y] = numbers(parts.next().unwrap_or(""))?;
            match (id, phase) {
                (Some(id), Some(phase)) => Step::Touch(id, phase, x, y),
                _ => return Err(format!("touch wants id,start|move|end,x,y not {rest:?}")),
            }
        }
        _ => return Err(format!("unknown step {verb:?}")),
    })
}

impl Script {
    pub fn parse(text: &str) -> Result<Script, String> {
        text.split_whitespace()
            .map(|token| {
                let (at, rest) = token
                    .split_once(':')
                    .ok_or_else(|| format!("{token:?} is not STEP:VERB=VALUE"))?;
                let at = at.parse().map_err(|_| format!("{at:?} is not a step"))?;
                let (verb, value) = rest
                    .split_once('=')
                    .ok_or_else(|| format!("{token:?} has no value"))?;
                Ok((at, step(verb, value)?))
            })
            .collect::<Result<_, String>>()
            .map(Script)
    }

    pub fn events(&self, at: u32, w: f32, h: f32) -> Vec<Event> {
        let point = |x: f32, y: f32| Point { x: x * w, y: y * h };
        let key = |key, down| Event::Key {
            key,
            down,
            mods: Mods::default(),
            repeat: false,
        };
        let button = |down| Event::PointerButton {
            button: Button::Left,
            down,
        };
        let mut out = Vec::new();
        for (_, step) in self.0.iter().filter(|(s, _)| *s == at) {
            match *step {
                Step::Key(k, down) => out.push(key(k, down)),
                Step::Press(k) => out.extend([key(k, true), key(k, false)]),
                Step::Tap(x, y) => out.extend([
                    Event::PointerMoved(point(x, y)),
                    button(true),
                    button(false),
                ]),
                Step::Drag(x, y, a, b) => out.extend([
                    Event::PointerMoved(point(x, y)),
                    button(true),
                    Event::PointerMoved(point(a, b)),
                    button(false),
                ]),
                Step::Touch(id, phase, x, y) => out.push(Event::Touch {
                    id,
                    phase,
                    at: point(x, y),
                }),
            }
        }
        out
    }
}
