use crate::controls::Controls;
use gilrs::{Axis, Button, EventType, Gilrs};
use glam::Vec2;
use glasswork_core::keymap::PadButton;

pub const DEAD_ZONE: f32 = 0.15;

pub fn pad_button(button: Button) -> Option<PadButton> {
    Some(match button {
        Button::DPadUp => PadButton::DpadUp,
        Button::DPadDown => PadButton::DpadDown,
        Button::DPadLeft => PadButton::DpadLeft,
        Button::DPadRight => PadButton::DpadRight,
        Button::South => PadButton::South,
        Button::East => PadButton::East,
        Button::West => PadButton::West,
        Button::North => PadButton::North,
        Button::Start => PadButton::Start,
        Button::Select => PadButton::Select,
        Button::LeftTrigger => PadButton::ShoulderLeft,
        Button::RightTrigger => PadButton::ShoulderRight,
        _ => return None,
    })
}

pub fn dead_zone(value: Vec2) -> Vec2 {
    let length = value.length();
    if !(length > DEAD_ZONE && length.is_finite()) {
        return Vec2::ZERO;
    }
    value / length * ((length - DEAD_ZONE) / (1.0 - DEAD_ZONE)).min(1.0)
}

pub struct Pads {
    gilrs: Gilrs,
    left: Vec2,
    right: Vec2,
}

impl Pads {
    pub fn open() -> Result<Pads, String> {
        Ok(Pads {
            gilrs: Gilrs::new().map_err(|e| e.to_string())?,
            left: Vec2::ZERO,
            right: Vec2::ZERO,
        })
    }

    pub fn names(&self) -> Vec<String> {
        self.gilrs
            .gamepads()
            .map(|(_, pad)| pad.name().to_string())
            .collect()
    }

    pub fn connected(&self) -> bool {
        self.gilrs.gamepads().next().is_some()
    }

    pub fn poll<A: Copy + PartialEq>(&mut self, controls: &mut Controls<A>, slot: usize) -> Vec2 {
        while let Some(event) = self.gilrs.next_event() {
            match event.event {
                EventType::ButtonPressed(button, _) => {
                    if let Some(button) = pad_button(button) {
                        controls.set(button, true);
                    }
                }
                EventType::ButtonReleased(button, _) => {
                    if let Some(button) = pad_button(button) {
                        controls.set(button, false);
                    }
                }
                EventType::AxisChanged(axis, value, _) => match axis {
                    Axis::LeftStickX => self.left.x = value,
                    Axis::LeftStickY => self.left.y = value,
                    Axis::RightStickX => self.right.x = value,
                    Axis::RightStickY => self.right.y = value,
                    _ => {}
                },
                EventType::Disconnected => {
                    self.left = Vec2::ZERO;
                    self.right = Vec2::ZERO;
                    controls.clear();
                }
                _ => {}
            }
        }
        controls.stick(slot, dead_zone(self.left));
        dead_zone(self.right)
    }
}
