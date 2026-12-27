use std::ptr::NonNull;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use glass_bench_core::input::{Event, Mods, Point};
use glass_bench_render::{FontSet, Gpu, Painter, Renderer};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, FrameCallbackData};
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::output::{OutputHandler, OutputInfo, OutputState};
use smithay_client_toolkit::reexports::calloop::ping::make_ping;
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::{
    wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface,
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
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use wgpu::rwh::{RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle};

use crate::layer_keys::{LatinKeys, button_of, mods_of, wheel_event};
pub use crate::layer_plan::{
    Anchor, KeyboardInteractivity, Layer, LayerOptions, Margins, SurfaceScale, Target, Zone,
};
use crate::layer_plan::{choose_present_mode, keyboard_for, plan_alpha};
pub use crate::window::{Flow, FrameTimes, Options, WindowApp};
use crate::window::{Next, Pacer, draw, open_surface, surface_config, typed_text};

const LAYER_SHELL: &str = "zwlr_layer_shell_v1";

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

type Make<A> = Box<dyn FnMut(Option<&OutputDesc>) -> A>;

struct Gfx {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
}

struct Win<A> {
    gfx: Option<Gfx>,
    viewport: Option<WpViewport>,
    fractional: Option<WpFractionalScaleV1>,
    layer: LayerSurface,
    output: Option<wl_output::WlOutput>,
    shown_on: Option<wl_output::WlOutput>,
    app: Option<A>,
    logical: (u32, u32),
    requested: (u32, u32),
    scale: SurfaceScale,
    pacer: Pacer,
    frame_pending: bool,
    missed: bool,
    last: Instant,
    pointer: Point,
    report: Option<SurfaceReport>,
}

impl<A> Drop for Win<A> {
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

struct State<A: WindowApp> {
    wins: Vec<Win<A>>,
    gpu: Option<Arc<Gpu>>,
    opts: Options,
    fonts: FontSet,
    layer_opts: LayerOptions,
    make: Make<A>,
    done: Vec<A>,
    report: Report,
    error: Option<anyhow::Error>,
    exit: bool,
    outputs_changed: bool,
    drawn: u32,

    compositor: CompositorState,
    shell: LayerShell,
    shell_version: u32,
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
    loop_handle: LoopHandle<'static, State<A>>,
    conn: Connection,
}

struct FractionalOf(wl_surface::WlSurface);
struct FocusWithoutKeymap;
struct Unused;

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

impl<A: WindowApp + 'static> State<A> {
    fn index(&self, surface: &wl_surface::WlSurface) -> Option<usize> {
        self.wins
            .iter()
            .position(|w| w.layer.wl_surface() == surface)
    }

    fn output_desc(&self, output: &wl_output::WlOutput) -> Option<OutputDesc> {
        self.outputs.info(output).map(|i| OutputDesc::of(&i))
    }

    fn fail(&mut self, error: anyhow::Error) {
        log::error!("layer shell runner: {error:#}");
        self.error = Some(error);
        self.exit = true;
    }

    fn sync_outputs(&mut self, qh: &QueueHandle<Self>) -> Result<()> {
        let outputs: Vec<_> = self.outputs.outputs().collect();
        self.report.outputs = outputs.iter().filter_map(|o| self.output_desc(o)).collect();
        for o in &self.report.outputs {
            log::info!("output {o:?}");
        }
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
        if lost && self.wins.is_empty() && self.layer_opts.target != Target::Each {
            log::info!("the output of the surface is gone");
            self.exit = true;
            return Ok(());
        }
        match self.layer_opts.target.clone() {
            Target::Compositor => {
                if self.wins.is_empty() {
                    self.open(qh, None)?;
                }
            }
            Target::Named(name) => {
                if self.wins.is_empty() {
                    let found = outputs
                        .iter()
                        .find(|o| self.output_desc(o).is_some_and(|d| d.name == name));
                    let Some(found) = found else {
                        let names: Vec<_> = self.report.outputs.iter().map(|o| &o.name).collect();
                        bail!("no output named {name:?}, the compositor has {names:?}");
                    };
                    self.open(qh, Some(found.clone()))?;
                }
            }
            Target::Each => {
                for o in outputs {
                    if !self.wins.iter().any(|w| w.output.as_ref() == Some(&o)) {
                        self.open(qh, Some(o))?;
                    }
                }
            }
        }
        Ok(())
    }

    fn open(&mut self, qh: &QueueHandle<Self>, output: Option<wl_output::WlOutput>) -> Result<()> {
        let o = self.layer_opts.clone();
        let known = match &output {
            Some(out) => self.output_desc(out),
            None => match self.report.outputs.as_slice() {
                [only] => Some(only.clone()),
                _ => None,
            },
        };
        let requested = o.request_size(known.as_ref().and_then(|d| d.logical));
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
        let layer = self.shell.create_layer_surface(
            qh,
            surface,
            o.layer,
            Some(self.opts.title.clone()),
            output.as_ref(),
        );
        let (keyboard, why) = keyboard_for(o.keyboard, self.shell_version);
        if let Some(why) = why {
            log::warn!("rejected {why}");
        }
        layer.set_anchor(o.anchor);
        layer.set_size(requested.0, requested.1);
        let m = o.margins;
        layer.set_margin(m.top, m.right, m.bottom, m.left);
        layer.set_exclusive_zone(o.exclusive_zone(requested));
        layer.set_keyboard_interactivity(keyboard);
        layer.commit();
        let scale = known.map_or(1, |d| d.scale.max(1).unsigned_abs());
        self.wins.push(Win {
            gfx: None,
            viewport,
            fractional,
            layer,
            output,
            shown_on: None,
            app: None,
            logical: (0, 0),
            requested,
            scale: SurfaceScale::Integer(scale),
            pacer: Pacer::default(),
            frame_pending: false,
            missed: false,
            last: Instant::now(),
            pointer: Point::default(),
            report: None,
        });
        Ok(())
    }

    fn close(&mut self, i: usize) {
        let mut win = self.wins.remove(i);
        log::info!(
            "surface closed on {:?}",
            win.report.as_ref().and_then(|r| r.output.as_deref())
        );
        if self.keyboard_focus.as_ref() == Some(win.layer.wl_surface()) {
            self.keyboard_focus = None;
        }
        self.report.surfaces.extend(win.report.take());
        self.done.extend(win.app.take());
    }

    fn refit(&mut self, i: usize, output: &wl_output::WlOutput) {
        let Some(desc) = self.output_desc(output) else {
            return;
        };
        let want = self.layer_opts.request_size(desc.logical);
        let zone = self.layer_opts.exclusive_zone(want);
        let w = &mut self.wins[i];
        if let Some(r) = &mut w.report {
            r.output = Some(desc.name);
        }
        if want != w.requested {
            w.requested = want;
            w.layer.set_size(want.0, want.1);
            w.layer.set_exclusive_zone(zone);
            w.layer.commit();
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
        w.layer
            .wl_surface()
            .set_buffer_scale(w.scale.buffer_scale());
        if let Some(v) = &w.viewport {
            let side = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
            v.set_destination(side(w.logical.0), side(w.logical.1));
        }
        gfx.config.width = width;
        gfx.config.height = height;
        gfx.surface.configure(&gfx.renderer.gpu.device, &gfx.config);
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

    fn start(&mut self, i: usize) -> Result<()> {
        let started = Instant::now();
        let wl = self.wins[i].layer.wl_surface().clone();
        let conn = self.conn.clone();
        let (gpu, surface) = open_surface(self.opts.software, self.gpu.as_ref(), |instance| {
            create_surface(instance, &conn, &wl)
        })?;
        self.gpu = Some(gpu.clone());
        let (mut config, mut rejected) = surface_config(&surface, &gpu, 1, 1)?;
        let caps = surface.get_capabilities(&gpu.adapter);
        config.present_mode =
            choose_present_mode(&caps.present_modes).context("no present mode")?;
        let alpha =
            plan_alpha(&caps.alpha_modes, &caps.formats, config.format).context("no alpha mode")?;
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
            .insert_source(source, move |_, _, state: &mut State<A>| {
                if let Some(i) = state.index(&woken) {
                    state.wins[i].pacer.dirty = true;
                }
            })
            .map_err(|e| anyhow!("watch the wake source: {e}"))?;
        app.set_wake(Arc::new(move || ping.ping()));
        let (keyboard, _) = keyboard_for(self.layer_opts.keyboard, self.shell_version);
        let exclusive_zone = self.layer_opts.exclusive_zone(self.wins[i].requested);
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

    fn input(&mut self, i: usize, event: Event) {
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
        if key != glass_bench_core::input::KeyName::Other {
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
        let wl = w.layer.wl_surface();
        wl.frame(qh, FrameCallbackData(wl.clone()));
        let (times, presented) = draw(app, &mut gfx.renderer, &gfx.surface, &gfx.config, dt)?;
        for request in app.keyboard_requests() {
            log::debug!("on screen keyboard is not offered to layer surfaces: {request:?}");
        }
        app.after(&mut gfx.renderer, times);
        if presented {
            w.frame_pending = true;
            w.missed = false;
            self.drawn += 1;
            if let Some(r) = &mut w.report {
                r.frames += 1;
                if r.frames == 1 {
                    log::info!("first frame presented after {:.1} ms", times.total_ms);
                }
            }
        } else if w.missed {
            log::warn!("no surface texture after a reconfigure, waiting for the next event");
        } else {
            w.missed = true;
            gfx.surface.configure(&gfx.renderer.gpu.device, &gfx.config);
            w.pacer.dirty = true;
        }
        Ok(())
    }

    fn finished(&self, started: Instant) -> bool {
        self.exit
            || self.opts.max_frames.is_some_and(|m| self.drawn >= m)
            || self
                .opts
                .max_seconds
                .is_some_and(|s| started.elapsed().as_secs_f32() >= s)
            || self
                .wins
                .iter()
                .any(|w| w.app.as_ref().is_some_and(|a| a.flow() == Flow::Exit))
    }

    fn redraw(&mut self, qh: &QueueHandle<Self>, deadline: Option<Instant>) -> Option<Duration> {
        let now = Instant::now();
        let mut wake = deadline;
        let mut again = false;
        for i in 0..self.wins.len() {
            let w = &mut self.wins[i];
            let Some(app) = &w.app else { continue };
            if w.frame_pending {
                continue;
            }
            match w.pacer.step(now, app.needs_redraw(), app.wait_ms()) {
                Next::Redraw => {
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

#[cfg(feature = "bundled-fonts")]
pub fn run<A: WindowApp + 'static>(
    layer: LayerOptions,
    opts: Options,
    make: impl FnMut(Option<&OutputDesc>) -> A + 'static,
) -> Result<Finished<A>> {
    run_with_fonts(layer, opts, FontSet::bundled(), make)
}

pub fn run_with_fonts<A: WindowApp + 'static>(
    layer: LayerOptions,
    opts: Options,
    fonts: FontSet,
    make: impl FnMut(Option<&OutputDesc>) -> A + 'static,
) -> Result<Finished<A>> {
    layer.check()?;
    let started = Instant::now();
    log::info!(
        "glass_bench {} layer shell runner: {layer:?}",
        env!("CARGO_PKG_VERSION")
    );
    if opts.size.is_some() {
        log::warn!("rejected Options::size: a layer surface takes LayerOptions::size");
    }
    let conn = Connection::connect_to_env().context("connect to the Wayland compositor")?;
    let (globals, mut queue) =
        registry_queue_init::<State<A>>(&conn).context("read the Wayland globals")?;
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
    let shell_version = found
        .iter()
        .find(|g| g.interface == LAYER_SHELL)
        .map(|g| g.version)
        .with_context(|| format!("the compositor has no {LAYER_SHELL}"))?;
    let mut event_loop: EventLoop<'static, State<A>> =
        EventLoop::try_new().context("create the event loop")?;
    let mut state = State {
        wins: Vec::new(),
        gpu: None,
        opts,
        fonts,
        layer_opts: layer,
        make: Box::new(make),
        done: Vec::new(),
        report: Report {
            globals: found,
            ..Report::default()
        },
        error: None,
        exit: false,
        outputs_changed: false,
        drawn: 0,
        compositor: CompositorState::bind(&globals, &qh).context("bind wl_compositor")?,
        shell: LayerShell::bind(&globals, &qh).context("bind the layer shell")?,
        shell_version,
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
    state.sync_outputs(&qh)?;
    state.outputs_changed = false;
    WaylandSource::new(conn, queue)
        .insert(event_loop.handle())
        .map_err(|e| anyhow!("watch the Wayland connection: {e}"))?;
    let deadline = state
        .opts
        .max_seconds
        .map(|s| started + Duration::from_secs_f32(s.max(0.0)));
    let mut timeout = None;
    while !state.finished(started) {
        event_loop
            .dispatch(timeout, &mut state)
            .context("run the event loop")?;
        if std::mem::take(&mut state.outputs_changed)
            && let Err(e) = state.sync_outputs(&qh)
        {
            state.fail(e);
        }
        if !state.finished(started) {
            timeout = state.redraw(&qh, deadline);
        }
    }
    while !state.wins.is_empty() {
        state.close(0);
    }
    state.conn.flush().context("flush the closed surfaces")?;
    log::info!(
        "layer shell runner ended: {} frames in {:?}",
        state.drawn,
        started.elapsed()
    );
    match state.error.take() {
        Some(e) => Err(e),
        None => Ok(Finished {
            apps: std::mem::take(&mut state.done),
            report: std::mem::take(&mut state.report),
        }),
    }
}

struct Blank;

impl WindowApp for Blank {
    fn frame(&mut self, _: &mut Renderer, _: f32, width: f32, height: f32) -> Painter {
        Painter::new(width, height)
    }
}

pub fn probe(layer: LayerOptions, mut opts: Options) -> Result<Report> {
    opts.max_seconds = Some(opts.max_seconds.unwrap_or(1.0));
    Ok(run_with_fonts(layer, opts, FontSet::new(""), |_| Blank)?.report)
}

impl<A: WindowApp + 'static> CompositorHandler for State<A> {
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
            self.refit(i, output);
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

impl<A: WindowApp + 'static> OutputHandler for State<A> {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.outputs_changed = true;
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, o: wl_output::WlOutput) {
        for i in 0..self.wins.len() {
            if self.wins[i].output.as_ref() == Some(&o) {
                self.refit(i, &o);
            }
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.outputs_changed = true;
    }
}

impl<A: WindowApp + 'static> LayerShellHandler for State<A> {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if let Some(i) = self.index(layer.wl_surface()) {
            self.close(i);
        }
        if self.wins.is_empty() && self.layer_opts.target != Target::Each {
            log::info!("the compositor closed the surface");
            self.exit = true;
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let Some(i) = self.index(layer.wl_surface()) else {
            return;
        };
        let w = &mut self.wins[i];
        let side = |given: u32, asked: u32| if given == 0 { asked } else { given };
        let logical = (
            side(configure.new_size.0, w.requested.0),
            side(configure.new_size.1, w.requested.1),
        );
        let same = logical == w.logical;
        w.logical = logical;
        if w.gfx.is_none() {
            if let Err(e) = self.start(i) {
                self.fail(e);
            }
        } else if !same {
            self.resize(i);
        }
    }
}

impl<A: WindowApp + 'static> SeatHandler for State<A> {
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
        if capability == Capability::Keyboard && !self.keyboards.iter().any(|k| k.0 == seat) {
            let keyboard = self.seats.get_keyboard_with_repeat(
                qh,
                &seat,
                None,
                self.loop_handle.clone(),
                Box::new(|state: &mut State<A>, _, event| state.key(&event, true, true)),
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
            let pointer = self.seats.get_pointer_with_theme::<State<A>, ()>(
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

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl<A: WindowApp + 'static> KeyboardHandler for State<A> {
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

impl<A: WindowApp + 'static> PointerHandler for State<A> {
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

impl<A: WindowApp + 'static> ShmHandler for State<A> {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl<A: WindowApp + 'static> ProvidesRegistryState for State<A> {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

impl<A: WindowApp + 'static> Dispatch2<WpViewporter, State<A>> for Unused {
    fn event(
        &self,
        _: &mut State<A>,
        _: &WpViewporter,
        _: wp_viewporter::Event,
        _: &Connection,
        _: &QueueHandle<State<A>>,
    ) {
    }
}

impl<A: WindowApp + 'static> Dispatch2<WpViewport, State<A>> for Unused {
    fn event(
        &self,
        _: &mut State<A>,
        _: &WpViewport,
        _: wp_viewport::Event,
        _: &Connection,
        _: &QueueHandle<State<A>>,
    ) {
    }
}

impl<A: WindowApp + 'static> Dispatch2<WpFractionalScaleManagerV1, State<A>> for Unused {
    fn event(
        &self,
        _: &mut State<A>,
        _: &WpFractionalScaleManagerV1,
        _: wp_fractional_scale_manager_v1::Event,
        _: &Connection,
        _: &QueueHandle<State<A>>,
    ) {
    }
}

impl<A: WindowApp + 'static> Dispatch2<WpFractionalScaleV1, State<A>> for FractionalOf {
    fn event(
        &self,
        state: &mut State<A>,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &Connection,
        _: &QueueHandle<State<A>>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let Some(i) = state.index(&self.0)
        {
            state.set_scale(i, SurfaceScale::Fractional(scale));
        }
    }
}

impl<A: WindowApp + 'static> Dispatch2<wl_keyboard::WlKeyboard, State<A>> for FocusWithoutKeymap {
    fn event(
        &self,
        state: &mut State<A>,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &Connection,
        _: &QueueHandle<State<A>>,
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

delegate_registry!(@<A: WindowApp + 'static> State<A>);
delegate_dispatch2!(@<A: WindowApp + 'static> State<A>);
