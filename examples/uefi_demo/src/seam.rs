use alloc::vec::Vec;

use glass_bench_core::input::Event;
use glass_bench_soft::PixelFormat;

pub trait FrameSink {
    fn write(&mut self, pixels: &[u32], x: usize, y: usize, w: usize, h: usize);
}

pub trait KeySource {
    fn poll(&mut self, in_field: bool, out: &mut Vec<Event>);
}

pub trait PointerSource {
    fn poll(&mut self, w: f32, h: f32, out: &mut Vec<Event>) -> Option<(f32, f32)>;
}

pub trait Ticks {
    fn now(&self) -> u64;
    fn per_ms(&self) -> u64;

    fn ms_since(&self, from: u64) -> f32 {
        self.now().saturating_sub(from) as f32 / self.per_ms().max(1) as f32
    }
}

pub trait LogSink {
    fn line(&mut self, s: &str);
}

#[derive(Clone, Copy, Debug)]
pub struct FbInfo {
    pub base: *mut u32,
    pub size_bytes: usize,
    pub stride: usize,
    pub w: usize,
    pub h: usize,
    pub format: PixelFormat,
}

pub struct DirectSink {
    info: FbInfo,
}

impl DirectSink {
    pub fn new(info: FbInfo) -> DirectSink {
        DirectSink { info }
    }
}

impl FrameSink for DirectSink {
    fn write(&mut self, pixels: &[u32], x: usize, y: usize, w: usize, _h: usize) {
        let words = self.info.size_bytes / 4;
        for (row, src) in pixels.chunks_exact(w).enumerate() {
            let at = (y + row) * self.info.stride + x;
            if at + w > words {
                return;
            }
            for (i, v) in src.iter().enumerate() {
                unsafe { self.info.base.add(at + i).write_volatile(*v) };
            }
        }
    }
}
