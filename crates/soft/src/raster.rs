use crate::fmath::{ceil, exp, floor, sqrt};
use glass_bench_paint::{
    Instance, KIND_FILL, KIND_IMAGE, KIND_LINE, KIND_RADIAL, KIND_RING, KIND_SHADOW, KIND_SHINE,
    QualityProfile, rrect_sd,
};

pub struct Texture {
    pub w: u32,
    pub h: u32,
    pub rgba: alloc::vec::Vec<u8>,
}

pub struct Canvas<'a> {
    pub w: i32,
    pub h: i32,
    pub px: &'a mut [u8],
}

impl Canvas<'_> {
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, r: f32, g: f32, b: f32, a: f32) {
        if a <= 0.0 {
            return;
        }
        let a = if a > 1.0 { 1.0 } else { a };
        let i = ((y * self.w + x) * 4) as usize;
        let inv = 1.0 - a;
        let dst = &mut self.px[i..i + 3];
        let src = [r, g, b];
        for k in 0..3 {
            let v = (src[k] * a + dst[k] as f32 * (1.0 / 255.0) * inv).clamp(0.0, 1.0);
            dst[k] = (v * 255.0 + 0.5) as u8;
        }
        self.px[i + 3] = 255;
    }
}

#[inline]
fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

#[inline]
fn sample(t: &Texture, u: f32, v: f32) -> [f32; 4] {
    let fx = u * t.w as f32 - 0.5;
    let fy = v * t.h as f32 - 0.5;
    let x0 = floor(fx);
    let y0 = floor(fy);
    let tx = fx - x0;
    let ty = fy - y0;
    let at = |x: i32, y: i32| -> [f32; 4] {
        let x = x.clamp(0, t.w as i32 - 1) as usize;
        let y = y.clamp(0, t.h as i32 - 1) as usize;
        let i = (y * t.w as usize + x) * 4;
        [
            t.rgba[i] as f32 / 255.0,
            t.rgba[i + 1] as f32 / 255.0,
            t.rgba[i + 2] as f32 / 255.0,
            t.rgba[i + 3] as f32 / 255.0,
        ]
    };
    let (x0, y0) = (x0 as i32, y0 as i32);
    let a = at(x0, y0);
    let b = at(x0 + 1, y0);
    let c = at(x0, y0 + 1);
    let d = at(x0 + 1, y0 + 1);
    let mut out = [0.0; 4];
    for k in 0..4 {
        let top = a[k] + (b[k] - a[k]) * tx;
        let bot = c[k] + (d[k] - c[k]) * tx;
        out[k] = top + (bot - top) * ty;
    }
    out
}

fn span(lo: f32, hi: f32) -> (i32, i32) {
    (ceil(lo - 0.5) as i32, floor(hi - 0.5) as i32 + 1)
}

#[inline]
fn fill_span(canvas: &mut Canvas, q: &Instance, y: i32, x0: i32, x1: i32, centre: (f32, f32)) {
    let span_g = q.grad[0].abs() * q.rect[2] + q.grad[1].abs() * q.rect[3];
    let py = y as f32 + 0.5;
    let flat = span_g <= 0.0;
    let step = if flat { 0.0 } else { q.grad[0] / span_g };
    let raw0 = if flat {
        0.0
    } else {
        ((x0 as f32 + 0.5 - centre.0) * q.grad[0] + (py - centre.1) * q.grad[1]) / span_g + 0.5
    };
    let row = (y * canvas.w) as usize * 4;
    let dst = &mut canvas.px[row + x0 as usize * 4..row + x1 as usize * 4];
    let mid = q.mid_stop().unwrap_or(q.c0);
    if q.c0[3] >= 1.0 && q.c1[3] >= 1.0 && mid[3] >= 1.0 {
        if flat || (q.c0 == q.c1 && q.c0 == mid) {
            let rgb = [0, 1, 2].map(|k| (q.c0[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            for px in dst.as_chunks_mut::<4>().0.iter_mut() {
                *px = [rgb[0], rgb[1], rgb[2], 255];
            }
            return;
        }
        for (i, px) in dst.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (from, to, t) = q.ramp_at(clamp01(raw0 + step * i as f32));
            for k in 0..3 {
                let src = from[k] + (to[k] - from[k]) * t;
                px[k] = (src.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            px[3] = 255;
        }
        return;
    }
    for (i, px) in dst.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (from, to, t) = q.ramp_at(clamp01(raw0 + step * i as f32));
        let a = from[3] + (to[3] - from[3]) * t;
        if a <= 0.0 {
            continue;
        }
        let a = if a > 1.0 { 1.0 } else { a };
        let inv = 1.0 - a;
        for k in 0..3 {
            let src = from[k] + (to[k] - from[k]) * t;
            let v = (src * a + px[k] as f32 * (1.0 / 255.0) * inv).clamp(0.0, 1.0);
            px[k] = (v * 255.0 + 0.5) as u8;
        }
        px[3] = 255;
    }
}

pub fn draw_quad(
    canvas: &mut Canvas,
    q: &Instance,
    tex: Option<&Texture>,
    profile: &QualityProfile,
) -> usize {
    let kind = q.misc[2];
    let is_shadow = kind == KIND_SHADOW;
    if !q.drawn_by(profile) {
        return 0;
    }
    if kind == KIND_IMAGE && tex.is_none() {
        return 0;
    }
    let rect = q.rect;
    let radius = q.misc[0];
    let param = q.misc[1];
    let pad = if is_shadow && !q.is_inset_shadow() {
        param * 3.0 + 2.0
    } else {
        1.5
    };
    let clip = q.clip;
    let bx0 = floor(rect[0] - pad).max(floor(clip[0] - 1.0)).max(0.0) as i32;
    let by0 = floor(rect[1] - pad).max(floor(clip[1] - 1.0)).max(0.0) as i32;
    let bx1 = ceil(rect[0] + rect[2] + pad)
        .min(ceil(clip[0] + clip[2] + 1.0))
        .min(canvas.w as f32) as i32;
    let by1 = ceil(rect[1] + rect[3] + pad)
        .min(ceil(clip[1] + clip[3] + 1.0))
        .min(canvas.h as f32) as i32;
    if bx1 <= bx0 || by1 <= by0 {
        return 0;
    }
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    let r_eff = radius.min((rect[2] * 0.5).min(rect[3] * 0.5));
    let span_g = q.grad[0].abs() * rect[2] + q.grad[1].abs() * rect[3];

    let inner_margin = r_eff + 0.5;
    let fill_like = kind == KIND_FILL || (kind == KIND_RADIAL && false);
    let (fast_x0, fast_x1, fast_y0, fast_y1) = if fill_like {
        let (ax, bx) = span(
            (rect[0] + inner_margin).max(clip[0] + 0.5),
            (rect[0] + rect[2] - inner_margin).min(clip[0] + clip[2] - 0.5),
        );
        let (ay, by) = span(
            (rect[1] + inner_margin).max(clip[1] + 0.5),
            (rect[1] + rect[3] - inner_margin).min(clip[1] + clip[3] - 0.5),
        );
        (ax, bx, ay, by)
    } else {
        (0, 0, 0, 0)
    };
    let (hole_x0, hole_x1, hole_y0, hole_y1) = if kind == KIND_RING {
        let m = r_eff + param + 0.6;
        let (ax, bx) = span(rect[0] + m, rect[0] + rect[2] - m);
        let (ay, by) = span(rect[1] + m, rect[1] + rect[3] - m);
        (ax, bx, ay, by)
    } else {
        (0, 0, 0, 0)
    };

    for y in by0..by1 {
        let py = y as f32 + 0.5;
        let mut x = bx0;
        while x < bx1 {
            if kind == KIND_RING && y >= hole_y0 && y < hole_y1 && x >= hole_x0 && x < hole_x1 {
                x = hole_x1;
                continue;
            }
            let pxf = x as f32 + 0.5;
            let fast = fill_like && y >= fast_y0 && y < fast_y1 && x >= fast_x0 && x < fast_x1;
            if fast && kind == KIND_FILL {
                let end = fast_x1.min(bx1);
                fill_span(canvas, q, y, x, end, (cx, cy));
                x = end;
                continue;
            }
            let mut color = q.c0;
            let mut cov;
            let mut clip_cov = 1.0;
            if fast {
                cov = 1.0;
            } else {
                let d = rrect_sd(pxf, py, rect, radius);
                cov = clamp01(0.5 - d);
                let cxm = (pxf - clip[0]).min(clip[0] + clip[2] - pxf);
                let cym = (py - clip[1]).min(clip[1] + clip[3] - py);
                clip_cov = clamp01(cxm + 0.5) * clamp01(cym + 0.5);
                if q.is_inset_shadow() {
                    cov = q.shadow_cover(pxf, py);
                } else if kind == KIND_SHADOW {
                    let sigma = param.max(0.001);
                    cov = 1.0 / (1.0 + exp(1.702 * d / sigma)) * q.outside_body(pxf, py);
                } else if kind == KIND_RING {
                    cov = clamp01(0.5 - ((d + param * 0.5).abs() - param * 0.5));
                    if q.c0 != q.c1 {
                        let t = if span_g > 0.0 {
                            clamp01(
                                ((pxf - cx) * q.grad[0] + (py - cy) * q.grad[1]) / span_g + 0.5,
                            )
                        } else {
                            0.0
                        };
                        for (k, c) in color.iter_mut().enumerate() {
                            *c = q.c0[k] + (q.c1[k] - q.c0[k]) * t;
                        }
                    }
                } else if kind == KIND_LINE {
                    let abx = q.uv[2] - q.uv[0];
                    let aby = q.uv[3] - q.uv[1];
                    let len2 = (abx * abx + aby * aby).max(0.000001);
                    let t = clamp01(((pxf - q.uv[0]) * abx + (py - q.uv[1]) * aby) / len2);
                    let dx = pxf - (q.uv[0] + abx * t);
                    let dy = py - (q.uv[1] + aby * t);
                    cov = clamp01(0.5 - (sqrt(dx * dx + dy * dy) - radius));
                } else if kind == KIND_RADIAL {
                    let ex = (pxf - cx) / (rect[2] * 0.5);
                    let ey = (py - cy) / (rect[3] * 0.5);
                    let t = clamp01(sqrt(ex * ex + ey * ey));
                    let s = t * t * (3.0 - 2.0 * t);
                    for k in 0..4 {
                        color[k] = q.c0[k] + (q.c1[k] - q.c0[k]) * s;
                    }
                    cov = if radius > 0.0 { clamp01(0.5 - d) } else { 1.0 };
                }
            }
            if kind == KIND_FILL {
                let mut t = 0.0;
                if span_g > 0.0 {
                    t = clamp01(((pxf - cx) * q.grad[0] + (py - cy) * q.grad[1]) / span_g + 0.5);
                }
                let (from, to, t) = q.ramp_at(t);
                for k in 0..4 {
                    color[k] = from[k] + (to[k] - from[k]) * t;
                }
            } else if kind == KIND_IMAGE {
                if let Some(t) = tex {
                    let fx = clamp01((pxf - rect[0]) / rect[2]);
                    let fy = clamp01((py - rect[1]) / rect[3]);
                    let u = q.uv[0] + (q.uv[2] - q.uv[0]) * fx;
                    let v = q.uv[1] + (q.uv[3] - q.uv[1]) * fy;
                    let s = sample(t, u, v);
                    for k in 0..4 {
                        color[k] = s[k] * q.c0[k];
                    }
                }
            } else if kind == KIND_SHINE {
                let fx = (pxf - rect[0]) / rect[2];
                let fy = (py - rect[1]) / rect[3];
                let s = fx + fy * 0.35;
                let at = param * 1.7 - 0.35;
                let xx = (s - at) / 0.1;
                color[3] = q.c0[3] * exp(-xx * xx);
            }
            let a = color[3] * cov * clip_cov;
            canvas.blend(x, y, color[0], color[1], color[2], a);
            x += 1;
        }
    }
    ((bx1 - bx0) * (by1 - by0)) as usize
}
