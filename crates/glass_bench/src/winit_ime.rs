use glass_bench_core::Rect;
use glass_bench_core::input::{Event, Ime};

pub fn ime_event(ev: &winit::event::Ime) -> Option<Event> {
    match ev {
        winit::event::Ime::Enabled => None,
        winit::event::Ime::Preedit(text, cursor) => Some(Event::Ime(Ime::Preedit {
            text: text.clone(),
            cursor: *cursor,
        })),
        winit::event::Ime::Commit(text) => Some(Event::Ime(Ime::Commit(text.clone()))),
        winit::event::Ime::Disabled => Some(Event::Ime(Ime::Preedit {
            text: String::new(),
            cursor: None,
        })),
    }
}

pub fn ime_cursor_area(
    caret: Rect,
    scale_factor: f32,
) -> (
    winit::dpi::PhysicalPosition<f32>,
    winit::dpi::PhysicalSize<f32>,
) {
    (
        winit::dpi::PhysicalPosition::new(caret.x * scale_factor, caret.y * scale_factor),
        winit::dpi::PhysicalSize::new(
            caret.w.max(1.0) * scale_factor,
            caret.h.max(1.0) * scale_factor,
        ),
    )
}

pub fn set_ime_cursor_area(window: &winit::window::Window, caret: Rect) {
    let (pos, size) = ime_cursor_area(caret, window.scale_factor() as f32);
    window.set_ime_cursor_area(pos, size);
}
