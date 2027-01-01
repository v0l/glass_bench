#![cfg(all(
    feature = "gamepad",
    not(any(target_os = "android", target_os = "ios"))
))]

use glasswork_game::gamepad::{DEAD_ZONE, dead_zone, pad_button, pad_event};
use glasswork_game::glam::Vec2;
use glasswork_game::pads::PadEvent;

#[test]
fn a_resting_stick_reads_nothing_and_a_full_push_reads_one() {
    assert_eq!(dead_zone(Vec2::new(DEAD_ZONE * 0.5, 0.0)), Vec2::ZERO);
    assert_eq!(dead_zone(Vec2::new(f32::NAN, 1.0)), Vec2::ZERO);
    assert!(dead_zone(Vec2::X).abs_diff_eq(Vec2::X, 1e-6));
    assert!(dead_zone(Vec2::ONE).length() <= 1.0 + 1e-6);
    assert!(pad_button(gilrs::Button::Unknown).is_none());
    assert_eq!(
        pad_event(gilrs::EventType::Disconnected),
        Some(PadEvent::Disconnected)
    );
    assert_eq!(pad_event(gilrs::EventType::Connected), None);
}
