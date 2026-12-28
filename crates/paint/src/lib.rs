#![no_std]
extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

mod measure;
mod path;
mod quality;
mod scene;
mod upload;
mod wrap;

pub use glass_bench_core::geom::{Color, Rect};
pub use measure::{TextMeasurer, TextMetrics};
pub use path::{FLATTEN_TOLERANCE_PX, Path, PathError, Point, Polyline};
pub use quality::{Quality, QualityProfile};
pub use scene::*;
pub use upload::TextureUpload;
pub use wrap::{LineWidth, break_lines, is_truncated};
