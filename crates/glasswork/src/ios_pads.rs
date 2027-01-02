#![allow(unsafe_code, unsafe_op_in_unsafe_fn)]

use glasswork_game::controls::Controls;
use glasswork_game::ios_pads::IosPads;
use glasswork_game::mobile_pads::IosPadSnapshot;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2_game_controller::{
    GCController, GCControllerButtonInput, GCControllerDirectionPad, GCExtendedGamepad,
};

pub struct IosPadInput {
    pads: IosPads,
}

impl IosPadInput {
    pub fn new() -> IosPadInput {
        IosPadInput {
            pads: IosPads::new(),
        }
    }

    pub fn poll<A: Copy + PartialEq>(
        &mut self,
        players: &mut [Controls<A>],
        slot: usize,
    ) -> Vec<String> {
        let mut seen = Vec::new();
        unsafe {
            for controller in GCController::controllers().iter() {
                let Some(gamepad) = controller.extendedGamepad() else {
                    continue;
                };
                let id = self.id_for(&controller);
                seen.push(format!("GameController {id}"));
                self.pads.snapshot(id, read(&gamepad));
            }
        }
        let mut lines = self.pads.poll_players(players, slot);
        if lines.is_empty() && !seen.is_empty() {
            lines.push(format!("gamepads: {seen:?}"));
        }
        lines
    }

    fn id_for(&self, controller: &GCController) -> u64 {
        let index: usize = unsafe { msg_send![controller, playerIndex] };
        index as u64
    }
}

impl Default for IosPadInput {
    fn default() -> IosPadInput {
        IosPadInput::new()
    }
}

unsafe fn read(gamepad: &GCExtendedGamepad) -> IosPadSnapshot {
    unsafe { read_inner(gamepad) }
}

unsafe fn read_inner(gamepad: &GCExtendedGamepad) -> IosPadSnapshot {
    let stick = |pad: Retained<GCControllerDirectionPad>| {
        let x: f32 = msg_send![&*pad.xAxis(), value];
        let y: f32 = msg_send![&*pad.yAxis(), value];
        (x, y)
    };
    let (left_x, left_y) = stick(gamepad.leftThumbstick());
    let (right_x, right_y) = stick(gamepad.rightThumbstick());
    let button =
        |input: Retained<GCControllerButtonInput>| -> f32 { unsafe { msg_send![&*input, value] } };
    let optional = |input: Option<Retained<GCControllerButtonInput>>| {
        input.map(|input| button(input)).unwrap_or(0.0)
    };
    let dpad = gamepad.dpad();
    IosPadSnapshot {
        left_x,
        left_y,
        right_x,
        right_y,
        left_trigger: button(gamepad.leftTrigger()),
        right_trigger: button(gamepad.rightTrigger()),
        button_a: button(gamepad.buttonA()),
        button_b: button(gamepad.buttonB()),
        button_x: button(gamepad.buttonX()),
        button_y: button(gamepad.buttonY()),
        menu: button(gamepad.buttonMenu()),
        home: optional(gamepad.buttonHome()),
        dpad_up: button(dpad.up()),
        dpad_down: button(dpad.down()),
        dpad_left: button(dpad.left()),
        dpad_right: button(dpad.right()),
        shoulder_left: button(gamepad.leftShoulder()),
        shoulder_right: button(gamepad.rightShoulder()),
    }
}
