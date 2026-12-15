use glass_bench_core::prelude::*;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::Painter;
use qrcode::{Color as Module, EcLevel, QrCode};

pub const QUIET_MODULES: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrModules {
    width: usize,
    dark: Vec<bool>,
}

impl QrModules {
    pub fn new(text: &str) -> Option<QrModules> {
        let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).ok()?;
        Some(QrModules {
            width: code.width(),
            dark: code
                .to_colors()
                .into_iter()
                .map(|c| c == Module::Dark)
                .collect(),
        })
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.width && self.dark[y * self.width + x]
    }

    pub fn side_with_quiet_zone(&self) -> usize {
        self.width + QUIET_MODULES * 2
    }

    pub fn fit(&self, side: f32, device_px_per_unit: f32) -> f32 {
        let k = device_px_per_unit.max(f32::EPSILON);
        let px = (side * k / self.side_with_quiet_zone() as f32)
            .floor()
            .max(1.0);
        px / k
    }

    pub fn runs(&self) -> Vec<(usize, usize, usize)> {
        let mut out = Vec::new();
        for y in 0..self.width {
            let mut x = 0;
            while x < self.width {
                if !self.is_dark(x, y) {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < self.width && self.is_dark(x, y) {
                    x += 1;
                }
                out.push((start, y, x - start));
            }
        }
        out
    }

    pub fn luma(&self, scale: usize) -> (usize, usize, Vec<u8>) {
        let side = self.side_with_quiet_zone() * scale;
        let mut px = vec![255u8; side * side];
        for (x, y, n) in self.runs() {
            for row in 0..scale {
                let o = ((y + QUIET_MODULES) * scale + row) * side + (x + QUIET_MODULES) * scale;
                px[o..o + n * scale].fill(0);
            }
        }
        (side, side, px)
    }
}

pub fn qr_size(qr: &QrModules, side: f32, device_px_per_unit: f32) -> f32 {
    qr.fit(side, device_px_per_unit) * qr.side_with_quiet_zone() as f32
}

pub fn paint_qr(
    p: &mut Painter,
    qr: &QrModules,
    at: (f32, f32),
    side: f32,
    device_px_per_unit: f32,
) -> Rect {
    let cell = qr.fit(side, device_px_per_unit);
    let total = cell * qr.side_with_quiet_zone() as f32;
    let rect = Rect::new(at.0, at.1, total, total);
    p.fill(rect, 0.0, Color::WHITE);
    let ox = at.0 + cell * QUIET_MODULES as f32;
    let oy = at.1 + cell * QUIET_MODULES as f32;
    for (x, y, n) in qr.runs() {
        p.fill(
            Rect::new(
                ox + x as f32 * cell,
                oy + y as f32 * cell,
                n as f32 * cell,
                cell,
            ),
            0.0,
            Color::BLACK,
        );
    }
    rect
}
