#[cfg(feature = "check")]
pub use glass_bench_check as check;
pub use glass_bench_core as core;
pub use glass_bench_render as render;
pub use glass_bench_ui as ui;
pub use glass_bench_widgets as widgets;

pub mod bench;

pub use glass_bench_core::focus::{Focus, FocusGrid, Key, RowSpec};
pub use glass_bench_core::{Color, Rect, Scale, SizeClass, Transfer};
pub use glass_bench_render::{
    FontSet, Gpu, ImageDraw, Painter, Quality, Renderer, TextAlign, TextStyle, TextureId,
};
pub use glass_bench_ui::{FocusAnim, Skin, Theme};

#[cfg(all(feature = "winit", target_os = "android"))]
pub mod android_input;
#[cfg(all(feature = "winit", any(target_os = "android", test)))]
mod android_text;
#[cfg(any(
    feature = "winit",
    all(
        feature = "layer-shell",
        any(target_os = "linux", target_os = "freebsd")
    )
))]
pub mod clipboard;
#[cfg(all(
    feature = "layer-shell",
    any(target_os = "linux", target_os = "freebsd")
))]
pub mod layer_keys;
#[cfg(all(
    feature = "layer-shell",
    any(target_os = "linux", target_os = "freebsd")
))]
pub mod layer_plan;
#[cfg(all(
    feature = "layer-shell",
    any(target_os = "linux", target_os = "freebsd")
))]
pub mod layer_run;
#[cfg(all(
    feature = "session-lock",
    any(target_os = "linux", target_os = "freebsd")
))]
pub mod lock_run;
#[cfg(all(
    feature = "layer-shell",
    any(target_os = "linux", target_os = "freebsd")
))]
mod warm;
#[cfg(all(
    feature = "layer-shell",
    any(target_os = "linux", target_os = "freebsd")
))]
mod wayland_input;
#[cfg(all(
    feature = "layer-shell",
    any(target_os = "linux", target_os = "freebsd")
))]
pub mod wayland_plan;
#[cfg(all(
    feature = "layer-shell",
    any(target_os = "linux", target_os = "freebsd")
))]
mod wayland_run;
#[cfg(all(
    feature = "layer-shell",
    any(target_os = "linux", target_os = "freebsd")
))]
mod wayland_seat;
#[cfg(any(
    feature = "winit",
    all(
        feature = "layer-shell",
        any(target_os = "linux", target_os = "freebsd")
    )
))]
pub mod window;
#[cfg(feature = "winit")]
pub mod winit_ime;
#[cfg(feature = "winit")]
pub mod winit_keys;
#[cfg(feature = "winit")]
pub mod winit_run;
