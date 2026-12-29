use std::marker::PhantomData;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use glass_bench_render::FontSet;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};

pub use crate::layer_plan::{
    Anchor, KeyboardInteractivity, Layer, LayerOptions, Margins, SurfaceScale, Target, Zone,
};
use crate::layer_plan::{keyboard_for, plan_alpha};
pub use crate::warm::Warm;
use crate::wayland_plan::AlphaPlan;
use crate::wayland_run::{Blank, Role, State, drive};
pub use crate::wayland_run::{Finished, Global, OutputDesc, Report, SurfaceReport};
pub use crate::window::{Flow, FrameTimes, Options, WindowApp};

const LAYER_SHELL: &str = "zwlr_layer_shell_v1";

struct Panels<A> {
    opts: LayerOptions,
    shell: LayerShell,
    shell_version: u32,
    app: PhantomData<fn() -> A>,
}

impl<A: WindowApp + 'static> Role for Panels<A> {
    type App = A;
    type Shell = LayerSurface;
    const NAME: &'static str = "layer shell";

    fn wl_surface(shell: &LayerSurface) -> &wl_surface::WlSurface {
        shell.wl_surface()
    }

    fn create(
        state: &mut State<Self>,
        qh: &QueueHandle<State<Self>>,
        surface: wl_surface::WlSurface,
        output: Option<&wl_output::WlOutput>,
        known: Option<&OutputDesc>,
    ) -> Result<(LayerSurface, (u32, u32))> {
        let o = &state.role.opts;
        let requested = o.request_size(known.and_then(|d| d.logical));
        let layer = state.role.shell.create_layer_surface(
            qh,
            surface,
            o.layer,
            Some(state.opts.title.clone()),
            output,
        );
        let (keyboard, why) = keyboard_for(o.keyboard, state.role.shell_version);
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
        Ok((layer, requested))
    }

    fn sync_outputs(
        state: &mut State<Self>,
        qh: &QueueHandle<State<Self>>,
        outputs: Vec<wl_output::WlOutput>,
    ) -> Result<()> {
        let lost = state.drop_lost(&outputs);
        if lost && state.wins.is_empty() && state.role.opts.target != Target::Each {
            log::info!("the output of the surface is gone");
            state.exit = true;
            return Ok(());
        }
        match state.role.opts.target.clone() {
            Target::Compositor => {
                if state.wins.is_empty() {
                    state.open(qh, None)?;
                }
            }
            Target::Named(name) => {
                if state.wins.is_empty() {
                    let found = outputs
                        .iter()
                        .find(|o| state.output_desc(o).is_some_and(|d| d.name == name));
                    let Some(found) = found else {
                        let names: Vec<_> = state.report.outputs.iter().map(|o| &o.name).collect();
                        bail!("no output named {name:?}, the compositor has {names:?}");
                    };
                    state.open(qh, Some(found.clone()))?;
                }
            }
            Target::Each => state.cover(qh, outputs)?,
        }
        Ok(())
    }

    fn refit(state: &mut State<Self>, i: usize, output: &wl_output::WlOutput) {
        let Some(desc) = state.output_desc(output) else {
            return;
        };
        let w = &mut state.wins[i];
        if let Some(r) = &mut w.report {
            r.output = Some(desc.name);
        }
        let want = match w.wanted {
            Some(wanted) => state.role.opts.resized(wanted, desc.logical),
            None => state.role.opts.request_size(desc.logical),
        };
        request(state, i, want);
    }

    fn resize_to(state: &mut State<Self>, i: usize, wanted: (u32, u32)) -> bool {
        let w = &state.wins[i];
        let output = w
            .output
            .as_ref()
            .or(w.shown_on.as_ref())
            .and_then(|o| state.output_desc(o))
            .or_else(|| match state.report.outputs.as_slice() {
                [only] => Some(only.clone()),
                _ => None,
            });
        let want = state
            .role
            .opts
            .resized(wanted, output.and_then(|d| d.logical));
        state.wins[i].wanted = Some(wanted);
        request(state, i, want)
    }

    fn plan_alpha(
        modes: &[wgpu::CompositeAlphaMode],
        formats: &[wgpu::TextureFormat],
        preferred: wgpu::TextureFormat,
    ) -> Option<AlphaPlan> {
        plan_alpha(modes, formats, preferred)
    }

    fn input_rect(&self, logical: (u32, u32)) -> Option<(i32, i32, i32, i32)> {
        self.opts.input_rect(logical)
    }

    fn placement(&self, requested: (u32, u32)) -> (KeyboardInteractivity, i32) {
        let (keyboard, _) = keyboard_for(self.opts.keyboard, self.shell_version);
        (keyboard, self.opts.exclusive_zone(requested))
    }

    fn done(state: &State<Self>, started: Instant) -> bool {
        state.exit
            || state.opts.max_frames.is_some_and(|m| state.drawn >= m)
            || state
                .opts
                .max_seconds
                .is_some_and(|s| started.elapsed().as_secs_f32() >= s)
            || state.exit_asked()
    }

    fn deadline(state: &State<Self>, started: Instant) -> Option<Instant> {
        state
            .opts
            .max_seconds
            .map(|s| started + Duration::from_secs_f32(s.max(0.0)))
    }
}

fn request<A: WindowApp + 'static>(
    state: &mut State<Panels<A>>,
    i: usize,
    want: (u32, u32),
) -> bool {
    let zone = state.role.opts.exclusive_zone(want);
    let w = &mut state.wins[i];
    if want == w.requested {
        return false;
    }
    log::info!("surface asks for {}x{}", want.0, want.1);
    w.requested = want;
    w.shell.set_size(want.0, want.1);
    w.shell.set_exclusive_zone(zone);
    w.shell.commit();
    if let Some(r) = &mut w.report {
        r.exclusive_zone = zone;
    }
    true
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
    run_warm(layer, opts, fonts, &Warm::default(), make)
}

pub fn run_warm<A: WindowApp + 'static>(
    layer: LayerOptions,
    opts: Options,
    fonts: FontSet,
    warm: &Warm,
    make: impl FnMut(Option<&OutputDesc>) -> A + 'static,
) -> Result<Finished<A>> {
    layer.check()?;
    log::info!(
        "glass_bench {} layer shell runner: {layer:?}",
        env!("CARGO_PKG_VERSION")
    );
    let warm = warm.clone();
    let (finished, _) = drive(opts, fonts, warm, Box::new(make), |globals, qh, found| {
        let shell_version = found
            .iter()
            .find(|g| g.interface == LAYER_SHELL)
            .map(|g| g.version)
            .with_context(|| format!("the compositor has no {LAYER_SHELL}"))?;
        Ok(Panels {
            opts: layer,
            shell: LayerShell::bind(globals, qh).context("bind the layer shell")?,
            shell_version,
            app: PhantomData,
        })
    })?;
    Ok(finished)
}

pub fn probe(layer: LayerOptions, opts: Options) -> Result<Report> {
    probe_warm(layer, opts, &Warm::default())
}

pub fn probe_warm(layer: LayerOptions, mut opts: Options, warm: &Warm) -> Result<Report> {
    opts.max_seconds = Some(opts.max_seconds.unwrap_or(1.0));
    Ok(run_warm(layer, opts, FontSet::new(""), warm, |_| Blank)?.report)
}

impl<A: WindowApp + 'static> LayerShellHandler for State<Panels<A>> {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if let Some(i) = self.index(layer.wl_surface()) {
            self.close(i);
        }
        if self.wins.is_empty() && self.role.opts.target != Target::Each {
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
        if let Some(i) = self.index(layer.wl_surface()) {
            State::configure(self, i, configure.new_size);
        }
    }
}
