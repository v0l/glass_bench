use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use glass_bench_core::geom::{Color, Rect};
#[cfg(not(feature = "std"))]
use glass_bench_core::prelude::F32Math;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureId(pub u32);

impl TextureId {
    pub const WHITE: TextureId = TextureId(0);
    pub const GLASS: TextureId = TextureId(u32::MAX);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    pub line_height: f32,
    pub color: Color,
    pub max_width: Option<f32>,
    pub max_lines: usize,
    pub align: TextAlign,
    pub keep_edge_spaces: bool,
    pub family: Option<&'static str>,
    pub letter_spacing: f32,
    pub tabular: bool,
    pub css_wrap: bool,
}

impl TextStyle {
    pub fn family(mut self, name: &'static str) -> Self {
        self.family = Some(name);
        self
    }

    pub fn tabular(mut self) -> Self {
        self.tabular = true;
        self
    }

    pub fn css_wrap(mut self) -> Self {
        self.css_wrap = true;
        self
    }

    pub fn tracking(mut self, px: f32) -> Self {
        self.letter_spacing = px;
        self
    }

    pub fn new(size: f32, weight: u16, color: Color) -> Self {
        Self {
            size,
            weight,
            line_height: 1.25,
            color,
            max_width: None,
            max_lines: 0,
            align: TextAlign::Left,
            keep_edge_spaces: false,
            family: None,
            letter_spacing: 0.0,
            tabular: false,
            css_wrap: false,
        }
    }

    pub fn keep_edge_spaces(mut self) -> Self {
        self.keep_edge_spaces = true;
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.max_width = Some(w);
        self
    }

    pub fn lines(mut self, n: usize) -> Self {
        self.max_lines = n;
        self
    }

    pub fn color_with(mut self, c: Color) -> Self {
        self.color = c;
        self
    }

    pub fn leading(mut self, k: f32) -> Self {
        self.line_height = k;
        self
    }

    pub fn align(mut self, a: TextAlign) -> Self {
        self.align = a;
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color = c;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub s: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Transform {
    const IDENTITY: Transform = Transform {
        s: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    fn rect(&self, r: Rect) -> Rect {
        Rect::new(
            r.x * self.s + self.tx,
            r.y * self.s + self.ty,
            r.w * self.s,
            r.h * self.s,
        )
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub rect: [f32; 4],
    pub c0: [f32; 4],
    pub c1: [f32; 4],
    pub uv: [f32; 4],
    pub clip: [f32; 4],
    pub grad: [f32; 2],
    pub misc: [f32; 4],
}

pub const KIND_FILL: f32 = 0.0;
pub const KIND_SHADOW: f32 = 1.0;
pub const SHADOW_REACH_SIGMAS: f32 = 3.0;

pub fn shadow_sigma(blur: f32) -> f32 {
    (blur * 0.5).max(0.01)
}
pub const KIND_RING: f32 = 2.0;
pub const KIND_IMAGE: f32 = 3.0;
pub const KIND_SHINE: f32 = 4.0;
pub const KIND_RADIAL: f32 = 5.0;
pub const KIND_LINE: f32 = 6.0;
pub const GLOW_MARK: f32 = 1.0;
pub const CUT_SHADOW_MARK: f32 = 2.0;
pub const CUT_GLOW_MARK: f32 = 3.0;
pub const INSET_SHADOW_MARK: f32 = 4.0;
pub const GLOWLESS_MARK: f32 = 1.0;
pub const STOPS_MARK: f32 = 1.0;
const FALLOFF: f32 = 1.702;

pub fn rrect_sd(px: f32, py: f32, rect: [f32; 4], radius: f32) -> f32 {
    let hx = rect[2] * 0.5;
    let hy = rect[3] * 0.5;
    let cx = rect[0] + hx;
    let cy = rect[1] + hy;
    let r = radius.min(hx.min(hy));
    let qx = (px - cx).abs() - hx + r;
    let qy = (py - cy).abs() - hy + r;
    let ox = if qx > 0.0 { qx } else { 0.0 };
    let oy = if qy > 0.0 { qy } else { 0.0 };
    let outside = if ox > 0.0 || oy > 0.0 {
        (ox * ox + oy * oy).sqrt()
    } else {
        0.0
    };
    outside + qx.max(qy).min(0.0) - r
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halo {
    pub grow: f32,
    pub blur: f32,
    pub color: Color,
    pub ring_width: f32,
}

impl Instance {
    pub fn is_inset_shadow(&self) -> bool {
        self.misc[2] == KIND_SHADOW && self.misc[3] == INSET_SHADOW_MARK
    }

    pub fn mid_stop(&self) -> Option<[f32; 4]> {
        (self.misc[2] == KIND_FILL && self.misc[3] == STOPS_MARK).then_some(self.uv)
    }

    pub fn ramp_at(&self, t: f32) -> ([f32; 4], [f32; 4], f32) {
        match self.mid_stop() {
            None => (self.c0, self.c1, t),
            Some(mid) if t < 0.5 => (self.c0, mid, t * 2.0),
            Some(mid) => (mid, self.c1, t * 2.0 - 1.0),
        }
    }

    pub fn fill_ends(&self, x: f32, y: f32) -> ([f32; 4], [f32; 4]) {
        let [rx, ry, w, h] = self.rect;
        let span = self.grad[0].abs() * w + self.grad[1].abs() * h;
        let along = (x - rx - w * 0.5) * self.grad[0] + (y - ry - h * 0.5) * self.grad[1];
        let t = if span > 0.0 { along / span + 0.5 } else { 0.0 };
        let (from, to, _) = self.ramp_at(t);
        (from, to)
    }

    pub fn is_glow(&self) -> bool {
        self.misc[2] == KIND_SHADOW && (self.misc[3] == GLOW_MARK || self.misc[3] == CUT_GLOW_MARK)
    }

    pub fn drawn_by(&self, profile: &crate::QualityProfile) -> bool {
        if self.misc[2] == KIND_RING {
            return self.misc[3] != GLOWLESS_MARK || !profile.glow;
        }
        if self.misc[2] != KIND_SHADOW {
            return true;
        }
        if self.is_glow() {
            profile.glow
        } else {
            profile.shadow
        }
    }

    pub fn shadow_cover(&self, x: f32, y: f32) -> f32 {
        let sigma = self.misc[1].max(0.001);
        let cover =
            |rect, radius| 1.0 / (1.0 + (FALLOFF * rrect_sd(x, y, rect, radius) / sigma).exp());
        if self.is_inset_shadow() {
            let inside = (0.5 - rrect_sd(x, y, self.rect, self.misc[0])).clamp(0.0, 1.0);
            return (1.0 - cover(self.uv, self.grad[0])) * inside;
        }
        cover(self.rect, self.misc[0]) * self.outside_body(x, y)
    }

    pub fn outside_body(&self, x: f32, y: f32) -> f32 {
        if self.misc[3] < CUT_SHADOW_MARK {
            return 1.0;
        }
        (0.5 + rrect_sd(x, y, self.uv, self.grad[0])).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug)]
pub struct TextItem {
    pub text: String,
    pub style: TextStyle,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub clip: Rect,
}

pub const TEXT_VISIBLE_ALPHA: f32 = 0.05;

impl TextItem {
    pub fn inked(&self) -> bool {
        self.style.color.a > TEXT_VISIBLE_ALPHA
    }

    pub fn visible(&self) -> bool {
        self.inked()
            && self.y + self.style.size * self.scale > self.clip.y
            && self.y < self.clip.y + self.clip.h
    }

    pub fn measured_rect(&self, m: &crate::TextMetrics) -> Rect {
        let slack = (self.style.max_width.unwrap_or(m.width) - m.width).max(0.0);
        let dx = match self.style.align {
            TextAlign::Left => 0.0,
            TextAlign::Center => slack * 0.5,
            TextAlign::Right => slack,
        };
        Rect::new(
            self.x + dx * self.scale,
            self.y,
            m.width * self.scale,
            m.height * self.scale,
        )
    }

    pub fn scaled(&self, s: f32) -> TextItem {
        let c = self.clip;
        let big = 1.0e5;
        let k = |v: f32| if v.abs() > big { v } else { v * s };
        TextItem {
            text: self.text.clone(),
            style: self.style,
            x: self.x * s,
            y: self.y * s,
            scale: self.scale * s,
            clip: Rect::new(k(c.x), k(c.y), k(c.w), k(c.h)),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Item {
    Quad(Instance, TextureId),
    Text(TextItem),
    Snapshot,
}

pub fn cover_uv(tex_size: (u32, u32), dest_aspect: f32, focus: (f32, f32)) -> Rect {
    let tw = tex_size.0.max(1) as f32;
    let th = tex_size.1.max(1) as f32;
    let tex_aspect = tw / th;
    let dest = dest_aspect.max(0.01);
    let (fx, fy) = (focus.0.clamp(0.0, 1.0), focus.1.clamp(0.0, 1.0));
    if tex_aspect > dest {
        let k = dest / tex_aspect;
        Rect::new((1.0 - k) * fx, 0.0, k, 1.0)
    } else {
        let k = tex_aspect / dest;
        Rect::new(0.0, (1.0 - k) * fy, 1.0, k)
    }
}

pub fn contain_rect(tex_size: (u32, u32), area: Rect) -> Rect {
    let tw = tex_size.0.max(1) as f32;
    let th = tex_size.1.max(1) as f32;
    let tex_aspect = tw / th;
    let area_w = area.w.max(0.0);
    let area_h = area.h.max(0.0);
    let enough_w = area_h * tex_aspect <= area_w;
    let (w, h) = if enough_w {
        (area_h * tex_aspect, area_h)
    } else {
        (area_w, area_w / tex_aspect)
    };
    Rect::new(
        area.x + (area_w - w) * 0.5,
        area.y + (area_h - h) * 0.5,
        w,
        h,
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageDraw {
    pub tex: TextureId,
    pub rect: Rect,
    pub uv: Rect,
    pub radius: f32,
}

pub struct Painter {
    pub items: Vec<Item>,
    pub width: f32,
    pub height: f32,
    transforms: Vec<Transform>,
    clips: Vec<Rect>,
    alphas: Vec<f32>,
}

const HUGE: f32 = 1.0e7;

impl Painter {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            items: Vec::new(),
            width,
            height,
            transforms: vec![Transform::IDENTITY],
            clips: vec![Rect::new(-HUGE, -HUGE, HUGE * 2.0, HUGE * 2.0)],
            alphas: vec![1.0],
        }
    }

    pub fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn dump(&self) -> String {
        format!("{:?}", self.items)
    }

    fn xf(&self) -> Transform {
        *self.transforms.last().unwrap()
    }

    pub fn current_transform(&self) -> Transform {
        self.xf()
    }

    fn clip(&self) -> Rect {
        *self.clips.last().unwrap()
    }

    fn alpha_now(&self) -> f32 {
        *self.alphas.last().unwrap()
    }

    pub fn push_scale_inward(&mut self, rect: Rect, margin: f32, s: f32) {
        let t = self.xf();
        let c = self
            .clip()
            .intersect(&Rect::new(0.0, 0.0, self.width, self.height))
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        let (cx, cy) = rect.center();
        let left = (c.x - t.tx) / t.s;
        let right = (c.right() - t.tx) / t.s;
        let lo = left.min(rect.x);
        let hi = right.max(rect.right());
        let min = (s * (rect.right() + margin) - hi) / (s - 1.0);
        let max = (s * (rect.x - margin) - lo) / (s - 1.0);
        let ox = if s > 1.0 && min <= max {
            cx.clamp(min, max)
        } else {
            cx
        };
        self.push_scale_about(ox, cy, s);
    }

    pub fn push_scale_about(&mut self, cx: f32, cy: f32, s: f32) {
        let t = self.xf();
        let ncx = cx * t.s + t.tx;
        let ncy = cy * t.s + t.ty;
        let ns = t.s * s;
        self.transforms.push(Transform {
            s: ns,
            tx: ncx - cx * ns,
            ty: ncy - cy * ns,
        });
    }

    pub fn push_translate(&mut self, dx: f32, dy: f32) {
        let t = self.xf();
        self.transforms.push(Transform {
            s: t.s,
            tx: t.tx + dx * t.s,
            ty: t.ty + dy * t.s,
        });
    }

    pub fn pop_transform(&mut self) {
        if self.transforms.len() > 1 {
            self.transforms.pop();
        }
    }

    pub fn push_clip(&mut self, r: Rect) {
        let t = self.xf().rect(r);
        let c = self
            .clip()
            .intersect(&t)
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        self.clips.push(c);
    }

    pub fn pop_clip(&mut self) {
        if self.clips.len() > 1 {
            self.clips.pop();
        }
    }

    pub fn push_alpha(&mut self, a: f32) {
        let n = self.alpha_now() * a;
        self.alphas.push(n);
    }

    pub fn pop_alpha(&mut self) {
        if self.alphas.len() > 1 {
            self.alphas.pop();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn quad(
        &mut self,
        rect: Rect,
        c0: Color,
        c1: Color,
        uv: [f32; 4],
        grad: [f32; 2],
        misc: [f32; 4],
        tex: TextureId,
    ) {
        let t = self.xf();
        let a = self.alpha_now();
        let r = t.rect(rect);
        let mut m = misc;
        m[0] *= t.s;
        let kind = misc[2];
        if kind == KIND_SHADOW || kind == KIND_RING {
            m[1] *= t.s;
        }
        let c = self.clip();
        self.items.push(Item::Quad(
            Instance {
                rect: [r.x, r.y, r.w, r.h],
                c0: c0.fade(a).to_array(),
                c1: c1.fade(a).to_array(),
                uv,
                clip: [c.x, c.y, c.w, c.h],
                grad,
                misc: m,
            },
            tex,
        ));
    }

    pub fn fill(&mut self, rect: Rect, radius: f32, color: Color) {
        self.quad(
            rect,
            color,
            color,
            [0.0; 4],
            [0.0, 0.0],
            [radius, 0.0, KIND_FILL, 0.0],
            TextureId::WHITE,
        );
    }

    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, color: Color) {
        let t = self.xf();
        let (ax, ay) = (a.0 * t.s + t.tx, a.1 * t.s + t.ty);
        let (bx, by) = (b.0 * t.s + t.tx, b.1 * t.s + t.ty);
        let half = width * 0.5 * t.s;
        let x0 = ax.min(bx) - half;
        let y0 = ay.min(by) - half;
        let x1 = ax.max(bx) + half;
        let y1 = ay.max(by) + half;
        let c = self.clip();
        let al = self.alpha_now();
        self.items.push(Item::Quad(
            Instance {
                rect: [x0, y0, x1 - x0, y1 - y0],
                c0: color.fade(al).to_array(),
                c1: color.fade(al).to_array(),
                uv: [ax, ay, bx, by],
                clip: [c.x, c.y, c.w, c.h],
                grad: [0.0, 0.0],
                misc: [half, 0.0, KIND_LINE, 0.0],
            },
            TextureId::WHITE,
        ));
    }

    pub fn gradient(&mut self, rect: Rect, radius: f32, from: Color, to: Color, angle_deg: f32) {
        let a = angle_deg.to_radians();
        self.quad(
            rect,
            from,
            to,
            [0.0; 4],
            [a.sin(), -a.cos()],
            [radius, 0.0, KIND_FILL, 0.0],
            TextureId::WHITE,
        );
    }

    pub fn gradient_stops(&mut self, rect: Rect, radius: f32, stops: [Color; 3], angle_deg: f32) {
        let a = angle_deg.to_radians();
        let [first, middle, last] = stops;
        self.quad(
            rect,
            first,
            last,
            middle.fade(self.alpha_now()).to_array(),
            [a.sin(), -a.cos()],
            [radius, 0.0, KIND_FILL, STOPS_MARK],
            TextureId::WHITE,
        );
    }

    pub fn radial(&mut self, rect: Rect, radius: f32, inner: Color, outer: Color) {
        self.quad(
            rect,
            inner,
            outer,
            [0.0; 4],
            [0.0, 0.0],
            [radius, 0.0, KIND_RADIAL, 0.0],
            TextureId::WHITE,
        );
    }

    pub fn shadow(&mut self, rect: Rect, radius: f32, blur: f32, color: Color, dx: f32, dy: f32) {
        self.shadow_marked(rect, radius, blur, color, (dx, dy), 0.0);
    }

    fn shadow_marked(
        &mut self,
        rect: Rect,
        radius: f32,
        blur: f32,
        color: Color,
        offset: (f32, f32),
        mark: f32,
    ) {
        let sigma = shadow_sigma(blur);
        self.quad(
            rect.translate(offset.0, offset.1),
            color,
            color,
            [0.0; 4],
            [0.0, 0.0],
            [radius, sigma, KIND_SHADOW, mark],
            TextureId::WHITE,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn inner_shadow(
        &mut self,
        body: Rect,
        radius: f32,
        blur: f32,
        color: Color,
        offset: (f32, f32),
        spread: f32,
    ) {
        let radius = radius.min(body.w.min(body.h) * 0.5);
        let sigma = shadow_sigma(blur);
        self.quad(
            body,
            color,
            color,
            [0.0; 4],
            [0.0, 0.0],
            [radius, sigma, KIND_SHADOW, INSET_SHADOW_MARK],
            TextureId::WHITE,
        );
        let t = self.xf();
        let hole = t.rect(body.translate(offset.0, offset.1).inflate(-spread));
        if let Some(Item::Quad(q, _)) = self.items.last_mut() {
            q.uv = [hole.x, hole.y, hole.w, hole.h];
            q.grad = [(radius - spread).max(0.0) * t.s, 0.0];
        }
    }

    pub fn glow(&mut self, rect: Rect, radius: f32, blur: f32, color: Color) {
        self.shadow_marked(rect, radius, blur, color, (0.0, 0.0), GLOW_MARK);
    }

    fn cut_out(&mut self, body: Rect, radius: f32) {
        let t = self.xf();
        let r = t.rect(body);
        if let Some(Item::Quad(q, _)) = self.items.last_mut() {
            q.uv = [r.x, r.y, r.w, r.h];
            q.grad = [radius * t.s, 0.0];
        }
    }

    pub fn halo(&mut self, body: Rect, radius: f32, h: &Halo) {
        self.outer_glow(body, radius, h.grow, h.blur, h.color);
        self.glowless_ring(body, radius, h.ring_width, h.color);
    }

    pub fn outer_glow(&mut self, body: Rect, radius: f32, grow: f32, blur: f32, color: Color) {
        let grown = body.inflate(grow);
        self.shadow_marked(grown, radius + grow, blur, color, (0.0, 0.0), CUT_GLOW_MARK);
        self.cut_out(body, radius);
    }

    pub fn glowless_ring(&mut self, body: Rect, radius: f32, width: f32, color: Color) {
        self.ring(body.inflate(width), radius + width, width, color);
        if let Some(Item::Quad(q, _)) = self.items.last_mut() {
            q.misc[3] = GLOWLESS_MARK;
        }
    }

    pub fn outer_shadow(
        &mut self,
        body: Rect,
        radius: f32,
        blur: f32,
        color: Color,
        offset: (f32, f32),
    ) {
        self.shadow_marked(body, radius, blur, color, offset, CUT_SHADOW_MARK);
        self.cut_out(body, radius);
    }

    pub fn ring(&mut self, rect: Rect, radius: f32, width: f32, color: Color) {
        self.gradient_ring(rect, radius, width, color, color, 0.0);
    }

    pub fn gradient_ring(
        &mut self,
        rect: Rect,
        radius: f32,
        width: f32,
        from: Color,
        to: Color,
        angle_deg: f32,
    ) {
        let a = angle_deg.to_radians();
        self.quad(
            rect,
            from,
            to,
            [0.0; 4],
            [a.sin(), -a.cos()],
            [radius, width, KIND_RING, 0.0],
            TextureId::WHITE,
        );
    }

    pub fn image(&mut self, tex: TextureId, rect: Rect, radius: f32, uv: Rect, tint: Color) {
        self.quad(
            rect,
            tint,
            tint,
            [uv.x, uv.y, uv.right(), uv.bottom()],
            [0.0, 0.0],
            [radius, 0.0, KIND_IMAGE, 0.0],
            tex,
        );
    }

    pub fn image_cover(
        &mut self,
        tex: TextureId,
        tex_size: (u32, u32),
        rect: Rect,
        radius: f32,
        focus: (f32, f32),
        tint: Color,
    ) {
        let uv = cover_uv(tex_size, rect.w / rect.h.max(1.0), focus);
        self.image(tex, rect, radius, uv, tint);
    }

    pub fn image_contain(
        &mut self,
        tex: TextureId,
        tex_size: (u32, u32),
        rect: Rect,
        radius: f32,
        tint: Color,
    ) {
        let placed = contain_rect(tex_size, rect);
        self.image(tex, placed, radius, Rect::new(0.0, 0.0, 1.0, 1.0), tint);
    }

    pub fn image_ops(&self) -> Vec<ImageDraw> {
        self.items
            .iter()
            .filter_map(|i| match i {
                Item::Quad(q, tex) if q.misc[2] == KIND_IMAGE => Some(ImageDraw {
                    tex: *tex,
                    rect: Rect::new(q.rect[0], q.rect[1], q.rect[2], q.rect[3]),
                    uv: Rect::new(q.uv[0], q.uv[1], q.uv[2] - q.uv[0], q.uv[3] - q.uv[1]),
                    radius: q.misc[0],
                }),
                _ => None,
            })
            .collect()
    }

    pub fn image_draws(&self) -> Vec<(TextureId, Rect, Rect)> {
        self.image_ops()
            .into_iter()
            .map(|d| (d.tex, d.rect, d.uv))
            .collect()
    }

    pub fn shine(&mut self, rect: Rect, radius: f32, progress: f32, color: Color) {
        self.quad(
            rect,
            color,
            color,
            [0.0; 4],
            [0.0, 0.0],
            [radius, progress, KIND_SHINE, 0.0],
            TextureId::WHITE,
        );
    }

    pub fn snapshot_backdrop(&mut self) {
        self.items.push(Item::Snapshot);
    }

    pub fn blurred_backdrop(&mut self, rect: Rect, radius: f32, alpha: f32) {
        let (w, h) = (self.width, self.height);
        let uv = Rect::new(0.0, 0.0, 1.0, 1.0);
        let rel = self.xf().rect(rect);
        let uvr = Rect::new(rel.x / w, rel.y / h, rel.w / w, rel.h / h);
        let _ = uv;
        let c = Color::WHITE.alpha(alpha);
        self.quad(
            rect,
            c,
            c,
            [uvr.x, uvr.y, uvr.right(), uvr.bottom()],
            [0.0, 0.0],
            [radius, 0.0, KIND_IMAGE, 0.0],
            TextureId::GLASS,
        );
    }

    pub fn panel_rects(&self) -> Vec<Rect> {
        self.rects_of(KIND_FILL)
    }

    pub fn ring_rects(&self) -> Vec<Rect> {
        self.rects_of(KIND_RING)
    }

    pub fn panel_instances(&self, kind: f32) -> impl Iterator<Item = &Instance> {
        self.items.iter().filter_map(move |i| match i {
            Item::Quad(q, _)
                if q.misc[2] == kind
                    && q.misc[0] > 4.0
                    && q.c0[3] >= 0.05
                    && q.rect[2] > 8.0
                    && q.rect[3] > 24.0
                    && q.rect[2] < self.width * 0.9
                    && q.rect[3] < self.height * 0.9 =>
            {
                Some(q)
            }
            _ => None,
        })
    }

    fn rects_of(&self, kind: f32) -> Vec<Rect> {
        self.panel_instances(kind)
            .map(|q| Rect::new(q.rect[0], q.rect[1], q.rect[2], q.rect[3]))
            .collect()
    }

    pub fn text_runs(&self) -> Vec<String> {
        self.items
            .iter()
            .filter_map(|i| match i {
                Item::Text(t) => Some(t.text.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn text_boxes(&self) -> Vec<(String, f32, f32, f32, f32)> {
        self.items
            .iter()
            .filter_map(|i| match i {
                Item::Text(t) if t.visible() => {
                    let lines = t.style.max_lines.max(1) as f32;
                    let chars = t.text.chars().count() as f32;
                    let want = (chars * t.style.size * 0.55
                        / t.style.max_width.unwrap_or(f32::MAX).max(1.0))
                    .ceil()
                    .max(1.0);
                    let lines = want.min(lines);
                    let w = t
                        .style
                        .max_width
                        .unwrap_or(t.text.chars().count() as f32 * t.style.size * 0.5);
                    let w = w.min(t.text.chars().count() as f32 * t.style.size * 0.55);
                    Some((
                        t.text.clone(),
                        t.x,
                        t.y,
                        w * t.scale,
                        t.style.size * 1.1 * lines * t.scale,
                    ))
                }
                _ => None,
            })
            .collect()
    }

    pub fn text(&mut self, x: f32, y: f32, text: &str, style: TextStyle) {
        if text.is_empty() {
            return;
        }
        let t = self.xf();
        let a = self.alpha_now();
        let mut st = style;
        st.color = st.color.fade(a);
        self.items.push(Item::Text(TextItem {
            text: text.to_string(),
            style: st,
            x: x * t.s + t.tx,
            y: y * t.s + t.ty,
            scale: t.s,
            clip: self.clip(),
        }));
    }
}
