use glass_bench_core::input::{KeyName, Mods};
use winit::keyboard::{Key as WKey, KeyCode, ModifiersState, NamedKey, PhysicalKey};

pub fn key_name(k: &WKey) -> KeyName {
    match k {
        WKey::Named(n) => match n {
            NamedKey::ArrowUp => KeyName::Up,
            NamedKey::ArrowDown => KeyName::Down,
            NamedKey::ArrowLeft => KeyName::Left,
            NamedKey::ArrowRight => KeyName::Right,
            NamedKey::Enter => KeyName::Enter,
            NamedKey::Space => KeyName::Space,
            NamedKey::Escape => KeyName::Escape,
            NamedKey::BrowserBack | NamedKey::GoBack => KeyName::Escape,
            NamedKey::Backspace => KeyName::Backspace,
            NamedKey::Delete => KeyName::Delete,
            NamedKey::Tab => KeyName::Tab,
            NamedKey::Home => KeyName::Home,
            NamedKey::End => KeyName::End,
            NamedKey::PageUp => KeyName::PageUp,
            NamedKey::PageDown => KeyName::PageDown,
            NamedKey::F11 => KeyName::F11,
            NamedKey::Info => KeyName::Info,
            NamedKey::F3 => KeyName::DebugOverlay,
            NamedKey::MediaPlay => KeyName::Play,
            NamedKey::MediaPause => KeyName::Pause,
            NamedKey::MediaPlayPause => KeyName::PlayPause,
            NamedKey::MediaStop => KeyName::Stop,
            NamedKey::MediaRewind => KeyName::Rewind,
            NamedKey::MediaFastForward => KeyName::FastForward,
            NamedKey::MediaTrackNext => KeyName::FastForward,
            NamedKey::MediaTrackPrevious => KeyName::Rewind,
            NamedKey::ChannelUp => KeyName::ChannelUp,
            NamedKey::ChannelDown => KeyName::ChannelDown,
            NamedKey::ColorF1Green => KeyName::Green,
            NamedKey::ColorF2Yellow => KeyName::Yellow,
            NamedKey::ColorF3Blue => KeyName::Blue,
            _ => KeyName::Other,
        },
        WKey::Character(s) => {
            let mut it = s.chars();
            match (it.next(), it.next()) {
                (Some(c), None) => KeyName::of_char(c),
                _ => KeyName::Other,
            }
        }
        _ => KeyName::Other,
    }
}

pub fn key_name_physical(logical: &WKey, physical: &PhysicalKey) -> KeyName {
    key_name(logical).or_position(match physical {
        PhysicalKey::Code(code) => latin_of(*code),
        _ => None,
    })
}

fn latin_of(code: KeyCode) -> Option<char> {
    Some(match code {
        KeyCode::KeyA => 'a',
        KeyCode::KeyB => 'b',
        KeyCode::KeyC => 'c',
        KeyCode::KeyD => 'd',
        KeyCode::KeyE => 'e',
        KeyCode::KeyF => 'f',
        KeyCode::KeyG => 'g',
        KeyCode::KeyH => 'h',
        KeyCode::KeyI => 'i',
        KeyCode::KeyJ => 'j',
        KeyCode::KeyK => 'k',
        KeyCode::KeyL => 'l',
        KeyCode::KeyM => 'm',
        KeyCode::KeyN => 'n',
        KeyCode::KeyO => 'o',
        KeyCode::KeyP => 'p',
        KeyCode::KeyQ => 'q',
        KeyCode::KeyR => 'r',
        KeyCode::KeyS => 's',
        KeyCode::KeyT => 't',
        KeyCode::KeyU => 'u',
        KeyCode::KeyV => 'v',
        KeyCode::KeyW => 'w',
        KeyCode::KeyX => 'x',
        KeyCode::KeyY => 'y',
        KeyCode::KeyZ => 'z',
        _ => return None,
    })
}

pub fn mods_of(m: ModifiersState) -> Mods {
    mods_with_command(m, cfg!(target_os = "macos"))
}

fn mods_with_command(m: ModifiersState, super_commands: bool) -> Mods {
    Mods {
        shift: m.shift_key(),
        ctrl: m.control_key() || super_commands && m.super_key(),
        alt: m.alt_key(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_key_is_the_shortcut_modifier_where_the_platform_says_so() {
        assert!(mods_with_command(ModifiersState::SUPER, true).ctrl);
        assert!(!mods_with_command(ModifiersState::SUPER, false).ctrl);
        assert!(mods_with_command(ModifiersState::CONTROL, true).ctrl);
    }

    #[test]
    fn named_keys_and_media_keys_map_to_key_names() {
        assert_eq!(key_name(&WKey::Named(NamedKey::Space)), KeyName::Space);
        assert_eq!(
            key_name(&WKey::Named(NamedKey::MediaPlayPause)),
            KeyName::PlayPause
        );
        assert_eq!(
            key_name(&WKey::Named(NamedKey::MediaTrackNext)),
            KeyName::FastForward
        );
        assert_eq!(key_name(&WKey::Named(NamedKey::F1)), KeyName::Other);
    }

    #[test]
    fn the_back_button_of_a_remote_or_phone_is_the_back_key() {
        for back in [NamedKey::BrowserBack, NamedKey::GoBack, NamedKey::Escape] {
            assert_eq!(key_name(&WKey::Named(back)), KeyName::Escape, "{back:?}");
        }
    }

    #[test]
    fn letters_are_lowercased_and_non_latin_layouts_fall_back_to_the_key_position() {
        assert_eq!(key_name(&WKey::Character("L".into())), KeyName::Char('l'));
        let cyrillic = WKey::Character("д".into());
        assert_eq!(
            key_name_physical(&cyrillic, &PhysicalKey::Code(KeyCode::KeyL)),
            KeyName::Char('l')
        );
        assert_eq!(
            key_name_physical(
                &WKey::Named(NamedKey::Enter),
                &PhysicalKey::Code(KeyCode::Enter)
            ),
            KeyName::Enter
        );
    }

    #[test]
    fn modifiers_carry_over() {
        let m = mods_of(ModifiersState::CONTROL | ModifiersState::SHIFT);
        assert!(m.ctrl && m.shift && !m.alt);
    }
}
