use crate::prelude::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum KeyboardHint {
    #[default]
    Text,
    Search,
    Number,
    Url,
    Password,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardRequest {
    Show(KeyboardHint),
    Hide,
}

#[derive(Clone, Debug, Default)]
pub struct TextFocus {
    owner: Option<u64>,
    hint: KeyboardHint,
    keyboard: bool,
    requests: Vec<KeyboardRequest>,
}

impl TextFocus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn owner(&self) -> Option<u64> {
        self.owner
    }

    pub fn is_focused(&self, id: u64) -> bool {
        self.owner == Some(id)
    }

    pub fn typing(&self) -> bool {
        self.owner.is_some()
    }

    pub fn caret_blink(&self) -> bool {
        self.typing() && self.keyboard
    }

    pub fn keyboard_visible(&self) -> bool {
        self.keyboard
    }

    pub fn focus(&mut self, id: u64, hint: KeyboardHint) {
        if self.owner == Some(id) && self.keyboard && self.hint == hint {
            return;
        }
        self.summon(id, hint);
    }

    pub fn summon(&mut self, id: u64, hint: KeyboardHint) {
        self.owner = Some(id);
        self.hint = hint;
        self.keyboard = true;
        self.requests.push(KeyboardRequest::Show(hint));
    }

    pub fn release(&mut self, id: u64) {
        if self.owner == Some(id) {
            self.blur();
        }
    }

    pub fn blur(&mut self) {
        if self.owner.take().is_some() || self.keyboard {
            self.hide();
        }
    }

    pub fn close_keyboard(&mut self) -> bool {
        if !self.keyboard {
            return false;
        }
        self.hide();
        true
    }

    pub fn reopen_keyboard(&mut self) {
        if self.owner.is_some() && !self.keyboard {
            self.keyboard = true;
            self.requests.push(KeyboardRequest::Show(self.hint));
        }
    }

    fn hide(&mut self) {
        if self.keyboard {
            self.keyboard = false;
            self.requests.push(KeyboardRequest::Hide);
        }
    }

    pub fn drain_requests(&mut self) -> Vec<KeyboardRequest> {
        core::mem::take(&mut self.requests)
    }

    pub fn mode(&self) -> crate::keymap::Mode {
        if self.owner.is_some() {
            crate::keymap::Mode::Typing
        } else {
            crate::keymap::Mode::Browse
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_field_owns_the_keyboard() {
        let mut t = TextFocus::new();
        t.focus(1, KeyboardHint::Text);
        t.focus(2, KeyboardHint::Number);
        assert!(!t.is_focused(1));
        assert!(t.is_focused(2));
        assert_eq!(
            t.drain_requests(),
            vec![
                KeyboardRequest::Show(KeyboardHint::Text),
                KeyboardRequest::Show(KeyboardHint::Number)
            ]
        );
    }

    #[test]
    fn the_keyboard_follows_focus() {
        let mut t = TextFocus::new();
        t.focus(1, KeyboardHint::Search);
        assert!(t.keyboard_visible());
        t.blur();
        assert!(!t.keyboard_visible());
        assert_eq!(t.owner(), None);
        assert_eq!(t.drain_requests().last(), Some(&KeyboardRequest::Hide));
    }

    #[test]
    fn refocusing_the_same_field_is_quiet() {
        let mut t = TextFocus::new();
        t.focus(1, KeyboardHint::Text);
        t.drain_requests();
        t.focus(1, KeyboardHint::Text);
        assert!(t.drain_requests().is_empty());
    }

    #[test]
    fn closing_the_keyboard_keeps_the_field_and_a_tap_reopens_it() {
        let mut t = TextFocus::new();
        t.focus(1, KeyboardHint::Text);
        assert!(t.close_keyboard());
        assert!(t.is_focused(1));
        assert!(!t.close_keyboard());
        t.reopen_keyboard();
        assert!(t.keyboard_visible());
    }

    #[test]
    fn releasing_a_field_that_is_not_the_owner_changes_nothing() {
        let mut t = TextFocus::new();
        t.focus(2, KeyboardHint::Text);
        t.release(1);
        assert!(t.is_focused(2));
        t.release(2);
        assert!(!t.typing());
    }

    #[test]
    fn the_mode_follows_the_owner() {
        let mut t = TextFocus::new();
        assert_eq!(t.mode(), crate::keymap::Mode::Browse);
        t.focus(1, KeyboardHint::Text);
        assert_eq!(t.mode(), crate::keymap::Mode::Typing);
    }
}
