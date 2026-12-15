use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use glass_bench_core::input::{Event, KeyName};
use glass_bench_paint::{Painter, Quality};
use glass_bench_soft::{PixelFormat, Soft};

use crate::seam::{FrameSink, KeySource, LogSink, PointerSource, Ticks};

pub trait Screen {
    fn frame(&mut self, events: &[Event], dt: f32, soft: &mut Soft) -> Painter;
    fn in_field(&self) -> bool;
    fn set_cursor(&mut self, cursor: Option<(f32, f32)>);
    fn finished(&self) -> bool;
    fn request_finish(&mut self);
    fn notes(&mut self, log: &mut dyn LogSink);
    fn heartbeat(&self) -> String;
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
    let Io {
        sink,
        keys,
        pointer,
        ticks,
        log,
    } = io;
    let mut soft = Soft::new(cfg.w, cfg.h, Quality::Low, crate::fonts());
    let mut scratch: Vec<u32> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    let start = ticks.now();
    let mut last = start;
    let mut beat = start;
    let mut frames_since = 0u32;
    let (mut draw_acc, mut pack_acc, mut copy_acc) = (0.0f32, 0.0f32, 0.0f32);
    loop {
        let frame_start = ticks.now();
        let dt = (ticks.ms_since(last) / 1000.0).min(0.1);
        last = frame_start;
        events.clear();
        keys.poll(screen.in_field(), &mut events);
        let cursor = pointer.poll(cfg.w as f32, cfg.h as f32, &mut events);
        if events.iter().any(|e| {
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
        let t = ticks.now();
        let painter = screen.frame(&events, dt, &mut soft);
        soft.render(&painter);
        draw_acc += ticks.ms_since(t);
        screen.notes(log);
        let t = ticks.now();
        let dirty = soft.pack_dirty(cfg.format, &mut scratch);
        pack_acc += ticks.ms_since(t);
        if let Some(r) = dirty {
            let t = ticks.now();
            sink.write(
                &scratch,
                r.x as usize,
                r.y as usize,
                r.w as usize,
                r.h as usize,
            );
            copy_acc += ticks.ms_since(t);
        }
        frames_since += 1;
        if ticks.ms_since(beat) >= 1000.0 {
            let n = frames_since.max(1) as f32;
            log.line(&format!(
                "heartbeat: fps {:.1} draw {:.2} ms pack {:.2} ms copy {:.2} ms {}",
                frames_since as f32 * 1000.0 / ticks.ms_since(beat),
                draw_acc / n,
                pack_acc / n,
                copy_acc / n,
                screen.heartbeat(),
            ));
            beat = ticks.now();
            frames_since = 0;
            draw_acc = 0.0;
            pack_acc = 0.0;
            copy_acc = 0.0;
        }
        if screen.finished() {
            log.line("screen finished, returning to firmware");
            break;
        }
        if let Some(s) = cfg.quit_after_secs
            && ticks.ms_since(start) >= s as f32 * 1000.0
        {
            log.line("quit_after reached, returning to firmware");
            break;
        }
        let spent = ticks.ms_since(frame_start);
        if spent < 16.0 {
            idle(16.0 - spent);
        }
    }
}
