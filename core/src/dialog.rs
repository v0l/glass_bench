use crate::focus::Key;
use crate::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogResult {
    Pending,
    Chose(usize),
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dialog {
    pub title: String,
    pub body: String,
    pub buttons: Vec<String>,
    pub cancel: Option<usize>,
    focus: usize,
}

impl Dialog {
    pub fn new(title: &str, body: &str, buttons: &[&str]) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            buttons: buttons.iter().map(|s| s.to_string()).collect(),
            cancel: buttons
                .len()
                .checked_sub(2)
                .or(Some(0))
                .filter(|_| buttons.len() > 1),
            focus: buttons.len().saturating_sub(1),
        }
    }

    pub fn confirm(title: &str, body: &str, yes: &str, no: &str) -> Self {
        let mut d = Self::new(title, body, &[no, yes]);
        d.cancel = Some(0);
        d.focus = 0;
        d
    }

    pub fn focus(&self) -> usize {
        self.focus
    }

    pub fn set_focus(&mut self, i: usize) {
        if i < self.buttons.len() {
            self.focus = i;
        }
    }

    pub fn press(&mut self, key: Key) -> DialogResult {
        match key {
            Key::Left => {
                self.focus = self.focus.saturating_sub(1);
                DialogResult::Pending
            }
            Key::Right => {
                self.focus = (self.focus + 1).min(self.buttons.len().saturating_sub(1));
                DialogResult::Pending
            }
            Key::Select => DialogResult::Chose(self.focus),
            Key::Back => DialogResult::Cancelled,
            Key::Up | Key::Down => DialogResult::Pending,
        }
    }

    pub fn tap(&mut self, i: usize) -> DialogResult {
        if i < self.buttons.len() {
            self.focus = i;
            DialogResult::Chose(i)
        } else {
            DialogResult::Pending
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_confirm_starts_on_the_safe_choice_and_back_cancels() {
        let mut d = Dialog::confirm("Keep settings?", "Reverting in 10 s", "Keep", "Revert");
        assert_eq!(d.focus(), 0);
        assert_eq!(d.press(Key::Select), DialogResult::Chose(0));
        assert_eq!(d.press(Key::Right), DialogResult::Pending);
        assert_eq!(d.press(Key::Select), DialogResult::Chose(1));
        assert_eq!(d.press(Key::Back), DialogResult::Cancelled);
    }

    #[test]
    fn focus_stops_at_the_ends() {
        let mut d = Dialog::new("t", "b", &["a", "b", "c"]);
        for _ in 0..5 {
            d.press(Key::Right);
        }
        assert_eq!(d.focus(), 2);
        for _ in 0..5 {
            d.press(Key::Left);
        }
        assert_eq!(d.focus(), 0);
    }

    #[test]
    fn a_tap_chooses_without_moving_first() {
        let mut d = Dialog::confirm("t", "b", "Yes", "No");
        assert_eq!(d.tap(1), DialogResult::Chose(1));
        assert_eq!(d.tap(5), DialogResult::Pending);
    }
}
