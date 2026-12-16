mod cache;
mod image;
mod paint;

pub use cache::{SvgCache, SvgCacheStats, SvgSlot};
pub use image::{SvgColor, SvgError, SvgImage, SvgLimits, straight_rgba};
pub use paint::{SvgFit, SvgPaint, SvgPlan, plan, tint_for};
pub use resvg;
