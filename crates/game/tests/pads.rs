use glasswork_core::keymap::{KeyMap, Mode, PadButton};
use glasswork_game::controls::{Controls, Side};
use glasswork_game::glam::Vec2;
use glasswork_game::pads::{PadAxis, PadEvent, PadHub};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Fire,
}

fn players(count: usize) -> Vec<Controls<Act>> {
    (0..count)
        .map(|_| Controls::new(KeyMap::new().bind(PadButton::South, Mode::Any, Act::Fire)))
        .collect()
}

const SOUTH: PadEvent = PadEvent::Button(PadButton::South, true);
const SOUTH_UP: PadEvent = PadEvent::Button(PadButton::South, false);

#[test]
fn two_pads_drive_two_players_in_the_order_they_are_first_used() {
    let mut hub = PadHub::default();
    let mut p = players(2);
    hub.feed(7, PadEvent::Axis(PadAxis::LeftX, 1.0), &mut p);
    hub.feed(3, SOUTH, &mut p);
    hub.feed(3, PadEvent::Axis(PadAxis::RightY, -1.0), &mut p);
    hub.feed(3, PadEvent::Axis(PadAxis::RightTrigger, 0.5), &mut p);
    hub.write(&mut p, 0);
    assert_eq!((hub.player_of(7), hub.player_of(3)), (Some(0), Some(1)));
    assert!(!p[0].held(Act::Fire) && p[1].held(Act::Fire));
    let walk = |c: &Controls<Act>| c.vector(Act::Fire, Act::Fire, Act::Fire, Act::Fire);
    assert_eq!((walk(&p[0]), walk(&p[1])), (Vec2::X, Vec2::ZERO));
    assert_eq!((p[0].look(), p[1].look()), (Vec2::ZERO, Vec2::NEG_Y));
    assert_eq!(p[0].pulled(Side::Right), 0.0);
    assert_eq!(p[1].pulled(Side::Right), 0.5);
}

#[test]
fn one_player_keeps_what_the_other_pad_still_holds() {
    let mut hub = PadHub::default();
    let mut p = players(1);
    hub.feed(1, SOUTH, &mut p);
    hub.feed(2, SOUTH, &mut p);
    hub.feed(2, PadEvent::Axis(PadAxis::LeftTrigger, 1.0), &mut p);
    hub.feed(1, SOUTH_UP, &mut p);
    assert!(p[0].held(Act::Fire));
    hub.feed(1, SOUTH, &mut p);
    hub.feed(2, PadEvent::Disconnected, &mut p);
    hub.write(&mut p, 0);
    assert!(p[0].held(Act::Fire));
    assert_eq!(p[0].pulled(Side::Left), 0.0);
    hub.feed(1, PadEvent::Disconnected, &mut p);
    assert!(!p[0].held(Act::Fire));
}

#[test]
fn a_pad_that_leaves_frees_its_player_for_the_next_one() {
    let mut hub = PadHub::default();
    let mut p = players(2);
    hub.feed(1, SOUTH, &mut p);
    hub.feed(2, SOUTH, &mut p);
    hub.feed(1, PadEvent::Disconnected, &mut p);
    assert_eq!(hub.player_of(1), None);
    assert!(!p[0].held(Act::Fire) && p[1].held(Act::Fire));
    hub.feed(9, SOUTH, &mut p);
    assert_eq!(hub.player_of(9), Some(0));
    hub.feed(4, SOUTH, &mut players(0));
    assert_eq!(hub.player_of(4), None);
}
