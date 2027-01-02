use crate::controls::Controls;
pub use crate::pads::{DEAD_ZONE, dead_zone};
use crate::pads::{PadAxis, PadEvent, PadHub};
use gilrs::{Axis, Button, EventType, Gilrs};
use glam::Vec2;
use glasswork_core::keymap::PadButton;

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

pub fn pad_event(event: EventType) -> Option<PadEvent> {
    Some(match event {
        EventType::ButtonPressed(button, _) => PadEvent::Button(pad_button(button)?, true),
        EventType::ButtonReleased(button, _) => PadEvent::Button(pad_button(button)?, false),
        EventType::ButtonChanged(Button::LeftTrigger2, value, _) => {
            PadEvent::Axis(PadAxis::LeftTrigger, value)
        }
        EventType::ButtonChanged(Button::RightTrigger2, value, _) => {
            PadEvent::Axis(PadAxis::RightTrigger, value)
        }
        EventType::AxisChanged(axis, value, _) => {
            let axis = match axis {
                Axis::LeftStickX => PadAxis::LeftX,
                Axis::LeftStickY => PadAxis::LeftY,
                Axis::RightStickX => PadAxis::RightX,
                Axis::RightStickY => PadAxis::RightY,
                _ => return None,
            };
            PadEvent::Axis(axis, value)
        }
        EventType::Disconnected => PadEvent::Disconnected,
        _ => return None,
    })
}

pub struct Pads {
    gilrs: Gilrs,
    hub: PadHub,
}

impl Pads {
    pub fn open() -> Result<Pads, String> {
        Ok(Pads {
            gilrs: Gilrs::new().map_err(|e| e.to_string())?,
            hub: PadHub::default(),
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
        self.poll_players(std::slice::from_mut(controls), slot);
        controls.look()
    }

    pub fn poll_players<A: Copy + PartialEq>(
        &mut self,
        players: &mut [Controls<A>],
        slot: usize,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        while let Some(event) = self.gilrs.next_event() {
            if let Some(input) = pad_event(event.event) {
                let id = usize::from(event.id) as u64;
                let player = self.hub.player_of(id);
                self.hub.feed(id, input, players);
                lines.push(crate::pads_log::log_line(
                    id,
                    player.or_else(|| self.hub.player_of(id)),
                    &input,
                ));
            }
        }
        self.hub.write(players, slot);
        lines
    }
}
