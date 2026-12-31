use std::ptr::NonNull;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use glasswork_core::input::{Event, Mods, Point};
use glasswork_core::text_focus::KeyboardHint;
use glasswork_render::{FontSet, Painter, Renderer, timed};
use smithay_client_toolkit::compositor::{
    CompositorHandler, CompositorState, FrameCallbackData, Region,
};
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::output::{OutputHandler, OutputInfo, OutputState};
use smithay_client_toolkit::reexports::calloop::ping::make_ping;
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::globals::{GlobalList, registry_queue_init};
use smithay_client_toolkit::reexports::client::protocol::{
    wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface, wl_touch,
};
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::{self, WpFractionalScaleManagerV1},
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::{
    wp_viewport::{self, WpViewport},
    wp_viewporter::{self, WpViewporter},
};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Modifiers, RawModifiers};
use smithay_client_toolkit::seat::pointer::{
    CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer,
};
use smithay_client_toolkit::reexports::protocols::wp::text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3;
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use wgpu::rwh::{
    DisplayHandle, HandleError, HasDisplayHandle, RawDisplayHandle, RawWindowHandle,
    WaylandDisplayHandle, WaylandWindowHandle,
};

use crate::layer_keys::{LatinKeys, button_of, mods_of, wheel_event};
use crate::warm::Warm;
use crate::wayland_input::{Touches, Wanted, cursor_rectangle};
use crate::wayland_plan::{AlphaPlan, SurfaceScale, choose_present_mode};
use crate::wayland_seat::TextInput;
use crate::window::{Flow, Next, Options, Pacer, WindowApp, draw, open_surface};
use crate::window::{surface_config, typed_text};

#[derive(Clone, Debug, PartialEq)]
pub struct Global {
    pub interface: String,
    pub version: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutputDesc {
    pub name: String,
    pub description: String,
    pub logical: Option<(u32, u32)>,
    pub mode: Option<(u32, u32)>,
    pub refresh_mhz: Option<i32>,
    pub scale: i32,
}

impl OutputDesc {
    fn of(info: &OutputInfo) -> OutputDesc {
        let mode = info.modes.iter().find(|m| m.current);
        let size = |(w, h): (i32, i32)| Some((u32::try_from(w).ok()?, u32::try_from(h).ok()?));
        OutputDesc {
            name: info.name.clone().unwrap_or_default(),
            description: info.description.clone().unwrap_or_default(),
            logical: info.logical_size.and_then(size),
            mode: mode.and_then(|m| size(m.dimensions)),
            refresh_mhz: mode.map(|m| m.refresh_rate),
            scale: info.scale_factor,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SurfaceReport {
    pub output: Option<String>,
    pub logical: (u32, u32),
    pub scale: f64,
    pub buffer: (u32, u32),
    pub format: wgpu::TextureFormat,
    pub present_mode: wgpu::PresentMode,
    pub alpha_mode: wgpu::CompositeAlphaMode,
    pub translucent: bool,
    pub adapter: String,
    pub keyboard: KeyboardInteractivity,
    pub exclusive_zone: i32,
    pub frames: u32,
    pub rejected: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub globals: Vec<Global>,
    pub outputs: Vec<OutputDesc>,
    pub surfaces: Vec<SurfaceReport>,
}

pub struct Finished<A> {
    pub apps: Vec<A>,
    pub report: Report,
}

pub(crate) trait Role: Sized + 'static {
    type App: WindowApp + 'static;
    type Shell;
    const NAME: &'static str;
    const CLIPBOARD: bool = true;

    fn wl_surface(shell: &Self::Shell) -> &wl_surface::WlSurface;
    fn create(
        state: &mut State<Self>,
        qh: &QueueHandle<State<Self>>,
        surface: wl_surface::WlSurface,
        output: Option<&wl_output::WlOutput>,
        known: Option<&OutputDesc>,
    ) -> Result<(Self::Shell, (u32, u32))>;
    fn begin(_: &mut State<Self>, _: &QueueHandle<State<Self>>) -> Result<()> {
        Ok(())
    }
    fn sync_outputs(
        state: &mut State<Self>,
        qh: &QueueHandle<State<Self>>,
        outputs: Vec<wl_output::WlOutput>,
    ) -> Result<()>;
    fn refit(_: &mut State<Self>, _: usize, _: &wl_output::WlOutput) {}
    fn resize_to(_: &mut State<Self>, _: usize, _: (u32, u32)) -> bool {
        false
    }
    fn plan_alpha(
        modes: &[wgpu::CompositeAlphaMode],
        formats: &[wgpu::TextureFormat],
        preferred: wgpu::TextureFormat,
    ) -> Option<AlphaPlan>;
    fn placement(&self, requested: (u32, u32)) -> (KeyboardInteractivity, i32);
    fn input_rect(&self, _logical: (u32, u32)) -> Option<(i32, i32, i32, i32)> {
        None
    }
    fn done(state: &State<Self>, started: Instant) -> bool;
    fn deadline(state: &State<Self>, started: Instant) -> Option<Instant>;
    fn finish(_: &mut State<Self>) -> Result<()> {
        Ok(())
    }
}

pub(crate) type Make<A> = Box<dyn FnMut(Option<&OutputDesc>) -> A>;

struct Gfx {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
}

pub(crate) struct Win<A, S> {
    gfx: Option<Gfx>,
    viewport: Option<WpViewport>,
    fractional: Option<WpFractionalScaleV1>,
    pub(crate) shell: S,
    pub(crate) output: Option<wl_output::WlOutput>,
    pub(crate) shown_on: Option<wl_output::WlOutput>,
    pub(crate) app: Option<A>,
    logical: (u32, u32),
    pub(crate) requested: (u32, u32),
    pub(crate) wanted: Option<(u32, u32)>,
    pub(crate) scale: SurfaceScale,
    pub(crate) pacer: Pacer,
    pub(crate) keyboard: Option<KeyboardHint>,
    pub(crate) show_keyboard: bool,
    frame_pending: bool,
    missed: bool,
    last: Instant,
    pointer: Point,
    pub(crate) report: Option<SurfaceReport>,
}

impl<A, S> Drop for Win<A, S> {
    fn drop(&mut self) {
        self.gfx = None;
        if let Some(v) = self.viewport.take() {
            v.destroy();
        }
        if let Some(f) = self.fractional.take() {
            f.destroy();
        }
    }
}

impl<A: WindowApp, S> Win<A, S> {
    pub(crate) fn wanted_text(&self) -> (Option<Wanted>, bool) {
        let field = self.app.as_ref().and_then(|a| a.text_input());
        let caret = self
            .app
            .as_ref()
            .and_then(|a| a.ime_caret())
            .map(|c| cursor_rectangle(c, self.scale.factor()));
        let want = match field {
            Some((hint, state)) => Some(Wanted {
                hint,
                field: Some(state),
                caret,
            }),
            None => self.keyboard.map(|hint| Wanted {
                hint,
                field: None,
                caret,
            }),
        };
        (want, self.show_keyboard)
    }
}

pub(crate) struct State<R: Role> {
    pub(crate) clipboard: Option<smithay_clipboard::Clipboard>,
    pub(crate) text_inputs: Vec<TextInput>,
    pub(crate) touches: Touches<wl_surface::WlSurface>,
    text_manager: Option<ZwpTextInputManagerV3>,
    touchscreens: Vec<(wl_seat::WlSeat, wl_touch::WlTouch)>,
    pub(crate) wins: Vec<Win<R::App, R::Shell>>,
    pub(crate) role: R,
    warm: Warm,
    pub(crate) opts: Options,
    fonts: FontSet,
    make: Make<R::App>,
    done: Vec<R::App>,
    pub(crate) report: Report,
    pub(crate) error: Option<anyhow::Error>,
    pub(crate) exit: bool,
    outputs_changed: bool,
    pub(crate) drawn: u32,
    asked: bool,
    began: Instant,

    compositor: CompositorState,
    shm: Shm,
    viewporter: Option<WpViewporter>,
    fractional: Option<WpFractionalScaleManagerV1>,
    registry: RegistryState,
    outputs: OutputState,
    seats: SeatState,
    keyboards: Vec<(wl_seat::WlSeat, [wl_keyboard::WlKeyboard; 2])>,
    pointers: Vec<(wl_seat::WlSeat, ThemedPointer)>,
    keyboard_focus: Option<wl_surface::WlSurface>,
    mods: Mods,
    logo: bool,
    latin: LatinKeys,
    loop_handle: LoopHandle<'static, State<R>>,
    pub(crate) conn: Connection,
}

struct FractionalOf(wl_surface::WlSurface);
struct FocusWithoutKeymap;
pub(crate) struct Unused;

#[allow(unsafe_code)]
fn open_clipboard(conn: &Connection) -> Option<smithay_clipboard::Clipboard> {
    let display = NonNull::new(conn.backend().display_ptr())?;
    Some(unsafe { smithay_clipboard::Clipboard::new(display.as_ptr().cast()) })
}

#[derive(Debug)]
struct WaylandDisplay(Connection);

impl HasDisplayHandle for WaylandDisplay {
    #[allow(unsafe_code)]
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let display =
            NonNull::new(self.0.backend().display_ptr().cast()).ok_or(HandleError::Unavailable)?;
        let raw = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display));
        Ok(unsafe { DisplayHandle::borrow_raw(raw) })
    }
}

#[allow(unsafe_code)]
fn create_surface(
    instance: &wgpu::Instance,
    conn: &Connection,
    surface: &wl_surface::WlSurface,
) -> Result<wgpu::Surface<'static>> {
    let display = NonNull::new(conn.backend().display_ptr().cast()).context("no wl_display")?;
    let window = NonNull::new(surface.id().as_ptr().cast()).context("no wl_surface")?;
    let target = wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: Some(RawDisplayHandle::Wayland(WaylandDisplayHandle::new(
            display,
        ))),
        raw_window_handle: RawWindowHandle::Wayland(WaylandWindowHandle::new(window)),
    };
    unsafe { instance.create_surface_unsafe(target) }.context("create the surface")
}

impl<R: Role> State<R> {
    pub(crate) fn index(&self, surface: &wl_surface::WlSurface) -> Option<usize> {
        self.wins
            .iter()
            .position(|w| R::wl_surface(&w.shell) == surface)
    }

    pub(crate) fn output_desc(&self, output: &wl_output::WlOutput) -> Option<OutputDesc> {
        self.outputs.info(output).map(|i| OutputDesc::of(&i))
    }

    pub(crate) fn fail(&mut self, error: anyhow::Error) {
        log::error!("{} runner: {error:#}", R::NAME);
        self.error = Some(error);
        self.exit = true;
    }

    pub(crate) fn exit_asked(&self) -> bool {
        self.asked
            || self
                .wins
                .iter()
                .any(|w| w.app.as_ref().is_some_and(|a| a.flow() == Flow::Exit))
    }

    fn sync_outputs(&mut self, qh: &QueueHandle<Self>) -> Result<()> {
        let outputs: Vec<_> = self.outputs.outputs().collect();
        self.report.outputs = outputs.iter().filter_map(|o| self.output_desc(o)).collect();
        for o in &self.report.outputs {
            log::info!("output {o:?}");
        }
        R::sync_outputs(self, qh, outputs)
    }

    pub(crate) fn drop_lost(&mut self, outputs: &[wl_output::WlOutput]) -> bool {
        let mut lost = false;
        for i in (0..self.wins.len()).rev() {
            if self.wins[i]
                .output
                .as_ref()
                .or(self.wins[i].shown_on.as_ref())
                .is_some_and(|o| !outputs.contains(o))
            {
                self.close(i);
                lost = true;
            }
        }
        lost
    }

    pub(crate) fn cover(
        &mut self,
        qh: &QueueHandle<Self>,
        outputs: Vec<wl_output::WlOutput>,
    ) -> Result<()> {
        for o in outputs {
            if !self.wins.iter().any(|w| w.output.as_ref() == Some(&o)) {
                self.open(qh, Some(o))?;
            }
        }
        Ok(())
    }

    pub(crate) fn open(
        &mut self,
        qh: &QueueHandle<Self>,
        output: Option<wl_output::WlOutput>,
    ) -> Result<()> {
        let known = match &output {
            Some(out) => self.output_desc(out),
            None => match self.report.outputs.as_slice() {
                [only] => Some(only.clone()),
                _ => None,
            },
        };
        let surface = self.compositor.create_surface(qh);
        let fractional = match (&self.fractional, &self.viewporter) {
            (Some(f), Some(_)) => {
                Some(f.get_fractional_scale(&surface, qh, FractionalOf(surface.clone())))
            }
            _ => None,
        };
        let viewport = match (&fractional, &self.viewporter) {
            (Some(_), Some(v)) => Some(v.get_viewport(&surface, qh, Unused)),
            _ => None,
        };
        let (shell, requested) = R::create(self, qh, surface, output.as_ref(), known.as_ref())?;
        let scale = known.map_or(1, |d| d.scale.max(1).unsigned_abs());
        self.wins.push(Win {
            gfx: None,
            viewport,
            fractional,
            shell,
            output,
            shown_on: None,
            app: None,
            logical: (0, 0),
            requested,
            wanted: None,
            scale: SurfaceScale::Integer(scale),
            pacer: Pacer::default(),
            frame_pending: false,
            missed: false,
            last: Instant::now(),
            keyboard: None,
            show_keyboard: false,
            pointer: Point::default(),
            report: None,
        });
        Ok(())
    }

    pub(crate) fn close(&mut self, i: usize) {
        let mut win = self.wins.remove(i);
        log::info!(
            "surface closed on {:?}",
            win.report.as_ref().and_then(|r| r.output.as_deref())
        );
        if self.keyboard_focus.as_ref() == Some(R::wl_surface(&win.shell)) {
            self.keyboard_focus = None;
        }
        self.report.surfaces.extend(win.report.take());
        if let Some(app) = win.app.take() {
            self.asked |= app.flow() == Flow::Exit;
            self.done.push(app);
        }
    }

    fn set_scale(&mut self, i: usize, scale: SurfaceScale) {
        if self.wins[i].scale == scale {
            return;
        }
        self.wins[i].scale = scale;
        self.resize(i);
    }

    fn resize(&mut self, i: usize) {
        let w = &mut self.wins[i];
        let Some(gfx) = &mut w.gfx else { return };
        let max = gfx.renderer.gpu.device.limits().max_texture_dimension_2d;
        let (width, height) = w.scale.buffer_size(w.logical, max);
        R::wl_surface(&w.shell).set_buffer_scale(w.scale.buffer_scale());
        if let Some(v) = &w.viewport {
            let side = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
            v.set_destination(side(w.logical.0), side(w.logical.1));
        }
        gfx.config.width = width;
        gfx.config.height = height;
        timed("configure", || {
            gfx.surface.configure(&gfx.renderer.gpu.device, &gfx.config)
        });
        w.pacer.dirty = true;
        let factor = w.scale.factor();
        if let Some(r) = &mut w.report {
            r.logical = w.logical;
            r.scale = factor;
            r.buffer = (width, height);
        }
        log::info!(
            "surface {}x{} at scale {factor} ({:?}), buffer {width}x{height}",
            w.logical.0,
            w.logical.1,
            w.scale
        );
        if let Some(app) = &mut w.app {
            app.resized(width, height, factor);
        }
    }

    pub(crate) fn configure(&mut self, i: usize, offered: (u32, u32)) {
        let w = &mut self.wins[i];
        let side = |given: u32, asked: u32| if given == 0 { asked } else { given };
        let logical = (
            side(offered.0, w.requested.0),
            side(offered.1, w.requested.1),
        );
        let same = logical == w.logical;
        w.logical = logical;
        if !same && let Some((x, y, width, height)) = self.role.input_rect(logical) {
            match Region::new(&self.compositor) {
                Ok(region) => {
                    region.add(x, y, width, height);
                    R::wl_surface(&w.shell).set_input_region(Some(region.wl_region()));
                    log::info!("input region {width}x{height} at {x},{y}");
                }
                Err(e) => log::warn!("the whole surface takes input: {e}"),
            }
        }
        if w.gfx.is_none() {
            if let Err(e) = self.start(i) {
                self.fail(e);
            }
        } else if !same {
            self.resize(i);
        } else if w.wanted.is_some() {
            w.pacer.dirty = true;
        }
    }

    fn start(&mut self, i: usize) -> Result<()> {
        let started = Instant::now();
        let wl = R::wl_surface(&self.wins[i].shell).clone();
        let conn = self.conn.clone();
        let kept = self.warm.gpu(self.opts.software);
        let (gpu, surface) = open_surface(
            self.opts.software,
            kept.as_ref(),
            Box::new(WaylandDisplay(conn.clone())),
            |instance| create_surface(instance, &conn, &wl),
        )?;
        self.warm.keep(self.opts.software, gpu.clone());
        let (mut config, mut rejected) = surface_config(&surface, &gpu, 1, 1)?;
        let caps = surface.get_capabilities(&gpu.adapter);
        config.present_mode =
            choose_present_mode(&caps.present_modes).context("no present mode")?;
        let alpha = R::plan_alpha(&caps.alpha_modes, &caps.formats, config.format)
            .context("no alpha mode")?;
        config.alpha_mode = alpha.mode;
        config.format = alpha.format;
        rejected.extend(alpha.rejected);
        rejected.extend(
            caps.present_modes
                .iter()
                .filter(|m| **m != config.present_mode)
                .map(|m| format!("present mode {m:?}: frame callbacks pace the loop")),
        );
        if self.wins[i].viewport.is_none() {
            rejected.push(
                "fractional scale: the compositor lacks wp_fractional_scale or wp_viewporter"
                    .into(),
            );
        }
        for why in &rejected {
            log::info!("rejected {why}");
        }
        let info = gpu.adapter.get_info();
        let adapter = format!("{} ({:?})", info.name, info.backend);
        log::info!(
            "adapter {adapter}, format {:?}, present {:?}, alpha {:?}, translucent {}",
            config.format,
            config.present_mode,
            config.alpha_mode,
            alpha.translucent
        );
        let mut renderer = Renderer::with_fonts(gpu, &self.fonts)?;
        renderer.set_translucent(alpha.translucent);
        let output = self.wins[i]
            .output
            .as_ref()
            .and_then(|o| self.output_desc(o));
        let mut app = (self.make)(output.as_ref());
        let (ping, source) = make_ping().context("create the wake source")?;
        let woken = wl.clone();
        self.loop_handle
            .insert_source(source, move |_, _, state: &mut State<R>| {
                if let Some(i) = state.index(&woken) {
                    state.wins[i].pacer.dirty = true;
                }
            })
            .map_err(|e| anyhow!("watch the wake source: {e}"))?;
        app.set_wake(Arc::new(move || ping.ping()));
        let (keyboard, exclusive_zone) = self.role.placement(self.wins[i].requested);
        let w = &mut self.wins[i];
        w.report = Some(SurfaceReport {
            output: output.map(|o| o.name),
            logical: w.logical,
            scale: w.scale.factor(),
            buffer: (0, 0),
            format: config.format,
            present_mode: config.present_mode,
            alpha_mode: config.alpha_mode,
            translucent: alpha.translucent,
            adapter,
            keyboard,
            exclusive_zone,
            frames: 0,
            rejected,
        });
        w.app = Some(app);
        w.gfx = Some(Gfx {
            surface,
            config,
            renderer,
        });
        self.resize(i);
        log::info!("surface started in {:?}", started.elapsed());
        Ok(())
    }

    pub(crate) fn input(&mut self, i: usize, event: Event) {
        let w = &mut self.wins[i];
        if let Some(app) = &mut w.app {
            app.input(event);
            w.pacer.dirty = true;
        }
    }

    fn key(&mut self, event: &KeyEvent, down: bool, repeat: bool) {
        let Some(i) = self.keyboard_focus.as_ref().and_then(|s| self.index(s)) else {
            return;
        };
        let key = self.latin.name(event.keysym, event.raw_code);
        let mods = self.mods;
        if key != glasswork_core::input::KeyName::Other {
            self.input(
                i,
                Event::Key {
                    key,
                    down,
                    mods,
                    repeat,
                },
            );
        }
        if let Some(text) = typed_text(event.utf8.as_deref(), down, mods, self.logo) {
            self.input(i, text);
        }
    }

    fn render(&mut self, qh: &QueueHandle<Self>, i: usize) -> Result<()> {
        let w = &mut self.wins[i];
        let (Some(gfx), Some(app)) = (&mut w.gfx, &mut w.app) else {
            return Ok(());
        };
        let dt = w.last.elapsed().as_secs_f32().min(0.1);
        w.last = Instant::now();
        let wl = R::wl_surface(&w.shell);
        wl.frame(qh, FrameCallbackData(wl.clone()));
        let (times, presented) = draw(app, &mut gfx.renderer, &gfx.surface, &gfx.config, dt)?;
        let requests = app.keyboard_requests();
        app.after(&mut gfx.renderer, times);
        w.pacer.settle(presented, gfx.renderer.text_settling());
        if presented {
            w.frame_pending = true;
            w.missed = false;
            self.drawn += 1;
            if let Some(r) = &mut w.report {
                r.frames += 1;
                if r.frames == 1 {
                    log::info!(
                        "first frame presented after {:.1} ms, {:.1} ms after the runner started",
                        times.total_ms,
                        self.began.elapsed().as_secs_f64() * 1000.0
                    );
                }
            }
        } else if w.missed {
            log::warn!("no surface texture after a reconfigure, waiting for the next event");
        } else {
            w.missed = true;
            gfx.surface.configure(&gfx.renderer.gpu.device, &gfx.config);
            w.pacer.dirty = true;
        }
        self.keyboard_asked(i, requests);
        self.clipboard(i);
        Ok(())
    }

    fn redraw(&mut self, qh: &QueueHandle<Self>, deadline: Option<Instant>) -> Option<Duration> {
        let now = Instant::now();
        let mut wake = deadline;
        let mut again = false;
        for i in 0..self.wins.len() {
            let w = &mut self.wins[i];
            let Some(app) = &mut w.app else { continue };
            if w.frame_pending {
                continue;
            }
            match w.pacer.step(now, app.needs_redraw(), app.wait_ms()) {
                Next::Redraw => {
                    if let Some(size) = app.wanted_size()
                        && R::resize_to(self, i, size)
                    {
                        continue;
                    }
                    if let Err(e) = self.render(qh, i) {
                        self.fail(e);
                    }
                    again |= self.wins[i].pacer.dirty;
                }
                Next::WaitUntil(at) => wake = Some(wake.map_or(at, |w| w.min(at))),
                Next::Sleep => {}
            }
        }
        if again {
            return Some(Duration::ZERO);
        }
        wake.map(|at| at.saturating_duration_since(Instant::now()))
    }
}

pub(crate) fn drive<R: Role>(
    opts: Options,
    fonts: FontSet,
    warm: Warm,
    make: Make<R::App>,
    role: impl FnOnce(&GlobalList, &QueueHandle<State<R>>, &[Global]) -> Result<R>,
) -> Result<(Finished<R::App>, R)> {
    let started = Instant::now();
    if opts.size.is_some() {
        log::warn!(
            "rejected Options::size: a {} surface is not sized by it",
            R::NAME
        );
    }
    let conn = timed("connect", Connection::connect_to_env)
        .context("connect to the Wayland compositor")?;
    let (globals, mut queue) = timed("globals", || registry_queue_init::<State<R>>(&conn))
        .context("read the Wayland globals")?;
    let qh = queue.handle();
    let found: Vec<Global> = globals
        .contents()
        .clone_list()
        .into_iter()
        .map(|g| Global {
            interface: g.interface,
            version: g.version,
        })
        .collect();
    let role = role(&globals, &qh, &found)?;
    let mut event_loop: EventLoop<'static, State<R>> =
        EventLoop::try_new().context("create the event loop")?;
    let mut state = State {
        clipboard: R::CLIPBOARD.then(|| open_clipboard(&conn)).flatten(),
        text_inputs: Vec::new(),
        touches: Touches::new(),
        text_manager: globals.bind(&qh, 1..=1, Unused).ok(),
        touchscreens: Vec::new(),
        wins: Vec::new(),
        role,
        warm,
        opts,
        fonts,
        make,
        done: Vec::new(),
        report: Report {
            globals: found,
            ..Report::default()
        },
        error: None,
        exit: false,
        outputs_changed: false,
        drawn: 0,
        asked: false,
        began: started,
        compositor: CompositorState::bind(&globals, &qh).context("bind wl_compositor")?,
        shm: Shm::bind(&globals, &qh).context("bind wl_shm")?,
        viewporter: globals.bind(&qh, 1..=1, Unused).ok(),
        fractional: globals.bind(&qh, 1..=1, Unused).ok(),
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        seats: SeatState::new(&globals, &qh),
        keyboards: Vec::new(),
        pointers: Vec::new(),
        keyboard_focus: None,
        mods: Mods::default(),
        logo: false,
        latin: LatinKeys::new(),
        loop_handle: event_loop.handle(),
        conn: conn.clone(),
    };
    queue.roundtrip(&mut state).context("read the outputs")?;
    queue.roundtrip(&mut state).context("read the outputs")?;
    R::begin(&mut state, &qh)?;
    state.sync_outputs(&qh)?;
    state.outputs_changed = false;
    WaylandSource::new(conn, queue)
        .insert(event_loop.handle())
        .map_err(|e| anyhow!("watch the Wayland connection: {e}"))?;
    let mut timeout = None;
    while !R::done(&state, started) {
        event_loop
            .dispatch(timeout, &mut state)
            .context("run the event loop")?;
        if std::mem::take(&mut state.outputs_changed)
            && let Err(e) = state.sync_outputs(&qh)
        {
            state.fail(e);
        }
        if !R::done(&state, started) {
            let deadline = R::deadline(&state, started);
            timeout = state.redraw(&qh, deadline);
            state.sync_text_input();
        }
    }
    R::finish(&mut state)?;
    state.clipboard = None;
    while !state.wins.is_empty() {
        state.close(0);
    }
    state.conn.flush().context("flush the closed surfaces")?;
    log::info!(
        "{} runner ended: {} frames in {:?}",
        R::NAME,
        state.drawn,
        started.elapsed()
    );
    match state.error.take() {
        Some(e) => Err(e),
        None => Ok((
            Finished {
                apps: std::mem::take(&mut state.done),
                report: std::mem::take(&mut state.report),
            },
            state.role,
        )),
    }
}

pub(crate) struct Blank;

impl WindowApp for Blank {
    fn frame(&mut self, _: &mut Renderer, _: f32, width: f32, height: f32) -> Painter {
        Painter::new(width, height)
    }
}

impl<R: Role> CompositorHandler for State<R> {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        factor: i32,
    ) {
        if let Some(i) = self.index(surface)
            && self.wins[i].viewport.is_none()
        {
            self.set_scale(i, SurfaceScale::Integer(factor.max(1).unsigned_abs()));
        }
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _: u32,
    ) {
        if let Some(i) = self.index(surface) {
            self.wins[i].frame_pending = false;
        }
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        output: &wl_output::WlOutput,
    ) {
        if let Some(i) = self.index(surface) {
            self.wins[i].shown_on = Some(output.clone());
            R::refit(self, i, output);
        }
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl<R: Role> OutputHandler for State<R> {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.outputs_changed = true;
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, o: wl_output::WlOutput) {
        for i in 0..self.wins.len() {
            if self.wins[i].output.as_ref() == Some(&o) {
                R::refit(self, i, &o);
            }
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.outputs_changed = true;
    }
}

impl<R: Role> SeatHandler for State<R> {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        log::info!("seat gained {capability}");
        if let Some(manager) = &self.text_manager
            && !self.text_inputs.iter().any(|t| t.seat == seat)
        {
            self.text_inputs
                .push(TextInput::new(manager, seat.clone(), qh));
        }
        if capability == Capability::Touch && !self.touchscreens.iter().any(|t| t.0 == seat) {
            match self.seats.get_touch(qh, &seat) {
                Ok(t) => self.touchscreens.push((seat.clone(), t)),
                Err(e) => log::warn!("no touch: {e}"),
            }
        }
        if capability == Capability::Keyboard && !self.keyboards.iter().any(|k| k.0 == seat) {
            let keyboard = self.seats.get_keyboard_with_repeat(
                qh,
                &seat,
                None,
                self.loop_handle.clone(),
                Box::new(|state: &mut State<R>, _, event| state.key(&event, true, true)),
            );
            match keyboard {
                Ok(k) => {
                    let watch = seat.get_keyboard(qh, FocusWithoutKeymap);
                    self.keyboards.push((seat.clone(), [k, watch]));
                }
                Err(e) => log::warn!("no keyboard: {e}"),
            }
        }
        if capability == Capability::Pointer && !self.pointers.iter().any(|p| p.0 == seat) {
            let cursor = self.compositor.create_surface(qh);
            let pointer = self.seats.get_pointer_with_theme::<State<R>, ()>(
                qh,
                &seat,
                self.shm.wl_shm(),
                cursor,
                ThemeSpec::default(),
            );
            match pointer {
                Ok(p) => self.pointers.push((seat, p)),
                Err(e) => log::warn!("no pointer: {e}"),
            }
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        log::info!("seat lost {capability}");
        if capability == Capability::Touch {
            for (surface, event) in self.touches.cancel() {
                if let Some(i) = self.index(&surface) {
                    self.input(i, event);
                }
            }
            self.touchscreens.retain(|(s, t)| {
                if *s == seat && t.version() >= 3 {
                    t.release();
                }
                *s != seat
            });
        }
        if capability == Capability::Keyboard {
            self.keyboards.retain(|(s, objects)| {
                for k in objects {
                    if *s == seat && k.version() >= 3 {
                        k.release();
                    }
                }
                *s != seat
            });
        }
        if capability == Capability::Pointer {
            self.pointers.retain(|(s, p)| {
                if *s == seat && p.pointer().version() >= 3 {
                    p.pointer().release();
                }
                *s != seat
            });
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        self.text_inputs.retain(|t| t.seat != seat);
    }
}

impl<R: Role> KeyboardHandler for State<R> {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[smithay_client_toolkit::seat::keyboard::Keysym],
    ) {
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, true, false);
    }

    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, true, true);
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, false, false);
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.mods = mods_of(modifiers);
        self.logo = modifiers.logo;
    }
}

impl<R: Role> PointerHandler for State<R> {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for e in events {
            let Some(i) = self.index(&e.surface) else {
                continue;
            };
            let scale = self.wins[i].scale.factor();
            let at = Point {
                x: (e.position.0 * scale) as f32,
                y: (e.position.1 * scale) as f32,
            };
            self.wins[i].pointer = at;
            match e.kind {
                PointerEventKind::Enter { .. } => {
                    if let Some((_, themed)) =
                        self.pointers.iter().find(|(_, p)| p.pointer() == pointer)
                        && let Err(err) = themed.set_cursor(conn, CursorIcon::Default)
                    {
                        log::warn!("no cursor: {err}");
                    }
                    self.input(i, Event::PointerMoved(at));
                }
                PointerEventKind::Motion { .. } => self.input(i, Event::PointerMoved(at)),
                PointerEventKind::Leave { .. } => self.input(i, Event::PointerLeft),
                PointerEventKind::Press { button, .. }
                | PointerEventKind::Release { button, .. } => {
                    if let Some(button) = button_of(button) {
                        let down = matches!(e.kind, PointerEventKind::Press { .. });
                        self.input(i, Event::PointerButton { button, down });
                    }
                }
                PointerEventKind::Axis {
                    horizontal,
                    vertical,
                    ..
                } => {
                    if let Some(event) = wheel_event(horizontal, vertical, scale, self.mods) {
                        self.input(i, event);
                    }
                }
            }
        }
    }
}

impl<R: Role> ShmHandler for State<R> {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl<R: Role> ProvidesRegistryState for State<R> {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

impl<R: Role> Dispatch2<WpViewporter, State<R>> for Unused {
    fn event(
        &self,
        _: &mut State<R>,
        _: &WpViewporter,
        _: wp_viewporter::Event,
        _: &Connection,
        _: &QueueHandle<State<R>>,
    ) {
    }
}

impl<R: Role> Dispatch2<WpViewport, State<R>> for Unused {
    fn event(
        &self,
        _: &mut State<R>,
        _: &WpViewport,
        _: wp_viewport::Event,
        _: &Connection,
        _: &QueueHandle<State<R>>,
    ) {
    }
}

impl<R: Role> Dispatch2<WpFractionalScaleManagerV1, State<R>> for Unused {
    fn event(
        &self,
        _: &mut State<R>,
        _: &WpFractionalScaleManagerV1,
        _: wp_fractional_scale_manager_v1::Event,
        _: &Connection,
        _: &QueueHandle<State<R>>,
    ) {
    }
}

impl<R: Role> Dispatch2<WpFractionalScaleV1, State<R>> for FractionalOf {
    fn event(
        &self,
        state: &mut State<R>,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &Connection,
        _: &QueueHandle<State<R>>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let Some(i) = state.index(&self.0)
        {
            state.set_scale(i, SurfaceScale::Fractional(scale));
        }
    }
}

impl<R: Role> Dispatch2<wl_keyboard::WlKeyboard, State<R>> for FocusWithoutKeymap {
    fn event(
        &self,
        state: &mut State<R>,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &Connection,
        _: &QueueHandle<State<R>>,
    ) {
        match event {
            wl_keyboard::Event::Enter { surface, .. } => {
                log::info!("keyboard focus entered");
                state.keyboard_focus = Some(surface);
            }
            wl_keyboard::Event::Leave { .. } => {
                log::info!("keyboard focus left");
                state.keyboard_focus = None;
            }
            _ => {}
        }
    }
}

delegate_registry!(@<R: Role> State<R>);
delegate_dispatch2!(@<R: Role> State<R>);
