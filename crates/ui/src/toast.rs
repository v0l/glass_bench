use glass_bench_core::Rect;
use glass_bench_core::input::Command;
use glass_bench_core::motion::{Spring, SpringConfig};
use glass_bench_core::prelude::*;
use glass_bench_paint::{Painter, TextAlign, TextMeasurer};

use crate::components::glass;
use crate::theme::{Skin, Theme, corner};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastConfig {
    pub max_visible: usize,
    pub duration: f32,
    pub gap: f32,
    pub max_lines: usize,
    pub stiffness: f32,
    pub damping: f32,
}

impl Default for ToastConfig {
    fn default() -> Self {
        Self {
            max_visible: 3,
            duration: 4.0,
            gap: 10.0,
            max_lines: 1,
            stiffness: 260.0,
            damping: 26.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToastSpec {
    pub text: String,
    pub action: Option<String>,
    pub duration: Option<f32>,
}

impl ToastSpec {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            action: None,
            duration: None,
        }
    }

    pub fn action(mut self, label: impl Into<String>) -> Self {
        self.action = Some(label.into());
        self
    }

    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = Some(seconds);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastEvent {
    Dismissed(u64),
    Action(u64),
    Expired(u64),
}

#[derive(Clone, Debug)]
struct Entry {
    id: u64,
    spec: ToastSpec,
    remaining: f32,
    leaving: bool,
    slot: Spring,
    shown: Spring,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToastView {
    pub id: u64,
    pub text: String,
    pub action: Option<String>,
    pub slot: f32,
    pub alpha: f32,
    pub leaving: bool,
}

#[derive(Clone, Debug)]
pub struct ToastStack {
    cfg: ToastConfig,
    reduced: bool,
    next_id: u64,
    queue: Vec<(u64, ToastSpec)>,
    visible: Vec<Entry>,
    events: Vec<ToastEvent>,
}

impl ToastStack {
    pub fn new(theme: &Theme, cfg: ToastConfig) -> Self {
        Self {
            cfg,
            reduced: theme.reduced_motion,
            next_id: 1,
            queue: Vec::new(),
            visible: Vec::new(),
            events: Vec::new(),
        }
    }

    pub fn say(&mut self, text: impl Into<String>) -> u64 {
        self.push(ToastSpec::new(text))
    }

    pub fn push(&mut self, spec: ToastSpec) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.queue.push((id, spec));
        self.promote();
        id
    }

    pub fn queued(&self) -> usize {
        self.queue.len()
    }

    pub fn active(&self) -> usize {
        self.visible.iter().filter(|e| !e.leaving).count()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty() && self.visible.is_empty()
    }

    pub fn is_settled(&self) -> bool {
        self.visible
            .iter()
            .all(|e| e.slot.is_settled() && e.shown.is_settled())
    }

    pub fn views(&self) -> Vec<ToastView> {
        self.visible
            .iter()
            .map(|e| ToastView {
                id: e.id,
                text: e.spec.text.clone(),
                action: e.spec.action.clone(),
                slot: e.slot.value,
                alpha: e.shown.value.clamp(0.0, 1.0),
                leaving: e.leaving,
            })
            .collect()
    }

    pub fn dismiss(&mut self, id: u64) -> bool {
        if let Some(pos) = self.queue.iter().position(|(q, _)| *q == id) {
            self.queue.remove(pos);
            return true;
        }
        let reduced = self.reduced;
        let Some(e) = self.visible.iter_mut().find(|e| e.id == id && !e.leaving) else {
            return false;
        };
        e.leaving = true;
        e.shown.set_target(0.0);
        if reduced {
            e.shown.snap(0.0);
        }
        self.reflow();
        true
    }

    pub fn dismiss_all(&mut self) {
        self.queue.clear();
        let ids: Vec<u64> = self.visible.iter().map(|e| e.id).collect();
        for id in ids {
            self.dismiss(id);
        }
    }

    pub fn take_events(&mut self) -> Vec<ToastEvent> {
        core::mem::take(&mut self.events)
    }

    pub fn step(&mut self, dt: f32) {
        let mut expired = Vec::new();
        for e in self.visible.iter_mut().filter(|e| !e.leaving) {
            e.remaining -= dt;
            if e.remaining <= 0.0 {
                expired.push(e.id);
            }
        }
        for id in expired {
            self.dismiss(id);
            self.events.push(ToastEvent::Expired(id));
        }
        for e in &mut self.visible {
            if self.reduced {
                let (s, a) = (e.slot.target, e.shown.target);
                e.slot.snap(s);
                e.shown.snap(a);
            } else {
                e.slot.step(dt);
                e.shown.step(dt);
            }
        }
        self.visible
            .retain(|e| !(e.leaving && e.shown.value <= 0.001 && e.shown.target == 0.0));
        self.promote();
    }

    pub fn pointer(&mut self, layout: &ToastLayout, cmd: &Command) -> Option<ToastEvent> {
        let Command::Release { at } = cmd else {
            return None;
        };
        let hit = layout
            .items
            .iter()
            .rev()
            .find(|i| i.rect.contains(at.x, at.y))?;
        let id = hit.id;
        let event = match hit.action {
            Some(a) if a.contains(at.x, at.y) => ToastEvent::Action(id),
            _ => ToastEvent::Dismissed(id),
        };
        self.dismiss(id);
        self.events.push(event);
        Some(event)
    }

    fn promote(&mut self) {
        while self.active() < self.cfg.max_visible && !self.queue.is_empty() {
            let (id, spec) = self.queue.remove(0);
            let spring = SpringConfig {
                stiffness: self.cfg.stiffness,
                damping: self.cfg.damping,
            };
            let start = if self.reduced { 0.0 } else { -1.0 };
            let mut e = Entry {
                id,
                remaining: spec.duration.unwrap_or(self.cfg.duration),
                spec,
                leaving: false,
                slot: Spring::new(start, spring),
                shown: Spring::new(if self.reduced { 1.0 } else { 0.0 }, spring),
            };
            e.shown.set_target(1.0);
            self.visible.push(e);
            self.reflow();
        }
    }

    fn reflow(&mut self) {
        for (k, e) in self
            .visible
            .iter_mut()
            .rev()
            .filter(|e| !e.leaving)
            .enumerate()
        {
            let target = k as f32;
            e.slot.set_target(target);
            if self.reduced {
                e.slot.snap(target);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToastItem {
    pub id: u64,
    pub rect: Rect,
    pub action: Option<Rect>,
    pub alpha: f32,
    pub lines: usize,
    pub broken: Vec<core::ops::Range<usize>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToastLayout {
    pub items: Vec<ToastItem>,
    pub height: f32,
}

pub fn toast_height(theme: &Theme) -> f32 {
    let t = &theme.type_scale;
    t.hint * t.line_height + theme.toast.pad * theme.toast.height_pad_factor
}

pub fn measure_toasts_with(
    m: &mut dyn crate::input::TextMeasure,
    s: &Skin,
    views: &[ToastView],
) -> Vec<(f32, f32)> {
    use crate::input::TextMeasure;
    let m = &mut s.theme.type_scale.measure(m);
    let t = &s.theme.type_scale;
    views
        .iter()
        .map(|v| {
            let text = m.width(&v.text, t.hint, t.medium).ceil();
            let action = v
                .action
                .as_ref()
                .map(|a| m.width(a, t.hint, t.bold).ceil())
                .unwrap_or(0.0);
            (text, action)
        })
        .collect()
}

pub fn measure_toasts(r: &mut dyn TextMeasurer, s: &Skin, views: &[ToastView]) -> Vec<(f32, f32)> {
    let t = &s.theme.type_scale;
    let style = t
        .style(t.hint, t.medium, s.txt(s.theme.toast.text_alpha))
        .lines(1);
    let bold = t.style(t.hint, t.bold, s.accent_text()).lines(1);
    views
        .iter()
        .map(|v| {
            let text = r.measure_text(&v.text, &style.width(4000.0)).width.ceil();
            let action = v
                .action
                .as_ref()
                .map(|a| r.measure_text(a, &bold.width(4000.0)).width.ceil())
                .unwrap_or(0.0);
            (text, action)
        })
        .collect()
}

pub fn break_lines(
    m: &mut dyn crate::input::TextMeasure,
    text: &str,
    size: f32,
    weight: u16,
    avail: f32,
    max_lines: usize,
) -> Vec<core::ops::Range<usize>> {
    let max_lines = max_lines.max(1);
    let mut lines: Vec<core::ops::Range<usize>> = Vec::with_capacity(max_lines.min(8));
    let mut open: Option<usize> = None;
    let mut end = 0;
    for word in text.split_whitespace() {
        let word_start = word.as_ptr() as usize - text.as_ptr() as usize;
        let word_end = word_start + word.len();
        if let Some(start) = open.take_if(|_| text[end..word_start].contains('\n')) {
            lines.push(start..end);
        }
        let line_start = open.unwrap_or(word_start);
        if m.width(&text[line_start..word_end], size, weight) <= avail {
            open = Some(line_start);
            end = word_end;
            continue;
        }
        if let Some(start) = open.take() {
            lines.push(start..end);
        }
        let mut piece = word_start;
        for (offset, ch) in word.char_indices() {
            let at = word_start + offset;
            let next = at + ch.len_utf8();
            if at > piece && m.width(&text[piece..next], size, weight) > avail {
                lines.push(piece..at);
                piece = at;
            }
        }
        open = Some(piece);
        end = word_end;
    }
    if let Some(start) = open {
        lines.push(start..end);
    }
    if lines.is_empty() {
        lines.push(0..0);
    }
    if lines.len() > max_lines {
        let from = lines[max_lines - 1].start;
        let to = lines[lines.len() - 1].end;
        lines.truncate(max_lines - 1);
        lines.push(from..to);
    }
    lines
}

pub fn layout_toasts(
    theme: &Theme,
    cfg: &ToastConfig,
    views: &[ToastView],
    measures: &[(f32, f32)],
    bounds: Rect,
) -> ToastLayout {
    layout_inner(theme, cfg, views, measures, bounds, None)
}

pub fn layout_toasts_broken(
    m: &mut dyn crate::input::TextMeasure,
    skin: &Skin,
    cfg: &ToastConfig,
    views: &[ToastView],
    measures: &[(f32, f32)],
    bounds: Rect,
) -> ToastLayout {
    layout_inner(&skin.theme, cfg, views, measures, bounds, Some(m))
}

fn layout_inner(
    theme: &Theme,
    cfg: &ToastConfig,
    views: &[ToastView],
    measures: &[(f32, f32)],
    bounds: Rect,
    mut breaker: Option<&mut dyn crate::input::TextMeasure>,
) -> ToastLayout {
    let pad = theme.toast.pad;
    let h = toast_height(theme);
    let line_h = theme.type_scale.hint * theme.type_scale.line_height;
    let max_lines = cfg.max_lines.max(1);
    let mut sized = Vec::with_capacity(views.len());
    for (v, (tw, aw)) in views.iter().zip(measures) {
        let action_w = if v.action.is_some() {
            aw + pad * theme.toast.action_pad_factor
        } else {
            0.0
        };
        let widest = (bounds.w * 0.5).max(bounds.w.min(theme.spacing.toast_max_w));
        let w = (tw + pad * 2.0 + action_w).min(widest);
        let avail = (w - pad * 2.0 - action_w).max(1.0);
        let (lines, broken) = match breaker.as_deref_mut() {
            Some(m) if *tw > avail => {
                let t = &theme.type_scale;
                let b = break_lines(
                    &mut t.measure(m),
                    &v.text,
                    t.hint,
                    t.medium,
                    avail,
                    max_lines,
                );
                (b.len(), b)
            }
            Some(_) => (1, Vec::new()),
            None if *tw > avail => (
                ((tw * theme.toast.wrap_slack / avail).ceil() as usize).clamp(1, max_lines),
                Vec::new(),
            ),
            None => (1, Vec::new()),
        };
        let item_h = h + (lines - 1) as f32 * line_h;
        sized.push((w, item_h, lines, broken));
    }
    let mut order: Vec<usize> = (0..views.len()).collect();
    order.sort_by(|a, b| views[*a].slot.total_cmp(&views[*b].slot));
    let mut cum = vec![0.0_f32];
    for i in &order {
        let last = *cum.last().unwrap_or(&0.0);
        cum.push(last + sized[*i].1 + cfg.gap);
    }
    let mut items = Vec::with_capacity(views.len());
    for (i, (v, (_, aw))) in views.iter().zip(measures).enumerate() {
        let (w, item_h, lines) = (sized[i].0, sized[i].1, sized[i].2);
        let broken = core::mem::take(&mut sized[i].3);
        let offset = if v.slot < 0.0 {
            v.slot * (item_h + cfg.gap)
        } else {
            let k = (v.slot.floor() as usize).min(cum.len() - 2);
            let frac = v.slot - k as f32;
            cum[k] + (cum[k + 1] - cum[k]) * frac
        };
        let x = bounds.x + (bounds.w - w) * 0.5;
        let y = bounds.bottom() - pad * 2.0 - item_h - offset;
        let rect = Rect::new(x, y, w, item_h);
        let action = v.action.as_ref().map(|_| {
            Rect::new(
                rect.right() - aw - pad * theme.toast.action_pad_factor,
                y,
                aw + pad * theme.toast.action_pad_factor,
                item_h,
            )
        });
        items.push(ToastItem {
            id: v.id,
            rect,
            action,
            alpha: v.alpha,
            lines,
            broken,
        });
    }
    ToastLayout { items, height: h }
}

pub fn toast_stack(p: &mut Painter, s: &Skin, views: &[ToastView], layout: &ToastLayout) {
    let t = &s.theme.type_scale;
    let pad = s.theme.toast.pad;
    let line_h = t.hint * t.line_height;
    for (v, item) in views.iter().zip(&layout.items) {
        let rect = item.rect;
        let lines = item.lines.max(1);
        p.push_alpha(item.alpha);
        let pill = (layout.height * 0.5).min(rect.h * 0.5);
        let radius = corner(s.theme.toast.radius, pill).min(rect.h * 0.5);
        glass(p, s, rect, radius, s.theme.toast.glass_alpha);
        let ty = rect.y + (rect.h - line_h * lines as f32) * 0.5;
        let text_w = rect.w - pad * 2.0 - item.action.map(|a| a.w).unwrap_or(0.0);
        if item.broken.is_empty() {
            p.text(
                rect.x + pad,
                ty,
                &v.text,
                t.style(t.hint, t.medium, s.txt(s.theme.toast.text_alpha))
                    .width(text_w.max(0.0) + if lines == 1 { 4.0 } else { 0.0 })
                    .lines(lines)
                    .align(TextAlign::Left),
            );
        } else {
            for (k, range) in item.broken.iter().enumerate() {
                let line = &v.text[range.clone()];
                p.text(
                    rect.x + pad,
                    ty + k as f32 * line_h,
                    line,
                    t.style(t.hint, t.medium, s.txt(s.theme.toast.text_alpha))
                        .width(text_w.max(0.0) + s.theme.toast.text_slack)
                        .lines(1)
                        .align(TextAlign::Left),
                );
            }
        }
        if let (Some(label), Some(a)) = (&v.action, item.action) {
            p.text(
                a.x + pad * 0.5,
                rect.y + (rect.h - line_h) * 0.5,
                label,
                t.style(t.hint, t.bold, s.accent_text())
                    .width(a.w)
                    .lines(1)
                    .align(TextAlign::Left),
            );
        }
        p.pop_alpha();
    }
}
