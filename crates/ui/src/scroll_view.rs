use glass_bench_core::Rect;
use glass_bench_core::gestures::Gesture;
use glass_bench_core::motion::SpringConfig;
use glass_bench_core::scroll::{
    Axis, FocusVia, ScrollConfig, ScrollKey, ScrollSnapshot, ScrollSource, ScrollTarget, Scroller,
    TimedGlide,
};
use glass_bench_paint::Painter;

use crate::theme::{ListTokens, Skin, Theme, read_default_theme};

pub trait ScrollOffset {
    fn offset(&self) -> f32;
    fn bar_alpha(&self) -> f32;
}

#[derive(Clone, Debug)]
pub struct ScrollController {
    scroller: Scroller,
    axis: Axis,
    tokens: ListTokens,
    now: f32,
    idle: f32,
    capturing: bool,
}

impl ScrollController {
    pub fn new(theme: &Theme, axis: Axis) -> Self {
        let cfg = ScrollConfig {
            glide: SpringConfig {
                stiffness: theme.list.glide_stiffness,
                damping: theme.list.glide_damping,
            },
            reduced: theme.reduced_motion,
            ..ScrollConfig::default()
        };
        Self {
            scroller: Scroller::new(cfg),
            axis,
            tokens: theme.list,
            now: 0.0,
            idle: f32::INFINITY,
            capturing: false,
        }
    }

    pub fn anchored(mut self, anchor: f32) -> Self {
        let mut cfg = *self.scroller.config();
        cfg.target = ScrollTarget::new(anchor);
        let (c, v) = (self.scroller.content(), self.scroller.viewport());
        self.scroller = Scroller::new(cfg);
        self.scroller.set_extent(c, v);
        self
    }

    pub fn timed_glide(mut self, timed: Option<TimedGlide>) -> Self {
        self.scroller.set_timed_glide(timed);
        self
    }

    pub fn scroll_to_with(&mut self, to: f32, timed: Option<TimedGlide>) {
        self.idle = 0.0;
        self.scroller.scroll_to_with(to, timed);
    }

    pub fn axis(&self) -> Axis {
        self.axis
    }

    pub fn scroller(&self) -> &Scroller {
        &self.scroller
    }

    pub fn scroller_mut(&mut self) -> &mut Scroller {
        self.idle = 0.0;
        &mut self.scroller
    }

    pub fn set_extent(&mut self, content: f32, viewport: f32) {
        self.scroller.set_extent(content, viewport);
    }

    pub fn is_moving(&self) -> bool {
        self.scroller.is_moving()
    }

    pub fn snapshot(&self) -> ScrollSnapshot {
        self.scroller.snapshot()
    }

    pub fn restore(&mut self, s: ScrollSnapshot) {
        self.scroller.restore(s);
    }

    pub fn focus_item(&mut self, start: f32, size: f32, via: FocusVia) -> bool {
        self.idle = 0.0;
        self.scroller.focus_item(start, size, via)
    }

    pub fn follow_row(&mut self, top: f32, row_h: f32, via: FocusVia) -> bool {
        self.focus_item(top, row_h, via)
    }

    pub fn fling(&mut self, velocity: f32) -> bool {
        self.idle = 0.0;
        self.scroller.fling(velocity)
    }

    pub fn key(&mut self, key: ScrollKey, line: f32) -> bool {
        self.idle = 0.0;
        self.scroller.scroll_key(key, line)
    }

    pub fn gesture(&mut self, g: &Gesture, area: Rect) -> bool {
        let pick = |dx: f32, dy: f32| match self.axis {
            Axis::Vertical => dy,
            Axis::Horizontal => dx,
        };
        match *g {
            Gesture::Wheel { dx, dy, at } if area.contains(at.x, at.y) => {
                let d = pick(dx, dy);
                if d == 0.0 {
                    return false;
                }
                self.idle = 0.0;
                self.scroller.scroll_by(ScrollSource::Wheel, d);
                true
            }
            Gesture::DragStart { at, axis } if area.contains(at.x, at.y) && axis == self.axis => {
                self.capturing = true;
                self.idle = 0.0;
                self.scroller.drag_start();
                true
            }
            Gesture::Drag { dx, dy, .. } if self.capturing => {
                self.idle = 0.0;
                self.scroller.drag_move(pick(dx, dy), self.now);
                true
            }
            Gesture::DragEnd { cancelled, .. } if self.capturing => {
                self.capturing = false;
                if cancelled {
                    self.scroller.drag_cancel();
                } else {
                    self.scroller.drag_end(self.now);
                }
                true
            }
            _ => false,
        }
    }

    pub fn captures(&self) -> bool {
        self.capturing
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        self.now += dt;
        self.scroller.step(dt);
        if self.scroller.is_moving() {
            self.idle = 0.0;
        } else {
            self.idle += dt;
        }
    }
}

impl ScrollOffset for ScrollController {
    fn offset(&self) -> f32 {
        self.scroller.display_offset()
    }

    fn bar_alpha(&self) -> f32 {
        if self.scroller.max() <= 0.0 {
            return 0.0;
        }
        bar_fade(&self.tokens, self.idle)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollViewStyle {
    pub fade: f32,
    pub bar: bool,
}

impl ScrollViewStyle {
    pub fn themed(theme: &Theme) -> Self {
        Self {
            fade: theme.scroll_view.fade,
            bar: true,
        }
    }
}

impl Default for ScrollViewStyle {
    fn default() -> Self {
        read_default_theme(Self::themed)
    }
}

pub fn content_rect(area: Rect, axis: Axis, content: f32, offset: f32) -> Rect {
    match axis {
        Axis::Vertical => Rect::new(area.x, area.y - offset, area.w, content),
        Axis::Horizontal => Rect::new(area.x - offset, area.y, content, area.h),
    }
}

pub fn scroll_view(
    p: &mut Painter,
    s: &Skin,
    area: Rect,
    ctl: &ScrollController,
    style: ScrollViewStyle,
    paint: impl FnOnce(&mut Painter, Rect),
) {
    let sc = ctl.scroller();
    let axis = ctl.axis();
    let offset = ctl.offset();
    p.push_clip(s.theme.ring_room(area));
    paint(p, content_rect(area, axis, sc.content(), offset));
    if style.fade > 0.0 && sc.max() > 0.0 {
        edge_fades(p, s, area, axis, sc.offset(), sc.max(), style.fade);
    }
    p.pop_clip();
    if style.bar {
        let a = ctl.bar_alpha();
        if a > 0.0 {
            scroll_bar(p, s, area, axis, sc, a);
        }
    }
}

pub fn edge_fades(
    p: &mut Painter,
    s: &Skin,
    area: Rect,
    axis: Axis,
    off: f32,
    max: f32,
    fade: f32,
) {
    let solid = s.theme.ink.alpha(0.0);
    let edge = s.theme.ink.alpha(s.theme.scroll_view.edge_alpha);
    let k_start = (off / fade).clamp(0.0, 1.0);
    let k_end = ((max - off) / fade).clamp(0.0, 1.0);
    match axis {
        Axis::Vertical => {
            let top = Rect::new(area.x, area.y, area.w, fade);
            let bot = Rect::new(area.x, area.bottom() - fade, area.w, fade);
            p.gradient(top, 0.0, edge.fade(k_start), solid, 180.0);
            p.gradient(bot, 0.0, solid, edge.fade(k_end), 180.0);
        }
        Axis::Horizontal => {
            let l = Rect::new(area.x, area.y, fade, area.h);
            let r = Rect::new(area.right() - fade, area.y, fade, area.h);
            p.gradient(l, 0.0, edge.fade(k_start), solid, 90.0);
            p.gradient(r, 0.0, solid, edge.fade(k_end), 90.0);
        }
    }
}

pub fn bar_fade(t: &ListTokens, idle: f32) -> f32 {
    (1.0 - (idle - t.bar_hold) / t.bar_fade).clamp(0.0, 1.0)
}

pub fn scroll_bar(p: &mut Painter, s: &Skin, area: Rect, axis: Axis, sc: &Scroller, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let t = &s.theme.list;
    let track = match axis {
        Axis::Vertical => area.h,
        Axis::Horizontal => area.w,
    };
    let Some((at, len)) = sc.thumb(track, t.min_thumb) else {
        return;
    };
    let rect = match axis {
        Axis::Vertical => Rect::new(
            area.right() - t.bar_inset - t.bar_width,
            area.y + at,
            t.bar_width,
            len,
        ),
        Axis::Horizontal => Rect::new(
            area.x + at,
            area.bottom() - t.bar_inset - t.bar_width,
            len,
            t.bar_width,
        ),
    };
    p.fill(rect, t.bar_width * 0.5, s.paper(t.bar_alpha * alpha));
}
