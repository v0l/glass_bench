use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use glasswork_core::input::{Button, Event, KeyName, Mods, Point, TouchPhase};
use glasswork_core::text_field::TextState;
use glasswork_core::text_focus::{KeyboardHint, KeyboardRequest};
use glasswork_render::{FontSet, Gpu, Renderer};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::ModifiersState;
use winit::window::{Window, WindowId};

use crate::clipboard::Clipboard;

pub use crate::window::{Flow, FrameTimes, Options, WindowApp};
use crate::window::{
    Fullscreen, Next, Pacer, Screen, draw, open_surface, surface_config, typed_text,
};
use crate::winit_keys::{key_name_physical, mods_of};

pub struct Ready<'a> {
    pub window: &'a Window,
    pub gpu: &'a Gpu,
    pub format: wgpu::TextureFormat,
    pub width: u32,
    pub height: u32,
    pub safe_dp: [f32; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PhysicalInsets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl PhysicalInsets {
    pub fn to_dp(self, scale_factor: f64) -> [f32; 4] {
        let s = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor as f32
        } else {
            1.0
        };
        [self.left, self.top, self.right, self.bottom].map(|v| (v / s).max(0.0))
    }
}

pub trait SafeAreaSource {
    fn insets(&self) -> PhysicalInsets;
}

pub struct FixedInsets(pub PhysicalInsets);

impl SafeAreaSource for FixedInsets {
    fn insets(&self) -> PhysicalInsets {
        self.0
    }
}

pub struct WindowSafeArea<'a> {
    pub window: &'a Window,
    #[cfg(target_os = "android")]
    pub app: Option<&'a winit::platform::android::activity::AndroidApp>,
}

impl<'a> WindowSafeArea<'a> {
    pub fn new(window: &'a Window) -> WindowSafeArea<'a> {
        WindowSafeArea {
            window,
            #[cfg(target_os = "android")]
            app: None,
        }
    }

    #[cfg(target_os = "android")]
    pub fn with_app(mut self, app: &'a winit::platform::android::activity::AndroidApp) -> Self {
        self.app = Some(app);
        self
    }

    pub fn for_window(window: &'a Window, el: &'a ActiveEventLoop) -> WindowSafeArea<'a> {
        let _ = el;
        let area = WindowSafeArea::new(window);
        #[cfg(target_os = "android")]
        {
            use winit::platform::android::ActiveEventLoopExtAndroid;
            return area.with_app(el.android_app());
        }
        #[cfg(not(target_os = "android"))]
        area
    }
}

impl SafeAreaSource for WindowSafeArea<'_> {
    #[cfg(target_os = "ios")]
    fn insets(&self) -> PhysicalInsets {
        let w = self.window;
        let (Ok(inner), Ok(outer)) = (w.inner_position(), w.outer_position()) else {
            return PhysicalInsets::default();
        };
        let (inner_size, outer_size) = (w.inner_size(), w.outer_size());
        let left = (inner.x - outer.x) as f32;
        let top = (inner.y - outer.y) as f32;
        PhysicalInsets {
            left,
            top,
            right: outer_size.width as f32 - inner_size.width as f32 - left,
            bottom: outer_size.height as f32 - inner_size.height as f32 - top,
        }
    }

    #[cfg(target_os = "android")]
    fn insets(&self) -> PhysicalInsets {
        use winit::platform::android::activity::InsetType;
        if let Some(app) = self.app {
            let rect = |kind| {
                app.window_insets(kind)
                    .map(|r| [r.left, r.top, r.right, r.bottom])
            };
            let got = system_insets(rect(InsetType::SystemBars), rect(InsetType::DisplayCutout));
            if got != PhysicalInsets::default() {
                return got;
            }
        }
        use winit::platform::android::WindowExtAndroid;
        let size = self.window.inner_size();
        let r = self.window.content_rect();
        content_insets(
            (size.width, size.height),
            [r.left, r.top, r.right, r.bottom],
        )
    }

    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    fn insets(&self) -> PhysicalInsets {
        PhysicalInsets::default()
    }
}

#[cfg(any(target_os = "android", test))]
fn system_insets(bars: Option<[i32; 4]>, cutout: Option<[i32; 4]>) -> PhysicalInsets {
    let mut out = PhysicalInsets::default();
    for [left, top, right, bottom] in [bars, cutout].into_iter().flatten() {
        out.left = out.left.max(left.max(0) as f32);
        out.top = out.top.max(top.max(0) as f32);
        out.right = out.right.max(right.max(0) as f32);
        out.bottom = out.bottom.max(bottom.max(0) as f32);
    }
    out
}

#[cfg(any(target_os = "android", test))]
fn content_insets(size: (u32, u32), [left, top, right, bottom]: [i32; 4]) -> PhysicalInsets {
    if right <= left || bottom <= top {
        return PhysicalInsets::default();
    }
    PhysicalInsets {
        left: left as f32,
        top: top as f32,
        right: size.0 as f32 - right as f32,
        bottom: size.1 as f32 - bottom as f32,
    }
}

pub fn safe_dp(source: &dyn SafeAreaSource, scale_factor: f64) -> [f32; 4] {
    source.insets().to_dp(scale_factor)
}

fn wake_window(window: &Arc<Window>) -> Arc<dyn Fn() + Send + Sync + 'static> {
    let w = window.clone();
    Arc::new(move || w.request_redraw())
}

pub fn button_of(b: MouseButton) -> Option<Button> {
    match b {
        MouseButton::Left => Some(Button::Left),
        MouseButton::Right => Some(Button::Right),
        MouseButton::Middle => Some(Button::Middle),
        MouseButton::Back => Some(Button::Back),
        MouseButton::Forward => Some(Button::Forward),
        MouseButton::Other(_) => None,
    }
}

pub fn touch_phase_of(p: winit::event::TouchPhase) -> TouchPhase {
    match p {
        winit::event::TouchPhase::Started => TouchPhase::Started,
        winit::event::TouchPhase::Moved => TouchPhase::Moved,
        winit::event::TouchPhase::Ended => TouchPhase::Ended,
        winit::event::TouchPhase::Cancelled => TouchPhase::Cancelled,
    }
}

pub fn wheel_event(delta: MouseScrollDelta, mods: Mods) -> Event {
    let (dx, dy, lines) = match delta {
        MouseScrollDelta::LineDelta(x, y) => (x, y, true),
        MouseScrollDelta::PixelDelta(p) => (p.x as f32, p.y as f32, false),
    };
    Event::Wheel {
        dx,
        dy,
        lines,
        mods,
    }
}

pub fn input_event(
    event: &WindowEvent,
    pointer: &mut Point,
    mods: ModifiersState,
) -> Option<Event> {
    match event {
        WindowEvent::CursorMoved { position, .. } => {
            *pointer = Point {
                x: position.x as f32,
                y: position.y as f32,
            };
            Some(Event::PointerMoved(*pointer))
        }
        WindowEvent::CursorLeft { .. } => Some(Event::PointerLeft),
        WindowEvent::MouseInput { state, button, .. } => Some(Event::PointerButton {
            button: button_of(*button)?,
            down: *state == ElementState::Pressed,
        }),
        WindowEvent::MouseWheel { delta, .. } => Some(wheel_event(*delta, mods_of(mods))),
        WindowEvent::Ime(ime) => crate::winit_ime::ime_event(ime),
        WindowEvent::Touch(t) => Some(Event::Touch {
            id: t.id,
            phase: touch_phase_of(t.phase),
            at: Point {
                x: t.location.x as f32,
                y: t.location.y as f32,
            },
        }),
        WindowEvent::KeyboardInput { event, .. } => {
            let key = key_name_physical(&event.logical_key, &event.physical_key);
            (key != KeyName::Other).then(|| Event::Key {
                key,
                down: event.state == ElementState::Pressed,
                mods: mods_of(mods),
                repeat: event.repeat,
            })
        }
        _ => None,
    }
}

struct Live {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    last: Instant,
    started: Instant,
    pointer: Point,
    mods: ModifiersState,
    drawn: u32,
    #[cfg(target_os = "android")]
    soft_input: Option<crate::android_input::AndroidInput>,
    pacer: Pacer,
    fullscreen: Fullscreen,
    screen: WindowScreen,
    clipboard: Option<Box<dyn Clipboard>>,
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn open_clipboard(window: &Window) -> Option<Box<dyn Clipboard>> {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    if let Some(wayland) = wayland_clipboard(window) {
        log::info!("clipboard: the Wayland seat");
        return Some(Box::new(wayland));
    }
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    let _ = window;
    match arboard::Clipboard::new() {
        Ok(board) => {
            log::info!("clipboard: the system one");
            Some(Box::new(board))
        }
        Err(e) => {
            log::warn!("no clipboard: {e}");
            None
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn open_clipboard(_: &Window) -> Option<Box<dyn Clipboard>> {
    None
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
#[allow(unsafe_code)]
fn wayland_clipboard(window: &Window) -> Option<smithay_clipboard::Clipboard> {
    use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    let RawDisplayHandle::Wayland(handle) = window.display_handle().ok()?.as_raw() else {
        return None;
    };
    Some(unsafe { smithay_clipboard::Clipboard::new(handle.display.as_ptr()) })
}

impl Live {
    fn keyboard(
        &mut self,
        requests: Vec<KeyboardRequest>,
        field: Option<(KeyboardHint, TextState)>,
    ) {
        let mut shown = false;
        for request in requests {
            let show = matches!(request, KeyboardRequest::Show(_));
            shown |= show;
            log::info!("keyboard request: {request:?}");
            #[cfg(target_os = "android")]
            if show && field.is_some() && self.soft_input.is_some() {
                continue;
            }
            self.window.set_ime_allowed(show);
        }
        #[cfg(target_os = "android")]
        if let Some(soft) = self.soft_input.as_mut() {
            soft.sync(shown, field);
        }
        #[cfg(not(target_os = "android"))]
        let _ = (shown, field);
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
struct WindowScreen {
    window: Arc<Window>,
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl WindowScreen {
    fn new(window: &Arc<Window>, _: &ActiveEventLoop) -> WindowScreen {
        WindowScreen {
            window: window.clone(),
        }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl Screen for WindowScreen {
    fn set_fullscreen(&mut self, on: bool) {
        self.window
            .set_fullscreen(on.then_some(winit::window::Fullscreen::Borderless(None)));
    }

    fn fullscreen(&self) -> bool {
        self.window.fullscreen().is_some()
    }
}

#[cfg(target_os = "ios")]
struct WindowScreen {
    window: Arc<Window>,
    on: bool,
}

#[cfg(target_os = "ios")]
impl WindowScreen {
    fn new(window: &Arc<Window>, _: &ActiveEventLoop) -> WindowScreen {
        WindowScreen {
            window: window.clone(),
            on: false,
        }
    }
}

#[cfg(target_os = "ios")]
impl Screen for WindowScreen {
    fn set_fullscreen(&mut self, on: bool) {
        use winit::platform::ios::WindowExtIOS;
        self.window.set_prefers_status_bar_hidden(on);
        self.window.set_prefers_home_indicator_hidden(on);
        self.on = on;
    }

    fn fullscreen(&self) -> bool {
        self.on
    }
}

#[cfg(target_os = "android")]
struct WindowScreen {
    bridge: Option<crate::android_screen::AndroidScreen>,
    on: bool,
}

#[cfg(target_os = "android")]
impl WindowScreen {
    fn new(_: &Arc<Window>, el: &ActiveEventLoop) -> WindowScreen {
        use winit::platform::android::ActiveEventLoopExtAndroid;
        WindowScreen {
            bridge: crate::android_screen::AndroidScreen::new(el.android_app()),
            on: false,
        }
    }
}

#[cfg(target_os = "android")]
impl Screen for WindowScreen {
    fn set_fullscreen(&mut self, on: bool) {
        if self.bridge.as_ref().is_some_and(|b| b.fullscreen(on)) {
            self.on = on;
        }
    }

    fn fullscreen(&self) -> bool {
        self.on
    }
}

struct Runner<A: WindowApp> {
    app: A,
    opts: Options,
    fonts: FontSet,
    live: Option<Live>,
    error: Option<anyhow::Error>,
}

impl<A: WindowApp> Runner<A> {
    fn start(&mut self, el: &ActiveEventLoop) -> Result<Live> {
        let mut attrs = Window::default_attributes().with_title(self.opts.title.as_str());
        if let Some((w, h)) = self.opts.size {
            attrs = attrs.with_inner_size(winit::dpi::PhysicalSize::new(w, h));
        }
        let window = Arc::new(el.create_window(attrs).context("create the window")?);
        let display = Box::new(el.owned_display_handle());
        let (gpu, surface) = open_surface(self.opts.software, None, display, |instance| {
            instance
                .create_surface(window.clone())
                .context("create the surface")
        })?;
        let size = window.inner_size();
        let (config, rejected) = surface_config(&surface, &gpu, size.width, size.height)?;
        for why in rejected {
            log::debug!("rejected {why}");
        }
        surface.configure(&gpu.device, &config);
        self.app.ready(&Ready {
            window: &window,
            gpu: &gpu,
            format: config.format,
            width: config.width,
            height: config.height,
            safe_dp: safe_dp(
                &WindowSafeArea::for_window(&window, el),
                window.scale_factor(),
            ),
        });
        #[cfg(target_os = "android")]
        {
            use winit::platform::android::ActiveEventLoopExtAndroid;
            self.app.set_pads(
                crate::android_pads::AndroidPadInput::attach(el.android_app()).map(Box::new),
            );
        }
        #[cfg(target_os = "ios")]
        self.app
            .set_pads(Some(Box::new(crate::ios_pads::IosPadInput::new())));
        let info = gpu.adapter.get_info();
        log::info!(
            "window ready: adapter {} ({:?}), {}x{} at scale {}, format {:?}",
            info.name,
            info.backend,
            config.width,
            config.height,
            window.scale_factor(),
            config.format
        );
        let renderer = Renderer::with_fonts(gpu, &self.fonts)?;
        #[cfg(target_os = "android")]
        let soft_input = {
            use winit::platform::android::ActiveEventLoopExtAndroid;
            crate::android_input::AndroidInput::attach(el.android_app())
        };
        let clipboard = open_clipboard(&window);
        let screen = WindowScreen::new(&window, el);
        Ok(Live {
            fullscreen: Fullscreen::default(),
            screen,
            clipboard,
            #[cfg(target_os = "android")]
            soft_input,
            window,
            surface,
            config,
            renderer,
            last: Instant::now(),
            started: Instant::now(),
            pointer: Point { x: 0.0, y: 0.0 },
            mods: ModifiersState::empty(),
            drawn: 0,
            pacer: Pacer::default(),
        })
    }
}

impl<A: WindowApp> ApplicationHandler for Runner<A> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        log::info!("resumed, live: {}", self.live.is_some());
        if self.live.is_some() {
            return;
        }
        match self.start(el) {
            Ok(live) => {
                live.window.request_redraw();
                self.live = Some(live);
                if let Some(l) = &self.live {
                    let wake = wake_window(&l.window);
                    self.app.set_wake(wake);
                }
            }
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(l) = self.live.as_mut() {
            l.clipboard = None;
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        log::info!("suspended");
        self.live = None;
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        #[cfg(target_os = "android")]
        self.app.pad_key(&event);
        let Some(l) = self.live.as_mut() else { return };
        if self.app.event(&event) == Flow::Exit {
            el.exit();
            return;
        }
        if !matches!(event, WindowEvent::RedrawRequested) {
            l.pacer.dirty = true;
        }
        match &event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => {
                l.config.width = s.width.max(1);
                l.config.height = s.height.max(1);
                self.app
                    .resized(l.config.width, l.config.height, l.window.scale_factor());
                l.surface.configure(&l.renderer.gpu.device, &l.config);
                let insets = safe_dp(
                    &WindowSafeArea::for_window(&l.window, el),
                    l.window.scale_factor(),
                );
                self.app.safe_area(insets);
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.app
                    .resized(l.config.width, l.config.height, *scale_factor);
                l.pacer.dirty = true;
                let insets = safe_dp(&WindowSafeArea::for_window(&l.window, el), *scale_factor);
                self.app.safe_area(insets);
            }
            WindowEvent::ModifiersChanged(m) => l.mods = m.state(),
            WindowEvent::RedrawRequested => {
                let insets = safe_dp(
                    &WindowSafeArea::for_window(&l.window, el),
                    l.window.scale_factor(),
                );
                self.app.safe_area(insets);
                let dt = l.last.elapsed().as_secs_f32().min(0.1);
                l.last = Instant::now();
                #[cfg(target_os = "android")]
                if let Some(soft) = l.soft_input.as_mut() {
                    for ime in soft.receive() {
                        self.app.input(Event::Ime(ime));
                    }
                }
                let (times, presented) =
                    match draw(&mut self.app, &mut l.renderer, &l.surface, &l.config, dt) {
                        Ok(drawn) => drawn,
                        Err(e) => {
                            self.error = Some(e);
                            el.exit();
                            return;
                        }
                    };
                l.keyboard(self.app.keyboard_requests(), self.app.text_input());
                if crate::clipboard::pump(&mut self.app, l.clipboard.as_deref_mut()) {
                    l.pacer.dirty = true;
                    l.window.request_redraw();
                }
                l.drawn += 1;
                if l.drawn == 1 {
                    log::info!("first frame presented");
                }
                self.app.after(&mut l.renderer, times);
                if l.pacer.settle(presented, l.renderer.text_settling()) {
                    l.window.request_redraw();
                }
                if l.fullscreen.sync(&mut self.app, &mut l.screen) {
                    l.pacer.dirty = true;
                    l.window.request_redraw();
                }
                if self.opts.max_frames.is_some_and(|m| l.drawn >= m) {
                    el.exit();
                    return;
                }
                if self
                    .opts
                    .max_seconds
                    .is_some_and(|s| l.started.elapsed().as_secs_f32() >= s)
                {
                    log::info!(
                        "drawn {} frames in {:.1} s",
                        l.drawn,
                        l.started.elapsed().as_secs_f32()
                    );
                    el.exit();
                    return;
                }
                if self.app.flow() == Flow::Exit {
                    el.exit();
                    return;
                }
                if self.app.needs_redraw() {
                    l.window.request_redraw();
                }
            }
            other => {
                if let Some(e) = input_event(other, &mut l.pointer, l.mods) {
                    self.app.input(e);
                    l.pacer.dirty = true;
                }
                if let WindowEvent::KeyboardInput { event, .. } = other
                    && let Some(e) = typed_text(
                        event.text.as_deref(),
                        event.state == ElementState::Pressed,
                        mods_of(l.mods),
                        l.mods.super_key(),
                    )
                {
                    self.app.input(e);
                }
            }
        }
        if self.app.flow() == Flow::Exit {
            el.exit();
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(l) = self.live.as_mut() else { return };
        let now = Instant::now();
        if self
            .opts
            .max_seconds
            .is_some_and(|s| l.started.elapsed().as_secs_f32() >= s)
        {
            log::info!(
                "drawn {} frames in {:.1} s",
                l.drawn,
                l.started.elapsed().as_secs_f32()
            );
            el.exit();
            return;
        }
        let step = l
            .pacer
            .step(now, self.app.needs_redraw(), self.app.wait_ms());
        let deadline = self
            .opts
            .max_seconds
            .map(|s| l.started + Duration::from_secs_f32(s));
        match step {
            Next::Redraw => {
                l.window.request_redraw();
                el.set_control_flow(ControlFlow::Wait);
            }
            Next::WaitUntil(at) => {
                el.set_control_flow(ControlFlow::WaitUntil(deadline.map_or(at, |d| at.min(d))));
            }
            Next::Sleep => match deadline {
                Some(d) => el.set_control_flow(ControlFlow::WaitUntil(d)),
                None => el.set_control_flow(ControlFlow::Wait),
            },
        }
    }
}

#[cfg(feature = "bundled-fonts")]
pub fn run<A: WindowApp>(app: A, opts: Options) -> Result<A> {
    run_with_fonts(app, opts, FontSet::bundled())
}

#[cfg(feature = "bundled-fonts")]
pub fn run_on<A: WindowApp>(el: EventLoop<()>, app: A, opts: Options) -> Result<A> {
    run_on_with_fonts(el, app, opts, FontSet::bundled())
}

pub fn run_with_fonts<A: WindowApp>(app: A, opts: Options, fonts: FontSet) -> Result<A> {
    let el = EventLoop::new().context("create the event loop")?;
    run_on_with_fonts(el, app, opts, fonts)
}

pub fn run_on_with_fonts<A: WindowApp>(
    el: EventLoop<()>,
    app: A,
    opts: Options,
    fonts: FontSet,
) -> Result<A> {
    el.set_control_flow(ControlFlow::Wait);
    let mut runner = Runner {
        app,
        opts,
        fonts,
        live: None,
        error: None,
    };
    el.run_app(&mut runner).context("run the event loop")?;
    match runner.error {
        Some(e) => Err(e),
        None => Ok(runner.app),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ime_commits_reach_the_app() {
        let mut pointer = Point { x: 0.0, y: 0.0 };
        let event = WindowEvent::Ime(winit::event::Ime::Commit("abc".into()));
        assert_eq!(
            input_event(&event, &mut pointer, ModifiersState::empty()),
            Some(Event::Ime(glasswork_core::input::Ime::Commit("abc".into())))
        );
    }

    #[test]
    fn mouse_buttons_map_and_unknown_ones_are_dropped() {
        assert_eq!(button_of(MouseButton::Left), Some(Button::Left));
        assert_eq!(button_of(MouseButton::Back), Some(Button::Back));
        assert_eq!(button_of(MouseButton::Other(9)), None);
    }

    fn scrolled(delta: MouseScrollDelta, mods: Mods) -> (f32, f32) {
        let mut input = glasswork_core::input::Input::new(false);
        match input
            .handle(wheel_event(delta, mods), Default::default())
            .as_slice()
        {
            [glasswork_core::input::Command::Scroll { dx, dy, .. }] => (*dx, *dy),
            other => panic!("no scroll from {delta:?}: {other:?}"),
        }
    }

    #[test]
    fn wheel_down_scrolls_down_and_wheel_right_scrolls_right() {
        let none = Mods::default();
        let shift = Mods {
            shift: true,
            ..none
        };
        let lines = MouseScrollDelta::LineDelta;
        let pixels = |x, y| MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(x, y));
        for delta in [lines(0.0, -1.0), pixels(0.0, -30.0)] {
            let (dx, dy) = scrolled(delta, none);
            assert!(dx == 0.0 && dy > 0.0, "down: {delta:?} gave {dx},{dy}");
            let (dx, dy) = scrolled(delta, shift);
            assert!(
                dx > 0.0 && dy == 0.0,
                "shift down: {delta:?} gave {dx},{dy}"
            );
        }
        for delta in [lines(0.0, 1.0), pixels(0.0, 30.0)] {
            let (dx, dy) = scrolled(delta, none);
            assert!(dx == 0.0 && dy < 0.0, "up: {delta:?} gave {dx},{dy}");
        }
        for delta in [lines(-1.0, 0.0), pixels(-30.0, 0.0)] {
            let (dx, dy) = scrolled(delta, none);
            assert!(dx > 0.0 && dy == 0.0, "right: {delta:?} gave {dx},{dy}");
        }
        for delta in [lines(1.0, 0.0), pixels(30.0, 0.0)] {
            let (dx, dy) = scrolled(delta, none);
            assert!(dx < 0.0 && dy == 0.0, "left: {delta:?} gave {dx},{dy}");
        }
        assert_eq!(scrolled(pixels(0.0, -30.0), none), (0.0, 30.0));
    }

    #[test]
    fn system_bar_and_cutout_insets_take_the_edge_maximum() {
        let bars = system_insets(Some([0, 136, 0, 63]), None);
        assert_eq!(bars.to_dp(2.625), [0.0, 136.0 / 2.625, 0.0, 24.0]);
        let cutout = system_insets(Some([0, 136, 0, 63]), Some([0, 289, 0, 0]));
        assert_eq!(cutout.top, 289.0);
        assert_eq!(cutout.bottom, 63.0);
        let landscape = system_insets(Some([136, 0, 0, 0]), Some([0, 0, 0, 63]));
        assert_eq!(
            landscape,
            PhysicalInsets {
                left: 136.0,
                top: 0.0,
                right: 0.0,
                bottom: 63.0
            }
        );
        assert_eq!(system_insets(None, None), PhysicalInsets::default());
        assert_eq!(
            system_insets(Some([0, 0, 0, 0]), Some([-4, 0, 0, 0])),
            PhysicalInsets::default()
        );
    }

    #[test]
    fn content_rect_gives_the_insets_round_it() {
        let got = content_insets((1080, 2400), [0, 136, 1080, 2337]);
        assert_eq!(safe_dp(&FixedInsets(got), 1.0), [0.0, 136.0, 0.0, 63.0]);
        let side = content_insets((2400, 1080), [136, 66, 2337, 1080]);
        assert_eq!(safe_dp(&FixedInsets(side), 1.0), [136.0, 66.0, 63.0, 0.0]);
        let none = content_insets((1080, 2400), [0, 0, 0, 0]);
        assert_eq!(safe_dp(&FixedInsets(none), 1.0), [0.0; 4]);
    }

    #[test]
    fn insets_map_physical_px_to_dp_per_edge() {
        let src = FixedInsets(PhysicalInsets {
            left: 0.0,
            top: 177.0,
            right: 12.0,
            bottom: 102.0,
        });
        assert_eq!(safe_dp(&src, 3.0), [0.0, 59.0, 4.0, 34.0]);
    }

    #[test]
    fn no_insets_and_bad_scales_give_zero_or_unscaled() {
        assert_eq!(
            safe_dp(&FixedInsets(PhysicalInsets::default()), 2.0),
            [0.0; 4]
        );
        let one = FixedInsets(PhysicalInsets {
            left: 5.0,
            top: -3.0,
            right: 0.0,
            bottom: 0.0,
        });
        assert_eq!(safe_dp(&one, 0.0), [5.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn touch_phases_map_one_to_one() {
        assert_eq!(
            touch_phase_of(winit::event::TouchPhase::Cancelled),
            TouchPhase::Cancelled
        );
        assert_eq!(
            touch_phase_of(winit::event::TouchPhase::Started),
            TouchPhase::Started
        );
    }
}
