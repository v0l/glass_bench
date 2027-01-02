#![allow(unsafe_code)]

use glasswork_game::android_pads::AndroidPads;
use glasswork_game::controls::Controls;
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{NativeKeyCode, PhysicalKey};

#[cfg(any(target_os = "android", test))]
pub struct AndroidPadInput {
    pads: AndroidPads,
    seen: Vec<String>,
}

#[cfg(any(target_os = "android", test))]
impl AndroidPadInput {
    #[cfg(target_os = "android")]
    pub fn attach(_app: &winit::platform::android::activity::AndroidApp) -> Option<Self> {
        log::info!("android pads attached, waiting for gamepad keys through winit");
        Some(AndroidPadInput {
            pads: AndroidPads::new(),
            seen: Vec::new(),
        })
    }

    pub fn feed_key<A: Copy + PartialEq>(
        &mut self,
        event: &WindowEvent,
        players: &mut [Controls<A>],
        slot: usize,
    ) {
        let WindowEvent::KeyboardInput {
            device_id, event, ..
        } = event
        else {
            return;
        };
        let Some(keycode) = android_keycode(event) else {
            return;
        };
        log::debug!(
            "pad key device {:?} keycode {keycode} state {:?}",
            device_id,
            event.state
        );
        self.pads.key(
            device_id_to_i32(device_id),
            keycode,
            event.state == ElementState::Pressed,
        );
        let lines = self.pads.drain_players(players, slot);
        for line in lines {
            log::info!("{line}");
        }
        let names = self.pads.names();
        if names != self.seen {
            self.seen = names.clone();
            log::info!("gamepads: {names:?}");
        }
    }
}

#[cfg(any(target_os = "android", test))]
fn device_id_to_i32(device_id: &winit::event::DeviceId) -> i32 {
    let text = format!("{device_id:?}");
    let start = text.find('(');
    let end = text.rfind(')');
    let id = start
        .zip(end)
        .and_then(|(start, end)| text.get(start + 1..end))
        .and_then(|digits| digits.parse::<i32>().ok())
        .unwrap_or(0);
    log::debug!("pad device id debug {text:?} parsed {id}");
    id
}

#[cfg(any(target_os = "android", test))]
fn android_keycode(event: &winit::event::KeyEvent) -> Option<i32> {
    match &event.physical_key {
        PhysicalKey::Unidentified(NativeKeyCode::Android(code)) => Some(*code as i32),
        PhysicalKey::Code(winit::keyboard::KeyCode::ArrowUp) => Some(19),
        PhysicalKey::Code(winit::keyboard::KeyCode::ArrowDown) => Some(20),
        PhysicalKey::Code(winit::keyboard::KeyCode::ArrowLeft) => Some(21),
        PhysicalKey::Code(winit::keyboard::KeyCode::ArrowRight) => Some(22),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glasswork_core::keymap::{KeyMap, Mode, PadButton};
    use winit::keyboard::Key;

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Act {
        Fire,
    }

    fn key_event(device: &winit::event::DeviceId, code: u32, down: bool) -> WindowEvent {
        let mut event: winit::event::KeyEvent = unsafe { std::mem::zeroed() };
        event.physical_key = PhysicalKey::Unidentified(NativeKeyCode::Android(code));
        event.logical_key = Key::Unidentified(winit::keyboard::NativeKey::Android(code));
        event.state = if down {
            ElementState::Pressed
        } else {
            ElementState::Released
        };
        WindowEvent::KeyboardInput {
            device_id: *device,
            event,
            is_synthetic: false,
        }
    }

    #[test]
    fn android_key_event_drives_controls_through_feed_key() {
        let mut input = AndroidPadInput {
            pads: AndroidPads::new(),
            seen: Vec::new(),
        };
        let device = winit::event::DeviceId::dummy();
        let mut players = vec![Controls::new(KeyMap::new().bind(
            PadButton::South,
            Mode::Any,
            Act::Fire,
        ))];
        input.feed_key(&key_event(&device, 96, true), &mut players, 0);
        assert!(players[0].held(Act::Fire));
        input.feed_key(&key_event(&device, 96, false), &mut players, 0);
        assert!(!players[0].held(Act::Fire));
    }

    #[test]
    fn arrow_physical_keys_map_to_dpad() {
        let mut event: winit::event::KeyEvent = unsafe { std::mem::zeroed() };
        event.physical_key = PhysicalKey::Code(winit::keyboard::KeyCode::ArrowLeft);
        assert_eq!(android_keycode(&event), Some(21));
    }
}
