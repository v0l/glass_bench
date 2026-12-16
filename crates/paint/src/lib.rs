#![no_std]
extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

mod measure;
mod quality;
mod scene;
mod upload;
mod wrap;

pub use glass_bench_core::geom::{Color, Rect};
pub use measure::{TextMeasurer, TextMetrics};
pub use quality::{Quality, QualityProfile};
pub use scene::*;
pub use upload::TextureUpload;
pub use wrap::{LineWidth, break_lines};
