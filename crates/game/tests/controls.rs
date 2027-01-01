use glasswork_core::input::{KeyName, TouchPhase};
use glasswork_core::keymap::{KeyMap, Mode, PadButton};
use glasswork_game::controls::{Controls, Side, TouchStick};
use glasswork_game::glam::Vec2;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Left,
    Right,
    Back,
    Forward,
    Fire,
}

fn controls() -> Controls<Act> {
    Controls::new(
        KeyMap::new()
            .bind(KeyName::Char('a'), Mode::Any, Act::Left)
            .bind(KeyName::Char('d'), Mode::Any, Act::Right)
            .bind(KeyName::Char('s'), Mode::Any, Act::Back)
            .bind(KeyName::Char('w'), Mode::Any, Act::Forward)
            .bind(KeyName::Space, Mode::Any, Act::Fire)
            .bind(PadButton::South, Mode::Any, Act::Fire),
    )
}

#[test]
fn a_touch_stick_keeps_the_finger_that_started_on_it() {
    let mut s = TouchStick::new(Vec2::new(100.0, 100.0), 50.0);
    assert!(!s.touch(1, TouchPhase::Started, Vec2::new(300.0, 100.0)));
    assert!(s.touch(2, TouchPhase::Started, Vec2::new(100.0, 75.0)));
    assert_eq!(s.value(), Vec2::new(0.0, 0.5));
    assert!(!s.touch(1, TouchPhase::Moved, Vec2::new(0.0, 0.0)));
    assert!(s.touch(2, TouchPhase::Moved, Vec2::new(400.0, 100.0)));
    assert_eq!(s.value(), Vec2::new(1.0, 0.0));
    assert!(s.touch(2, TouchPhase::Ended, Vec2::new(400.0, 100.0)));
    assert_eq!(s.value(), Vec2::ZERO);
}

#[test]
fn held_until_every_trigger_is_released_and_pressed_once() {
    let mut c = controls();
    assert!(c.set(KeyName::Space, true));
    assert!(c.set(KeyName::Space, true));
    assert!(c.set(PadButton::South, true));
    assert_eq!(c.take_pressed(), [Act::Fire]);
    c.set(KeyName::Space, false);
    assert!(c.held(Act::Fire));
    c.set(PadButton::South, false);
    assert!(!c.held(Act::Fire));
    assert!(!c.set(KeyName::Char('z'), true));
}

#[test]
fn one_button_does_one_thing_in_play_and_another_in_a_menu() {
    let mut c = controls();
    c.map.rebind(PadButton::South, Mode::Browse, Act::Back);
    c.set(PadButton::South, true);
    assert!(c.held(Act::Fire));
    c.set_mode(Mode::Browse);
    assert!(!c.held(Act::Fire));
    assert!(c.take_pressed().is_empty());
    c.set(PadButton::South, false);
    c.set(PadButton::South, true);
    assert_eq!(c.take_pressed(), [Act::Back]);
    c.set_mode(Mode::Browse);
    assert!(c.held(Act::Back));
}

#[test]
fn a_binding_changed_while_held_releases_the_old_action() {
    let mut c = controls();
    c.set(KeyName::Space, true);
    c.rebind(KeyName::Space, Mode::Any, Act::Left);
    assert!(!c.held(Act::Fire));
    c.set(KeyName::Space, true);
    assert!(c.held(Act::Left));
    assert!(c.unbind(KeyName::Space, Mode::Any));
    assert!(!c.held(Act::Left));
    assert!(!c.set(KeyName::Space, true));
    assert!(!c.unbind(KeyName::Space, Mode::Any));
}

#[test]
fn the_right_stick_and_the_triggers_keep_their_analogue_values() {
    let mut c = controls();
    c.right_stick(0, Vec2::new(0.25, 0.0));
    c.right_stick(1, Vec2::new(0.0, 0.5));
    assert_eq!(c.look(), Vec2::new(0.25, 0.5));
    c.pull(Side::Left, 0.4);
    c.pull(Side::Right, 7.0);
    assert_eq!(c.pulled(Side::Left), 0.4);
    assert_eq!(c.pulled(Side::Right), 1.0);
    c.pull(Side::Right, f32::NAN);
    assert_eq!(c.pulled(Side::Right), 0.0);
    c.clear();
    assert_eq!((c.look(), c.pulled(Side::Left)), (Vec2::ZERO, 0.0));
}

#[test]
fn keys_and_sticks_add_up_to_at_most_one() {
    let mut c = controls();
    let read = |c: &Controls<Act>| c.vector(Act::Left, Act::Right, Act::Back, Act::Forward);
    c.set(KeyName::Char('w'), true);
    c.set(KeyName::Char('d'), true);
    assert!((read(&c).length() - 1.0).abs() < 1e-5);
    c.clear();
    c.stick(0, Vec2::new(0.25, 0.0));
    c.stick(1, Vec2::new(0.25, f32::NAN));
    c.stick(9, Vec2::ONE);
    assert_eq!(read(&c), Vec2::new(0.25, 0.0));
    c.clear();
    assert_eq!(read(&c), Vec2::ZERO);
}
