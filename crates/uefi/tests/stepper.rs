use std::cell::Cell;
use std::string::String;
use std::vec::Vec;

use glass_bench_core::input::{Event, KeyName, Mods};
use glass_bench_paint::Painter;
use glass_bench_soft::{PixelFormat, Soft};
use glass_bench_uefi::run::{Io, RunConfig, Screen, Step, Stepper};
use glass_bench_uefi::seam::{FrameSink, KeySource, LogSink, PointerSource, Ticks};

struct Clock {
    now: Cell<u64>,
    step: u64,
}

impl Clock {
    fn new(step: u64) -> Clock {
        Clock {
            now: Cell::new(0),
            step,
        }
    }
}

impl Ticks for Clock {
    fn now(&self) -> u64 {
        let n = self.now.get();
        self.now.set(n + self.step);
        n
    }

    fn per_ms(&self) -> u64 {
        1000
    }
}

#[derive(Default)]
struct Sink {
    writes: usize,
}

impl FrameSink for Sink {
    fn write(&mut self, _pixels: &[u32], _x: usize, _y: usize, _w: usize, _h: usize) {
        self.writes += 1;
    }
}

#[derive(Default)]
struct Keys {
    queued: Vec<Event>,
}

impl KeySource for Keys {
    fn poll(&mut self, _in_field: bool, out: &mut Vec<Event>) {
        out.append(&mut self.queued);
    }
}

struct NoPointer;

impl PointerSource for NoPointer {
    fn poll(&mut self, _w: f32, _h: f32, _out: &mut Vec<Event>) -> Option<(f32, f32)> {
        None
    }
}

#[derive(Default)]
struct Log {
    lines: Vec<String>,
}

impl LogSink for Log {
    fn line(&mut self, s: &str) {
        self.lines.push(s.into());
    }
}

#[derive(Default)]
struct Counting {
    frames: u32,
    finish: bool,
}

impl Screen for Counting {
    fn frame(&mut self, _events: &[Event], _dt: f32, _soft: &mut Soft) -> Painter {
        self.frames += 1;
        Painter::new(64.0, 48.0)
    }

    fn in_field(&self) -> bool {
        false
    }

    fn set_cursor(&mut self, _cursor: Option<(f32, f32)>) {}

    fn finished(&self) -> bool {
        self.finish
    }

    fn request_finish(&mut self) {
        self.finish = true;
    }

    fn notes(&mut self, _log: &mut dyn LogSink) {}

    fn heartbeat(&self) -> String {
        String::new()
    }
}

struct Still {
    frames: u32,
    wake: Option<f32>,
    changed: bool,
}

impl Screen for Still {
    fn frame(&mut self, _events: &[Event], _dt: f32, _soft: &mut Soft) -> Painter {
        self.frames += 1;
        Painter::new(64.0, 48.0)
    }

    fn in_field(&self) -> bool {
        false
    }

    fn set_cursor(&mut self, _cursor: Option<(f32, f32)>) {}

    fn finished(&self) -> bool {
        false
    }

    fn request_finish(&mut self) {}

    fn notes(&mut self, _log: &mut dyn LogSink) {}

    fn heartbeat(&self) -> String {
        String::new()
    }

    fn next_wake(&self) -> Option<f32> {
        self.wake
    }

    fn take_repaint(&mut self) -> bool {
        core::mem::replace(&mut self.changed, false)
    }
}

fn config() -> RunConfig {
    RunConfig {
        w: 64,
        h: 48,
        format: PixelFormat::Bgr,
        quit_after_secs: None,
    }
}

#[test]
fn each_step_draws_exactly_one_frame_and_returns_to_the_caller() {
    let clock = Clock::new(1000);
    let mut sink = Sink::default();
    let mut keys = Keys::default();
    let mut pointer = NoPointer;
    let mut log = Log::default();
    let mut screen = Counting::default();
    let mut stepper = Stepper::new(config(), &clock);
    let mut io = Io {
        sink: &mut sink,
        keys: &mut keys,
        pointer: &mut pointer,
        ticks: &clock,
        log: &mut log,
    };
    for n in 1..=3 {
        assert_eq!(stepper.step(&mut screen, &mut io), Step::Continue);
        assert_eq!(screen.frames, n);
    }
}

#[test]
fn escape_ends_the_stepper_on_that_step() {
    let clock = Clock::new(1000);
    let mut sink = Sink::default();
    let mut keys = Keys::default();
    keys.queued.push(Event::Key {
        key: KeyName::Escape,
        down: true,
        repeat: false,
        mods: Mods::default(),
    });
    let mut pointer = NoPointer;
    let mut log = Log::default();
    let mut screen = Counting::default();
    let mut stepper = Stepper::new(config(), &clock);
    let mut io = Io {
        sink: &mut sink,
        keys: &mut keys,
        pointer: &mut pointer,
        ticks: &clock,
        log: &mut log,
    };
    assert_eq!(stepper.step(&mut screen, &mut io), Step::Finished);
    assert!(log.lines.iter().any(|l| l.contains("screen finished")));
}

#[test]
fn the_quit_after_limit_ends_the_stepper() {
    let clock = Clock::new(1000);
    let mut sink = Sink::default();
    let mut keys = Keys::default();
    let mut pointer = NoPointer;
    let mut log = Log::default();
    let mut screen = Counting::default();
    let mut cfg = config();
    cfg.quit_after_secs = Some(1);
    let mut stepper = Stepper::new(cfg, &clock);
    let mut io = Io {
        sink: &mut sink,
        keys: &mut keys,
        pointer: &mut pointer,
        ticks: &clock,
        log: &mut log,
    };
    let mut steps = 0;
    while stepper.step(&mut screen, &mut io) == Step::Continue {
        steps += 1;
        assert!(steps < 10_000, "never finished");
    }
    assert!(log.lines.iter().any(|l| l.contains("quit_after reached")));
}

#[test]
fn the_overlay_repaints_a_still_screen_once_a_second_and_no_more() {
    let clock = Clock::new(100);
    let mut sink = Sink::default();
    let mut keys = Keys::default();
    let mut pointer = NoPointer;
    let mut log = Log::default();
    let mut screen = Still {
        frames: 0,
        wake: None,
        changed: false,
    };
    let mut stepper = Stepper::new(config(), &clock);
    let mut io = Io {
        sink: &mut sink,
        keys: &mut keys,
        pointer: &mut pointer,
        ticks: &clock,
        log: &mut log,
    };
    let start = clock.now.get();
    let mut steps = 0;
    while clock.now.get() - start < 3_500_000 {
        stepper.step(&mut screen, &mut io);
        steps += 1;
        assert!(steps < 1_000_000);
    }
    let seconds = (clock.now.get() - start) / 1_000_000;
    assert_eq!(seconds, 3);
    assert!(
        (3..=5).contains(&screen.frames),
        "{} frames in {seconds} s",
        screen.frames
    );
    io.keys.queued.push(Event::Key {
        key: KeyName::DebugOverlay,
        down: true,
        repeat: false,
        mods: Mods::default(),
    });
    stepper.step(&mut screen, &mut io);
    assert!(!stepper.overlay);
    let frames = screen.frames;
    let from = clock.now.get();
    while clock.now.get() - from < 3_000_000 {
        stepper.step(&mut screen, &mut io);
    }
    assert_eq!(screen.frames, frames + 1);
}

#[test]
fn a_screen_that_reports_a_change_is_drawn_once_without_input() {
    let clock = Clock::new(1000);
    let mut sink = Sink::default();
    let mut keys = Keys::default();
    let mut pointer = NoPointer;
    let mut log = Log::default();
    let mut screen = Still {
        frames: 0,
        wake: None,
        changed: false,
    };
    let mut stepper = Stepper::new(config(), &clock);
    stepper.overlay = false;
    let mut io = Io {
        sink: &mut sink,
        keys: &mut keys,
        pointer: &mut pointer,
        ticks: &clock,
        log: &mut log,
    };
    for _ in 0..10 {
        stepper.step(&mut screen, &mut io);
    }
    assert_eq!(screen.frames, 1);
    screen.changed = true;
    for _ in 0..10 {
        stepper.step(&mut screen, &mut io);
    }
    assert_eq!(screen.frames, 2);
}

#[test]
fn a_still_screen_draws_once_then_only_for_input_or_its_own_wake() {
    let clock = Clock::new(1000);
    let mut sink = Sink::default();
    let mut keys = Keys::default();
    let mut pointer = NoPointer;
    let mut log = Log::default();
    let mut screen = Still {
        frames: 0,
        wake: None,
        changed: false,
    };
    let mut stepper = Stepper::new(config(), &clock);
    stepper.overlay = false;
    let mut io = Io {
        sink: &mut sink,
        keys: &mut keys,
        pointer: &mut pointer,
        ticks: &clock,
        log: &mut log,
    };
    for _ in 0..20 {
        stepper.step(&mut screen, &mut io);
    }
    assert_eq!(screen.frames, 1);
    io.keys.queued.push(Event::Text("a".into()));
    stepper.step(&mut screen, &mut io);
    assert_eq!(screen.frames, 2);
    for _ in 0..5 {
        stepper.step(&mut screen, &mut io);
    }
    assert_eq!(screen.frames, 2);
    screen.wake = Some(0.003);
    io.keys.queued.push(Event::Text("b".into()));
    stepper.step(&mut screen, &mut io);
    let after_input = screen.frames;
    for _ in 0..20 {
        stepper.step(&mut screen, &mut io);
    }
    assert!(screen.frames > after_input + 2, "{}", screen.frames);
    assert_eq!(stepper.rendered, screen.frames as u64);
}
