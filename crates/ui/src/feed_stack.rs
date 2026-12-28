use alloc::string::{String, ToString};
use alloc::vec::Vec;

use glass_bench_core::Rect;
use glass_bench_core::motion::{Spring, spring_cfg};
#[cfg(not(feature = "std"))]
use glass_bench_core::prelude::F32Math;
use glass_bench_paint::{Painter, TextAlign, TextureId};

use crate::components::glass;
use crate::input::TextMeasure;
use crate::theme::{Skin, Theme};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FeedImage {
    Texture(TextureId, (u32, u32)),
    Initial,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FeedRowSpec {
    pub image: Option<FeedImage>,
    pub title: String,
    pub body: String,
    pub lifetime: f32,
    pub emphasis: bool,
}

impl FeedRowSpec {
    pub fn new(title: impl Into<String>, body: impl Into<String>, lifetime: f32) -> Self {
        Self {
            image: None,
            title: title.into(),
            body: body.into(),
            lifetime,
            emphasis: false,
        }
    }

    pub fn image(mut self, image: FeedImage) -> Self {
        self.image = Some(image);
        self
    }

    pub fn emphasis(mut self, on: bool) -> Self {
        self.emphasis = on;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedLayout {
    pub area: Rect,
    pub size: f32,
    pub line_h: f32,
    pub pad: f32,
    pub gap: f32,
    pub radius: f32,
    pub row_h: f32,
    pub body_lines: usize,
    pub count: usize,
}

impl FeedLayout {
    pub fn new(theme: &Theme, area: Rect, body_lines: usize, scale: f32) -> Self {
        let t = &theme.type_scale;
        let size = t.hint * scale;
        let line_h = size * t.line_height;
        let pad = theme.toast.pad * scale;
        let gap = theme.spacing.message_gap * scale;
        let body_lines = body_lines.max(1);
        let row_h = line_h * (1 + body_lines) as f32 + pad * 2.0;
        let count = (((area.h + gap) / (row_h + gap)).floor() as usize).max(1);
        Self {
            area,
            size,
            line_h,
            pad,
            gap,
            radius: theme.toast.radius * scale,
            row_h,
            body_lines,
            count,
        }
    }

    pub fn image_side(&self) -> f32 {
        self.row_h - self.pad * 2.0
    }

    pub fn used_height(&self) -> f32 {
        self.count as f32 * (self.row_h + self.gap) - self.gap
    }

    pub fn row_rect(&self, slot: f32) -> Rect {
        let y = self.area.bottom() - (slot + 1.0) * (self.row_h + self.gap) + self.gap;
        Rect::new(self.area.x, y, self.area.w, self.row_h)
    }

    pub fn text_x(&self, has_image: bool) -> f32 {
        let lead = if has_image {
            self.image_side() + self.pad
        } else {
            0.0
        };
        self.area.x + self.pad + lead
    }

    pub fn text_width(&self, has_image: bool) -> f32 {
        let lead = if has_image {
            self.image_side() + self.pad
        } else {
            0.0
        };
        (self.area.w - self.pad * 2.0 - lead).max(1.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FeedRowView {
    pub id: u64,
    pub spec: FeedRowSpec,
    pub slot: f32,
    pub alpha: f32,
    pub leaving: bool,
}

struct Entry {
    id: u64,
    spec: FeedRowSpec,
    age: f32,
    leaving: bool,
    slot: Spring,
    shown: Spring,
}

pub struct FeedStack {
    layout: FeedLayout,
    reduced: bool,
    retain_epsilon: f32,
    next_id: u64,
    rows: Vec<Entry>,
}

impl FeedStack {
    pub fn new(theme: &Theme, layout: FeedLayout) -> Self {
        Self {
            layout,
            reduced: theme.reduced_motion,
            retain_epsilon: theme.feed_stack.retain_epsilon,
            next_id: 1,
            rows: Vec::new(),
        }
    }

    pub fn layout(&self) -> &FeedLayout {
        &self.layout
    }

    pub fn set_layout(&mut self, layout: FeedLayout) {
        self.layout = layout;
    }

    pub fn active(&self) -> usize {
        self.rows.iter().filter(|r| !r.leaving).count()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn is_settled(&self) -> bool {
        self.rows
            .iter()
            .all(|r| r.slot.is_settled() && r.shown.is_settled())
    }

    pub fn push(&mut self, spec: FeedRowSpec) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let mut shown = Spring::new(if self.reduced { 1.0 } else { 0.0 }, spring_cfg::CARD_LIFT);
        shown.set_target(1.0);
        let slot = Spring::new(if self.reduced { 0.0 } else { -1.0 }, spring_cfg::CARD_LIFT);
        self.rows.push(Entry {
            id,
            spec,
            age: 0.0,
            leaving: false,
            slot,
            shown,
        });
        while self.active() > self.layout.count {
            if let Some(r) = self.rows.iter_mut().find(|r| !r.leaving) {
                Self::leave(r);
            }
        }
        self.reflow();
        id
    }

    pub fn dismiss_all(&mut self) {
        for r in &mut self.rows {
            Self::leave(r);
        }
    }

    fn leave(r: &mut Entry) {
        r.leaving = true;
        r.shown.set_target(0.0);
    }

    pub fn views(&self) -> Vec<FeedRowView> {
        self.rows
            .iter()
            .map(|r| FeedRowView {
                id: r.id,
                spec: r.spec.clone(),
                slot: r.slot.value,
                alpha: r.shown.value.clamp(0.0, 1.0),
                leaving: r.leaving,
            })
            .collect()
    }

    pub fn step(&mut self, dt: f32) {
        for r in &mut self.rows {
            r.age += dt;
            if !r.leaving && r.age >= r.spec.lifetime {
                Self::leave(r);
            }
        }
        for r in &mut self.rows {
            if self.reduced {
                let (s, a) = (r.slot.target, r.shown.target);
                r.slot.snap(s);
                r.shown.snap(a);
            } else {
                r.slot.step(dt);
                r.shown.step(dt);
            }
        }
        let before = self.rows.len();
        self.rows.retain(|r| {
            !(r.leaving && r.shown.target == 0.0 && r.shown.value <= self.retain_epsilon)
        });
        self.reflow();
        if self.rows.len() != before && self.reduced {
            for r in &mut self.rows {
                let s = r.slot.target;
                r.slot.snap(s);
            }
        }
    }

    fn reflow(&mut self) {
        for (k, r) in self
            .rows
            .iter_mut()
            .rev()
            .filter(|r| !r.leaving)
            .enumerate()
        {
            r.slot.set_target(k as f32);
            if self.reduced {
                r.slot.snap(k as f32);
            }
        }
    }
}

pub fn ellipsize_to_width(
    m: &mut dyn TextMeasure,
    text: &str,
    size: f32,
    weight: u16,
    avail: f32,
) -> String {
    if m.width(text, size, weight) <= avail {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len();
    while n > 0 {
        let head: String = chars[..n].iter().collect();
        let cut = alloc::format!("{}\u{2026}", head.trim_end());
        if m.width(&cut, size, weight) <= avail {
            return cut;
        }
        n -= 1;
    }
    "\u{2026}".to_string()
}

pub fn feed_body_lines(
    m: &mut dyn TextMeasure,
    text: &str,
    size: f32,
    weight: u16,
    avail: f32,
    max_lines: usize,
) -> Vec<String> {
    let max_lines = max_lines.max(1);
    let ranges = crate::toast::break_lines(m, text, size, weight, avail, max_lines);
    let last = ranges.len().saturating_sub(1);
    ranges
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let line = &text[r.clone()];
            if i == last {
                ellipsize_to_width(m, line, size, weight, avail)
            } else {
                line.to_string()
            }
        })
        .collect()
}

pub fn feed_stack(
    p: &mut Painter,
    skin: &Skin,
    m: &mut dyn TextMeasure,
    views: &[FeedRowView],
    layout: &FeedLayout,
) {
    let m = &mut skin.theme.type_scale.measure(m);
    let t = &skin.theme.type_scale;
    let f = &skin.theme.feed_stack;
    for v in views {
        if v.alpha <= f.alpha_epsilon {
            continue;
        }
        let rect = layout.row_rect(v.slot);
        p.push_alpha(v.alpha);
        glass(p, skin, rect, layout.radius, f.glass_dark);
        if v.spec.emphasis {
            p.ring(
                rect,
                layout.radius,
                (layout.pad * f.ring_ratio).max(1.0),
                skin.theme.accent,
            );
        }
        let has_image = v.spec.image.is_some();
        if let Some(image) = v.spec.image {
            let side = layout.image_side();
            let r = Rect::new(rect.x + layout.pad, rect.y + layout.pad, side, side);
            match image {
                FeedImage::Texture(tex, size) => {
                    p.image_cover(
                        tex,
                        size,
                        r,
                        side * 0.5,
                        (0.5, 0.5),
                        glass_bench_core::Color::new(1.0, 1.0, 1.0, 1.0),
                    );
                }
                FeedImage::Initial => {
                    p.fill(r, side * 0.5, skin.theme.accent.fade(f.initial_fade));
                    let initial: String = v
                        .spec
                        .title
                        .chars()
                        .next()
                        .into_iter()
                        .flat_map(|c| c.to_uppercase())
                        .collect();
                    p.text(
                        r.x,
                        r.y + (r.h - layout.line_h) * 0.5,
                        &initial,
                        t.style(layout.size, t.bold, skin.txt(f.text_alpha))
                            .width(r.w)
                            .lines(1)
                            .align(TextAlign::Center),
                    );
                }
            }
        }
        let tx = layout.text_x(has_image) - layout.area.x + rect.x;
        let tw = layout.text_width(has_image);
        let title = ellipsize_to_width(m, &v.spec.title, layout.size, t.bold, tw);
        let style = |weight: u16, color| {
            let mut st = skin
                .theme
                .type_scale
                .style(layout.size, weight, color)
                .width(tw + f.title_slack)
                .lines(1)
                .align(TextAlign::Left);
            st.line_height = t.line_height;
            st
        };
        p.text(
            tx,
            rect.y + layout.pad,
            &title,
            style(t.bold, skin.theme.accent),
        );
        let lines = feed_body_lines(
            m,
            &v.spec.body,
            layout.size,
            t.medium,
            tw,
            layout.body_lines,
        );
        for (i, line) in lines.iter().enumerate() {
            p.text(
                tx,
                rect.y + layout.pad + layout.line_h * (1 + i) as f32,
                line,
                style(t.medium, skin.txt(f.text_alpha)),
            );
        }
        p.pop_alpha();
    }
}
