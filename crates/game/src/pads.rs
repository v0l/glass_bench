use crate::controls::{Controls, Side};
use glam::Vec2;
use glasswork_core::keymap::PadButton;

pub const DEAD_ZONE: f32 = 0.15;

pub fn dead_zone(value: Vec2) -> Vec2 {
    let length = value.length();
    if !(length > DEAD_ZONE && length.is_finite()) {
        return Vec2::ZERO;
    }
    value / length * ((length - DEAD_ZONE) / (1.0 - DEAD_ZONE)).min(1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadAxis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    LeftTrigger,
    RightTrigger,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PadEvent {
    Button(PadButton, bool),
    Axis(PadAxis, f32),
    Disconnected,
}

struct Pad {
    id: u64,
    player: usize,
    held: Vec<PadButton>,
    left: Vec2,
    right: Vec2,
    pulls: [f32; 2],
}

#[derive(Default)]
pub struct PadHub {
    pads: Vec<Pad>,
}

impl PadHub {
    pub fn player_of(&self, id: u64) -> Option<usize> {
        self.pads.iter().find(|p| p.id == id).map(|p| p.player)
    }

    pub fn feed<A: Copy + PartialEq>(
        &mut self,
        id: u64,
        event: PadEvent,
        players: &mut [Controls<A>],
    ) {
        if event == PadEvent::Disconnected {
            if let Some(at) = self.pads.iter().position(|p| p.id == id) {
                let gone = self.pads.remove(at);
                for button in gone.held {
                    self.release(gone.player, button, players);
                }
            }
            return;
        }
        let Some(at) = self.join(id, players.len()) else {
            return;
        };
        let pad = &mut self.pads[at];
        let player = pad.player;
        match event {
            PadEvent::Button(button, true) => {
                if !pad.held.contains(&button) {
                    pad.held.push(button);
                }
                if let Some(controls) = players.get_mut(player) {
                    controls.set(button, true);
                }
            }
            PadEvent::Button(button, false) => {
                pad.held.retain(|b| *b != button);
                self.release(player, button, players);
            }
            PadEvent::Axis(axis, value) => match axis {
                PadAxis::LeftX => pad.left.x = value,
                PadAxis::LeftY => pad.left.y = value,
                PadAxis::RightX => pad.right.x = value,
                PadAxis::RightY => pad.right.y = value,
                PadAxis::LeftTrigger => pad.pulls[Side::Left as usize] = value,
                PadAxis::RightTrigger => pad.pulls[Side::Right as usize] = value,
            },
            PadEvent::Disconnected => {}
        }
    }

    pub fn write<A: Copy + PartialEq>(&self, players: &mut [Controls<A>], source: usize) {
        for (player, controls) in players.iter_mut().enumerate() {
            let mine = || self.pads.iter().filter(move |p| p.player == player);
            controls.stick(source, mine().map(|p| dead_zone(p.left)).sum());
            controls.right_stick(source, mine().map(|p| dead_zone(p.right)).sum());
            for side in [Side::Left, Side::Right] {
                let pulled = mine().map(|p| p.pulls[side as usize]).fold(0.0, f32::max);
                controls.pull(side, pulled);
            }
        }
    }

    fn join(&mut self, id: u64, players: usize) -> Option<usize> {
        if let Some(at) = self.pads.iter().position(|p| p.id == id) {
            return Some(at);
        }
        let player =
            (0..players).min_by_key(|n| self.pads.iter().filter(|p| p.player == *n).count())?;
        self.pads.push(Pad {
            id,
            player,
            held: Vec::new(),
            left: Vec2::ZERO,
            right: Vec2::ZERO,
            pulls: [0.0; 2],
        });
        Some(self.pads.len() - 1)
    }

    fn release<A: Copy + PartialEq>(
        &self,
        player: usize,
        button: PadButton,
        players: &mut [Controls<A>],
    ) {
        let still = self
            .pads
            .iter()
            .any(|p| p.player == player && p.held.contains(&button));
        if !still && let Some(controls) = players.get_mut(player) {
            controls.set(button, false);
        }
    }
}
