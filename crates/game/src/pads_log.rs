use crate::pads::{PadAxis, PadEvent};

pub fn describe(event: &PadEvent) -> String {
    match event {
        PadEvent::Button(button, down) => {
            format!("button {button:?} {}", if *down { "down" } else { "up" })
        }
        PadEvent::Axis(axis, value) => match axis {
            PadAxis::LeftX => format!("left_x {value:.3}"),
            PadAxis::LeftY => format!("left_y {value:.3}"),
            PadAxis::RightX => format!("right_x {value:.3}"),
            PadAxis::RightY => format!("right_y {value:.3}"),
            PadAxis::LeftTrigger => format!("left_trigger {value:.3}"),
            PadAxis::RightTrigger => format!("right_trigger {value:.3}"),
        },
        PadEvent::Disconnected => "disconnected".to_string(),
    }
}

pub fn log_line(id: u64, player: Option<usize>, event: &PadEvent) -> String {
    match player {
        Some(player) => format!("pad {id} player {player}: {}", describe(event)),
        None => format!("pad {id}: {}", describe(event)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pads::{PadAxis, PadEvent};
    use glasswork_core::keymap::PadButton;

    #[test]
    fn log_line_names_pad_player_and_event() {
        assert_eq!(
            log_line(7, Some(1), &PadEvent::Button(PadButton::South, true)),
            "pad 7 player 1: button South down"
        );
        assert_eq!(
            log_line(7, None, &PadEvent::Axis(PadAxis::LeftX, 0.5)),
            "pad 7: left_x 0.500"
        );
        assert_eq!(describe(&PadEvent::Disconnected), "disconnected");
    }
}
