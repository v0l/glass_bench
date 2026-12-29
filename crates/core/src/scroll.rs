use crate::motion::{Ease, Spring, SpringConfig, Tween};
use crate::prelude::*;

const REST_PX: f32 = 0.05;
const REST_PX_PER_S: f32 = 1.0;
const WHEEL_QUIET_SECS: f32 = 0.15;
const WHEEL_PAGE_DP: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollSource {
    Wheel,
    TouchDrag,
    Keyboard,
    Hover,
}

impl ScrollSource {
    pub fn may_scroll(self) -> bool {
        !matches!(self, ScrollSource::Hover)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusVia {
    Key,
    Tap,
    Hover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollKey {
    Line(i32),
    Page(i32),
    Start,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollTarget {
    anchor: f32,
}

impl Default for ScrollTarget {
    fn default() -> Self {
        Self { anchor: 0.35 }
    }
}

impl ScrollTarget {
    pub fn new(anchor: f32) -> Self {
        Self {
            anchor: anchor.clamp(0.0, 1.0),
        }
    }

    pub fn anchor(&self) -> f32 {
        self.anchor
    }

    pub fn trailing_for(&self, last_size: f32, viewport: f32) -> f32 {
        (viewport * (1.0 - self.anchor) - last_size * 0.5).max(0.0)
    }

    pub fn offset_for(&self, start: f32, size: f32, content: f32, viewport: f32) -> f32 {
        self.offset_for_insets(start, size, content, viewport, ScrollInsets::default())
    }

    pub fn offset_for_insets(
        &self,
        start: f32,
        size: f32,
        content: f32,
        viewport: f32,
        insets: ScrollInsets,
    ) -> f32 {
        let max = insets.max(content, viewport);
        let wanted = start + size * 0.5 - self.anchor * viewport;
        fit(wanted, start, size, viewport, max, insets.leading)
    }

    pub fn reveal_for(
        &self,
        current: f32,
        start: f32,
        size: f32,
        content: f32,
        viewport: f32,
    ) -> f32 {
        let max = (content - viewport).max(0.0);
        let wanted = if start < current {
            start
        } else if start + size > current + viewport {
            start + size - viewport
        } else {
            current
        };
        fit(wanted, start, size, viewport, max, 0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ScrollInsets {
    pub leading: f32,
    pub trailing: f32,
    pub end_room_when_short: bool,
}

impl ScrollInsets {
    pub fn max(&self, content: f32, viewport: f32) -> f32 {
        if content > viewport || self.end_room_when_short {
            (content - viewport + self.trailing.max(0.0)).max(0.0)
        } else {
            0.0
        }
    }
}

fn fit(wanted: f32, start: f32, size: f32, viewport: f32, max: f32, leading: f32) -> f32 {
    let lo = (start + size - viewport).max(0.0);
    let hi = (start - leading.max(0.0)).min(max).max(0.0);
    let v = if lo <= hi {
        wanted.clamp(lo, hi)
    } else {
        start.clamp(0.0, max)
    };
    v.clamp(0.0, max)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimedGlide {
    pub duration: f32,
    pub ease: Ease,
}

impl TimedGlide {
    pub fn new(duration: f32, ease: Ease) -> Self {
        Self { duration, ease }
    }

    pub fn ease_out(duration: f32) -> Self {
        Self::new(duration, Ease::OutCubic)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollConfig {
    pub target: ScrollTarget,
    pub timed: Option<TimedGlide>,
    pub glide: SpringConfig,
    pub fling: SpringConfig,
    pub snap_back: SpringConfig,
    pub overscroll: f32,
    pub fling_min: f32,
    pub velocity_window: f32,
    pub reduced: bool,
    pub insets: ScrollInsets,
}

impl Default for ScrollConfig {
    fn default() -> Self {
        Self {
            target: ScrollTarget::default(),
            timed: None,
            glide: SpringConfig {
                stiffness: 320.0,
                damping: 36.0,
            },
            fling: SpringConfig {
                stiffness: 36.0,
                damping: 12.0,
            },
            snap_back: SpringConfig {
                stiffness: 260.0,
                damping: 32.0,
            },
            overscroll: 0.12,
            fling_min: 0.4,
            velocity_window: 0.1,
            reduced: false,
            insets: ScrollInsets::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollSnapshot {
    pub offset: f32,
}

#[derive(Clone, Copy, Debug)]
struct PageWheel {
    travel: f32,
    last: f32,
    quiet: f32,
}

impl Default for PageWheel {
    fn default() -> Self {
        Self {
            travel: 0.0,
            last: 0.0,
            quiet: f32::INFINITY,
        }
    }
}

impl PageWheel {
    fn turn(&mut self, delta: f32, settled: bool) -> i32 {
        let fresh = self.quiet >= WHEEL_QUIET_SECS || delta * self.last < 0.0;
        let coasting = !fresh && delta.abs() < self.last.abs();
        self.quiet = 0.0;
        self.last = delta;
        if fresh {
            self.travel = 0.0;
        }
        if !settled || coasting {
            return 0;
        }
        self.travel += delta;
        if self.travel.abs() < WHEEL_PAGE_DP {
            return 0;
        }
        let step = self.travel.signum() as i32;
        self.travel = 0.0;
        step
    }
}

#[derive(Clone, Debug)]
pub struct Scroller {
    cfg: ScrollConfig,
    content: f32,
    viewport: f32,
    offset: f32,
    glide: Option<Spring>,
    timed: Option<Tween>,
    dragging: bool,
    pull: f32,
    over: Spring,
    samples: Vec<(f32, f32)>,
    drag_total: f32,
    page: Option<f32>,
    drag_page: usize,
    wheel: PageWheel,
}

impl Scroller {
    pub fn new(cfg: ScrollConfig) -> Self {
        Self {
            cfg,
            content: 0.0,
            viewport: 0.0,
            offset: 0.0,
            glide: None,
            timed: None,
            dragging: false,
            pull: 0.0,
            over: Spring::new(0.0, cfg.snap_back),
            samples: Vec::new(),
            drag_total: 0.0,
            page: None,
            drag_page: 0,
            wheel: PageWheel::default(),
        }
    }

    pub fn set_page(&mut self, pitch: Option<f32>) {
        let pitch = pitch.filter(|p| *p > 0.0);
        if pitch == self.page {
            return;
        }
        let kept = self.page_index();
        self.page = pitch;
        if let (Some(index), Some(p)) = (kept, pitch) {
            self.glide = None;
            self.timed = None;
            self.offset = index as f32 * p;
        }
    }

    pub fn page_index(&self) -> Option<usize> {
        self.page.map(|p| (self.target() / p).round() as usize)
    }

    pub fn page_to(&mut self, index: usize) -> bool {
        let Some(p) = self.page else { return false };
        let to = (index as f32 * p).min(self.max());
        let moved = to != self.target();
        self.scroll_to(to);
        moved
    }

    pub fn page_by(&mut self, pages: i32) -> bool {
        let Some(at) = self.page_index() else {
            return false;
        };
        self.page_to(at.saturating_add_signed(pages as isize))
    }

    pub fn start_at(&mut self, offset: f32) {
        self.set_extent(offset + self.viewport, self.viewport);
        self.restore(ScrollSnapshot { offset });
    }

    pub fn config(&self) -> &ScrollConfig {
        &self.cfg
    }

    pub fn set_target(&mut self, target: ScrollTarget) {
        if self.cfg.target != target {
            self.cfg.target = target;
        }
    }

    pub fn set_timed_glide(&mut self, timed: Option<TimedGlide>) {
        self.cfg.timed = timed;
    }

    pub fn set_reduced(&mut self, on: bool) {
        self.cfg.reduced = on;
        if on {
            self.glide = None;
            self.timed = None;
            self.pull = 0.0;
            self.over.snap(0.0);
        }
    }

    pub fn set_insets(&mut self, leading: f32, trailing: f32) {
        self.cfg.insets.leading = leading.max(0.0);
        self.cfg.insets.trailing = trailing.max(0.0);
        self.reclamp();
    }

    pub fn set_end_room_when_short(&mut self, on: bool) {
        self.cfg.insets.end_room_when_short = on;
        self.reclamp();
    }

    pub fn set_extent(&mut self, content: f32, viewport: f32) {
        self.content = content.max(0.0);
        self.viewport = viewport.max(0.0);
        self.reclamp();
    }

    fn reclamp(&mut self) {
        let max = self.max();
        self.offset = self.offset.clamp(0.0, max);
        if let Some(g) = &mut self.glide {
            g.target = g.target.clamp(0.0, max);
        }
        if let Some(t) = &mut self.timed
            && t.target() > max
        {
            t.retarget(max, 0.0, Ease::Linear);
        }
    }

    pub fn content(&self) -> f32 {
        self.content
    }

    pub fn viewport(&self) -> f32 {
        self.viewport
    }

    pub fn max(&self) -> f32 {
        match self.page {
            Some(p) => ((self.content / p).round() - 1.0).max(0.0) * p,
            None => self.cfg.insets.max(self.content, self.viewport),
        }
    }

    pub fn offset(&self) -> f32 {
        self.offset
    }

    pub fn overscroll(&self) -> f32 {
        self.over.value
    }

    pub fn display_offset(&self) -> f32 {
        self.offset + self.over.value
    }

    pub fn target(&self) -> f32 {
        if let Some(t) = &self.timed {
            return t.target();
        }
        self.glide.map(|g| g.target).unwrap_or(self.offset)
    }

    pub fn is_moving(&self) -> bool {
        self.glide.is_some() || self.timed.is_some() || !self.over.is_settled() || self.dragging
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    pub fn snapshot(&self) -> ScrollSnapshot {
        ScrollSnapshot {
            offset: self.target(),
        }
    }

    pub fn restore(&mut self, s: ScrollSnapshot) {
        self.glide = None;
        self.timed = None;
        self.pull = 0.0;
        self.over.snap(0.0);
        self.offset = s.offset.clamp(0.0, self.max());
    }

    pub fn scroll_by(&mut self, source: ScrollSource, delta: f32) -> bool {
        if !source.may_scroll() || self.max() <= 0.0 {
            return false;
        }
        if self.page.is_some() {
            let settled = self.glide.is_none() && self.timed.is_none();
            return match self.wheel.turn(delta, settled) {
                0 => false,
                step => self.page_by(step),
            };
        }
        self.glide = None;
        self.timed = None;
        let before = self.offset;
        self.offset = (self.offset + delta).clamp(0.0, self.max());
        self.offset != before
    }

    pub fn scroll_key(&mut self, key: ScrollKey, line: f32) -> bool {
        let page = (self.viewport - line).max(line);
        let base = self.target();
        let to = match key {
            ScrollKey::Line(n) => base + line * n as f32,
            ScrollKey::Page(n) => base + page * n as f32,
            ScrollKey::Start => 0.0,
            ScrollKey::End => self.max(),
        };
        let to = to.clamp(0.0, self.max());
        let moved = to != base;
        self.scroll_to(to);
        moved
    }

    pub fn scroll_to(&mut self, to: f32) {
        self.scroll_to_with(to, self.cfg.timed);
    }

    pub fn scroll_to_with(&mut self, to: f32, timed: Option<TimedGlide>) {
        let to = to.clamp(0.0, self.max());
        if self.cfg.reduced {
            self.glide = None;
            self.timed = None;
            self.offset = to;
            return;
        }
        if let Some(tg) = timed {
            self.glide = None;
            if to == self.offset && self.timed.is_none() {
                return;
            }
            let mut t = self.timed.unwrap_or_else(|| Tween::new(self.offset));
            t.retarget(to, tg.duration, tg.ease);
            self.timed = Some(t);
            return;
        }
        if let Some(t) = self.timed.take() {
            self.offset = t.value().clamp(0.0, self.max());
        }
        match &mut self.glide {
            Some(g) => g.set_target(to),
            None => {
                if to == self.offset {
                    return;
                }
                let mut g = Spring::new(self.offset, self.cfg.glide);
                g.set_target(to);
                self.glide = Some(g);
            }
        }
    }

    pub fn focus_item(&mut self, start: f32, size: f32, via: FocusVia) -> bool {
        if self.page.is_some() {
            return false;
        }
        let to = match via {
            FocusVia::Hover => return false,
            FocusVia::Key => self.cfg.target.offset_for_insets(
                start,
                size,
                self.content,
                self.viewport,
                self.cfg.insets,
            ),
            FocusVia::Tap => {
                self.cfg
                    .target
                    .reveal_for(self.target(), start, size, self.content, self.viewport)
            }
        };
        let moved = to != self.target();
        self.scroll_to(to);
        moved
    }

    pub fn drag_start(&mut self) {
        self.drag_page = self.page_index().unwrap_or(0);
        self.dragging = true;
        self.glide = None;
        self.timed = None;
        self.samples.clear();
        self.drag_total = 0.0;
        self.pull = 0.0;
        self.over.snap(0.0);
    }

    pub fn drag_move(&mut self, delta: f32, now: f32) {
        if !self.dragging {
            self.drag_start();
        }
        let max = self.max();
        let cap = self.viewport * self.cfg.overscroll;
        let allowed = !self.cfg.reduced && cap > 0.0 && max > 0.0;
        let mut delta = delta;
        if self.pull != 0.0 && delta * self.pull < 0.0 {
            let next = self.pull + delta;
            if next * self.pull > 0.0 {
                self.pull = next;
                delta = 0.0;
            } else {
                self.pull = 0.0;
                delta = next;
            }
        }
        let wanted = self.offset + delta;
        self.offset = wanted.clamp(0.0, max);
        if let Some(p) = self.page {
            let from = self.drag_page as f32 * p;
            self.offset = self.offset.clamp((from - p).max(0.0), (from + p).min(max));
        }
        if allowed {
            self.pull += wanted - self.offset;
        } else {
            self.pull = 0.0;
        }
        self.over.snap(band(self.pull, cap));
        self.drag_total += delta;
        self.samples.push((now, self.offset + self.over.value));
        self.samples
            .retain(|s| now - s.0 <= self.cfg.velocity_window);
    }

    pub fn drag_end(&mut self, now: f32) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        let v = self.release_velocity(now);
        self.samples.clear();
        if self.pull != 0.0 {
            self.pull = 0.0;
            self.over.velocity = 0.0;
            self.over.set_target(0.0);
            return;
        }
        if let Some(p) = self.page {
            self.page_to(self.landing_page(p, v));
            return;
        }
        self.fling(v);
    }

    fn landing_page(&self, pitch: f32, velocity: f32) -> usize {
        let moved = self.offset - self.drag_page as f32 * pitch;
        let flung = velocity.abs() >= self.cfg.fling_min * self.viewport;
        let step = if flung && velocity * moved > 0.0 {
            moved.signum() as isize
        } else if flung {
            0
        } else {
            (moved / pitch).round() as isize
        };
        self.drag_page.saturating_add_signed(step)
    }

    pub fn drag_cancel(&mut self) {
        self.samples.clear();
        self.drag_end(0.0);
    }

    pub fn fling(&mut self, velocity: f32) -> bool {
        let slow = velocity.abs() < self.cfg.fling_min * self.viewport;
        if self.cfg.reduced || !velocity.is_finite() || slow {
            return false;
        }
        let omega = self.cfg.fling.stiffness.sqrt();
        let to = (self.offset + velocity / omega).clamp(0.0, self.max());
        if to == self.offset {
            return false;
        }
        self.timed = None;
        let mut g = Spring::new(self.offset, self.cfg.fling);
        g.velocity = velocity;
        g.set_target(to);
        self.glide = Some(g);
        true
    }

    fn release_velocity(&self, now: f32) -> f32 {
        let recent: Vec<&(f32, f32)> = self
            .samples
            .iter()
            .filter(|s| now - s.0 <= self.cfg.velocity_window)
            .collect();
        match (recent.first(), recent.last()) {
            (Some(a), Some(b)) if b.0 > a.0 => (b.1 - a.1) / (b.0 - a.0),
            _ => 0.0,
        }
    }

    pub fn step(&mut self, dt: f32) {
        let max = self.max();
        self.wheel.quiet += dt;
        if let Some(t) = &mut self.timed {
            t.step(dt);
            self.offset = t.value().clamp(0.0, max);
            if t.is_done() {
                self.offset = t.target().clamp(0.0, max);
                self.timed = None;
            }
        }
        if let Some(g) = &mut self.glide {
            g.step(dt);
            self.offset = g.value.clamp(0.0, max);
            if g.is_settled()
                || (g.value - g.target).abs() < REST_PX && g.velocity.abs() < REST_PX_PER_S
                || (g.value != self.offset && g.target == self.offset)
            {
                self.offset = g.target.clamp(0.0, max);
                self.glide = None;
            }
        }
        if !self.dragging {
            self.over.step(dt);
        }
    }

    pub fn thumb(&self, track: f32, min_thumb: f32) -> Option<(f32, f32)> {
        if self.max() <= 0.0 || self.viewport <= 0.0 || track <= 0.0 {
            return None;
        }
        let len = (track * self.viewport / (self.content + self.cfg.insets.trailing))
            .clamp(min_thumb.min(track), track);
        let frac = (self.offset / self.max()).clamp(0.0, 1.0);
        Some(((track - len) * frac, len))
    }
}

fn band(pull: f32, cap: f32) -> f32 {
    if cap <= 0.0 || pull == 0.0 {
        return 0.0;
    }
    let k = pull.abs() / cap;
    pull.signum() * cap * (1.0 - 1.0 / (k * 0.55 + 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: f32 = 50.0;

    fn scroller(rows: usize, viewport: f32) -> Scroller {
        let mut s = Scroller::new(ScrollConfig::default());
        s.set_extent(rows as f32 * ROW, viewport);
        s
    }

    #[test]
    fn a_new_anchor_moves_where_focus_lands() {
        let mut low = scroller(40, 400.0);
        let mut high = scroller(40, 400.0);
        high.set_target(ScrollTarget::new(0.8));
        low.set_target(ScrollTarget::new(0.2));
        low.focus_item(1000.0, ROW, FocusVia::Key);
        high.focus_item(1000.0, ROW, FocusVia::Key);
        settle(&mut low);
        settle(&mut high);
        assert!(low.offset() > high.offset());
    }

    fn settle(s: &mut Scroller) {
        for _ in 0..600 {
            s.step(1.0 / 60.0);
        }
    }

    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    fn pager(pages: usize) -> Scroller {
        let mut s = Scroller::new(ScrollConfig::default());
        s.set_page(Some(720.0));
        s.set_extent(pages as f32 * 720.0 - 16.0, 744.0);
        s
    }

    #[test]
    fn a_wheel_notch_turns_one_page_and_waits_for_the_slide() {
        let mut s = pager(5);
        assert!(s.scroll_by(ScrollSource::Wheel, 80.0));
        s.step(1.0 / 60.0);
        assert!(!s.scroll_by(ScrollSource::Wheel, 80.0));
        settle(&mut s);
        assert_eq!(s.offset(), 720.0);
        assert!(s.scroll_by(ScrollSource::Wheel, 80.0));
        settle(&mut s);
        assert_eq!(s.page_index(), Some(2));
        assert!(s.scroll_by(ScrollSource::Wheel, -80.0));
        settle(&mut s);
        assert_eq!(s.page_index(), Some(1));
    }

    #[test]
    fn the_coasting_tail_of_a_touchpad_swipe_turns_one_page() {
        let mut s = pager(5);
        let mut delta = 60.0;
        while delta > 0.1 {
            s.scroll_by(ScrollSource::Wheel, delta);
            s.step(1.0 / 60.0);
            delta *= 0.97;
        }
        settle(&mut s);
        assert_eq!(s.page_index(), Some(1));
    }

    #[test]
    fn a_drag_lands_on_the_next_page_by_distance_or_by_a_flick() {
        let drag = |step: f32, moves: usize, hold: bool| {
            let mut s = pager(5);
            s.page_to(2);
            settle(&mut s);
            s.drag_start();
            for i in 0..moves {
                s.drag_move(step, i as f32 / 60.0);
            }
            s.drag_end(moves as f32 / 60.0 + if hold { 1.0 } else { 0.0 });
            settle(&mut s);
            assert_eq!(s.offset() % 720.0, 0.0);
            s.page_index()
        };
        assert_eq!(drag(10.0, 10, true), Some(2));
        assert_eq!(drag(10.0, 10, false), Some(3));
        assert_eq!(drag(-10.0, 10, false), Some(1));
        assert_eq!(drag(10.0, 50, true), Some(3));
        assert_eq!(drag(100.0, 30, false), Some(3));
    }

    #[test]
    fn pages_stop_at_both_ends_and_survive_a_resize() {
        let mut s = pager(3);
        assert!(!s.page_by(-1));
        assert!(s.page_to(9));
        settle(&mut s);
        assert_eq!(s.offset(), 1440.0);
        assert!(!s.page_by(1));
        s.set_page(Some(844.0));
        s.set_extent(3.0 * 844.0, 844.0);
        assert_eq!((s.page_index(), s.offset()), (Some(2), 1688.0));
    }

    #[test]
    fn a_scroller_can_start_at_an_offset_before_its_content_is_known() {
        let mut s = Scroller::new(ScrollConfig::default());
        s.start_at(900.0);
        assert_eq!(s.offset(), 900.0);
        s.set_extent(2000.0, 400.0);
        assert_eq!(s.offset(), 900.0);
        s.set_extent(1000.0, 400.0);
        assert_eq!(s.offset(), 600.0);
    }

    #[test]
    fn trailing_inset_puts_the_last_row_on_the_anchor_line() {
        let anchor = 0.38;
        let viewport = 400.0;
        let last = 19.0 * ROW;
        let mut s = Scroller::new(ScrollConfig {
            target: ScrollTarget::new(anchor),
            ..ScrollConfig::default()
        });
        s.set_extent(20.0 * ROW, viewport);
        s.focus_item(last, ROW, FocusVia::Key);
        settle(&mut s);
        assert_eq!(s.offset(), 20.0 * ROW - viewport);
        let bottom_centre = last + ROW * 0.5 - s.offset();
        assert!(bottom_centre > viewport * anchor + 1.0);

        let trailing = s.config().target.trailing_for(ROW, viewport);
        s.set_insets(0.0, trailing);
        s.focus_item(last, ROW, FocusVia::Key);
        settle(&mut s);
        let centre = last + ROW * 0.5 - s.offset();
        assert!((centre - viewport * anchor).abs() < 0.01, "{centre}");
    }

    #[test]
    fn a_short_list_does_not_scroll_unless_end_room_is_asked() {
        let mut s = Scroller::new(ScrollConfig::default());
        s.set_insets(0.0, 500.0);
        s.set_extent(3.0 * ROW, 400.0);
        assert_eq!(s.max(), 0.0);
        s.focus_item(2.0 * ROW, ROW, FocusVia::Key);
        settle(&mut s);
        assert_eq!(s.offset(), 0.0);
        s.set_end_room_when_short(true);
        assert_eq!(s.max(), 3.0 * ROW - 400.0 + 500.0);
    }

    #[test]
    fn the_first_rows_stay_where_laid_out_with_insets() {
        let mut s = Scroller::new(ScrollConfig::default());
        s.set_insets(0.0, 300.0);
        s.set_extent(40.0 * ROW, 400.0);
        for row in 0..3 {
            s.focus_item(row as f32 * ROW, ROW, FocusVia::Key);
            settle(&mut s);
            assert_eq!(s.offset(), 0.0, "row {row}");
        }
    }

    #[test]
    fn leading_inset_keeps_clearance_above_the_focused_row() {
        let t = ScrollTarget::new(0.0);
        let insets = ScrollInsets {
            leading: 20.0,
            trailing: 0.0,
            end_room_when_short: false,
        };
        let v = t.offset_for_insets(500.0, ROW, 2000.0, 400.0, insets);
        assert_eq!(v, 480.0);
    }

    #[test]
    fn reduced_motion_and_glide_settle_on_the_same_offset_with_insets() {
        let run = |reduced: bool| {
            let mut s = Scroller::new(ScrollConfig {
                target: ScrollTarget::new(0.38),
                reduced,
                ..ScrollConfig::default()
            });
            s.set_insets(0.0, 150.0);
            s.set_extent(20.0 * ROW, 400.0);
            s.focus_item(19.0 * ROW, ROW, FocusVia::Key);
            settle(&mut s);
            s.offset()
        };
        assert!((run(true) - run(false)).abs() < 0.01);
    }

    #[test]
    fn focus_moves_land_on_the_anchor_table() {
        let cases: [(usize, f32, f32); 6] = [
            (0, 0.35, 0.0),
            (3, 0.35, 150.0 + 25.0 - 0.35 * 400.0),
            (10, 0.35, 500.0 + 25.0 - 140.0),
            (10, 0.5, 500.0 + 25.0 - 200.0),
            (19, 0.35, 600.0),
            (19, 0.0, 600.0),
        ];
        for (row, anchor, want) in cases {
            let mut s = Scroller::new(ScrollConfig {
                target: ScrollTarget::new(anchor),
                ..ScrollConfig::default()
            });
            s.set_extent(20.0 * ROW, 400.0);
            s.focus_item(row as f32 * ROW, ROW, FocusVia::Key);
            settle(&mut s);
            assert!(
                (s.offset() - want.max(0.0)).abs() < 0.01,
                "row {row} anchor {anchor}"
            );
        }
    }

    #[test]
    fn the_same_rule_serves_both_axes() {
        let t = ScrollTarget::new(0.4);
        let a = t.offset_for(700.0, 120.0, 3000.0, 900.0);
        let mut h = Scroller::new(ScrollConfig {
            target: t,
            ..ScrollConfig::default()
        });
        h.set_extent(3000.0, 900.0);
        h.focus_item(700.0, 120.0, FocusVia::Key);
        settle(&mut h);
        assert!((h.offset() - a).abs() < 0.01);
    }

    #[test]
    fn hover_never_scrolls_or_focuses() {
        let mut s = scroller(40, 400.0);
        s.scroll_by(ScrollSource::Wheel, 300.0);
        let before = (s.offset(), s.target());
        assert!(!s.scroll_by(ScrollSource::Hover, 120.0));
        assert!(!s.focus_item(1800.0, ROW, FocusVia::Hover));
        settle(&mut s);
        assert_eq!((s.offset(), s.target()), before);
    }

    #[test]
    fn a_tap_focus_only_reveals_a_partly_hidden_item() {
        let mut s = scroller(40, 400.0);
        s.scroll_by(ScrollSource::Wheel, 300.0);
        assert!(!s.focus_item(400.0, ROW, FocusVia::Tap));
        assert!(s.focus_item(680.0, ROW, FocusVia::Tap));
        settle(&mut s);
        assert_eq!(s.offset(), 330.0);
    }

    #[test]
    fn a_focused_row_never_ends_at_the_bottom_edge_when_it_can_sit_higher() {
        let mut s = scroller(40, 400.0);
        s.focus_item(10.0 * ROW, ROW, FocusVia::Key);
        settle(&mut s);
        let top = 10.0 * ROW - s.offset();
        assert!(top < 400.0 * 0.5);
    }

    #[test]
    fn property_focused_item_stays_inside_and_offset_in_clamp() {
        let mut rng = Rng(0x9e3779b97f4a7c15);
        for case in 0..200 {
            let rows = 1 + (rng.next() % 60) as usize;
            let viewport = 100.0 + (rng.next() % 700) as f32;
            let anchor = (rng.next() % 101) as f32 / 100.0;
            let mut s = Scroller::new(ScrollConfig {
                target: ScrollTarget::new(anchor),
                ..ScrollConfig::default()
            });
            s.set_extent(rows as f32 * ROW, viewport.max(ROW));
            let mut at = 0usize;
            for _ in 0..40 {
                match rng.next() % 4 {
                    0 => at = at.saturating_sub(1),
                    1 => at = (at + 1).min(rows - 1),
                    2 => at = (at + 5).min(rows - 1),
                    _ => at = at.saturating_sub(5),
                }
                let via = if rng.next().is_multiple_of(5) {
                    FocusVia::Tap
                } else {
                    FocusVia::Key
                };
                s.focus_item(at as f32 * ROW, ROW, via);
                if rng.next().is_multiple_of(3) {
                    s.step(1.0 / 60.0 * (rng.next() % 5) as f32);
                }
                let t = s.target();
                let top = at as f32 * ROW;
                assert!(t >= 0.0 && t <= s.max() + 1e-3, "case {case}");
                assert!(
                    s.offset() >= 0.0 && s.offset() <= s.max() + 1e-3,
                    "case {case}"
                );
                assert!(
                    top >= t - 1e-3 && top + ROW <= t + s.viewport() + 1e-3,
                    "case {case}"
                );
            }
            settle(&mut s);
            let top = at as f32 * ROW;
            assert!(top >= s.offset() - 1e-3 && top + ROW <= s.offset() + s.viewport() + 1e-3);
        }
    }

    #[test]
    fn property_offset_stays_clamped_under_any_input() {
        let mut rng = Rng(0xdeadbeefcafef00d);
        for _ in 0..100 {
            let mut s = scroller(
                1 + (rng.next() % 50) as usize,
                120.0 + (rng.next() % 500) as f32,
            );
            let mut now = 0.0;
            for _ in 0..100 {
                let d = (rng.next() % 400) as f32 - 200.0;
                now += 0.008;
                match rng.next() % 6 {
                    0 => {
                        s.scroll_by(ScrollSource::Wheel, d);
                    }
                    1 => s.drag_move(d, now),
                    2 => s.drag_end(now),
                    3 => {
                        s.scroll_key(ScrollKey::Page(if d > 0.0 { 1 } else { -1 }), ROW);
                    }
                    4 => s.scroll_to(d * 10.0),
                    _ => s.step(0.016),
                }
                assert!(s.offset() >= 0.0 && s.offset() <= s.max() + 1e-3);
            }
        }
    }

    #[test]
    fn keys_scroll_by_lines_pages_and_ends() {
        let mut s = scroller(40, 400.0);
        assert!(s.scroll_key(ScrollKey::Line(1), ROW));
        settle(&mut s);
        assert_eq!(s.offset(), ROW);
        s.scroll_key(ScrollKey::Page(1), ROW);
        settle(&mut s);
        assert_eq!(s.offset(), ROW + 350.0);
        s.scroll_key(ScrollKey::End, ROW);
        settle(&mut s);
        assert_eq!(s.offset(), s.max());
        assert!(!s.scroll_key(ScrollKey::End, ROW));
        s.scroll_key(ScrollKey::Start, ROW);
        settle(&mut s);
        assert_eq!(s.offset(), 0.0);
    }

    #[test]
    fn timed_glide_lands_exactly_without_overshoot() {
        let mut s = scroller(40, 400.0);
        s.scroll_to_with(500.0, Some(TimedGlide::ease_out(0.13)));
        assert!(s.is_moving());
        assert_eq!(s.target(), 500.0);
        let mut last = 0.0;
        for _ in 0..8 {
            s.step(0.13 / 8.0);
            assert!(s.offset() >= last && s.offset() <= 500.0);
            last = s.offset();
        }
        assert_eq!(s.offset(), 500.0);
        assert!(!s.is_moving());
    }

    #[test]
    fn timed_glide_config_applies_to_every_scroll_to() {
        let mut s = Scroller::new(ScrollConfig {
            timed: Some(TimedGlide::new(0.12, Ease::OutQuad)),
            ..ScrollConfig::default()
        });
        s.set_extent(4000.0, 400.0);
        s.scroll_to(300.0);
        s.step(0.06);
        assert!(s.offset() > 0.0 && s.offset() < 300.0);
        s.step(0.07);
        assert_eq!(s.offset(), 300.0);
    }

    #[test]
    fn spring_glide_is_the_default_and_overshoot_free_timed_is_opt_in() {
        let mut a = scroller(40, 400.0);
        a.scroll_to(500.0);
        a.step(0.13);
        assert!(a.offset() < 500.0);
        assert!(a.is_moving());
    }

    #[test]
    fn timed_glide_retargets_from_the_current_offset() {
        let mut s = scroller(40, 400.0);
        s.scroll_to_with(500.0, Some(TimedGlide::ease_out(0.2)));
        s.step(0.1);
        let mid = s.offset();
        s.scroll_to_with(100.0, Some(TimedGlide::ease_out(0.2)));
        s.step(0.001);
        assert!((s.offset() - mid).abs() < 20.0);
        s.step(0.3);
        assert_eq!(s.offset(), 100.0);
    }

    #[test]
    fn reduced_motion_ignores_the_timed_glide() {
        let mut s = Scroller::new(ScrollConfig {
            reduced: true,
            ..ScrollConfig::default()
        });
        s.set_extent(2000.0, 400.0);
        s.scroll_to_with(300.0, Some(TimedGlide::ease_out(0.13)));
        assert_eq!(s.offset(), 300.0);
        assert!(!s.is_moving());
    }

    #[test]
    fn reduced_motion_jumps_without_a_glide() {
        let mut s = Scroller::new(ScrollConfig {
            reduced: true,
            ..ScrollConfig::default()
        });
        s.set_extent(2000.0, 400.0);
        s.focus_item(1200.0, ROW, FocusVia::Key);
        assert!(!s.is_moving());
        assert!(s.offset() > 0.0);
        s.scroll_to(0.0);
        s.drag_start();
        s.drag_move(-100.0, 0.01);
        assert_eq!(s.overscroll(), 0.0);
    }

    #[test]
    fn restore_returns_to_the_saved_offset() {
        let mut s = scroller(40, 400.0);
        s.scroll_by(ScrollSource::Wheel, 640.0);
        let snap = s.snapshot();
        let mut t = scroller(40, 400.0);
        t.restore(snap);
        assert_eq!(t.offset(), 640.0);
        let mut small = scroller(5, 400.0);
        small.restore(snap);
        assert_eq!(small.offset(), 0.0);
    }

    #[test]
    fn a_drag_past_the_top_rubber_bands_and_springs_back() {
        let mut s = scroller(40, 400.0);
        s.drag_start();
        s.drag_move(-60.0, 0.01);
        assert!(s.overscroll() < 0.0);
        assert!(s.overscroll().abs() <= 400.0 * 0.12);
        s.drag_end(0.5);
        settle(&mut s);
        assert_eq!(s.overscroll(), 0.0);
        assert_eq!(s.offset(), 0.0);
    }

    #[test]
    fn a_fast_drag_release_coasts_and_stops_inside_the_clamp() {
        let mut s = scroller(100, 400.0);
        s.drag_start();
        let mut now = 0.0;
        for _ in 0..8 {
            now += 0.016;
            s.drag_move(40.0, now);
        }
        let at_release = s.offset();
        s.drag_end(now);
        assert!(s.is_moving());
        let mut t = now;
        while s.is_moving() && t < now + 10.0 {
            s.step(1.0 / 60.0);
            t += 1.0 / 60.0;
            assert!(s.offset() <= s.max());
        }
        assert!(s.offset() > at_release + 50.0);
        assert!(!s.is_moving());
    }

    #[test]
    fn a_slow_release_does_not_coast() {
        let mut s = scroller(100, 400.0);
        s.drag_start();
        s.drag_move(5.0, 0.0);
        s.drag_move(5.0, 0.5);
        s.drag_end(0.5);
        assert!(!s.is_moving());
        assert_eq!(s.offset(), 10.0);
    }

    #[test]
    fn a_hold_before_release_kills_the_fling() {
        let mut s = scroller(100, 400.0);
        s.drag_start();
        s.drag_move(40.0, 0.0);
        s.drag_move(40.0, 0.016);
        s.drag_end(0.6);
        assert!(!s.is_moving());
    }

    #[test]
    fn extent_changes_clamp_the_offset_and_the_glide() {
        let mut s = scroller(40, 400.0);
        s.scroll_to(1500.0);
        s.set_extent(10.0 * ROW, 400.0);
        settle(&mut s);
        assert_eq!(s.offset(), 100.0);
    }

    #[test]
    fn a_short_list_never_scrolls() {
        let mut s = scroller(3, 400.0);
        assert!(!s.scroll_by(ScrollSource::Wheel, 50.0));
        s.drag_start();
        s.drag_move(-50.0, 0.0);
        assert_eq!(s.offset(), 0.0);
    }

    #[test]
    fn thumb_tracks_the_offset() {
        let mut s = scroller(40, 400.0);
        let (y0, len) = s.thumb(400.0, 20.0).unwrap();
        assert_eq!(y0, 0.0);
        assert!((len - 80.0).abs() < 1e-3);
        s.scroll_by(ScrollSource::Wheel, s.max());
        let (y1, len1) = s.thumb(400.0, 20.0).unwrap();
        assert!((y1 + len1 - 400.0).abs() < 1e-3);
        assert!(scroller(3, 400.0).thumb(400.0, 20.0).is_none());
    }
}
