use std::collections::HashMap;

use glass_bench_render::{Renderer, TextureId};

pub const SIZES: [u32; 7] = [64, 128, 256, 512, 1024, 2048, 4096];

const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

fn xorshift(state: &mut u32) -> u32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

pub fn noise(size: u32, seed: u32) -> Vec<u8> {
    let mut s = seed.wrapping_mul(2_654_435_761).max(1);
    let mut out = vec![255u8; (size * size * 4) as usize];
    for px in out.as_chunks_mut::<4>().0.iter_mut() {
        let v = xorshift(&mut s);
        px[0] = v as u8;
        px[1] = (v >> 8) as u8;
        px[2] = (v >> 16) as u8;
    }
    out
}

pub fn gradient(size: u32, seed: u32) -> Vec<u8> {
    let mut out = vec![255u8; (size * size * 4) as usize];
    let a = [
        (seed * 37 % 256) as f32,
        (seed * 91 % 256) as f32,
        (seed * 17 % 256) as f32,
    ];
    let b = [255.0 - a[1], 255.0 - a[2], 255.0 - a[0]];
    let n = size.max(2) as f32 - 1.0;
    for y in 0..size {
        for x in 0..size {
            let t = (x + y) as f32 / (2.0 * n);
            let i = ((y * size + x) * 4) as usize;
            for c in 0..3 {
                out[i + c] = (a[c] + (b[c] - a[c]) * t) as u8;
            }
        }
    }
    out
}

pub fn text_bitmap(size: u32, seed: u32) -> Vec<u8> {
    let mut out = gradient(size, seed ^ 0x55);
    let digits: Vec<usize> = format!("{:04}", seed % 10_000)
        .bytes()
        .map(|b| (b - b'0') as usize)
        .collect();
    let cell = (size / 24).max(1);
    let (x0, y0) = (size / 8, size / 2 - cell * 3);
    for (di, d) in digits.iter().enumerate() {
        for (row, bits) in DIGITS[*d].iter().enumerate() {
            for col in 0..3u32 {
                if bits >> (2 - col) & 1 == 0 {
                    continue;
                }
                let bx = x0 + (di as u32 * 4 + col) * cell;
                let by = y0 + row as u32 * cell;
                for yy in by..(by + cell).min(size) {
                    for xx in bx..(bx + cell).min(size) {
                        let i = ((yy * size + xx) * 4) as usize;
                        out[i..i + 3].copy_from_slice(&[255, 255, 255]);
                    }
                }
            }
        }
    }
    out
}

pub fn procedural(kind: usize, size: u32, seed: u32) -> Vec<u8> {
    match kind % 3 {
        0 => noise(size, seed),
        1 => gradient(size, seed),
        _ => text_bitmap(size, seed),
    }
}

fn variants(size: u32) -> usize {
    if size >= 2048 { 2 } else { 6 }
}

#[derive(Default)]
pub struct ImagePool {
    cache: HashMap<(u32, usize), Vec<u8>>,
    live: Vec<(TextureId, u32)>,
    churn: Vec<(TextureId, u32)>,
    uploaded: u64,
    churn_cursor: usize,
}

impl ImagePool {
    pub fn new() -> ImagePool {
        ImagePool::default()
    }

    fn bytes(&mut self, size: u32, variant: usize) -> &[u8] {
        let v = variant % variants(size);
        self.cache
            .entry((size, v))
            .or_insert_with(|| procedural(v, size, v as u32 + size))
    }

    fn upload(&mut self, r: &mut Renderer, size: u32, variant: usize) -> TextureId {
        let data = self.bytes(size, variant).to_vec();
        self.uploaded += data.len() as u64;
        r.create_texture(size, size, &data)
    }

    pub fn ensure(&mut self, r: &mut Renderer, plan: &[(u32, usize)]) {
        let want: Vec<u32> = plan
            .iter()
            .flat_map(|(size, n)| std::iter::repeat_n(*size, *n))
            .collect();
        while self.live.len() > want.len() {
            let (id, _) = self.live.pop().unwrap();
            r.remove_texture(id);
        }
        for (i, size) in want.iter().enumerate() {
            if self.live.get(i).map(|l| l.1) == Some(*size) {
                continue;
            }
            if i < self.live.len() {
                r.remove_texture(self.live[i].0);
            }
            let id = self.upload(r, *size, i);
            if i < self.live.len() {
                self.live[i] = (id, *size);
            } else {
                self.live.push((id, *size));
            }
        }
    }

    pub fn churn(&mut self, r: &mut Renderer, n: usize, size: u32, keep: usize) {
        for _ in 0..n {
            let id = self.upload(r, size, self.churn_cursor);
            self.churn_cursor += 1;
            self.churn.push((id, size));
            while self.churn.len() > keep {
                let (old, _) = self.churn.remove(0);
                r.remove_texture(old);
            }
        }
    }

    pub fn live(&self) -> &[(TextureId, u32)] {
        &self.live
    }

    pub fn churned(&self) -> &[(TextureId, u32)] {
        &self.churn
    }

    pub fn take_uploaded(&mut self) -> u64 {
        std::mem::take(&mut self.uploaded)
    }

    pub fn clear(&mut self, r: &mut Renderer) {
        for (id, _) in self.live.drain(..).chain(self.churn.drain(..)) {
            r.remove_texture(id);
        }
    }
}
