use crate::focus::Focus;
use crate::prelude::*;
use crate::scroll::ScrollSnapshot;
use crate::text_focus::TextFocus;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ScreenState {
    pub focus: Option<Focus>,
    pub scroll: Option<ScrollSnapshot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackPill {
    Shown,
    OptOut,
}

#[derive(Clone, Debug)]
pub struct Entry<S> {
    pub screen: S,
    pub state: ScreenState,
    pub pill: BackPill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackOutcome {
    Popped,
    ClosedKeyboard,
    Exit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NavEvent<S> {
    Pushed(S),
    Popped { from: S, restore: ScreenState },
    Replaced { from: S, to: S },
    ResetToRoot,
    KeyboardClosed,
    Exit,
}

#[derive(Clone, Debug)]
pub struct NavStack<S> {
    entries: Vec<Entry<S>>,
    events: Vec<NavEvent<S>>,
}

impl<S: Clone> NavStack<S> {
    pub fn new(root: S) -> Self {
        Self {
            entries: vec![Entry {
                screen: root,
                state: ScreenState::default(),
                pill: BackPill::OptOut,
            }],
            events: Vec::new(),
        }
    }

    pub fn depth(&self) -> usize {
        self.entries.len()
    }

    pub fn at_root(&self) -> bool {
        self.entries.len() == 1
    }

    pub fn current(&self) -> &S {
        &self.entries[self.entries.len() - 1].screen
    }

    pub fn current_state(&self) -> ScreenState {
        self.top().state
    }

    pub fn screens(&self) -> impl Iterator<Item = &S> {
        self.entries.iter().map(|e| &e.screen)
    }

    fn top(&self) -> &Entry<S> {
        &self.entries[self.entries.len() - 1]
    }

    fn top_mut(&mut self) -> &mut Entry<S> {
        let n = self.entries.len();
        &mut self.entries[n - 1]
    }

    pub fn remember(&mut self, state: ScreenState) {
        self.top_mut().state = state;
    }

    pub fn push(&mut self, screen: S) {
        self.push_with(screen, BackPill::Shown);
    }

    pub fn push_with(&mut self, screen: S, pill: BackPill) {
        self.events.push(NavEvent::Pushed(screen.clone()));
        self.entries.push(Entry {
            screen,
            state: ScreenState::default(),
            pill,
        });
    }

    pub fn replace(&mut self, screen: S) {
        let pill = self.top().pill;
        let from = self.top().screen.clone();
        let top = self.top_mut();
        top.screen = screen.clone();
        top.state = ScreenState::default();
        self.events.push(NavEvent::Replaced { from, to: screen });
        self.top_mut().pill = pill;
    }

    pub fn pop(&mut self) -> bool {
        if self.entries.len() <= 1 {
            return false;
        }
        let gone = self.entries.pop().map(|e| e.screen);
        if let Some(from) = gone {
            let restore = self.top().state;
            self.events.push(NavEvent::Popped { from, restore });
        }
        true
    }

    pub fn reset_to_root(&mut self) {
        if self.entries.len() > 1 {
            self.entries.truncate(1);
            self.events.push(NavEvent::ResetToRoot);
        }
    }

    pub fn back(&mut self, text: &mut TextFocus) -> BackOutcome {
        if text.close_keyboard() {
            self.events.push(NavEvent::KeyboardClosed);
            return BackOutcome::ClosedKeyboard;
        }
        if text.typing() {
            text.blur();
        }
        if self.pop() {
            return BackOutcome::Popped;
        }
        self.events.push(NavEvent::Exit);
        BackOutcome::Exit
    }

    pub fn back_pill_visible(&self) -> bool {
        !self.at_root() && self.top().pill == BackPill::Shown
    }

    pub fn drain_events(&mut self) -> Vec<NavEvent<S>> {
        core::mem::take(&mut self.events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scroll::{ScrollConfig, Scroller};
    use crate::text_focus::KeyboardHint;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Screen {
        Home,
        List,
        Detail(u32),
        Form,
    }

    fn stack() -> NavStack<Screen> {
        NavStack::new(Screen::Home)
    }

    #[test]
    fn push_pop_replace_and_root_move_the_stack() {
        let mut n = stack();
        n.push(Screen::List);
        n.push(Screen::Detail(7));
        assert_eq!(n.depth(), 3);
        assert_eq!(n.current(), &Screen::Detail(7));
        n.replace(Screen::Detail(8));
        assert_eq!(n.depth(), 3);
        assert_eq!(n.current(), &Screen::Detail(8));
        assert!(n.pop());
        assert_eq!(n.current(), &Screen::List);
        n.push(Screen::Form);
        n.reset_to_root();
        assert!(n.at_root());
        assert_eq!(n.current(), &Screen::Home);
        assert!(!n.pop());
    }

    #[test]
    fn back_pops_until_the_root_then_reports_exit() {
        let mut n = stack();
        let mut t = TextFocus::new();
        n.push(Screen::List);
        assert_eq!(n.back(&mut t), BackOutcome::Popped);
        assert_eq!(n.back(&mut t), BackOutcome::Exit);
        assert_eq!(n.depth(), 1);
    }

    #[test]
    fn back_from_a_text_field_closes_the_keyboard_first() {
        let mut n = stack();
        let mut t = TextFocus::new();
        n.push(Screen::Form);
        t.focus(1, KeyboardHint::Text);
        assert_eq!(n.back(&mut t), BackOutcome::ClosedKeyboard);
        assert_eq!(n.current(), &Screen::Form);
        assert_eq!(n.back(&mut t), BackOutcome::Popped);
        assert!(!t.typing());
        assert!(n.at_root());
    }

    #[test]
    fn the_screen_below_keeps_its_focus_and_scroll() {
        let mut n = stack();
        let mut sc = Scroller::new(ScrollConfig::default());
        sc.set_extent(4000.0, 500.0);
        sc.scroll_to(1200.0);
        for _ in 0..600 {
            sc.step(1.0 / 60.0);
        }
        n.push(Screen::List);
        n.remember(ScreenState {
            focus: Some(Focus { row: 12, col: 2 }),
            scroll: Some(sc.snapshot()),
        });
        n.push(Screen::Detail(1));
        n.drain_events();
        assert!(n.pop());
        let ev = n.drain_events();
        let NavEvent::Popped { restore, .. } = &ev[0] else {
            panic!("no pop event");
        };
        assert_eq!(restore.focus, Some(Focus { row: 12, col: 2 }));
        let mut fresh = Scroller::new(ScrollConfig::default());
        fresh.set_extent(4000.0, 500.0);
        fresh.restore(restore.scroll.unwrap());
        assert_eq!(fresh.offset(), 1200.0);
    }

    #[test]
    fn a_replace_forgets_the_old_screen_state_and_keeps_the_pill_rule() {
        let mut n = stack();
        n.push_with(Screen::List, BackPill::OptOut);
        n.remember(ScreenState {
            focus: Some(Focus { row: 1, col: 1 }),
            scroll: None,
        });
        n.replace(Screen::Detail(2));
        assert_eq!(n.current_state(), ScreenState::default());
        assert!(!n.back_pill_visible());
    }

    #[test]
    fn every_pushed_screen_shows_the_back_pill_unless_it_opts_out() {
        let mut n = stack();
        assert!(!n.back_pill_visible());
        for s in [Screen::List, Screen::Detail(1), Screen::Form] {
            n.push(s);
            assert!(n.back_pill_visible());
        }
        n.push_with(Screen::Detail(2), BackPill::OptOut);
        assert!(!n.back_pill_visible());
        n.pop();
        assert!(n.back_pill_visible());
        n.reset_to_root();
        assert!(!n.back_pill_visible());
    }

    #[test]
    fn events_describe_every_transition() {
        let mut n = stack();
        let mut t = TextFocus::new();
        n.push(Screen::List);
        n.replace(Screen::Form);
        t.focus(1, KeyboardHint::Text);
        n.back(&mut t);
        n.back(&mut t);
        n.back(&mut t);
        let ev = n.drain_events();
        assert_eq!(ev[0], NavEvent::Pushed(Screen::List));
        assert_eq!(
            ev[1],
            NavEvent::Replaced {
                from: Screen::List,
                to: Screen::Form
            }
        );
        assert_eq!(ev[2], NavEvent::KeyboardClosed);
        assert!(matches!(ev[3], NavEvent::Popped { .. }));
        assert_eq!(ev[4], NavEvent::Exit);
        assert!(n.drain_events().is_empty());
    }

    #[test]
    fn reset_to_root_from_the_root_is_silent() {
        let mut n = stack();
        n.reset_to_root();
        assert!(n.drain_events().is_empty());
    }
}
