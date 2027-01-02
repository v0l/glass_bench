#![allow(unsafe_code)]

#[cfg(target_os = "android")]
use android_activity::InputStatus;
#[cfg(target_os = "android")]
use android_activity::input::{Axis, InputEvent, KeyAction, Source};
#[cfg(any(target_os = "android", test))]
use glasswork_game::android_pads::AndroidPads;
#[cfg(target_os = "android")]
use glasswork_game::controls::Controls;

#[cfg(target_os = "android")]
pub struct AndroidPadInput {
    app: android_activity::AndroidApp,
    pads: AndroidPads,
    seen: Vec<String>,
}

#[cfg(target_os = "android")]
impl AndroidPadInput {
    pub fn attach(app: &android_activity::AndroidApp) -> Option<AndroidPadInput> {
        Some(AndroidPadInput {
            app: app.clone(),
            pads: AndroidPads::new(),
            seen: Vec::new(),
        })
    }

    pub fn receive<A: Copy + PartialEq>(
        &mut self,
        players: &mut [Controls<A>],
        slot: usize,
    ) -> Vec<String> {
        let mut out = Vec::new();
        let mut events = match self.app.input_events_iter() {
            Ok(events) => events,
            Err(e) => {
                log::error!("reading gamepad events failed: {e}");
                return out;
            }
        };
        while events.next(|event| {
            apply_event(&mut self.pads, event);
            InputStatus::Handled
        }) {}
        out.extend(self.pads.drain_players(players, slot));
        let names = self.pads.names();
        if names != self.seen {
            self.seen = names.clone();
            out.push(format!("gamepads: {names:?}"));
        }
        out
    }
}

#[cfg(target_os = "android")]
fn apply_event(pads: &mut AndroidPads, event: &InputEvent<'_>) {
    match event {
        InputEvent::KeyEvent(event) => {
            if !is_gamepad(event.source()) {
                return;
            }
            let keycode: i32 = u32::from(event.key_code()) as i32;
            pads.key(
                event.device_id(),
                keycode,
                event.action() == KeyAction::Down,
            );
        }
        InputEvent::MotionEvent(event) => {
            if !is_gamepad(event.source()) {
                return;
            }
            if event.pointer_count() == 0 {
                return;
            }
            let pointer = event.pointer_at_index(0);
            let device = event.device_id();
            for (axis, code) in AXES {
                let value = pointer.axis_value(*axis);
                if value != 0.0 || matches!(axis, Axis::HatX | Axis::HatY) {
                    pads.motion(device, *code, value);
                }
            }
        }
        _ => {}
    }
}

#[cfg(target_os = "android")]
fn is_gamepad(source: Source) -> bool {
    matches!(source, Source::Gamepad | Source::Joystick | Source::Dpad)
}

#[cfg(target_os = "android")]
const AXES: &[(Axis, i32)] = &[
    (Axis::X, 0),
    (Axis::Y, 1),
    (Axis::Z, 11),
    (Axis::Rx, 12),
    (Axis::Ry, 13),
    (Axis::Rz, 14),
    (Axis::HatX, 15),
    (Axis::HatY, 16),
    (Axis::Ltrigger, 17),
    (Axis::Rtrigger, 18),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_parses_bridge_lines() {
        let mut pads = AndroidPads::new();
        pads.key(3, 96, true);
        pads.motion(3, 0, 0.5);
        assert!(pads.connected());
    }
}
