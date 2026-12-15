use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::arch::x86_64::_rdtsc;
use core::time::Duration;

use glass_bench_core::input::{Button, Event, KeyName, Mods, Point};
use glass_bench_soft::PixelFormat;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, ScopedProtocol};
use uefi::proto::console::gop::{
    BltOp, BltPixel, BltRegion, GraphicsOutput, Mode, PixelFormat as GopFormat,
};
use uefi::proto::console::pointer::{AbsolutePointer, Pointer};
use uefi::proto::console::serial::Serial;
use uefi::proto::console::text::{Input, InputEx, Key, ScanCode};
use uefi::system;
use uefi_raw::protocol::console::KeyShiftState;

use crate::plan::{ModeFormat, ModeInfo, Route, Wanted, choose};
use crate::run::{RunConfig, Screen, Step, Stepper, bench_copy, run};
use crate::seam::{DirectSink, FbInfo, FrameSink, KeySource, LogSink, PointerSource, Ticks};

pub fn open_all<P: uefi::proto::ProtocolPointer + ?Sized>() -> Vec<ScopedProtocol<P>> {
    let mut out = Vec::new();
    for h in boot::find_handles::<P>().unwrap_or_default() {
        let opened = unsafe {
            boot::open_protocol::<P>(
                OpenProtocolParams {
                    handle: h,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            )
        };
        if let Ok(p) = opened {
            out.push(p);
        }
    }
    out
}

pub fn open_first<P: uefi::proto::ProtocolPointer + ?Sized>() -> Option<ScopedProtocol<P>> {
    open_all::<P>().into_iter().next()
}

pub struct SerialLog {
    serial: Option<ScopedProtocol<Serial>>,
}

impl SerialLog {
    pub fn open() -> SerialLog {
        SerialLog {
            serial: open_first::<Serial>(),
        }
    }
}

impl LogSink for SerialLog {
    fn line(&mut self, s: &str) {
        if let Some(sp) = self.serial.as_mut() {
            let _ = sp.write(s.as_bytes());
            let _ = sp.write(b"\r\n");
        }
    }
}

pub struct TscTicks {
    per_ms: u64,
}

impl TscTicks {
    pub fn calibrate() -> TscTicks {
        let a = unsafe { _rdtsc() };
        boot::stall(Duration::from_millis(50));
        let b = unsafe { _rdtsc() };
        TscTicks {
            per_ms: ((b - a) / 50).max(1),
        }
    }
}

impl Ticks for TscTicks {
    fn now(&self) -> u64 {
        unsafe { _rdtsc() }
    }

    fn per_ms(&self) -> u64 {
        self.per_ms
    }
}

fn describe(f: ModeFormat) -> String {
    match f {
        ModeFormat::Rgb => "rgb".into(),
        ModeFormat::Bgr => "bgr".into(),
        ModeFormat::Bitmask { red, green, blue } => {
            format!("bitmask r={red:#x} g={green:#x} b={blue:#x}")
        }
        ModeFormat::BltOnly => "blt-only".into(),
    }
}

fn mode_infos(gop: &GraphicsOutput) -> (Vec<Mode>, Vec<ModeInfo>) {
    let modes: Vec<Mode> = gop.modes().collect();
    let infos = modes
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let info = m.info();
            let (w, h) = info.resolution();
            let format = match info.pixel_format() {
                GopFormat::Rgb => ModeFormat::Rgb,
                GopFormat::Bgr => ModeFormat::Bgr,
                GopFormat::Bitmask => match info.pixel_bitmask() {
                    Some(b) => ModeFormat::Bitmask {
                        red: b.red,
                        green: b.green,
                        blue: b.blue,
                    },
                    None => ModeFormat::BltOnly,
                },
                GopFormat::BltOnly => ModeFormat::BltOnly,
            };
            ModeInfo {
                index: i,
                w,
                h,
                stride: info.stride(),
                format,
            }
        })
        .collect();
    (modes, infos)
}

struct BltSink<'a> {
    gop: &'a mut GraphicsOutput,
}

impl FrameSink for BltSink<'_> {
    fn write(&mut self, pixels: &[u32], x: usize, y: usize, w: usize, h: usize) {
        let blt: &[BltPixel] = unsafe {
            core::slice::from_raw_parts(pixels.as_ptr().cast::<BltPixel>(), pixels.len())
        };
        let _ = self.gop.blt(BltOp::BufferToVideo {
            buffer: blt,
            src: BltRegion::Full,
            dest: (x, y),
            dims: (w, h),
        });
    }
}

enum Keys {
    Ex(Vec<ScopedProtocol<InputEx>>),
    Plain(Vec<ScopedProtocol<Input>>),
    Console,
}

pub struct FirmwareKeys {
    keys: Keys,
}

fn key_events(k: Key, mods: Mods, in_field: bool, out: &mut Vec<Event>) {
    let press = |key: KeyName, out: &mut Vec<Event>| {
        for down in [true, false] {
            out.push(Event::Key {
                key,
                down,
                mods,
                repeat: false,
            });
        }
    };
    match k {
        Key::Special(ScanCode::UP) => press(KeyName::Up, out),
        Key::Special(ScanCode::DOWN) => press(KeyName::Down, out),
        Key::Special(ScanCode::LEFT) => press(KeyName::Left, out),
        Key::Special(ScanCode::RIGHT) => press(KeyName::Right, out),
        Key::Special(ScanCode::HOME) => press(KeyName::Home, out),
        Key::Special(ScanCode::END) => press(KeyName::End, out),
        Key::Special(ScanCode::DELETE) => press(KeyName::Delete, out),
        Key::Special(ScanCode::ESCAPE) => press(KeyName::Escape, out),
        Key::Special(ScanCode::FUNCTION_3) => press(KeyName::DebugOverlay, out),
        Key::Special(_) => {}
        Key::Printable(c) => {
            let c: char = c.into();
            match c {
                '\r' | '\n' => press(KeyName::Enter, out),
                '\t' => press(KeyName::Tab, out),
                '\u{8}' => press(KeyName::Backspace, out),
                ' ' if !in_field => press(KeyName::Space, out),
                c if !c.is_control() => out.push(Event::Text(c.into())),
                _ => {}
            }
        }
    }
}

impl KeySource for FirmwareKeys {
    fn poll(&mut self, in_field: bool, out: &mut Vec<Event>) {
        for _ in 0..32 {
            let got = match &mut self.keys {
                Keys::Ex(devices) => devices.iter_mut().find_map(|ex| match ex.read_key() {
                    Ok(Some(kd)) => {
                        let sh = kd
                            .key_state
                            .key_shift_state
                            .unwrap_or(KeyShiftState::empty());
                        let mods = Mods {
                            shift: sh
                                .intersects(KeyShiftState::LEFT_SHIFT | KeyShiftState::RIGHT_SHIFT),
                            ctrl: sh.intersects(
                                KeyShiftState::LEFT_CONTROL | KeyShiftState::RIGHT_CONTROL,
                            ),
                            alt: sh.intersects(KeyShiftState::LEFT_ALT | KeyShiftState::RIGHT_ALT),
                        };
                        Some((kd.key, mods))
                    }
                    _ => None,
                }),
                Keys::Plain(devices) => devices.iter_mut().find_map(|i| match i.read_key() {
                    Ok(Some(k)) => Some((k, Mods::default())),
                    _ => None,
                }),
                Keys::Console => system::with_stdin(|i| i.read_key().ok().flatten())
                    .map(|k| (k, Mods::default())),
            };
            match got {
                Some((k, mods)) => key_events(k, mods, in_field, out),
                None => return,
            }
        }
    }
}

pub struct FirmwarePointer {
    abs: Vec<ScopedProtocol<AbsolutePointer>>,
    rel: Vec<ScopedProtocol<Pointer>>,
    x: f32,
    y: f32,
    left: bool,
    present: bool,
}

impl PointerSource for FirmwarePointer {
    fn poll(&mut self, w: f32, h: f32, out: &mut Vec<Event>) -> Option<(f32, f32)> {
        let mut moved = false;
        let mut left = self.left;
        for a in self.abs.iter_mut() {
            let m = *a.mode();
            if let Ok(Some(s)) = a.read_state() {
                let sx = (m.absolute_max_x.saturating_sub(m.absolute_min_x)).max(1) as f32;
                let sy = (m.absolute_max_y.saturating_sub(m.absolute_min_y)).max(1) as f32;
                self.x = (s.current_x.saturating_sub(m.absolute_min_x)) as f32 / sx * (w - 1.0);
                self.y = (s.current_y.saturating_sub(m.absolute_min_y)) as f32 / sy * (h - 1.0);
                left = s.active_buttons & 1 != 0;
                moved = true;
            }
        }
        for r in self.rel.iter_mut() {
            let res = r.mode().resolution_x.max(1) as f32;
            if let Ok(Some(s)) = r.read_state() {
                self.x = (self.x + s.relative_movement_x as f32 / res * 4.0).clamp(0.0, w - 1.0);
                self.y = (self.y + s.relative_movement_y as f32 / res * 4.0).clamp(0.0, h - 1.0);
                left = s.left_button.into();
                moved = true;
            }
        }
        if moved {
            self.present = true;
            out.push(Event::PointerMoved(Point {
                x: self.x,
                y: self.y,
            }));
            if left != self.left {
                out.push(Event::PointerButton {
                    button: Button::Left,
                    down: left,
                });
                self.left = left;
            }
        }
        if self.present {
            Some((self.x, self.y))
        } else {
            None
        }
    }
}

pub struct Options {
    pub wanted: Wanted,
    pub force_blt: bool,
    pub quit_after: Option<u64>,
}

pub struct Capture {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

pub struct Display {
    pub log: SerialLog,
    ticks: TscTicks,
    gop: ScopedProtocol<GraphicsOutput>,
    keys: FirmwareKeys,
    pointer: FirmwarePointer,
    route: Route,
    format: PixelFormat,
    pub w: usize,
    pub h: usize,
    stride: usize,
    quit_after: Option<u64>,
    stepper: Option<Stepper>,
    overlay_default: bool,
}

pub fn start(opts: Options) -> Result<Display, uefi::Status> {
    let mut log = SerialLog::open();
    let ticks = TscTicks::calibrate();
    log.line(&format!("clock: {} ticks per ms", ticks.per_ms));
    let Some(mut gop) = open_first::<GraphicsOutput>() else {
        log.line("no graphics output protocol");
        return Err(uefi::Status::UNSUPPORTED);
    };
    let (modes, infos) = mode_infos(&gop);
    for m in &infos {
        log.line(&format!(
            "mode {}: {}x{} stride {} {}",
            m.index,
            m.w,
            m.h,
            m.stride,
            describe(m.format)
        ));
    }
    let plan = choose(&infos, &opts.wanted);
    for r in &plan.rejected {
        log.line(&format!("mode {} rejected: {}", r.index, r.reason));
    }
    if !plan.note.is_empty() {
        log.line(&format!("note: {}", plan.note));
    }
    let Some((chosen, route)) = plan.chosen else {
        log.line("no usable graphics mode");
        return Err(uefi::Status::UNSUPPORTED);
    };
    if gop.set_mode(&modes[chosen.index]).is_err() {
        log.line("set_mode failed, keeping the current mode");
    }
    let now = gop.current_mode_info();
    let (w, h) = now.resolution();
    let stride = now.stride();
    let route = if opts.force_blt {
        log.line("route: blt forced (direct write rejected: asked for blt)");
        Route::Blt
    } else {
        route
    };
    let format = match &route {
        Route::Direct(f) => *f,
        Route::Blt => PixelFormat::Bgr,
    };
    log.line(&format!(
        "mode set: {w}x{h} stride {stride} route {} (rejected: {})",
        match &route {
            Route::Direct(_) => "direct volatile write",
            Route::Blt => "gop blt",
        },
        match &route {
            Route::Direct(_) => "blt (slower, needs conversion)",
            Route::Blt => "direct write (not available or not chosen)",
        }
    ));
    let keys = {
        let mut ex = open_all::<InputEx>();
        let mut plain = open_all::<Input>();
        log.line(&format!(
            "keyboard: {} text input ex handle(s), {} simple text input handle(s)",
            ex.len(),
            plain.len()
        ));
        for k in ex.iter_mut() {
            let _ = k.reset(false);
        }
        for k in plain.iter_mut() {
            let _ = k.reset(false);
        }
        if !ex.is_empty() {
            log.line("keyboard: reading every text input ex handle");
            Keys::Ex(ex)
        } else if !plain.is_empty() {
            log.line("keyboard: reading every simple text input handle (ex not present)");
            Keys::Plain(plain)
        } else {
            log.line("keyboard: console stdin (no text input protocol handle)");
            Keys::Console
        }
    };
    let mut pointer = FirmwarePointer {
        abs: open_all::<AbsolutePointer>(),
        rel: open_all::<Pointer>(),
        x: w as f32 / 2.0,
        y: h as f32 / 2.0,
        left: false,
        present: false,
    };
    for a in pointer.abs.iter_mut() {
        let _ = a.reset(false);
        let m = *a.mode();
        log.line(&format!(
            "absolute pointer: x {}..{} y {}..{}",
            m.absolute_min_x, m.absolute_max_x, m.absolute_min_y, m.absolute_max_y
        ));
    }
    for r in pointer.rel.iter_mut() {
        let _ = r.reset(false);
    }
    log.line(&format!(
        "pointer: {} absolute, {} simple",
        pointer.abs.len(),
        pointer.rel.len()
    ));
    Ok(Display {
        log,
        ticks,
        gop,
        keys: FirmwareKeys { keys },
        pointer,
        route,
        format,
        w,
        h,
        stride,
        quit_after: opts.quit_after,
        stepper: None,
        overlay_default: true,
    })
}

pub fn route_name(route: &Route) -> &'static str {
    if matches!(route, Route::Blt) {
        "blt"
    } else {
        "direct"
    }
}

impl Display {
    pub fn route_name(&self) -> &'static str {
        route_name(&self.route)
    }

    pub fn capture(&mut self, step: usize) -> Option<Capture> {
        let step = step.max(1);
        let (w, h) = (self.w, self.h);
        let (cw, ch) = (w.div_ceil(step), h.div_ceil(step));
        let mut rgb = Vec::with_capacity(cw * ch * 3);
        match self.route {
            Route::Direct(_) => {
                let mut fb = self.gop.frame_buffer();
                let words = fb.size() / 4;
                let base = fb.as_mut_ptr().cast::<u32>();
                for y in (0..h).step_by(step) {
                    for x in (0..w).step_by(step) {
                        let at = y * self.stride + x;
                        if at >= words {
                            return None;
                        }
                        let v = unsafe { base.add(at).read_volatile() };
                        let (r, g, b) = self.format.unpack(v);
                        rgb.extend_from_slice(&[r, g, b]);
                    }
                }
            }
            Route::Blt => {
                let mut line = alloc::vec![BltPixel::new(0, 0, 0); w];
                for y in (0..h).step_by(step) {
                    self.gop
                        .blt(BltOp::VideoToBltBuffer {
                            buffer: &mut line,
                            src: (0, y),
                            dest: BltRegion::Full,
                            dims: (w, 1),
                        })
                        .ok()?;
                    for x in (0..w).step_by(step) {
                        let p = &line[x];
                        rgb.extend_from_slice(&[p.red, p.green, p.blue]);
                    }
                }
            }
        }
        Some(Capture { w: cw, h: ch, rgb })
    }

    pub fn blank(&mut self) {
        let _ = self.gop.blt(BltOp::VideoFill {
            color: BltPixel::new(0, 0, 0),
            dest: (0, 0),
            dims: (self.w, self.h),
        });
    }

    pub fn step<Sc: Screen>(&mut self, screen: &mut Sc) -> Step {
        let (w, h) = (self.w, self.h);
        if self.stepper.is_none() {
            let cfg = RunConfig {
                w,
                h,
                format: self.format,
                quit_after_secs: self.quit_after,
            };
            self.stepper = Some(Stepper::new(cfg, &self.ticks));
            if let Some(s) = self.stepper.as_mut() {
                s.overlay = self.overlay_default;
            }
        }
        let Some(mut stepper) = self.stepper.take() else {
            return Step::Finished;
        };
        let outcome = match self.route {
            Route::Blt => {
                let mut sink = BltSink { gop: &mut self.gop };
                let mut io = crate::run::Io {
                    sink: &mut sink,
                    keys: &mut self.keys,
                    pointer: &mut self.pointer,
                    ticks: &self.ticks,
                    log: &mut self.log,
                };
                stepper.step(screen, &mut io)
            }
            Route::Direct(_) => {
                let mut fb = self.gop.frame_buffer();
                let info = FbInfo {
                    base: fb.as_mut_ptr().cast::<u32>(),
                    size_bytes: fb.size(),
                    stride: self.stride,
                    w,
                    h,
                    format: self.format,
                };
                let mut sink = DirectSink::new(info);
                let mut io = crate::run::Io {
                    sink: &mut sink,
                    keys: &mut self.keys,
                    pointer: &mut self.pointer,
                    ticks: &self.ticks,
                    log: &mut self.log,
                };
                stepper.step(screen, &mut io)
            }
        };
        self.stepper = Some(stepper);
        outcome
    }

    pub fn now_ms(&self) -> f32 {
        self.ticks.now() as f32 / self.ticks.per_ms().max(1) as f32
    }

    pub fn set_overlay(&mut self, on: bool) {
        self.overlay_default = on;
        if let Some(s) = self.stepper.as_mut() {
            s.overlay = on;
        }
    }

    pub fn run<Sc: Screen>(&mut self, screen: &mut Sc) {
        let cfg = RunConfig {
            w: self.w,
            h: self.h,
            format: self.format,
            quit_after_secs: self.quit_after,
        };
        let (w, h) = (self.w, self.h);
        match self.route {
            Route::Blt => {
                let mut sink = BltSink { gop: &mut self.gop };
                bench_copy(&mut sink, &self.ticks, &mut self.log, w, h);
                run(
                    screen,
                    crate::run::Io {
                        sink: &mut sink,
                        keys: &mut self.keys,
                        pointer: &mut self.pointer,
                        ticks: &self.ticks,
                        log: &mut self.log,
                    },
                    cfg,
                    |ms| boot::stall(Duration::from_micros((ms * 1000.0) as u64)),
                );
            }
            Route::Direct(_) => {
                let mut fb = self.gop.frame_buffer();
                let info = FbInfo {
                    base: fb.as_mut_ptr().cast::<u32>(),
                    size_bytes: fb.size(),
                    stride: self.stride,
                    w,
                    h,
                    format: self.format,
                };
                let mut sink = DirectSink::new(info);
                bench_copy(&mut sink, &self.ticks, &mut self.log, w, h);
                run(
                    screen,
                    crate::run::Io {
                        sink: &mut sink,
                        keys: &mut self.keys,
                        pointer: &mut self.pointer,
                        ticks: &self.ticks,
                        log: &mut self.log,
                    },
                    cfg,
                    |ms| boot::stall(Duration::from_micros((ms * 1000.0) as u64)),
                );
            }
        }
    }
}
