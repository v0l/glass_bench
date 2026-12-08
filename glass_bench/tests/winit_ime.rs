use glass_bench::core::Rect;
use glass_bench::core::input::{Event, Ime};
use glass_bench::winit_ime::{ime_cursor_area, ime_event};

#[test]
fn winit_ime_events_map_to_core_events() {
    assert_eq!(ime_event(&winit::event::Ime::Enabled), None);
    assert_eq!(
        ime_event(&winit::event::Ime::Preedit("ni".into(), Some((0, 2)))),
        Some(Event::Ime(Ime::Preedit {
            text: "ni".into(),
            cursor: Some((0, 2))
        }))
    );
    assert_eq!(
        ime_event(&winit::event::Ime::Commit("你".into())),
        Some(Event::Ime(Ime::Commit("你".into())))
    );
    assert_eq!(
        ime_event(&winit::event::Ime::Disabled),
        Some(Event::Ime(Ime::Preedit {
            text: String::new(),
            cursor: None
        }))
    );
}

#[test]
fn cursor_area_scales_to_physical_pixels() {
    let (pos, size) = ime_cursor_area(Rect::new(10.0, 20.0, 2.0, 30.0), 2.0);
    assert_eq!((pos.x, pos.y), (20.0, 40.0));
    assert_eq!((size.width, size.height), (4.0, 60.0));
}
