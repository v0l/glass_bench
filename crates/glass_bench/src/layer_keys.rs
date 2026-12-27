use glass_bench_core::input::{Button, Event, KeyName, Mods};
use smithay_client_toolkit::seat::keyboard::{Keysym, Modifiers};
use smithay_client_toolkit::seat::pointer::{
    AxisScroll, BTN_BACK, BTN_EXTRA, BTN_FORWARD, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, BTN_SIDE,
};
use xkbcommon::xkb;

const EVDEV_TO_XKB: u32 = 8;

pub fn key_name(sym: Keysym) -> KeyName {
    match sym {
        Keysym::Up | Keysym::KP_Up => KeyName::Up,
        Keysym::Down | Keysym::KP_Down => KeyName::Down,
        Keysym::Left | Keysym::KP_Left => KeyName::Left,
        Keysym::Right | Keysym::KP_Right => KeyName::Right,
        Keysym::Return | Keysym::KP_Enter => KeyName::Enter,
        Keysym::space => KeyName::Space,
        Keysym::Escape | Keysym::XF86_Back => KeyName::Escape,
        Keysym::BackSpace => KeyName::Backspace,
        Keysym::Delete | Keysym::KP_Delete => KeyName::Delete,
        Keysym::Tab | Keysym::ISO_Left_Tab => KeyName::Tab,
        Keysym::Home | Keysym::KP_Home => KeyName::Home,
        Keysym::End | Keysym::KP_End => KeyName::End,
        Keysym::Page_Up | Keysym::KP_Page_Up => KeyName::PageUp,
        Keysym::Page_Down | Keysym::KP_Page_Down => KeyName::PageDown,
        Keysym::F11 => KeyName::F11,
        Keysym::XF86_Info => KeyName::Info,
        Keysym::F3 => KeyName::DebugOverlay,
        Keysym::XF86_AudioPlay => KeyName::Play,
        Keysym::XF86_AudioPause => KeyName::Pause,
        Keysym::XF86_AudioStop => KeyName::Stop,
        Keysym::XF86_AudioRewind | Keysym::XF86_AudioPrev => KeyName::Rewind,
        Keysym::XF86_AudioForward | Keysym::XF86_AudioNext => KeyName::FastForward,
        Keysym::XF86_ChannelUp => KeyName::ChannelUp,
        Keysym::XF86_ChannelDown => KeyName::ChannelDown,
        Keysym::XF86_Green => KeyName::Green,
        Keysym::XF86_Yellow => KeyName::Yellow,
        Keysym::XF86_Blue => KeyName::Blue,
        other => other
            .key_char()
            .filter(|c| !c.is_control())
            .map_or(KeyName::Other, KeyName::of_char),
    }
}

pub struct LatinKeys(Option<xkb::Keymap>);

impl LatinKeys {
    pub fn new() -> LatinKeys {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let map = xkb::Keymap::new_from_names(
            &context,
            "",
            "",
            "us",
            "",
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        );
        if map.is_none() {
            log::warn!("no us keymap: shortcuts on non latin layouts stay unnamed");
        }
        LatinKeys(map)
    }

    pub fn at(&self, evdev_code: u32) -> Option<char> {
        let map = self.0.as_ref()?;
        let code = xkb::Keycode::new(evdev_code.checked_add(EVDEV_TO_XKB)?);
        let sym = map.key_get_syms_by_level(code, 0, 0).first()?;
        char::from_u32(xkb::keysym_to_utf32(*sym)).filter(char::is_ascii_lowercase)
    }

    pub fn name(&self, sym: Keysym, evdev_code: u32) -> KeyName {
        key_name(sym).or_position(self.at(evdev_code))
    }
}

impl Default for LatinKeys {
    fn default() -> LatinKeys {
        LatinKeys::new()
    }
}

pub fn mods_of(m: Modifiers) -> Mods {
    Mods {
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
    }
}

pub fn button_of(code: u32) -> Option<Button> {
    match code {
        BTN_LEFT => Some(Button::Left),
        BTN_RIGHT => Some(Button::Right),
        BTN_MIDDLE => Some(Button::Middle),
        BTN_SIDE | BTN_BACK => Some(Button::Back),
        BTN_EXTRA | BTN_FORWARD => Some(Button::Forward),
        _ => None,
    }
}

pub fn wheel_event(
    horizontal: AxisScroll,
    vertical: AxisScroll,
    scale: f64,
    mods: Mods,
) -> Option<Event> {
    let steps = |a: AxisScroll| {
        if a.value120 != 0 {
            a.value120 as f32 / 120.0
        } else {
            a.discrete as f32
        }
    };
    let (x, y) = (steps(horizontal), steps(vertical));
    let lines = x != 0.0 || y != 0.0;
    let (x, y) = if lines {
        (x, y)
    } else {
        (
            (horizontal.absolute * scale) as f32,
            (vertical.absolute * scale) as f32,
        )
    };
    (x != 0.0 || y != 0.0).then_some(Event::Wheel {
        dx: -x,
        dy: -y,
        lines,
        mods,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glass_bench_core::input::{Command, Input};

    #[test]
    fn every_named_key_has_a_keysym() {
        let syms = [
            Keysym::Up,
            Keysym::Down,
            Keysym::Left,
            Keysym::Right,
            Keysym::Return,
            Keysym::space,
            Keysym::Escape,
            Keysym::BackSpace,
            Keysym::Delete,
            Keysym::Tab,
            Keysym::Home,
            Keysym::End,
            Keysym::Page_Up,
            Keysym::Page_Down,
            Keysym::F11,
            Keysym::XF86_Info,
            Keysym::F3,
            Keysym::XF86_AudioPlay,
            Keysym::XF86_AudioPause,
            Keysym::XF86_AudioStop,
            Keysym::XF86_AudioRewind,
            Keysym::XF86_AudioForward,
            Keysym::XF86_ChannelUp,
            Keysym::XF86_ChannelDown,
            Keysym::XF86_Green,
            Keysym::XF86_Yellow,
            Keysym::XF86_Blue,
        ];
        let got: Vec<KeyName> = syms.into_iter().map(key_name).collect();
        for named in KeyName::NAMED {
            if named != KeyName::PlayPause {
                assert!(got.contains(&named), "{named:?}");
            }
        }
        assert_eq!(key_name(Keysym::L), KeyName::Char('l'));
        assert_eq!(key_name(Keysym::Shift_L), KeyName::Other);
    }

    #[test]
    fn a_non_latin_layout_falls_back_to_the_key_position() {
        let keys = LatinKeys::new();
        let evdev_l = 38;
        assert_eq!(keys.at(evdev_l), Some('l'));
        assert_eq!(keys.at(u32::MAX), None);
        assert_eq!(keys.name(Keysym::Cyrillic_de, evdev_l), KeyName::Char('l'));
        assert_eq!(keys.name(Keysym::a, evdev_l), KeyName::Char('a'));
        assert_eq!(keys.name(Keysym::Return, evdev_l), KeyName::Enter);
    }

    fn scrolled(horizontal: AxisScroll, vertical: AxisScroll) -> (f32, f32) {
        let mut input = Input::new(false);
        let event = wheel_event(horizontal, vertical, 2.0, Mods::default()).unwrap();
        match input.handle(event, Default::default()).as_slice() {
            [Command::Scroll { dx, dy, .. }] => (*dx, *dy),
            other => panic!("no scroll: {other:?}"),
        }
    }

    #[test]
    fn wheel_down_scrolls_down_and_wheel_right_scrolls_right() {
        let none = AxisScroll::default();
        let notch = AxisScroll {
            absolute: 15.0,
            value120: 120,
            ..none
        };
        let finger = AxisScroll {
            absolute: 15.0,
            ..none
        };
        for axis in [notch, finger] {
            let (dx, dy) = scrolled(none, axis);
            assert!(dx == 0.0 && dy > 0.0, "down gave {dx},{dy}");
            let (dx, dy) = scrolled(axis, none);
            assert!(dx > 0.0 && dy == 0.0, "right gave {dx},{dy}");
        }
        assert_eq!(scrolled(none, finger), (0.0, 30.0));
        assert_eq!(wheel_event(none, none, 1.0, Mods::default()), None);
    }

    #[test]
    fn mouse_buttons_map_and_unknown_ones_are_dropped() {
        assert_eq!(button_of(BTN_LEFT), Some(Button::Left));
        assert_eq!(button_of(BTN_SIDE), Some(Button::Back));
        assert_eq!(button_of(0), None);
    }
}
