use crate::controls::Controls;
use crate::mobile_pads::{IosPadSnapshot, ios_snapshot_diff};
use crate::pads::{PadEvent, PadHub};
use crate::pads_feed::feed_pending;
use glam::Vec2;

pub struct IosPads {
    hub: PadHub,
    prev: Vec<(u64, IosPadSnapshot)>,
    pending: Vec<(u64, PadEvent)>,
}

impl IosPads {
    pub fn new() -> IosPads {
        IosPads {
            hub: PadHub::default(),
            prev: Vec::new(),
            pending: Vec::new(),
        }
    }

    pub fn snapshot(&mut self, id: u64, snap: IosPadSnapshot) {
        let before = self
            .prev
            .iter()
            .find(|(seen, _)| *seen == id)
            .map(|(_, seen)| *seen)
            .unwrap_or_default();
        for event in ios_snapshot_diff(&before, &snap) {
            self.pending.push((id, event));
        }
        if let Some(entry) = self.prev.iter_mut().find(|(seen, _)| *seen == id) {
            entry.1 = snap;
        } else {
            self.prev.push((id, snap));
        }
    }

    pub fn disconnected(&mut self, id: u64) {
        self.prev.retain(|(seen, _)| *seen != id);
        self.pending.push((id, PadEvent::Disconnected));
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
        let lines = feed_pending(&mut self.hub, &mut self.pending, players);
        self.hub.write(players, slot);
        lines
    }

    pub fn names(&self) -> Vec<String> {
        self.prev
            .iter()
            .map(|(id, _)| format!("GameController {id}"))
            .collect()
    }

    pub fn connected(&self) -> bool {
        !self.prev.is_empty()
    }
}

impl Default for IosPads {
    fn default() -> IosPads {
        IosPads::new()
    }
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
    fn ios_snapshot_drives_controls() {
        let mut pads = IosPads::new();
        let mut players = vec![Controls::new(KeyMap::new().bind(
            PadButton::South,
            Mode::Any,
            Act::Fire,
        ))];
        let mut snap = IosPadSnapshot {
            button_a: 1.0,
            left_x: 0.7,
            ..Default::default()
        };
        pads.snapshot(1, snap);
        pads.poll_players(&mut players, 0);
        assert!(players[0].held(Act::Fire));
        snap.button_a = 0.0;
        pads.snapshot(1, snap);
        pads.poll_players(&mut players, 0);
        assert!(!players[0].held(Act::Fire));
    }
}
