use glam::Vec2;
use glasswork_core::input::TouchPhase;
use glasswork_core::keymap::{Dispatch, KeyMap, Mode, Trigger};

#[derive(Clone, Copy, Debug)]
pub struct TouchStick {
    pub center: Vec2,
    pub radius: f32,
    finger: Option<(u64, Vec2)>,
}

impl TouchStick {
    pub fn new(center: Vec2, radius: f32) -> Self {
        TouchStick {
            center,
            radius,
            finger: None,
        }
    }

    pub fn place(&mut self, center: Vec2, radius: f32) {
        self.center = center;
        self.radius = radius;
    }

    pub fn touch(&mut self, id: u64, phase: TouchPhase, at: Vec2) -> bool {
        let held = self.finger.is_some_and(|(f, _)| f == id);
        match phase {
            TouchPhase::Started => {
                if self.finger.is_some() || at.distance(self.center) > self.radius {
                    return false;
                }
                self.finger = Some((id, at));
            }
            TouchPhase::Moved if held => self.finger = Some((id, at)),
            TouchPhase::Ended | TouchPhase::Cancelled if held => self.finger = None,
            _ => return false,
        }
        true
    }

    pub fn value(&self) -> Vec2 {
        self.finger.map_or(Vec2::ZERO, |(_, at)| {
            let pushed = (at - self.center) / self.radius.max(f32::EPSILON);
            Vec2::new(pushed.x, -pushed.y).clamp_length_max(1.0)
        })
    }

    pub fn release(&mut self) {
        self.finger = None;
    }
}

pub struct Controls<A> {
    pub map: KeyMap<A>,
    down: Vec<(Trigger, A)>,
    pressed: Vec<A>,
    sticks: [Vec2; 2],
}

impl<A: Copy + PartialEq> Controls<A> {
    pub fn new(map: KeyMap<A>) -> Self {
        Controls {
            map,
            down: Vec::new(),
            pressed: Vec::new(),
            sticks: [Vec2::ZERO; 2],
        }
    }

    pub fn set(&mut self, trigger: impl Into<Trigger>, down: bool) -> bool {
        let trigger = trigger.into();
        if !down {
            let before = self.down.len();
            self.down.retain(|(t, _)| *t != trigger);
            return before != self.down.len();
        }
        let Dispatch::Action(action) = self.map.dispatch(trigger, Mode::Any, false) else {
            return false;
        };
        if !self.down.iter().any(|(t, _)| *t == trigger) {
            if !self.held(action) {
                self.pressed.push(action);
            }
            self.down.push((trigger, action));
        }
        true
    }

    pub fn stick(&mut self, source: usize, value: Vec2) {
        if let Some(stick) = self.sticks.get_mut(source) {
            *stick = if value.is_finite() {
                value.clamp_length_max(1.0)
            } else {
                Vec2::ZERO
            };
        }
    }

    pub fn held(&self, action: A) -> bool {
        self.down.iter().any(|(_, a)| *a == action)
    }

    pub fn axis(&self, negative: A, positive: A) -> f32 {
        f32::from(i8::from(self.held(positive)) - i8::from(self.held(negative)))
    }

    pub fn vector(&self, left: A, right: A, back: A, forward: A) -> Vec2 {
        let keys = Vec2::new(self.axis(left, right), self.axis(back, forward));
        self.sticks
            .iter()
            .fold(keys, |sum, stick| sum + *stick)
            .clamp_length_max(1.0)
    }

    pub fn take_pressed(&mut self) -> Vec<A> {
        std::mem::take(&mut self.pressed)
    }

    pub fn clear(&mut self) {
        self.down.clear();
        self.pressed.clear();
        self.sticks = [Vec2::ZERO; 2];
    }
}
