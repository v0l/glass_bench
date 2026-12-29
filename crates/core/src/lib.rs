#![no_std]
extern crate alloc;
#[cfg(any(test, feature = "std"))]
extern crate std;

#[doc(hidden)]
pub mod prelude;

pub mod control;
pub mod crawl;
pub mod dialog;
pub mod flow;
pub mod focus;
pub mod frame_clock;
pub mod geom;
pub mod gestures;
pub mod idle;
pub mod input;
pub mod keyboard;
pub mod keymap;
pub mod motion;
pub mod nav;
pub mod repaint;
pub mod router;
pub mod samples;
pub mod scale;
pub mod scroll;
pub mod settings;
pub mod text_field;
pub mod text_focus;
pub mod text_touch;
pub mod transfer;

pub use control::{Control, ControlState};
pub use geom::{Color, Rect, SafeArea};
pub use scale::{Scale, SizeClass};
pub use transfer::Transfer;

#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod text_field_tests;
