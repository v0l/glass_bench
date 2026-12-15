#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::arch::x86_64::_rdtsc;
use core::time::Duration;

use glass_bench_core::input::{Button, Event, KeyName, Mods, Point};
use glass_bench_paint::Quality;
use glass_bench_soft::{PixelFormat, Soft};
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, ScopedProtocol};
use uefi::prelude::*;
use uefi::proto::console::gop::{BltOp, BltPixel, BltRegion, GraphicsOutput, Mode, PixelFormat as GopFormat};
use uefi::proto::console::pointer::{AbsolutePointer, Pointer};
use uefi::proto::console::serial::Serial;
use uefi::proto::console::text::{Input, InputEx, Key, ScanCode};
use uefi_raw::protocol::console::KeyShiftState;
use uefi::{cstr16, system};
use uefi_demo::dashboard::{Dashboard, control_name};
use uefi_demo::plan::{ModeFormat, ModeInfo, Route, Wanted, choose, parse_wanted};

fn open_shared<P: uefi::proto::ProtocolPointer + ?Sized>() -> Option<ScopedProtocol<P>> {
    let handles = boot::find_handles::<P>().ok()?;
    for h in handles {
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
            return Some(p);
        }
    }
    None
}

struct Log {
    serial: Option<ScopedProtocol<Serial>>,
}

impl Log {
    fn line(&mut self, s: &str) {
        if let Some(sp) = self.serial.as_mut() {
            let _ = sp.write(s.as_bytes());
            let _ = sp.write(b"\r\n");
        }
    }
}

struct Clock {
    per_ms: u64,
}

impl Clock {
    fn calibrate() -> Clock {
        let a = unsafe { _rdtsc() };
        boot::stall(Duration::from_millis(50));
        let b = unsafe { _rdtsc() };
        Clock {
            per_ms: ((b - a) / 50).max(1),
        }
    }

    fn now(&self) -> u64 {
        unsafe { _rdtsc() }
    }

    fn ms(&self, from: u64) -> f32 {
        (self.now().saturating_sub(from)) as f32 / self.per_ms as f32
    }
}

struct Conf {
    wanted: Wanted,
    force_blt: bool,
    strip: bool,
    quit_after: Option<u64>,
}

fn read_conf() -> Conf {
    let mut text = String::new();
    if let Ok(fs) = boot::get_image_file_system(boot::image_handle()) {
        let mut fs = uefi::fs::FileSystem::new(fs);
        if let Ok(t) = fs.read_to_string(uefi::fs::Path::new(cstr16!("\\glass.conf"))) {
            text = t;
        }
    }
    let mut c = Conf {
        wanted: parse_wanted(&text),
        force_blt: false,
        strip: false,
        quit_after: None,
    };
    for l in text.lines() {
        let l = l.trim();
        if l == "present=blt" {
            c.force_blt = true;
        }
        if l == "strip=1" {
            c.strip = true;
        }
        if let Some(v) = l.strip_prefix("quit_after=") {
            c.quit_after = v.trim().parse().ok();
        }
    }
    c
}

fn describe(f: ModeFormat) -> String {
    match f {
        ModeFormat::Rgb => "rgb".into(),
        ModeFormat::Bgr => "bgr".into(),
        ModeFormat::Bitmask { red, green, blue } => format!("bitmask r={red:#x} g={green:#x} b={blue:#x}"),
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

enum Keys {
    Ex(ScopedProtocol<InputEx>),
    Plain(Option<ScopedProtocol<Input>>),
}

struct Pointers {
    abs: Option<ScopedProtocol<AbsolutePointer>>,
    rel: Option<ScopedProtocol<Pointer>>,
    x: f32,
    y: f32,
    left: bool,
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

fn poll_keys(keys: &mut Keys, in_field: bool, out: &mut Vec<Event>, log: &mut Log) {
    for _ in 0..32 {
        match keys {
            Keys::Ex(ex) => match ex.read_key() {
                Ok(Some(kd)) => {
                    let sh = kd.key_state.key_shift_state.unwrap_or(KeyShiftState::empty());
                    let mods = Mods {
                        shift: sh.intersects(KeyShiftState::LEFT_SHIFT | KeyShiftState::RIGHT_SHIFT),
                        ctrl: sh.intersects(KeyShiftState::LEFT_CONTROL | KeyShiftState::RIGHT_CONTROL),
                        alt: sh.intersects(KeyShiftState::LEFT_ALT | KeyShiftState::RIGHT_ALT),
                    };
                    log.line(&format!("key {:?}", kd.key));
                    key_events(kd.key, mods, in_field, out);
                }
                _ => return,
            },
            Keys::Plain(Some(i)) => match i.read_key() {
                Ok(Some(k)) => {
                    log.line(&format!("key {k:?}"));
                    key_events(k, Mods::default(), in_field, out);
                }
                _ => return,
            },
            Keys::Plain(None) => {
                let k = system::with_stdin(|i| i.read_key().ok().flatten());
                match k {
                    Some(k) => {
                        log.line(&format!("key {k:?}"));
                        key_events(k, Mods::default(), in_field, out);
                    }
                    None => return,
                }
            }
        }
    }
}

fn poll_pointer(p: &mut Pointers, w: f32, h: f32, out: &mut Vec<Event>) -> bool {
    let mut moved = false;
    let mut left = p.left;
    if let Some(a) = p.abs.as_mut() {
        let m = *a.mode();
        if let Ok(Some(s)) = a.read_state() {
            let sx = (m.absolute_max_x.saturating_sub(m.absolute_min_x)).max(1) as f32;
            let sy = (m.absolute_max_y.saturating_sub(m.absolute_min_y)).max(1) as f32;
            p.x = (s.current_x.saturating_sub(m.absolute_min_x)) as f32 / sx * (w - 1.0);
            p.y = (s.current_y.saturating_sub(m.absolute_min_y)) as f32 / sy * (h - 1.0);
            left = s.active_buttons & 1 != 0;
            moved = true;
        }
    } else if let Some(r) = p.rel.as_mut() {
        let res = r.mode().resolution_x.max(1) as f32;
        if let Ok(Some(s)) = r.read_state() {
            p.x = (p.x + s.relative_movement_x as f32 / res * 4.0).clamp(0.0, w - 1.0);
            p.y = (p.y + s.relative_movement_y as f32 / res * 4.0).clamp(0.0, h - 1.0);
            left = s.left_button.into();
            moved = true;
        }
    }
    if moved {
        out.push(Event::PointerMoved(Point { x: p.x, y: p.y }));
        if left != p.left {
            out.push(Event::PointerButton {
                button: Button::Left,
                down: left,
            });
            p.left = left;
        }
    }
    moved
}

fn write_direct(
    gop: &mut GraphicsOutput,
    stride: usize,
    pixels: &[u32],
    x: usize,
    y: usize,
    w: usize,
) {
    let mut fb = gop.frame_buffer();
    let words = fb.size() / 4;
    let base = fb.as_mut_ptr().cast::<u32>();
    for (row, src) in pixels.chunks_exact(w).enumerate() {
        let at = (y + row) * stride + x;
        if at + w > words {
            return;
        }
        for (i, v) in src.iter().enumerate() {
            unsafe { base.add(at + i).write_volatile(*v) };
        }
    }
}

fn write_blt(gop: &mut GraphicsOutput, pixels: &[u32], x: usize, y: usize, w: usize, h: usize) {
    let blt: &[BltPixel] =
        unsafe { core::slice::from_raw_parts(pixels.as_ptr().cast::<BltPixel>(), pixels.len()) };
    let _ = gop.blt(BltOp::BufferToVideo {
        buffer: blt,
        src: BltRegion::Full,
        dest: (x, y),
        dims: (w, h),
    });
}

#[entry]
fn main() -> Status {
    uefi::helpers::init().unwrap();
    let mut log = Log {
        serial: open_shared::<Serial>(),
    };
    log.line("glass demo: start");
    let conf = read_conf();
    let clock = Clock::calibrate();
    log.line(&format!("clock: {} ticks per ms", clock.per_ms));

    let Some(mut gop) = open_shared::<GraphicsOutput>() else {
        log.line("fatal: no graphics output protocol");
        boot::stall(Duration::from_secs(5));
        return Status::UNSUPPORTED;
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
    let plan = choose(&infos, &conf.wanted);
    for r in &plan.rejected {
        log.line(&format!("mode {} rejected: {}", r.index, r.reason));
    }
    if !plan.note.is_empty() {
        log.line(&format!("note: {}", plan.note));
    }
    let Some((chosen, route)) = plan.chosen else {
        log.line("fatal: no usable graphics mode");
        boot::stall(Duration::from_secs(5));
        return Status::UNSUPPORTED;
    };
    if gop.set_mode(&modes[chosen.index]).is_err() {
        log.line("set_mode failed, keeping the current mode");
    }
    let now = gop.current_mode_info();
    let (w, h) = now.resolution();
    let stride = now.stride();
    let route = if conf.force_blt {
        log.line("route: blt forced by glass.conf (direct write rejected: asked for blt)");
        Route::Blt
    } else {
        route
    };
    let format = match &route {
        Route::Direct(f) => *f,
        Route::Blt => PixelFormat::Bgr,
    };
    log.line(&format!(
        "mode set: {}x{} stride {} route {} (rejected: {})",
        w,
        h,
        stride,
        match &route {
            Route::Direct(_) => "direct volatile write",
            Route::Blt => "gop blt",
        },
        match &route {
            Route::Direct(_) => "blt (slower, needs conversion)",
            Route::Blt => "direct write (not available or not chosen)",
        }
    ));

    let mut keys = match open_shared::<InputEx>() {
        Some(ex) => {
            log.line("keyboard: simple text input ex");
            Keys::Ex(ex)
        }
        None => {
            let plain = open_shared::<Input>();
            log.line("keyboard: simple text input (ex not present)");
            Keys::Plain(plain)
        }
    };
    let mut pointers = Pointers {
        abs: open_shared::<AbsolutePointer>(),
        rel: None,
        x: w as f32 / 2.0,
        y: h as f32 / 2.0,
        left: false,
    };
    if pointers.abs.is_none() {
        pointers.rel = open_shared::<Pointer>();
    }
    log.line(&format!(
        "pointer: {}",
        if pointers.abs.is_some() {
            "absolute"
        } else if pointers.rel.is_some() {
            "simple (relative)"
        } else {
            "none"
        }
    ));

    let mut soft = Soft::new(w, h, Quality::Low, uefi_demo::fonts());
    let mut dash = Dashboard::new(w as f32, h as f32);
    dash.strip = conf.strip;
    dash.info = format!("{w}x{h} {}", match &route {
        Route::Direct(_) => "direct",
        Route::Blt => "blt",
    });
    let mut scratch: Vec<u32> = Vec::new();

    let t0 = clock.now();
    let full = alloc::vec![0x00203040u32; w * h];
    if matches!(route, Route::Blt) {
        write_blt(&mut gop, &full, 0, 0, w, h);
    } else {
        write_direct(&mut gop, stride, &full, 0, 0, w);
    }
    let full_ms = clock.ms(t0);
    let (rw, rh) = (200.min(w), 100.min(h));
    let rect = alloc::vec![0x00506070u32; rw * rh];
    let t1 = clock.now();
    if matches!(route, Route::Blt) {
        write_blt(&mut gop, &rect, 0, 0, rw, rh);
    } else {
        write_direct(&mut gop, stride, &rect, 0, 0, rw);
    }
    let rect_ms = clock.ms(t1);
    drop(full);
    log.line(&format!(
        "bench copy: full frame {w}x{h} {full_ms:.2} ms, dirty {rw}x{rh} {rect_ms:.3} ms"
    ));

    let start = clock.now();
    let mut last = start;
    let mut beat = start;
    let mut frames_since = 0u32;
    let mut draw_acc = 0.0f32;
    let mut pack_acc = 0.0f32;
    let mut copy_acc = 0.0f32;
    let mut events: Vec<Event> = Vec::new();
    loop {
        let frame_start = clock.now();
        let dt = (clock.ms(last) / 1000.0).min(0.1);
        last = frame_start;
        events.clear();
        poll_keys(&mut keys, dash.in_field(), &mut events, &mut log);
        poll_pointer(&mut pointers, w as f32, h as f32, &mut events);
        if pointers.abs.is_some() || pointers.rel.is_some() {
            dash.cursor = Some((pointers.x, pointers.y));
        }
        let t = clock.now();
        let painter = dash.frame(&events, dt, &mut soft);
        soft.render(&painter);
        draw_acc += clock.ms(t);
        if let Some(n) = dash.focus_log {
            log.line(&format!("focus: {n}"));
        }
        if let Some(n) = dash.activated_log {
            log.line(&format!("activated: {n}"));
        }
        let t = clock.now();
        let dirty = soft.pack_dirty(format, &mut scratch);
        pack_acc += clock.ms(t);
        if let Some(r) = dirty {
            let t = clock.now();
            if matches!(route, Route::Blt) {
                write_blt(&mut gop, &scratch, r.x as usize, r.y as usize, r.w as usize, r.h as usize);
            } else {
                write_direct(&mut gop, stride, &scratch, r.x as usize, r.y as usize, r.w as usize);
            }
            copy_acc += clock.ms(t);
        }
        frames_since += 1;
        if clock.ms(beat) >= 1000.0 {
            let n = frames_since.max(1) as f32;
            log.line(&format!(
                "heartbeat: frames {} fps {:.1} draw {:.2} ms pack {:.2} ms copy {:.2} ms focus {} graph {:.1} text '{}'",
                dash.frames,
                frames_since as f32 * 1000.0 / clock.ms(beat),
                draw_acc / n,
                pack_acc / n,
                copy_acc / n,
                dash.ui.focus().map(control_name).unwrap_or("none"),
                dash.latest(),
                dash.field_text()
            ));
            beat = clock.now();
            frames_since = 0;
            draw_acc = 0.0;
            pack_acc = 0.0;
            copy_acc = 0.0;
        }
        if dash.quit {
            log.line("quit requested, returning to firmware");
            break;
        }
        if let Some(s) = conf.quit_after {
            if clock.ms(start) >= s as f32 * 1000.0 {
                log.line("quit_after reached, returning to firmware");
                break;
            }
        }
        let spent = clock.ms(frame_start);
        if spent < 16.0 {
            boot::stall(Duration::from_micros(((16.0 - spent) * 1000.0) as u64));
        }
    }
    system::with_stdout(|o| {
        let _ = o.clear();
    });
    Status::SUCCESS
}
