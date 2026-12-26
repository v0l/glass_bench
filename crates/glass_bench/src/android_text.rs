use glass_bench_core::input::Ime;
use glass_bench_core::text_field::{TextState, floor_boundary};
use glass_bench_core::text_focus::KeyboardHint;

const CLASS_TEXT: i32 = 0x1;
const CLASS_NUMBER: i32 = 0x2;
const VARIATION_URI: i32 = 0x10;
const VARIATION_PASSWORD: i32 = 0x80;
const FLAG_CAP_SENTENCES: i32 = 0x4000;
const FLAG_AUTO_CORRECT: i32 = 0x8000;
const FLAG_NO_SUGGESTIONS: i32 = 0x80000;

const ACTION_GO: i32 = 2;
const ACTION_SEARCH: i32 = 3;
const ACTION_DONE: i32 = 6;
const NO_FULLSCREEN: i32 = 0x0200_0000;
const NO_EXTRACT_UI: i32 = 0x1000_0000;

pub fn input_type(hint: KeyboardHint) -> i32 {
    match hint {
        KeyboardHint::Text => CLASS_TEXT | FLAG_CAP_SENTENCES | FLAG_AUTO_CORRECT,
        KeyboardHint::Search => CLASS_TEXT,
        KeyboardHint::Number => CLASS_NUMBER,
        KeyboardHint::Url => CLASS_TEXT | VARIATION_URI | FLAG_NO_SUGGESTIONS,
        KeyboardHint::Password => CLASS_TEXT | VARIATION_PASSWORD | FLAG_NO_SUGGESTIONS,
    }
}

pub fn ime_options(hint: KeyboardHint) -> i32 {
    let action = match hint {
        KeyboardHint::Search => ACTION_SEARCH,
        KeyboardHint::Url => ACTION_GO,
        KeyboardHint::Text | KeyboardHint::Number | KeyboardHint::Password => ACTION_DONE,
    };
    action | NO_FULLSCREEN | NO_EXTRACT_UI
}

pub fn utf16_offset(text: &str, byte: usize) -> usize {
    text[..floor_boundary(text, byte)].encode_utf16().count()
}

pub fn byte_offset(text: &str, utf16: usize) -> usize {
    let mut seen = 0;
    for (at, c) in text.char_indices() {
        if seen + c.len_utf16() > utf16 {
            return at;
        }
        seen += c.len_utf16();
    }
    text.len()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Show {
        generation: i32,
        input_type: i32,
        ime_options: i32,
        state: TextState,
    },
    Update {
        generation: i32,
        state: TextState,
    },
    Hide,
}

#[derive(Debug, Default)]
pub struct TextMirror {
    generation: i32,
    known: Option<(KeyboardHint, TextState)>,
}

impl TextMirror {
    pub fn sync(
        &mut self,
        show_requested: bool,
        current: Option<(KeyboardHint, TextState)>,
    ) -> Option<Action> {
        let Some((hint, state)) = current else {
            return self.known.take().map(|_| Action::Hide);
        };
        let restart = show_requested || self.known.as_ref().is_none_or(|k| k.0 != hint);
        if !restart && self.known.as_ref().is_some_and(|k| k.1 == state) {
            return None;
        }
        self.generation = self.generation.wrapping_add(1);
        self.known = Some((hint, state.clone()));
        let generation = self.generation;
        Some(if restart {
            Action::Show {
                generation,
                input_type: input_type(hint),
                ime_options: ime_options(hint),
                state,
            }
        } else {
            Action::Update { generation, state }
        })
    }

    pub fn receive(&mut self, update: &str) -> Option<Ime> {
        let (head, text) = update.split_once('\n')?;
        let mut head = head.split(' ').map(str::parse::<i64>);
        let mut next = || head.next()?.ok();
        if next()? != i64::from(self.generation) {
            return None;
        }
        let known = self.known.as_mut()?;
        let kind = next()?;
        if kind == 1 {
            return Some(Ime::Submit);
        }
        if kind == 2 {
            return Some(Ime::Back);
        }
        let mut offset = || next().map(|n| usize::try_from(n).ok().map(|n| byte_offset(text, n)));
        let anchor = offset()??;
        let caret = offset()??;
        let marked = offset()?.zip(offset()?).map(|(a, b)| (a.min(b), a.max(b)));
        let state = TextState {
            text: text.to_string(),
            anchor,
            caret,
            marked: marked.filter(|(a, b)| a < b),
        };
        known.1 = state.clone();
        Some(Ime::Replace(state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(text: &str) -> TextState {
        TextState {
            text: text.into(),
            anchor: text.len(),
            caret: text.len(),
            marked: None,
        }
    }

    fn shown(mirror: &mut TextMirror, text: &str) -> i32 {
        match mirror.sync(true, Some((KeyboardHint::Text, state(text)))) {
            Some(Action::Show { generation, .. }) => generation,
            other => panic!("expected a show, got {other:?}"),
        }
    }

    #[test]
    fn every_hint_has_its_own_keyboard_layout() {
        let hints = [
            KeyboardHint::Text,
            KeyboardHint::Search,
            KeyboardHint::Number,
            KeyboardHint::Url,
            KeyboardHint::Password,
        ];
        let layouts: std::collections::HashSet<(i32, i32)> = hints
            .iter()
            .map(|&h| (input_type(h), ime_options(h)))
            .collect();
        assert_eq!(layouts.len(), hints.len());
    }

    #[test]
    fn offsets_cross_between_utf16_and_bytes() {
        let text = "a\u{1F600}\u{65E5}b";
        assert_eq!(utf16_offset(text, 5), 3);
        assert_eq!(byte_offset(text, 3), 5);
        assert_eq!(byte_offset(text, 2), 1);
        assert_eq!(byte_offset(text, 99), text.len());
    }

    #[test]
    fn composed_text_from_the_keyboard_becomes_a_replacement() {
        let mut m = TextMirror::default();
        let g = shown(&mut m, "");
        let ime = m.receive(&format!("{g} 0 3 3 0 3\n\u{1F600}x"));
        let expected = TextState {
            marked: Some((0, 5)),
            ..state("\u{1F600}x")
        };
        assert_eq!(ime, Some(Ime::Replace(expected.clone())));
        assert_eq!(m.sync(false, Some((KeyboardHint::Text, expected))), None);
    }

    #[test]
    fn a_change_by_the_app_is_sent_to_the_keyboard_and_older_updates_dropped() {
        let mut m = TextMirror::default();
        let g = shown(&mut m, "sent");
        let cleared = m.sync(false, Some((KeyboardHint::Text, state(""))));
        assert!(matches!(cleared, Some(Action::Update { .. })));
        assert_eq!(m.receive(&format!("{g} 0 4 4 -1 -1\nsent")), None);
    }

    #[test]
    fn leaving_the_field_hides_once() {
        let mut m = TextMirror::default();
        shown(&mut m, "");
        assert_eq!(m.sync(false, None), Some(Action::Hide));
        assert_eq!(m.sync(false, None), None);
    }

    #[test]
    fn the_keyboard_action_key_submits() {
        let mut m = TextMirror::default();
        let g = shown(&mut m, "q");
        assert_eq!(m.receive(&format!("{g} 1\n")), Some(Ime::Submit));
    }

    #[test]
    fn back_from_the_soft_keyboard_is_a_back_press() {
        let mut m = TextMirror::default();
        let g = shown(&mut m, "q");
        assert_eq!(m.receive(&format!("{g} 2\n")), Some(Ime::Back));
        assert_eq!(m.receive("7 2\n"), None);
    }
}
