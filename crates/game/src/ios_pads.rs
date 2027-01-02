use crate::controls::Controls;
use crate::mobile_pads::{IosPadSnapshot, ios_snapshot_diff};
use crate::pads::{PadEvent, PadHub};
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
    ) {
        for (id, event) in self.pending.drain(..) {
            self.hub.feed(id, event, players);
        }
        self.hub.write(players, slot);
    }

    pub fn names(&self) -> Vec<String> {
        self.prev.iter().map(|(id, _)| format!("GameController {id}")).collect()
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
