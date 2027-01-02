use crate::pads::{PadAxis, PadEvent};
use glasswork_core::keymap::PadButton;

pub const ANDROID_KEY_DPAD_UP: i32 = 19;
pub const ANDROID_KEY_DPAD_DOWN: i32 = 20;
pub const ANDROID_KEY_DPAD_LEFT: i32 = 21;
pub const ANDROID_KEY_DPAD_RIGHT: i32 = 22;
pub const ANDROID_KEY_BUTTON_A: i32 = 96;
pub const ANDROID_KEY_BUTTON_B: i32 = 97;
pub const ANDROID_KEY_BUTTON_X: i32 = 99;
pub const ANDROID_KEY_BUTTON_Y: i32 = 100;
pub const ANDROID_KEY_BUTTON_L1: i32 = 102;
pub const ANDROID_KEY_BUTTON_R1: i32 = 103;
pub const ANDROID_KEY_BUTTON_L2: i32 = 104;
pub const ANDROID_KEY_BUTTON_R2: i32 = 105;
pub const ANDROID_KEY_BUTTON_START: i32 = 108;
pub const ANDROID_KEY_BUTTON_SELECT: i32 = 109;
pub const ANDROID_KEY_BUTTON_MODE: i32 = 110;

pub const ANDROID_AXIS_X: i32 = 0;
pub const ANDROID_AXIS_Y: i32 = 1;
pub const ANDROID_AXIS_Z: i32 = 11;
pub const ANDROID_AXIS_RX: i32 = 12;
pub const ANDROID_AXIS_RY: i32 = 13;
pub const ANDROID_AXIS_RZ: i32 = 14;
pub const ANDROID_AXIS_HAT_X: i32 = 15;
pub const ANDROID_AXIS_HAT_Y: i32 = 16;
pub const ANDROID_AXIS_LTRIGGER: i32 = 17;
pub const ANDROID_AXIS_RTRIGGER: i32 = 18;

pub fn android_key_button(keycode: i32) -> Option<PadButton> {
    Some(match keycode {
        ANDROID_KEY_DPAD_UP => PadButton::DpadUp,
        ANDROID_KEY_DPAD_DOWN => PadButton::DpadDown,
        ANDROID_KEY_DPAD_LEFT => PadButton::DpadLeft,
        ANDROID_KEY_DPAD_RIGHT => PadButton::DpadRight,
        ANDROID_KEY_BUTTON_A => PadButton::South,
        ANDROID_KEY_BUTTON_B => PadButton::East,
        ANDROID_KEY_BUTTON_X => PadButton::West,
        ANDROID_KEY_BUTTON_Y => PadButton::North,
        ANDROID_KEY_BUTTON_L1 => PadButton::ShoulderLeft,
        ANDROID_KEY_BUTTON_R1 => PadButton::ShoulderRight,
        ANDROID_KEY_BUTTON_START => PadButton::Start,
        ANDROID_KEY_BUTTON_SELECT => PadButton::Select,
        _ => return None,
    })
}

pub fn android_key_event(keycode: i32, down: bool) -> Option<PadEvent> {
    Some(PadEvent::Button(android_key_button(keycode)?, down))
}

pub fn android_motion_event(axis: i32, value: f32) -> Vec<PadEvent> {
    let mut out = Vec::new();
    let push = |out: &mut Vec<PadEvent>, axis: PadAxis, value: f32| {
        if value.is_finite() {
            out.push(PadEvent::Axis(axis, value.clamp(-1.0, 1.0)));
        }
    };
    match axis {
        ANDROID_AXIS_X => push(&mut out, PadAxis::LeftX, value),
        ANDROID_AXIS_Y => push(&mut out, PadAxis::LeftY, value),
        ANDROID_AXIS_RX => push(&mut out, PadAxis::RightX, value),
        ANDROID_AXIS_RY => push(&mut out, PadAxis::RightY, value),
        ANDROID_AXIS_Z => push(&mut out, PadAxis::LeftTrigger, clamp01(value)),
        ANDROID_AXIS_RZ => push(&mut out, PadAxis::RightTrigger, clamp01(value)),
        ANDROID_AXIS_LTRIGGER => push(&mut out, PadAxis::LeftTrigger, clamp01(value)),
        ANDROID_AXIS_RTRIGGER => push(&mut out, PadAxis::RightTrigger, clamp01(value)),
        ANDROID_AXIS_HAT_X => {
            if value > 0.5 {
                out.push(PadEvent::Button(PadButton::DpadRight, true));
                out.push(PadEvent::Button(PadButton::DpadLeft, false));
            } else if value < -0.5 {
                out.push(PadEvent::Button(PadButton::DpadLeft, true));
                out.push(PadEvent::Button(PadButton::DpadRight, false));
            } else {
                out.push(PadEvent::Button(PadButton::DpadLeft, false));
                out.push(PadEvent::Button(PadButton::DpadRight, false));
            }
        }
        ANDROID_AXIS_HAT_Y => {
            if value > 0.5 {
                out.push(PadEvent::Button(PadButton::DpadDown, true));
                out.push(PadEvent::Button(PadButton::DpadUp, false));
            } else if value < -0.5 {
                out.push(PadEvent::Button(PadButton::DpadUp, true));
                out.push(PadEvent::Button(PadButton::DpadDown, false));
            } else {
                out.push(PadEvent::Button(PadButton::DpadUp, false));
                out.push(PadEvent::Button(PadButton::DpadDown, false));
            }
        }
        _ => {}
    }
    out
}

fn clamp01(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IosButtonKind {
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    ButtonA,
    ButtonB,
    ButtonX,
    ButtonY,
    Menu,
    Home,
    ShoulderLeft,
    ShoulderRight,
    TriggerLeft,
    TriggerRight,
    Unknown,
}

pub fn ios_button(kind: IosButtonKind, down: bool) -> Option<PadEvent> {
    let button = match kind {
        IosButtonKind::DpadUp => PadButton::DpadUp,
        IosButtonKind::DpadDown => PadButton::DpadDown,
        IosButtonKind::DpadLeft => PadButton::DpadLeft,
        IosButtonKind::DpadRight => PadButton::DpadRight,
        IosButtonKind::ButtonA => PadButton::South,
        IosButtonKind::ButtonB => PadButton::East,
        IosButtonKind::ButtonX => PadButton::West,
        IosButtonKind::ButtonY => PadButton::North,
        IosButtonKind::Menu => PadButton::Start,
        IosButtonKind::Home => PadButton::Select,
        IosButtonKind::ShoulderLeft => PadButton::ShoulderLeft,
        IosButtonKind::ShoulderRight => PadButton::ShoulderRight,
        IosButtonKind::Unknown => return None,
        IosButtonKind::TriggerLeft => PadButton::ShoulderLeft,
        IosButtonKind::TriggerRight => PadButton::ShoulderRight,
    };
    Some(PadEvent::Button(button, down))
}

pub fn ios_button_value(kind: IosButtonKind, value: f32) -> Vec<PadEvent> {
    match kind {
        IosButtonKind::TriggerLeft => vec![PadEvent::Axis(PadAxis::LeftTrigger, clamp01(value))],
        IosButtonKind::TriggerRight => {
            vec![PadEvent::Axis(PadAxis::RightTrigger, clamp01(value))]
        }
        other => ios_button(other, value > 0.5).into_iter().collect(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IosAxisKind {
    LeftX,
    LeftY,
    RightX,
    RightY,
}

pub fn ios_axis(kind: IosAxisKind, value: f32) -> Option<PadEvent> {
    if !value.is_finite() {
        return None;
    }
    Some(PadEvent::Axis(
        match kind {
            IosAxisKind::LeftX => PadAxis::LeftX,
            IosAxisKind::LeftY => PadAxis::LeftY,
            IosAxisKind::RightX => PadAxis::RightX,
            IosAxisKind::RightY => PadAxis::RightY,
        },
        value.clamp(-1.0, 1.0),
    ))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IosPadSnapshot {
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub button_a: f32,
    pub button_b: f32,
    pub button_x: f32,
    pub button_y: f32,
    pub menu: f32,
    pub home: f32,
    pub dpad_up: f32,
    pub dpad_down: f32,
    pub dpad_left: f32,
    pub dpad_right: f32,
    pub shoulder_left: f32,
    pub shoulder_right: f32,
}

pub fn ios_snapshot_to_events(snap: &IosPadSnapshot) -> Vec<PadEvent> {
    ios_snapshot_diff(&IosPadSnapshot::default(), snap)
}

pub fn ios_snapshot_diff(prev: &IosPadSnapshot, cur: &IosPadSnapshot) -> Vec<PadEvent> {
    let mut out = Vec::new();
    if prev.left_x != cur.left_x {
        out.extend(ios_axis(IosAxisKind::LeftX, cur.left_x));
    }
    if prev.left_y != cur.left_y {
        out.extend(ios_axis(IosAxisKind::LeftY, cur.left_y));
    }
    if prev.right_x != cur.right_x {
        out.extend(ios_axis(IosAxisKind::RightX, cur.right_x));
    }
    if prev.right_y != cur.right_y {
        out.extend(ios_axis(IosAxisKind::RightY, cur.right_y));
    }
    if prev.left_trigger != cur.left_trigger {
        out.extend(ios_button_value(
            IosButtonKind::TriggerLeft,
            cur.left_trigger,
        ));
    }
    if prev.right_trigger != cur.right_trigger {
        out.extend(ios_button_value(
            IosButtonKind::TriggerRight,
            cur.right_trigger,
        ));
    }
    let button = |prev: f32, cur: f32, kind: IosButtonKind, out: &mut Vec<PadEvent>| {
        if (prev > 0.5) != (cur > 0.5) {
            out.extend(ios_button(kind, cur > 0.5));
        }
    };
    button(
        prev.button_a,
        cur.button_a,
        IosButtonKind::ButtonA,
        &mut out,
    );
    button(
        prev.button_b,
        cur.button_b,
        IosButtonKind::ButtonB,
        &mut out,
    );
    button(
        prev.button_x,
        cur.button_x,
        IosButtonKind::ButtonX,
        &mut out,
    );
    button(
        prev.button_y,
        cur.button_y,
        IosButtonKind::ButtonY,
        &mut out,
    );
    button(prev.menu, cur.menu, IosButtonKind::Menu, &mut out);
    button(prev.home, cur.home, IosButtonKind::Home, &mut out);
    button(prev.dpad_up, cur.dpad_up, IosButtonKind::DpadUp, &mut out);
    button(
        prev.dpad_down,
        cur.dpad_down,
        IosButtonKind::DpadDown,
        &mut out,
    );
    button(
        prev.dpad_left,
        cur.dpad_left,
        IosButtonKind::DpadLeft,
        &mut out,
    );
    button(
        prev.dpad_right,
        cur.dpad_right,
        IosButtonKind::DpadRight,
        &mut out,
    );
    button(
        prev.shoulder_left,
        cur.shoulder_left,
        IosButtonKind::ShoulderLeft,
        &mut out,
    );
    button(
        prev.shoulder_right,
        cur.shoulder_right,
        IosButtonKind::ShoulderRight,
        &mut out,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_keycodes_follow_aosp_values() {
        assert_eq!(android_key_button(96), Some(PadButton::South));
        assert_eq!(android_key_button(97), Some(PadButton::East));
        assert_eq!(android_key_button(99), Some(PadButton::West));
        assert_eq!(android_key_button(100), Some(PadButton::North));
        assert_eq!(android_key_button(102), Some(PadButton::ShoulderLeft));
        assert_eq!(android_key_button(103), Some(PadButton::ShoulderRight));
        assert_eq!(android_key_button(108), Some(PadButton::Start));
        assert_eq!(android_key_button(109), Some(PadButton::Select));
        assert_eq!(android_key_button(19), Some(PadButton::DpadUp));
        assert_eq!(android_key_button(22), Some(PadButton::DpadRight));
        assert_eq!(android_key_button(110), None);
        assert_eq!(android_key_button(4), None);
        assert_eq!(
            android_key_event(96, true),
            Some(PadEvent::Button(PadButton::South, true))
        );
    }

    #[test]
    fn android_motion_axes_map_and_clamp() {
        assert_eq!(
            android_motion_event(0, 2.0),
            vec![PadEvent::Axis(PadAxis::LeftX, 1.0)]
        );
        assert_eq!(
            android_motion_event(1, -0.5),
            vec![PadEvent::Axis(PadAxis::LeftY, -0.5)]
        );
        assert_eq!(
            android_motion_event(12, 0.25),
            vec![PadEvent::Axis(PadAxis::RightX, 0.25)]
        );
        assert_eq!(
            android_motion_event(13, 0.25),
            vec![PadEvent::Axis(PadAxis::RightY, 0.25)]
        );
        assert_eq!(
            android_motion_event(11, -0.5),
            vec![PadEvent::Axis(PadAxis::LeftTrigger, 0.0)]
        );
        assert_eq!(
            android_motion_event(17, 0.4),
            vec![PadEvent::Axis(PadAxis::LeftTrigger, 0.4)]
        );
        assert_eq!(
            android_motion_event(18, 1.5),
            vec![PadEvent::Axis(PadAxis::RightTrigger, 1.0)]
        );
        assert!(android_motion_event(0, f32::NAN).is_empty());
        assert!(android_motion_event(2, 1.0).is_empty());
        assert_eq!(
            android_motion_event(15, 1.0),
            vec![
                PadEvent::Button(PadButton::DpadRight, true),
                PadEvent::Button(PadButton::DpadLeft, false),
            ]
        );
        assert_eq!(
            android_motion_event(16, 0.0),
            vec![
                PadEvent::Button(PadButton::DpadUp, false),
                PadEvent::Button(PadButton::DpadDown, false),
            ]
        );
    }

    #[test]
    fn ios_buttons_follow_gamecontroller_order() {
        assert_eq!(
            ios_button(IosButtonKind::ButtonA, true),
            Some(PadEvent::Button(PadButton::South, true))
        );
        assert_eq!(
            ios_button(IosButtonKind::ButtonB, false),
            Some(PadEvent::Button(PadButton::East, false))
        );
        assert_eq!(
            ios_button(IosButtonKind::ButtonX, true),
            Some(PadEvent::Button(PadButton::West, true))
        );
        assert_eq!(
            ios_button(IosButtonKind::ButtonY, true),
            Some(PadEvent::Button(PadButton::North, true))
        );
        assert_eq!(
            ios_button(IosButtonKind::Menu, true),
            Some(PadEvent::Button(PadButton::Start, true))
        );
        assert_eq!(
            ios_button(IosButtonKind::Home, true),
            Some(PadEvent::Button(PadButton::Select, true))
        );
        assert_eq!(ios_button(IosButtonKind::Unknown, true), None);
        assert_eq!(
            ios_button_value(IosButtonKind::TriggerLeft, 0.7),
            vec![PadEvent::Axis(PadAxis::LeftTrigger, 0.7)]
        );
        assert_eq!(
            ios_button_value(IosButtonKind::TriggerRight, -1.0),
            vec![PadEvent::Axis(PadAxis::RightTrigger, 0.0)]
        );
        assert_eq!(
            ios_axis(IosAxisKind::LeftX, 2.0),
            Some(PadEvent::Axis(PadAxis::LeftX, 1.0))
        );
        assert_eq!(ios_axis(IosAxisKind::RightY, f32::INFINITY), None);
    }
}
