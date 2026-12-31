mod emoji;
pub mod governor;
mod hole;
pub mod mips;
mod moving_text;
mod renderer;
mod stage;
mod text;

#[cfg(feature = "kit")]
pub mod aa;
#[cfg(feature = "kit")]
pub mod frames;
#[cfg(feature = "kit")]
pub mod image_out;
#[cfg(feature = "kit")]
pub mod showcase;
mod texture_layer;

#[cfg(feature = "dolby_vision")]
pub mod dovi;
#[cfg(feature = "hdr")]
pub mod tonemap;

pub use emoji::{ColourFormat, EmojiPlan, Facts, Rejection, judge};
pub use glasswork_core::geom::{Color, Rect};
pub use glasswork_gpu as gpu_timer;
pub use glasswork_gpu::PassTime;
pub use glasswork_paint::{
    ImageDraw, Item, Painter, Quality, QualityProfile, TextAlign, TextMeasurer, TextMetrics,
    TextStyle, TextureId, TextureUpload, contain_rect, cover_uv,
};
pub use hole::hole_scissor;
pub use renderer::{
    DeviceOpener, FrameStats, Gpu, Renderer, SCENE_FORMAT, VideoLayer, request_gpu_timestamps,
    set_device_opener,
};
pub use stage::timed;
pub use text::{FontSet, TextEngine};
pub use texture_layer::{TextureLayer, TextureLayers};
