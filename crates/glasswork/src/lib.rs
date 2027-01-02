#[cfg(feature = "check")]
pub use glasswork_check as check;
pub use glasswork_core as core;
pub use glasswork_render as render;
pub use glasswork_ui as ui;
pub use glasswork_widgets as widgets;

pub mod bench;
#[cfg(feature = "scene3d")]
pub mod scene_view;

pub use glasswork_core::focus::{Focus, FocusGrid, Key, RowSpec};
pub use glasswork_core::{Color, Rect, Scale, SizeClass, Transfer};
pub use glasswork_render::{
    FontSet, Gpu, ImageDraw, Painter, Quality, Renderer, TextAlign, TextStyle, TextureId,
};
pub use glasswork_ui::{FocusAnim, Skin, Theme};

#[cfg(all(feature = "winit", target_os = "android"))]
mod android_bridge;
#[cfg(all(feature = "winit", target_os = "android"))]
pub mod android_input;
#[cfg(all(feature = "winit", any(target_os = "android", test)))]
pub mod android_pads;
#[cfg(all(feature = "winit", target_os = "ios"))]
pub mod ios_pads;
#[cfg(all(feature = "winit", any(target_os = "android", target_os = "ios")))]
pub mod mobile_pads;
#[cfg(all(feature = "winit", target_os = "android"))]
mod android_screen;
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
