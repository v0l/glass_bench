use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use glass_bench_core::Rect;
use glass_bench_core::frame_clock::{FrameClock, FrameTimes};
use glass_bench_core::input::{Event, KeyName};
use glass_bench_core::repaint::Repaint;
use glass_bench_paint::{Painter, Quality};
use glass_bench_soft::{PixelFormat, Soft};
use glass_bench_ui::{Skin, Theme, fps_overlay};

use crate::seam::{FrameSink, KeySource, LogSink, PointerSource, Ticks};

pub trait Screen {
    fn frame(&mut self, events: &[Event], dt: f32, soft: &mut Soft) -> Painter;
    fn in_field(&self) -> bool;
    fn set_cursor(&mut self, cursor: Option<(f32, f32)>);
    fn finished(&self) -> bool;
    fn request_finish(&mut self);
    fn notes(&mut self, log: &mut dyn LogSink);
    fn heartbeat(&self) -> String;
    fn next_wake(&self) -> Option<f32> {
        Some(0.0)
    }
    fn take_repaint(&mut self) -> bool {
        false
    }
}

pub struct RunConfig {
    pub w: usize,
    pub h: usize,
    pub format: PixelFormat,
    pub quit_after_secs: Option<u64>,
}

pub struct Io<'a, S: FrameSink, K: KeySource, P: PointerSource, T: Ticks, L: LogSink> {
    pub sink: &'a mut S,
    pub keys: &'a mut K,
    pub pointer: &'a mut P,
    pub ticks: &'a T,
    pub log: &'a mut L,
}

pub fn bench_copy<S: FrameSink, T: Ticks, L: LogSink>(
    sink: &mut S,
    ticks: &T,
    log: &mut L,
    w: usize,
    h: usize,
) {
    let full = alloc::vec![0x0020_3040u32; w * h];
    let t0 = ticks.now();
    sink.write(&full, 0, 0, w, h);
    let full_ms = ticks.ms_since(t0);
    let (rw, rh) = (200.min(w), 100.min(h));
    let rect = alloc::vec![0x0050_6070u32; rw * rh];
    let t1 = ticks.now();
    sink.write(&rect, 0, 0, rw, rh);
    let rect_ms = ticks.ms_since(t1);
    log.line(&format!(
        "bench copy: full frame {w}x{h} {full_ms:.2} ms, dirty {rw}x{rh} {rect_ms:.3} ms"
    ));
}

pub struct Stepper {
    cfg: RunConfig,
    soft: Soft,
    scratch: Vec<u32>,
    events: Vec<Event>,
    start: u64,
    last: u64,
    beat: u64,
    frames_since: u32,
    draw_acc: f32,
    pack_acc: f32,
    copy_acc: f32,
    repaint: Repaint,
    pending_dt: f32,
    cursor: Option<(f32, f32)>,
    pub rendered: u64,
    pub overlay: bool,
    clock: FrameClock,
    shown: Option<FrameTimes>,
    overlay_age: f32,
    last_render: Option<u64>,
    skin: Skin,
}

const OVERLAY_PERIOD: f32 = 1.0;
const OVERLAY_SLACK: f32 = 0.001;
const IDLE_GAP_SECS: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Continue,
    Finished,
}

impl Stepper {
    pub fn new<T: Ticks>(cfg: RunConfig, ticks: &T) -> Stepper {
        let soft = Soft::new(cfg.w, cfg.h, Quality::Low, crate::fonts());
        let now = ticks.now();
        Stepper {
            cfg,
            soft,
            scratch: Vec::new(),
            events: Vec::new(),
            start: now,
            last: now,
            beat: now,
            frames_since: 0,
            draw_acc: 0.0,
            pack_acc: 0.0,
            copy_acc: 0.0,
            repaint: Repaint::new(),
            pending_dt: 0.0,
            cursor: None,
            rendered: 0,
            overlay: true,
            clock: FrameClock::new(),
            shown: None,
            overlay_age: OVERLAY_PERIOD,
            last_render: None,
            skin: Skin::new(Theme::cinema()),
        }
    }

    pub fn step<Sc, S, K, P, T, L>(
        &mut self,
        screen: &mut Sc,
        io: &mut Io<'_, S, K, P, T, L>,
    ) -> Step
    where
        Sc: Screen,
        S: FrameSink,
        K: KeySource,
        P: PointerSource,
        T: Ticks,
        L: LogSink,
    {
        let ticks = io.ticks;
        let frame_start = ticks.now();
        let dt = ticks.ms_since(self.last) / 1000.0;
        self.last = frame_start;
        self.pending_dt += dt;
        self.overlay_age += dt;
        self.repaint.elapse(dt);
        self.events.clear();
        io.keys.poll(screen.in_field(), &mut self.events);
        let cursor = io
            .pointer
            .poll(self.cfg.w as f32, self.cfg.h as f32, &mut self.events);
        if !self.events.is_empty() || cursor != self.cursor || screen.take_repaint() {
            self.repaint.request();
        }
        self.cursor = cursor;
        if self.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    key: KeyName::DebugOverlay,
                    down: true,
                    ..
                }
            )
        }) {
            self.overlay = !self.overlay;
        }
        if self.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    key: KeyName::Escape,
                    down: true,
                    ..
                }
            )
        }) {
            screen.request_finish();
        }
        screen.set_cursor(cursor);
        if self.repaint.take() {
            self.render_frame(screen, io);
        }
        if ticks.ms_since(self.beat) >= 1000.0 {
            let n = self.frames_since.max(1) as f32;
            io.log.line(&format!(
                "heartbeat: fps {:.1} draw {:.2} ms pack {:.2} ms copy {:.2} ms {}",
                self.frames_since as f32 * 1000.0 / ticks.ms_since(self.beat),
                self.draw_acc / n,
                self.pack_acc / n,
                self.copy_acc / n,
                screen.heartbeat(),
            ));
            self.beat = ticks.now();
            self.frames_since = 0;
            self.draw_acc = 0.0;
            self.pack_acc = 0.0;
            self.copy_acc = 0.0;
        }
        if screen.finished() {
            io.log.line("screen finished, returning to firmware");
            return Step::Finished;
        }
        if let Some(s) = self.cfg.quit_after_secs
            && ticks.ms_since(self.start) >= s as f32 * 1000.0
        {
            io.log.line("quit_after reached, returning to firmware");
            return Step::Finished;
        }
        Step::Continue
    }

    fn render_frame<Sc, S, K, P, T, L>(&mut self, screen: &mut Sc, io: &mut Io<'_, S, K, P, T, L>)
    where
        Sc: Screen,
        S: FrameSink,
        K: KeySource,
        P: PointerSource,
        T: Ticks,
        L: LogSink,
    {
        let ticks = io.ticks;
        let dt = self.pending_dt.min(0.1);
        self.pending_dt = 0.0;
        let t = ticks.now();
        if let Some(prev) = self.last_render.replace(t) {
            let gap = t.saturating_sub(prev) as f32 / ticks.per_ms().max(1) as f32 / 1000.0;
            if gap <= IDLE_GAP_SECS {
                self.clock.frame(gap);
            }
        }
        let mut painter = screen.frame(&self.events, dt, &mut self.soft);
        if self.overlay {
            if self.overlay_age + OVERLAY_SLACK >= OVERLAY_PERIOD {
                self.shown = self.clock.stats();
                self.overlay_age = 0.0;
            }
            let screen_rect = Rect::new(0.0, 0.0, self.cfg.w as f32, self.cfg.h as f32);
            fps_overlay(&mut painter, &self.skin, screen_rect, self.shown);
            self.repaint
                .request_after((OVERLAY_PERIOD - self.overlay_age).max(OVERLAY_SLACK));
        }
        self.soft.render(&painter);
        self.draw_acc += ticks.ms_since(t);
        screen.notes(io.log);
        let t = ticks.now();
        let dirty = self.soft.pack_dirty(self.cfg.format, &mut self.scratch);
        self.pack_acc += ticks.ms_since(t);
        if let Some(r) = dirty {
            let t = ticks.now();
            io.sink.write(
                &self.scratch,
                r.x as usize,
                r.y as usize,
                r.w as usize,
                r.h as usize,
            );
            self.copy_acc += ticks.ms_since(t);
        }
        self.frames_since += 1;
        self.rendered += 1;
        match screen.next_wake() {
            Some(s) if s <= 0.0 => self.repaint.request(),
            Some(s) => self.repaint.request_after(s),
            None => {}
        }
    }
}

pub fn run<Sc, S, K, P, T, L>(
    screen: &mut Sc,
    io: Io<'_, S, K, P, T, L>,
    cfg: RunConfig,
    mut idle: impl FnMut(f32),
) where
    Sc: Screen,
    S: FrameSink,
    K: KeySource,
    P: PointerSource,
    T: Ticks,
    L: LogSink,
{
    let mut io = io;
    let mut stepper = Stepper::new(cfg, io.ticks);
    loop {
        let frame_start = io.ticks.now();
        if stepper.step(screen, &mut io) == Step::Finished {
            break;
        }
        let spent = io.ticks.ms_since(frame_start);
        if spent < 16.0 {
            idle(16.0 - spent);
        }
    }
}
