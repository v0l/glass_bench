mod cache;
mod image;
mod paint;
mod set;

pub use cache::{SvgCache, SvgCacheStats, SvgSlot};
pub use image::{SvgColor, SvgError, SvgImage, SvgLimits, straight_rgba};
pub use paint::{SvgFit, SvgPaint, SvgPlan, plan, tint_for};
pub use resvg;
pub use set::SvgSet;
