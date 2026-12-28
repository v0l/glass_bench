use std::marker::PhantomData;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use glass_bench_render::FontSet;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::session_lock::{
    SessionLock, SessionLockHandler, SessionLockState, SessionLockSurface,
    SessionLockSurfaceConfigure,
};
use smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity;

use crate::warm::Warm;
use crate::wayland_plan::{AlphaPlan, plan_opaque};
use crate::wayland_run::{Blank, Role, State, drive};
pub use crate::wayland_run::{Finished, Global, OutputDesc, Report, SurfaceReport};
pub use crate::window::{Flow, FrameTimes, Options, WindowApp};

const SESSION_LOCK: &str = "ext_session_lock_manager_v1";
const PROBE_SECONDS: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Unlocked,
    Compositor,
}

struct Screens<A> {
    app: PhantomData<fn() -> A>,
    manager: SessionLockState,
    lock: Option<SessionLock>,
    hold: Option<Duration>,
    ended: bool,
}

impl<A> Screens<A> {
    fn locked(&self) -> bool {
        self.lock.as_ref().is_some_and(SessionLock::is_locked)
    }
}

impl<A> Drop for Screens<A> {
    fn drop(&mut self) {
        if let Some(lock) = self.lock.take().filter(SessionLock::is_locked) {
            std::mem::forget(lock);
        }
    }
}

fn refuse_bounds(opts: &Options) -> Result<()> {
    if opts.max_seconds.is_some() {
        bail!("Options::max_seconds is refused: only the app may end a session lock");
    }
    if opts.max_frames.is_some() {
        bail!("Options::max_frames is refused: only the app may end a session lock");
    }
    Ok(())
}

fn may_unlock(locked: bool, asked: bool, held: bool) -> bool {
    locked && (asked || held)
}

impl<A: WindowApp + 'static> Role for Screens<A> {
    type App = A;
    type Shell = SessionLockSurface;
    const NAME: &'static str = "session lock";
    const CLIPBOARD: bool = false;

    fn wl_surface(shell: &SessionLockSurface) -> &wl_surface::WlSurface {
        shell.wl_surface()
    }

    fn create(
        state: &mut State<Self>,
        qh: &QueueHandle<State<Self>>,
        surface: wl_surface::WlSurface,
        output: Option<&wl_output::WlOutput>,
        _: Option<&OutputDesc>,
    ) -> Result<(SessionLockSurface, (u32, u32))> {
        let output = output.context("a lock surface needs an output")?;
        let lock = state.role.lock.as_ref().context("no session lock")?;
        Ok((lock.create_lock_surface(surface, output, qh), (0, 0)))
    }

    fn begin(state: &mut State<Self>, qh: &QueueHandle<State<Self>>) -> Result<()> {
        let lock = state
            .role
            .manager
            .lock(qh)
            .context("ask for the session lock")?;
        state.role.lock = Some(lock);
        log::info!("session lock requested");
        Ok(())
    }

    fn sync_outputs(
        state: &mut State<Self>,
        qh: &QueueHandle<State<Self>>,
        outputs: Vec<wl_output::WlOutput>,
    ) -> Result<()> {
        state.drop_lost(&outputs);
        state.cover(qh, outputs)
    }

    fn plan_alpha(
        modes: &[wgpu::CompositeAlphaMode],
        _: &[wgpu::TextureFormat],
        preferred: wgpu::TextureFormat,
    ) -> Option<AlphaPlan> {
        plan_opaque(modes, preferred)
    }

    fn placement(&self, _: (u32, u32)) -> (KeyboardInteractivity, i32) {
        (KeyboardInteractivity::Exclusive, -1)
    }

    fn done(state: &State<Self>, started: Instant) -> bool {
        let held = state.role.hold.is_some_and(|h| started.elapsed() >= h);
        state.exit || may_unlock(state.role.locked(), state.exit_asked(), held)
    }

    fn deadline(state: &State<Self>, started: Instant) -> Option<Instant> {
        state
            .role
            .hold
            .filter(|_| state.role.locked())
            .map(|h| started + h)
    }

    fn finish(state: &mut State<Self>) -> Result<()> {
        if state.role.ended {
            return Ok(());
        }
        if state.error.is_some() {
            if state.role.locked() {
                log::error!("not unlocking after a failure: the session stays locked");
            }
            return Ok(());
        }
        let lock = state.role.lock.take().context("no session lock")?;
        lock.unlock();
        state
            .conn
            .roundtrip()
            .context("confirm the unlock with the compositor")?;
        log::info!("session unlocked");
        Ok(())
    }
}

#[cfg(feature = "bundled-fonts")]
pub fn run<A: WindowApp + 'static>(
    opts: Options,
    make: impl FnMut(Option<&OutputDesc>) -> A + 'static,
) -> Result<(Finished<A>, Ending)> {
    run_with_fonts(opts, FontSet::bundled(), make)
}

pub fn run_with_fonts<A: WindowApp + 'static>(
    opts: Options,
    fonts: FontSet,
    make: impl FnMut(Option<&OutputDesc>) -> A + 'static,
) -> Result<(Finished<A>, Ending)> {
    refuse_bounds(&opts)?;
    lock_session(opts, fonts, None, make)
}

pub fn probe(mut opts: Options) -> Result<(Report, Ending)> {
    let seconds = opts.max_seconds.take().unwrap_or(PROBE_SECONDS);
    let hold = Duration::try_from_secs_f32(seconds)
        .map_err(|e| anyhow!("cannot hold the lock for {seconds} seconds: {e}"))?;
    refuse_bounds(&opts)?;
    let (done, ending) = lock_session(opts, FontSet::new(""), Some(hold), |_| Blank)?;
    Ok((done.report, ending))
}

fn lock_session<A: WindowApp + 'static>(
    opts: Options,
    fonts: FontSet,
    hold: Option<Duration>,
    make: impl FnMut(Option<&OutputDesc>) -> A + 'static,
) -> Result<(Finished<A>, Ending)> {
    log::info!(
        "glass_bench {} session lock runner: software {}, hold {hold:?}",
        env!("CARGO_PKG_VERSION"),
        opts.software
    );
    let warm = Warm::default();
    let (finished, screens) = drive(opts, fonts, warm, Box::new(make), |globals, qh, found| {
        if !found.iter().any(|g| g.interface == SESSION_LOCK) {
            bail!("the compositor has no {SESSION_LOCK}");
        }
        Ok(Screens {
            app: PhantomData,
            manager: SessionLockState::new(globals, qh),
            lock: None,
            hold,
            ended: false,
        })
    })?;
    let ending = if screens.ended {
        Ending::Compositor
    } else {
        Ending::Unlocked
    };
    Ok((finished, ending))
}

impl<A: WindowApp + 'static> SessionLockHandler for State<Screens<A>> {
    fn locked(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        log::info!("session locked");
    }

    fn finished(&mut self, _: &Connection, _: &QueueHandle<Self>, lock: SessionLock) {
        if lock.is_locked() {
            log::warn!("the compositor ended the session lock, leaving it without unlocking");
            self.role.ended = true;
            self.exit = true;
        } else {
            self.fail(anyhow!(
                "the compositor refused the session lock, another lock may hold it"
            ));
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: SessionLockSurface,
        configure: SessionLockSurfaceConfigure,
        _: u32,
    ) {
        if let Some(i) = self.index(surface.wl_surface()) {
            State::configure(self, i, configure.new_size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_locked_session_the_app_is_done_with_is_unlocked() {
        for locked in [false, true] {
            for asked in [false, true] {
                for held in [false, true] {
                    assert_eq!(
                        may_unlock(locked, asked, held),
                        locked && (asked || held),
                        "locked {locked} asked {asked} held {held}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_bound_that_would_end_the_lock_is_refused() {
        assert!(refuse_bounds(&Options::default()).is_ok());
        let bounded = [
            Options {
                max_seconds: Some(1.0),
                ..Options::default()
            },
            Options {
                max_frames: Some(1),
                ..Options::default()
            },
        ];
        for opts in bounded {
            let why = refuse_bounds(&opts).expect_err("refused").to_string();
            assert!(why.contains("only the app may end"), "{why}");
        }
    }
}
