use crate::controls::Controls;
use crate::mobile_pads::{android_key_event, android_motion_event};
use crate::pads::{PadEvent, PadHub};
use crate::pads_feed::feed_pending;
use glam::Vec2;

pub struct AndroidPads {
    hub: PadHub,
    pending: Vec<(u64, PadEvent)>,
    devices: Vec<u64>,
}

impl AndroidPads {
    pub fn new() -> AndroidPads {
        AndroidPads {
            hub: PadHub::default(),
            pending: Vec::new(),
            devices: Vec::new(),
        }
    }

    pub fn key(&mut self, device_id: i32, keycode: i32, down: bool) {
        if let Some(event) = android_key_event(keycode, down) {
            self.pending.push((device_id as u64, event));
        }
    }

    pub fn motion(&mut self, device_id: i32, axis: i32, value: f32) {
        for event in android_motion_event(axis, value) {
            self.pending.push((device_id as u64, event));
        }
    }

    pub fn disconnected(&mut self, device_id: i32) {
        self.pending
            .push((device_id as u64, PadEvent::Disconnected));
    }

    pub fn drain<A: Copy + PartialEq>(&mut self, players: &mut [Controls<A>], slot: usize) -> Vec2 {
        self.drain_players(players, slot);
        players.first().map(Controls::look).unwrap_or_default()
    }

    pub fn drain_players<A: Copy + PartialEq>(
        &mut self,
        players: &mut [Controls<A>],
        slot: usize,
    ) -> Vec<String> {
        let seen = self.pending.iter().map(|(id, _)| *id).collect::<Vec<_>>();
        let gone = self
            .pending
            .iter()
            .filter(|(_, event)| matches!(event, PadEvent::Disconnected))
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        let lines = feed_pending(&mut self.hub, &mut self.pending, players);
        for id in seen {
            if !gone.contains(&id) && !self.devices.contains(&id) {
                self.devices.push(id);
            }
        }
        self.devices.retain(|id| !gone.contains(id));
        self.hub.write(players, slot);
        lines
    }

    pub fn names(&self) -> Vec<String> {
        self.devices
            .iter()
            .map(|id| format!("Android gamepad {id}"))
            .collect()
    }

    pub fn connected(&self) -> bool {
        !self.devices.is_empty() || !self.pending.is_empty()
    }
}

impl Default for AndroidPads {
    fn default() -> AndroidPads {
        AndroidPads::new()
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
    fn android_events_drive_controls() {
        let mut pads = AndroidPads::new();
        let mut players = vec![Controls::new(KeyMap::new().bind(
            PadButton::South,
            Mode::Any,
            Act::Fire,
        ))];
        pads.key(3, 96, true);
        pads.motion(3, 0, 0.8);
        pads.drain_players(&mut players, 0);
        assert!(players[0].held(Act::Fire));
        pads.key(3, 96, false);
        pads.drain_players(&mut players, 0);
        assert!(!players[0].held(Act::Fire));
    }
}
