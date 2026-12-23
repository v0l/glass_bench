use crate::geom::Rect;
use crate::prelude::*;
use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ControlState {
    pub focused: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub active: bool,
}

impl ControlState {
    pub fn is_rest(&self) -> bool {
        *self == ControlState::default()
    }

    pub fn has_cursor(&self) -> bool {
        self.focused || self.hovered
    }
}

impl fmt::Display for ControlState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let named = [
            (self.focused, "focused"),
            (self.hovered, "hovered"),
            (self.pressed, "pressed"),
            (self.active, "active"),
        ];
        let mut first = true;
        for (_, name) in named.iter().filter(|(on, _)| *on) {
            if !first {
                f.write_str("+")?;
            }
            f.write_str(name)?;
            first = false;
        }
        if first {
            f.write_str("rest")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub label: String,
    pub group: String,
    pub rect: Rect,
    pub state: ControlState,
}

impl Control {
    pub fn new(label: impl Into<String>, rect: Rect) -> Control {
        Control {
            label: label.into(),
            group: String::new(),
            rect,
            state: ControlState::default(),
        }
    }

    pub fn group(mut self, name: impl Into<String>) -> Control {
        self.group = name.into();
        self
    }

    pub fn focused(mut self, on: bool) -> Control {
        self.state.focused = on;
        self
    }

    pub fn hovered(mut self, on: bool) -> Control {
        self.state.hovered = on;
        self
    }

    pub fn pressed(mut self, on: bool) -> Control {
        self.state.pressed = on;
        self
    }

    pub fn active(mut self, on: bool) -> Control {
        self.state.active = on;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_names_every_part_that_is_on() {
        let c = Control::new("a", Rect::new(0.0, 0.0, 1.0, 1.0));
        assert_eq!(c.state.to_string(), "rest");
        assert!(c.state.is_rest());
        let c = c.focused(true).active(true);
        assert_eq!(c.state.to_string(), "focused+active");
        assert!(c.state.has_cursor());
    }
}
