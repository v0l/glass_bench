use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use glasswork_core::Rect;
use glasswork_core::input::{Event, Mods};
use glasswork_core::text_field::TextState;
use glasswork_core::text_focus::{KeyboardHint, KeyboardRequest};
use glasswork_render::{Gpu, Painter, Renderer, timed};

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub title: String,
    pub size: Option<(u32, u32)>,
    pub software: bool,
    pub max_frames: Option<u32>,
    pub max_seconds: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Exit,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameTimes {
    pub encode_ms: f32,
    pub present_ms: f32,
    pub total_ms: f32,
}

pub trait WindowApp {
    #[cfg(feature = "winit")]
    fn ready(&mut self, _ready: &crate::winit_run::Ready) {}
    #[cfg(all(feature = "winit", any(target_os = "android", target_os = "ios")))]
    fn set_pads(&mut self, _pads: Option<Box<crate::mobile_pads::MobilePads>>) {}
    #[cfg(all(feature = "winit", target_os = "android"))]
    fn pad_key(&mut self, _event: &winit::event::WindowEvent) {}
    fn resized(&mut self, _width: u32, _height: u32, _scale_factor: f64) {}
    fn safe_area(&mut self, _insets_dp: [f32; 4]) {}
    #[cfg(feature = "winit")]
    fn event(&mut self, _event: &winit::event::WindowEvent) -> Flow {
        Flow::Continue
    }
    fn input(&mut self, _event: Event) {}
    fn keyboard_requests(&mut self) -> Vec<KeyboardRequest> {
        Vec::new()
    }
    fn text_input(&self) -> Option<(KeyboardHint, TextState)> {
        None
    }
    fn ime_caret(&self) -> Option<Rect> {
        None
    }
    fn copied(&mut self) -> Option<String> {
        None
    }
    fn paste_requested(&mut self) -> bool {
        false
    }
    fn primary_paste_requested(&mut self) -> bool {
        false
    }
    fn paste(&mut self, _text: &str) {}
    fn frame(&mut self, r: &mut Renderer, dt: f32, width: f32, height: f32) -> Painter;
    fn after(&mut self, _r: &mut Renderer, _times: FrameTimes) {}
    fn needs_redraw(&self) -> bool {
        false
    }
    fn wanted_size(&mut self) -> Option<(u32, u32)> {
        None
    }
    fn wait_ms(&self) -> u64 {
        0
    }
    fn set_wake(&mut self, _wake: Arc<dyn Fn() + Send + Sync + 'static>) {}
    fn flow(&self) -> Flow {
        Flow::Continue
    }
    fn wanted_fullscreen(&mut self) -> Option<bool> {
        None
    }
    fn fullscreen_changed(&mut self, _on: bool) {}
}

#[cfg(any(feature = "winit", test))]
pub(crate) trait Screen {
    fn set_fullscreen(&mut self, on: bool);
    fn fullscreen(&self) -> bool;
}

#[cfg(any(feature = "winit", test))]
#[derive(Default)]
pub(crate) struct Fullscreen {
    reported: bool,
}

#[cfg(any(feature = "winit", test))]
impl Fullscreen {
    pub(crate) fn sync<A: WindowApp>(&mut self, app: &mut A, screen: &mut impl Screen) -> bool {
        if let Some(on) = app.wanted_fullscreen() {
            log::info!("full screen asked: {on}");
            screen.set_fullscreen(on);
        }
        let now = screen.fullscreen();
        if now == self.reported {
            return false;
        }
        self.reported = now;
        log::info!("full screen is now {now}");
        app.fullscreen_changed(now);
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Redraw,
    WaitUntil(Instant),
    Sleep,
}

#[derive(Debug)]
pub(crate) struct Pacer {
    pub(crate) dirty: bool,
    redraw_at: Option<Instant>,
}

impl Default for Pacer {
    fn default() -> Pacer {
        Pacer {
            dirty: true,
            redraw_at: None,
        }
    }
}

impl Pacer {
    pub(crate) fn settle(&mut self, presented: bool, text_settling: bool) -> bool {
        let again = presented && text_settling;
        self.dirty |= again;
        again
    }

    pub(crate) fn step(&mut self, now: Instant, animating: bool, wait_ms: u64) -> Next {
        let due = self.redraw_at.is_some_and(|t| now >= t);
        let dirty = std::mem::take(&mut self.dirty);
        if dirty || due || animating {
            self.redraw_at = None;
            return Next::Redraw;
        }
        if wait_ms == 0 {
            self.redraw_at = None;
            return Next::Sleep;
        }
        Next::WaitUntil(
            *self
                .redraw_at
                .get_or_insert(now + Duration::from_millis(wait_ms)),
        )
    }
}

pub(crate) fn typed_text(text: Option<&str>, down: bool, mods: Mods, logo: bool) -> Option<Event> {
    let text = text.filter(|t| !t.is_empty() && !t.chars().any(char::is_control))?;
    let shortcut = logo || mods.ctrl && !mods.alt;
    (down && !shortcut).then(|| Event::Text(text.to_string()))
}

pub(crate) fn open_surface(
    software: bool,
    existing: Option<&Arc<Gpu>>,
    display: Box<dyn wgpu::wgt::WgpuHasDisplayHandle>,
    create: impl Fn(&wgpu::Instance) -> Result<wgpu::Surface<'static>>,
) -> Result<(Arc<Gpu>, wgpu::Surface<'static>)> {
    if let Some(gpu) = existing {
        match timed("surface", || create(&gpu.instance)) {
            Ok(surface) if gpu.adapter.is_surface_supported(&surface) => {
                return Ok((gpu.clone(), surface));
            }
            Ok(_) => log::warn!(
                "rejected the open adapter {}: it cannot present to this surface",
                gpu.adapter_name()
            ),
            Err(e) => log::warn!("rejected the open instance: {e:#}"),
        }
    }
    if software {
        let gpu = Gpu::software()?;
        let surface = timed("surface", || create(&gpu.instance))?;
        Ok((Arc::new(gpu), surface))
    } else {
        open_on(Gpu::instance_descriptor(), &create).or_else(|e| {
            log::info!("rejected an instance without the display handle: {e:#}");
            open_on(
                Gpu::instance_descriptor().with_display_handle(display),
                &create,
            )
            .with_context(|| {
                format!(
                    "no graphics backend can present here (built with {:?}), install a Vulkan or EGL driver",
                    wgpu::Instance::enabled_backend_features()
                )
            })
        })
    }
}

fn open_on(
    descriptor: wgpu::InstanceDescriptor,
    create: &impl Fn(&wgpu::Instance) -> Result<wgpu::Surface<'static>>,
) -> Result<(Arc<Gpu>, wgpu::Surface<'static>)> {
    let instance = timed("instance", || wgpu::Instance::new(descriptor));
    let surface = timed("surface", || create(&instance))?;
    let gpu = Gpu::with_instance(instance, Some(&surface))?;
    Ok((Arc::new(gpu), surface))
}

pub(crate) fn choose_format(
    offered: &[wgpu::TextureFormat],
) -> Option<(wgpu::TextureFormat, Vec<String>)> {
    let twin = offered.first().map(|f| f.remove_srgb_suffix());
    let chosen = twin
        .filter(|f| offered.contains(f))
        .or_else(|| offered.iter().copied().find(|f| !f.is_srgb()))?;
    let rejected = offered
        .iter()
        .filter(|f| **f != chosen)
        .map(|f| {
            let why = if f.is_srgb() {
                "the shaders write encoded colour"
            } else {
                "offered after the chosen one"
            };
            format!("format {f:?}: {why}")
        })
        .collect();
    Some((chosen, rejected))
}

pub(crate) fn surface_config(
    surface: &wgpu::Surface,
    gpu: &Gpu,
    width: u32,
    height: u32,
) -> Result<(wgpu::SurfaceConfiguration, Vec<String>)> {
    let mut config = surface
        .get_default_config(&gpu.adapter, width.max(1), height.max(1))
        .context("the adapter cannot present to this surface")?;
    let caps = surface.get_capabilities(&gpu.adapter);
    let (format, rejected) = choose_format(&caps.formats)
        .with_context(|| format!("no linear surface format among {:?}", caps.formats))?;
    config.format = format;
    config.view_formats = vec![];
    Ok((config, rejected))
}

pub(crate) fn draw<A: WindowApp>(
    app: &mut A,
    renderer: &mut Renderer,
    surface: &wgpu::Surface,
    config: &wgpu::SurfaceConfiguration,
    dt: f32,
) -> Result<(FrameTimes, bool)> {
    let frame_start = Instant::now();
    let p = app.frame(renderer, dt, config.width as f32, config.height as f32);
    let encode_start = Instant::now();
    let mut present_ms = 0.0;
    let mut presented = false;
    if let wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) =
        surface.get_current_texture()
    {
        let view = f.texture.create_view(&Default::default());
        renderer.render_to(&p, Some((&view, config.format)))?;
        let present_start = Instant::now();
        renderer.gpu.queue.present(f);
        present_ms = present_start.elapsed().as_secs_f32() * 1000.0;
        presented = true;
    }
    let times = FrameTimes {
        encode_ms: encode_start.elapsed().as_secs_f32() * 1000.0 - present_ms,
        present_ms,
        total_ms: frame_start.elapsed().as_secs_f32() * 1000.0,
    };
    Ok((times, presented))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::TextureFormat as F;

    #[derive(Default)]
    struct Asks {
        ask: Option<bool>,
        told: Vec<bool>,
    }

    impl WindowApp for Asks {
        fn frame(&mut self, _: &mut Renderer, _: f32, _: f32, _: f32) -> Painter {
            Painter::new(1.0, 1.0)
        }
        fn wanted_fullscreen(&mut self) -> Option<bool> {
            self.ask.take()
        }
        fn fullscreen_changed(&mut self, on: bool) {
            self.told.push(on);
        }
    }

    struct Glass(bool);

    impl Screen for Glass {
        fn set_fullscreen(&mut self, on: bool) {
            self.0 = on;
        }
        fn fullscreen(&self) -> bool {
            self.0
        }
    }

    #[test]
    fn an_app_enters_and_leaves_full_screen_and_hears_when_the_system_leaves_it() {
        let (mut app, mut screen) = (Asks::default(), Glass(false));
        let mut full = Fullscreen::default();
        assert!(!full.sync(&mut app, &mut screen));
        app.ask = Some(true);
        assert!(full.sync(&mut app, &mut screen));
        assert!(screen.0);
        assert!(!full.sync(&mut app, &mut screen));
        app.ask = Some(false);
        full.sync(&mut app, &mut screen);
        app.ask = Some(true);
        full.sync(&mut app, &mut screen);
        screen.0 = false;
        full.sync(&mut app, &mut screen);
        assert_eq!(app.told, [true, false, true, false]);
    }

    #[test]
    fn the_default_app_asks_for_no_frames_of_its_own() {
        struct Still;
        impl WindowApp for Still {
            fn frame(&mut self, _: &mut Renderer, _: f32, _: f32, _: f32) -> Painter {
                Painter::new(1.0, 1.0)
            }
        }
        assert!(!Still.needs_redraw());
        assert_eq!(Still.wait_ms(), 0);
        assert_eq!(Still.flow(), Flow::Continue);
    }

    fn settled() -> Pacer {
        let mut p = Pacer::default();
        assert_eq!(p.step(Instant::now(), false, 0), Next::Redraw);
        p
    }

    #[test]
    fn a_still_screen_sleeps_until_something_happens() {
        assert_eq!(settled().step(Instant::now(), false, 0), Next::Sleep);
    }

    #[test]
    fn input_or_a_resize_asks_for_one_frame() {
        let mut p = settled();
        p.dirty = true;
        assert_eq!(p.step(Instant::now(), false, 0), Next::Redraw);
        assert_eq!(p.step(Instant::now(), false, 0), Next::Sleep);
    }

    #[test]
    fn text_that_moved_asks_for_one_frame_to_settle() {
        let mut p = settled();
        assert!(!p.settle(false, true));
        assert!(!p.settle(true, false));
        assert_eq!(p.step(Instant::now(), false, 0), Next::Sleep);
        assert!(p.settle(true, true));
        assert_eq!(p.step(Instant::now(), false, 0), Next::Redraw);
        assert!(!p.settle(true, false));
        assert_eq!(p.step(Instant::now(), false, 0), Next::Sleep);
    }

    #[test]
    fn an_animating_screen_asks_for_every_frame() {
        assert_eq!(settled().step(Instant::now(), true, 0), Next::Redraw);
    }

    #[test]
    fn a_pending_wait_wakes_after_its_gap() {
        let mut p = settled();
        let now = Instant::now();
        let at = now + Duration::from_millis(100);
        assert_eq!(p.step(now, false, 100), Next::WaitUntil(at));
        let later = now + Duration::from_millis(50);
        assert_eq!(p.step(later, false, 100), Next::WaitUntil(at));
        assert_eq!(p.step(at, false, 100), Next::Redraw);
    }

    #[test]
    fn typed_keys_carry_their_text_and_shortcuts_and_controls_do_not() {
        let none = Mods::default();
        let mods = |shift, ctrl, alt| Mods { shift, ctrl, alt };
        let text = |s: &str| Some(Event::Text(s.into()));
        assert_eq!(typed_text(Some("a"), true, none, false), text("a"));
        let shift = mods(true, false, false);
        assert_eq!(typed_text(Some("A"), true, shift, false), text("A"));
        assert_eq!(typed_text(Some(" "), true, none, false), text(" "));
        let alt_gr = mods(false, true, true);
        assert_eq!(typed_text(Some("@"), true, alt_gr, false), text("@"));
        assert_eq!(typed_text(Some("a"), false, none, false), None);
        let ctrl = mods(false, true, false);
        assert_eq!(typed_text(Some("a"), true, ctrl, false), None);
        assert_eq!(typed_text(Some("a"), true, none, true), None);
        assert_eq!(typed_text(Some("\r"), true, none, false), None);
        assert_eq!(typed_text(Some("\u{8}"), true, none, false), None);
        assert_eq!(typed_text(None, true, none, false), None);
    }

    #[test]
    fn a_linear_format_is_chosen_from_what_is_offered_or_refused() {
        let chosen = |o: &[F]| choose_format(o).map(|c| c.0);
        assert_eq!(
            chosen(&[F::Bgra8UnormSrgb, F::Rgba8Unorm, F::Bgra8Unorm]),
            Some(F::Bgra8Unorm)
        );
        assert_eq!(
            chosen(&[F::Rgba8UnormSrgb, F::Rgb10a2Unorm]),
            Some(F::Rgb10a2Unorm)
        );
        assert_eq!(chosen(&[F::Bgra8Unorm]), Some(F::Bgra8Unorm));
        assert_eq!(chosen(&[F::Bgra8UnormSrgb]), None);
        assert_eq!(chosen(&[]), None);
        let (_, rejected) = choose_format(&[F::Bgra8UnormSrgb, F::Bgra8Unorm]).unwrap();
        assert_eq!(rejected.len(), 1);
    }
}
