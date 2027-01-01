use crate::input::KeyName;
use crate::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteButton {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    Menu,
    Play,
    Pause,
    Info,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadButton {
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    South,
    East,
    West,
    North,
    Start,
    Select,
    ShoulderLeft,
    ShoulderRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerClick {
    Primary,
    Secondary,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Key(KeyName),
    Remote(RemoteButton),
    Pad(PadButton),
    Pointer(PointerClick),
}

impl Trigger {
    pub fn is_back(self) -> bool {
        matches!(
            self,
            Trigger::Key(KeyName::Escape)
                | Trigger::Remote(RemoteButton::Back)
                | Trigger::Pad(PadButton::East)
                | Trigger::Pointer(PointerClick::Back)
                | Trigger::Pointer(PointerClick::Secondary)
        )
    }
}

impl From<KeyName> for Trigger {
    fn from(k: KeyName) -> Self {
        Trigger::Key(k)
    }
}

impl From<RemoteButton> for Trigger {
    fn from(b: RemoteButton) -> Self {
        Trigger::Remote(b)
    }
}

impl From<PadButton> for Trigger {
    fn from(b: PadButton) -> Self {
        Trigger::Pad(b)
    }
}

impl From<PointerClick> for Trigger {
    fn from(b: PointerClick) -> Self {
        Trigger::Pointer(b)
    }
}

impl From<crate::focus::Key> for Trigger {
    fn from(k: crate::focus::Key) -> Self {
        use crate::focus::Key;
        Trigger::Key(match k {
            Key::Up => KeyName::Up,
            Key::Down => KeyName::Down,
            Key::Left => KeyName::Left,
            Key::Right => KeyName::Right,
            Key::Select => KeyName::Enter,
            Key::Back => KeyName::Escape,
        })
    }
}

pub fn logical_triggers(k: crate::focus::Key) -> [Trigger; 3] {
    use crate::focus::Key;
    match k {
        Key::Up => [
            Trigger::Key(KeyName::Up),
            Trigger::Remote(RemoteButton::Up),
            Trigger::Pad(PadButton::DpadUp),
        ],
        Key::Down => [
            Trigger::Key(KeyName::Down),
            Trigger::Remote(RemoteButton::Down),
            Trigger::Pad(PadButton::DpadDown),
        ],
        Key::Left => [
            Trigger::Key(KeyName::Left),
            Trigger::Remote(RemoteButton::Left),
            Trigger::Pad(PadButton::DpadLeft),
        ],
        Key::Right => [
            Trigger::Key(KeyName::Right),
            Trigger::Remote(RemoteButton::Right),
            Trigger::Pad(PadButton::DpadRight),
        ],
        Key::Select => [
            Trigger::Key(KeyName::Enter),
            Trigger::Remote(RemoteButton::Ok),
            Trigger::Pad(PadButton::South),
        ],
        Key::Back => [
            Trigger::Key(KeyName::Escape),
            Trigger::Remote(RemoteButton::Back),
            Trigger::Pad(PadButton::East),
        ],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Any,
    Browse,
    Typing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dispatch<A> {
    Action(A),
    Back,
    Unhandled,
}

#[derive(Clone, Copy, Debug)]
struct Binding<A> {
    trigger: Trigger,
    mode: Mode,
    action: A,
    repeat: bool,
}

#[derive(Clone, Debug)]
pub struct KeyMap<A> {
    bindings: Vec<Binding<A>>,
}

impl<A> Default for KeyMap<A> {
    fn default() -> Self {
        Self {
            bindings: Vec::new(),
        }
    }
}

impl<A: Copy> KeyMap<A> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bind(mut self, trigger: impl Into<Trigger>, mode: Mode, action: A) -> Self {
        self.bindings.push(Binding {
            trigger: trigger.into(),
            mode,
            action,
            repeat: false,
        });
        self
    }

    pub fn bind_repeating(mut self, trigger: impl Into<Trigger>, mode: Mode, action: A) -> Self {
        self.bindings.push(Binding {
            trigger: trigger.into(),
            mode,
            action,
            repeat: true,
        });
        self
    }

    pub fn bind_all(mut self, triggers: &[Trigger], mode: Mode, action: A, repeat: bool) -> Self {
        for t in triggers {
            self.bindings.push(Binding {
                trigger: *t,
                mode,
                action,
                repeat,
            });
        }
        self
    }

    pub fn rebind(&mut self, trigger: impl Into<Trigger>, mode: Mode, action: A) {
        let trigger = trigger.into();
        let mut found = false;
        self.bindings.retain_mut(|b| {
            if b.trigger != trigger || b.mode != mode {
                return true;
            }
            b.action = action;
            !::core::mem::replace(&mut found, true)
        });
        if !found {
            self.bindings.push(Binding {
                trigger,
                mode,
                action,
                repeat: false,
            });
        }
    }

    pub fn unbind(&mut self, trigger: impl Into<Trigger>, mode: Mode) -> bool {
        let trigger = trigger.into();
        let before = self.bindings.len();
        self.bindings
            .retain(|b| b.trigger != trigger || b.mode != mode);
        before != self.bindings.len()
    }

    pub fn declares_back(&self) -> bool {
        self.bindings.iter().any(|b| b.trigger.is_back())
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn triggers_for(&self, mode: Mode, action_matches: impl Fn(&A) -> bool) -> Vec<Trigger> {
        self.bindings
            .iter()
            .filter(|b| (b.mode == mode || b.mode == Mode::Any) && action_matches(&b.action))
            .map(|b| b.trigger)
            .collect()
    }

    fn find(&self, trigger: Trigger, mode: Mode) -> Option<&Binding<A>> {
        self.bindings
            .iter()
            .find(|b| b.trigger == trigger && b.mode == mode)
            .or_else(|| {
                self.bindings
                    .iter()
                    .find(|b| b.trigger == trigger && b.mode == Mode::Any)
            })
    }

    pub fn dispatch_logical(&self, k: crate::focus::Key, mode: Mode, repeat: bool) -> Dispatch<A> {
        for t in logical_triggers(k) {
            match self.dispatch(t, mode, repeat) {
                Dispatch::Action(a) => return Dispatch::Action(a),
                Dispatch::Back | Dispatch::Unhandled => {}
            }
        }
        if k == crate::focus::Key::Back && !repeat {
            Dispatch::Back
        } else {
            Dispatch::Unhandled
        }
    }

    pub fn dispatch(&self, trigger: impl Into<Trigger>, mode: Mode, repeat: bool) -> Dispatch<A> {
        let trigger = trigger.into();
        match self.find(trigger, mode) {
            Some(b) if repeat && !b.repeat => Dispatch::Unhandled,
            Some(b) => Dispatch::Action(b.action),
            None if trigger.is_back() && !repeat => Dispatch::Back,
            None => Dispatch::Unhandled,
        }
    }
}

pub fn directional_keys() -> [(Trigger, crate::focus::Key); 12] {
    use crate::focus::Key;
    [
        (Trigger::Key(KeyName::Up), Key::Up),
        (Trigger::Key(KeyName::Down), Key::Down),
        (Trigger::Key(KeyName::Left), Key::Left),
        (Trigger::Key(KeyName::Right), Key::Right),
        (Trigger::Remote(RemoteButton::Up), Key::Up),
        (Trigger::Remote(RemoteButton::Down), Key::Down),
        (Trigger::Remote(RemoteButton::Left), Key::Left),
        (Trigger::Remote(RemoteButton::Right), Key::Right),
        (Trigger::Pad(PadButton::DpadUp), Key::Up),
        (Trigger::Pad(PadButton::DpadDown), Key::Down),
        (Trigger::Pad(PadButton::DpadLeft), Key::Left),
        (Trigger::Pad(PadButton::DpadRight), Key::Right),
    ]
}

pub fn activate_triggers() -> [Trigger; 5] {
    [
        Trigger::Key(KeyName::Enter),
        Trigger::Key(KeyName::Space),
        Trigger::Remote(RemoteButton::Ok),
        Trigger::Pad(PadButton::South),
        Trigger::Pointer(PointerClick::Primary),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Act {
        Move(crate::focus::Key),
        Activate,
        Submit,
        Play,
        Cancel,
    }

    fn map() -> KeyMap<Act> {
        let mut m = KeyMap::new();
        for (t, k) in directional_keys() {
            m = m.bind_repeating(t, Mode::Browse, Act::Move(k));
        }
        m.bind_all(&activate_triggers(), Mode::Browse, Act::Activate, false)
            .bind(KeyName::Enter, Mode::Typing, Act::Submit)
            .bind(RemoteButton::Ok, Mode::Typing, Act::Submit)
            .bind(RemoteButton::Play, Mode::Any, Act::Play)
    }

    #[test]
    fn keys_remote_and_pad_reach_the_same_action() {
        let m = map();
        let want = Dispatch::Action(Act::Move(crate::focus::Key::Down));
        for t in [
            Trigger::Key(KeyName::Down),
            Trigger::Remote(RemoteButton::Down),
            Trigger::Pad(PadButton::DpadDown),
        ] {
            assert_eq!(m.dispatch(t, Mode::Browse, false), want);
        }
    }

    #[test]
    fn a_pointer_click_activates_through_the_same_table() {
        let m = map();
        assert_eq!(
            m.dispatch(PointerClick::Primary, Mode::Browse, false),
            Dispatch::Action(Act::Activate)
        );
    }

    #[test]
    fn the_mode_picks_the_binding() {
        let m = map();
        assert_eq!(
            m.dispatch(KeyName::Enter, Mode::Typing, false),
            Dispatch::Action(Act::Submit)
        );
        assert_eq!(
            m.dispatch(KeyName::Enter, Mode::Browse, false),
            Dispatch::Action(Act::Activate)
        );
        assert_eq!(
            m.dispatch(RemoteButton::Play, Mode::Typing, false),
            Dispatch::Action(Act::Play)
        );
    }

    #[test]
    fn an_undeclared_back_falls_to_the_nav_back() {
        let m = map();
        assert!(!m.declares_back());
        for t in [
            Trigger::Key(KeyName::Escape),
            Trigger::Remote(RemoteButton::Back),
            Trigger::Pad(PadButton::East),
            Trigger::Pointer(PointerClick::Back),
            Trigger::Pointer(PointerClick::Secondary),
        ] {
            assert_eq!(m.dispatch(t, Mode::Browse, false), Dispatch::Back);
            assert_eq!(m.dispatch(t, Mode::Typing, false), Dispatch::Back);
        }
    }

    #[test]
    fn a_declared_back_is_not_replaced() {
        let m = map().bind(KeyName::Escape, Mode::Any, Act::Cancel);
        assert!(m.declares_back());
        assert_eq!(
            m.dispatch(KeyName::Escape, Mode::Browse, false),
            Dispatch::Action(Act::Cancel)
        );
        assert_eq!(
            m.dispatch(RemoteButton::Back, Mode::Browse, false),
            Dispatch::Back
        );
    }

    #[test]
    fn repeat_only_passes_for_repeating_bindings() {
        let m = map();
        assert_eq!(
            m.dispatch(KeyName::Down, Mode::Browse, true),
            Dispatch::Action(Act::Move(crate::focus::Key::Down))
        );
        assert_eq!(
            m.dispatch(KeyName::Enter, Mode::Browse, true),
            Dispatch::Unhandled
        );
        assert_eq!(
            m.dispatch(KeyName::Escape, Mode::Browse, true),
            Dispatch::Unhandled
        );
    }

    #[test]
    fn unbound_keys_are_unhandled() {
        let m = map();
        assert_eq!(
            m.dispatch(KeyName::F11, Mode::Browse, false),
            Dispatch::Unhandled
        );
    }

    #[test]
    fn a_logical_key_finds_a_binding_made_for_any_device() {
        use crate::focus::Key;
        let m = map();
        assert_eq!(
            m.dispatch_logical(Key::Select, Mode::Browse, false),
            Dispatch::Action(Act::Activate)
        );
        assert_eq!(
            m.dispatch_logical(Key::Select, Mode::Typing, false),
            Dispatch::Action(Act::Submit)
        );
        assert_eq!(
            m.dispatch_logical(Key::Back, Mode::Browse, false),
            Dispatch::Back
        );
        assert_eq!(
            m.dispatch_logical(Key::Back, Mode::Browse, true),
            Dispatch::Unhandled
        );
        let declared = map().bind(RemoteButton::Back, Mode::Any, Act::Cancel);
        assert_eq!(
            declared.dispatch_logical(Key::Back, Mode::Browse, false),
            Dispatch::Action(Act::Cancel)
        );
    }

    #[test]
    fn the_hint_list_reads_the_table() {
        let m = map();
        let t = m.triggers_for(Mode::Browse, |a| *a == Act::Activate);
        assert!(t.contains(&Trigger::Remote(RemoteButton::Ok)));
        assert!(!t.contains(&Trigger::Key(KeyName::Down)));
    }
}
