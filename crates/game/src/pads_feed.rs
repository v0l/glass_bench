use crate::controls::Controls;
use crate::pads::{PadEvent, PadHub};
use crate::pads_log::log_line;

pub fn feed_pending<A: Copy + PartialEq>(
    hub: &mut PadHub,
    pending: &mut Vec<(u64, PadEvent)>,
    players: &mut [Controls<A>],
) -> Vec<String> {
    let mut lines = Vec::new();
    for (id, event) in pending.drain(..) {
        let player = hub.player_of(id);
        hub.feed(id, event, players);
        lines.push(log_line(id, player.or_else(|| hub.player_of(id)), &event));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::Controls;
    use glasswork_core::keymap::{KeyMap, Mode, PadButton};

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Act {
        Fire,
    }

    #[test]
    fn feed_pending_logs_and_drives() {
        let mut hub = PadHub::default();
        let mut players = vec![Controls::new(KeyMap::new().bind(
            PadButton::South,
            Mode::Any,
            Act::Fire,
        ))];
        let mut pending = vec![
            (7u64, PadEvent::Button(PadButton::South, true)),
            (7, PadEvent::Axis(crate::pads::PadAxis::LeftX, 0.5)),
        ];
        let lines = feed_pending(&mut hub, &mut pending, &mut players);
        assert_eq!(lines.len(), 2);
        assert!(players[0].held(Act::Fire));
        assert!(pending.is_empty());
        assert!(lines[0].contains("pad 7 player 0"));
    }
}
