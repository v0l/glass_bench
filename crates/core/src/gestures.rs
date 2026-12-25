use crate::geom::SafeArea;
use crate::input::Point;
use crate::prelude::*;
use crate::scale::{EDGE_SWIPE_DP, EDGE_SWIPE_TRAVEL_DP, Scale};
use crate::scroll::Axis;

pub const LONG_PRESS_SECS: f32 = 0.5;
pub const TAP_MAX_SECS: f32 = 0.5;
pub const WHEEL_LINE_DP: f32 = 56.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Mouse,
    Touch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerEvent {
    Move(Point),
    Down(Point, Pointer),
    Up(Point),
    Cancel,
    Wheel { dx: f32, dy: f32, lines: bool },
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Hover(Point),
    Press(Point),
    Tap(Point),
    LongPress(Point),
    DragStart { at: Point, axis: Axis },
    Drag { dx: f32, dy: f32, at: Point },
    DragEnd { at: Point, cancelled: bool },
    Wheel { dx: f32, dy: f32, at: Point },
    EdgeSwipeBack,
}

impl Gesture {
    pub fn moves_focus(&self) -> bool {
        matches!(
            self,
            Gesture::Hover(_) | Gesture::Tap(_) | Gesture::Press(_)
        )
    }

    pub fn scrolls(&self) -> bool {
        matches!(self, Gesture::Drag { .. } | Gesture::Wheel { .. })
    }

    pub fn activates(&self) -> bool {
        matches!(self, Gesture::Tap(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeSwipe {
    Pending,
    Back,
    Dropped,
}

impl EdgeSwipe {
    pub fn starts(scale: &Scale, safe: SafeArea, x: f32) -> bool {
        x <= scale.px(safe.left + EDGE_SWIPE_DP)
    }

    pub fn follow(scale: &Scale, start: Point, at: Point) -> EdgeSwipe {
        let (dx, dy) = (at.x - start.x, at.y - start.y);
        if dy.abs() >= scale.touch_slop() && dy.abs() > dx.abs() {
            EdgeSwipe::Dropped
        } else if dx >= scale.px(EDGE_SWIPE_TRAVEL_DP) && dx.abs() > dy.abs() * 1.5 {
            EdgeSwipe::Back
        } else {
            EdgeSwipe::Pending
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Down {
    kind: Pointer,
    start: Point,
    last: Point,
    began: f32,
    dragging: bool,
    long_fired: bool,
    from_edge: bool,
    swiped: bool,
}

#[derive(Clone, Debug)]
pub struct Gestures {
    scale: Scale,
    width: f32,
    safe: SafeArea,
    now: f32,
    pos: Option<Point>,
    down: Option<Down>,
}

fn dist(a: Point, b: Point) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

impl Gestures {
    pub fn new(scale: Scale, width: f32) -> Self {
        Self {
            scale,
            width,
            safe: SafeArea::default(),
            now: 0.0,
            pos: None,
            down: None,
        }
    }

    pub fn set_scale(&mut self, scale: Scale, width: f32) {
        self.scale = scale;
        self.width = width;
    }

    pub fn set_safe_area(&mut self, safe: SafeArea) {
        self.safe = safe;
    }

    pub fn is_pressed(&self) -> bool {
        self.down.is_some()
    }

    pub fn is_dragging(&self) -> bool {
        self.down.is_some_and(|d| d.dragging)
    }

    pub fn pointer(&self) -> Option<Point> {
        self.pos
    }

    fn slop(&self, kind: Pointer) -> f32 {
        match kind {
            Pointer::Touch => self.scale.touch_slop(),
            Pointer::Mouse => self.scale.pointer_slop(),
        }
    }

    pub fn tick(&mut self, dt: f32) -> Vec<Gesture> {
        self.now += dt.max(0.0);
        let mut out = Vec::new();
        if let Some(d) = &mut self.down
            && !d.dragging
            && !d.long_fired
            && self.now - d.began >= LONG_PRESS_SECS
        {
            d.long_fired = true;
            out.push(Gesture::LongPress(d.start));
        }
        out
    }

    pub fn handle(&mut self, ev: PointerEvent) -> Vec<Gesture> {
        match ev {
            PointerEvent::Move(p) => self.moved(p),
            PointerEvent::Down(p, kind) => self.pressed(p, kind),
            PointerEvent::Up(p) => self.released(p),
            PointerEvent::Cancel => self.cancelled(),
            PointerEvent::Wheel { dx, dy, lines } => {
                let k = if lines {
                    self.scale.px(WHEEL_LINE_DP)
                } else {
                    1.0
                };
                let at = self.pos.unwrap_or_default();
                vec![Gesture::Wheel {
                    dx: -dx * k,
                    dy: -dy * k,
                    at,
                }]
            }
            PointerEvent::Left => {
                self.pos = None;
                Vec::new()
            }
        }
    }

    fn pressed(&mut self, p: Point, kind: Pointer) -> Vec<Gesture> {
        if self.down.is_some() {
            return Vec::new();
        }
        self.pos = Some(p);
        self.down = Some(Down {
            kind,
            start: p,
            last: p,
            began: self.now,
            dragging: false,
            long_fired: false,
            from_edge: kind == Pointer::Touch && EdgeSwipe::starts(&self.scale, self.safe, p.x),
            swiped: false,
        });
        vec![Gesture::Press(p)]
    }

    fn moved(&mut self, p: Point) -> Vec<Gesture> {
        let Some(mut d) = self.down else {
            if self.pos == Some(p) {
                return Vec::new();
            }
            self.pos = Some(p);
            return vec![Gesture::Hover(p)];
        };
        self.pos = Some(p);
        let mut out = Vec::new();
        if d.from_edge && !d.swiped {
            match EdgeSwipe::follow(&self.scale, d.start, p) {
                EdgeSwipe::Back => {
                    if d.dragging {
                        out.push(Gesture::DragEnd {
                            at: d.last,
                            cancelled: true,
                        });
                    }
                    d.swiped = true;
                    d.dragging = true;
                    self.down = Some(d);
                    out.push(Gesture::EdgeSwipeBack);
                    return out;
                }
                EdgeSwipe::Dropped => d.from_edge = false,
                EdgeSwipe::Pending => {}
            }
        }
        if d.swiped {
            return out;
        }
        if !d.dragging {
            if dist(p, d.start) < self.slop(d.kind) {
                self.down = Some(d);
                return out;
            }
            d.dragging = true;
            let axis = if (p.x - d.start.x).abs() > (p.y - d.start.y).abs() {
                Axis::Horizontal
            } else {
                Axis::Vertical
            };
            out.push(Gesture::DragStart { at: d.start, axis });
            d.last = d.start;
        }
        out.push(Gesture::Drag {
            dx: d.last.x - p.x,
            dy: d.last.y - p.y,
            at: p,
        });
        d.last = p;
        self.down = Some(d);
        out
    }

    fn released(&mut self, p: Point) -> Vec<Gesture> {
        let Some(d) = self.down.take() else {
            return Vec::new();
        };
        self.pos = Some(p);
        if d.swiped {
            return Vec::new();
        }
        if d.dragging {
            return vec![Gesture::DragEnd {
                at: p,
                cancelled: false,
            }];
        }
        if d.long_fired || self.now - d.began > TAP_MAX_SECS {
            return Vec::new();
        }
        vec![Gesture::Tap(p)]
    }

    fn cancelled(&mut self) -> Vec<Gesture> {
        match self.down.take() {
            Some(d) if d.dragging && !d.swiped => vec![Gesture::DragEnd {
                at: d.last,
                cancelled: true,
            }],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(x: f32, y: f32) -> Point {
        Point { x, y }
    }

    fn g() -> Gestures {
        Gestures::new(Scale::fit(1080.0, 1920.0, 1080.0, 1500.0), 1080.0)
    }

    fn feed(g: &mut Gestures, evs: &[PointerEvent]) -> Vec<Gesture> {
        evs.iter().flat_map(|e| g.handle(*e)).collect()
    }

    #[test]
    fn a_tap_with_wobble_still_taps() {
        let mut g = g();
        let out = feed(
            &mut g,
            &[
                PointerEvent::Down(pt(200.0, 300.0), Pointer::Touch),
                PointerEvent::Move(pt(203.0, 302.0)),
                PointerEvent::Move(pt(198.0, 299.0)),
                PointerEvent::Up(pt(199.0, 300.0)),
            ],
        );
        assert!(out.iter().any(|e| matches!(e, Gesture::Tap(_))));
        assert!(!out.iter().any(|e| e.scrolls()));
    }

    #[test]
    fn a_tap_needs_no_hover_first() {
        let mut g = g();
        let out = feed(
            &mut g,
            &[
                PointerEvent::Down(pt(200.0, 300.0), Pointer::Touch),
                PointerEvent::Up(pt(200.0, 300.0)),
            ],
        );
        assert!(out.iter().any(|e| e.activates()));
        assert!(!out.iter().any(|e| matches!(e, Gesture::Hover(_))));
    }

    #[test]
    fn a_drag_scrolls_and_does_not_tap() {
        let mut g = g();
        let out = feed(
            &mut g,
            &[
                PointerEvent::Down(pt(200.0, 600.0), Pointer::Touch),
                PointerEvent::Move(pt(200.0, 560.0)),
                PointerEvent::Move(pt(200.0, 500.0)),
                PointerEvent::Up(pt(200.0, 500.0)),
            ],
        );
        assert!(out.iter().any(|e| matches!(
            e,
            Gesture::DragStart {
                axis: Axis::Vertical,
                ..
            }
        )));
        let total: f32 = out
            .iter()
            .filter_map(|e| match e {
                Gesture::Drag { dy, .. } => Some(*dy),
                _ => None,
            })
            .sum();
        assert!((total - 100.0).abs() < 1e-3);
        assert!(!out.iter().any(|e| e.activates()));
        assert!(out.iter().any(|e| matches!(e, Gesture::DragEnd { .. })));
    }

    #[test]
    fn the_slop_comes_from_the_scale() {
        let small = Scale::fit(1280.0, 720.0, 1080.0, 1500.0);
        let big = Scale::fit(3840.0, 2160.0, 1080.0, 1500.0);
        let moves = |sc: Scale| {
            let mut g = Gestures::new(sc, 1000.0);
            g.handle(PointerEvent::Down(pt(500.0, 500.0), Pointer::Touch));
            let step = sc.touch_slop() * 0.9;
            g.handle(PointerEvent::Move(pt(500.0, 500.0 + step)));
            g.is_dragging()
        };
        assert!(!moves(small));
        assert!(!moves(big));
        let mut g = Gestures::new(big, 1000.0);
        g.handle(PointerEvent::Down(pt(500.0, 500.0), Pointer::Touch));
        g.handle(PointerEvent::Move(pt(
            500.0,
            500.0 + small.touch_slop() * 1.1,
        )));
        assert!(!g.is_dragging());
        g.handle(PointerEvent::Move(pt(
            500.0,
            500.0 + big.touch_slop() * 1.1,
        )));
        assert!(g.is_dragging());
    }

    #[test]
    fn a_drag_does_not_jump_by_the_slop_when_it_starts() {
        let mut g = g();
        g.handle(PointerEvent::Down(pt(300.0, 300.0), Pointer::Touch));
        let out = g.handle(PointerEvent::Move(pt(300.0, 270.0)));
        let dy: f32 = out
            .iter()
            .filter_map(|e| match e {
                Gesture::Drag { dy, .. } => Some(*dy),
                _ => None,
            })
            .sum();
        assert!((dy - 30.0).abs() < 1e-3);
    }

    #[test]
    fn hover_only_reports_real_movement_and_never_scrolls() {
        let mut g = g();
        let a = g.handle(PointerEvent::Move(pt(10.0, 10.0)));
        assert!(matches!(a[..], [Gesture::Hover(_)]));
        assert!(g.handle(PointerEvent::Move(pt(10.0, 10.0))).is_empty());
        let moved = g.handle(PointerEvent::Move(pt(40.0, 90.0)));
        assert!(moved.iter().all(|e| !e.scrolls() && !e.activates()));
    }

    #[test]
    fn a_long_press_fires_once_and_suppresses_the_tap() {
        let mut g = g();
        g.handle(PointerEvent::Down(pt(50.0, 50.0), Pointer::Touch));
        assert!(g.tick(0.3).is_empty());
        let l = g.tick(0.3);
        assert!(matches!(l[..], [Gesture::LongPress(_)]));
        assert!(g.tick(1.0).is_empty());
        assert!(g.handle(PointerEvent::Up(pt(50.0, 50.0))).is_empty());
    }

    #[test]
    fn a_slow_press_is_not_a_tap_and_a_drag_cancels_the_long_press() {
        let mut g = g();
        g.handle(PointerEvent::Down(pt(50.0, 50.0), Pointer::Touch));
        g.handle(PointerEvent::Move(pt(50.0, 200.0)));
        assert!(g.tick(2.0).is_empty());
    }

    #[test]
    fn the_wheel_scrolls_in_pixels_and_lines_scale() {
        let mut g = g();
        let px = g.handle(PointerEvent::Wheel {
            dx: 0.0,
            dy: -30.0,
            lines: false,
        });
        assert!(matches!(px[0], Gesture::Wheel { dy, .. } if dy == 30.0));
        let lines = g.handle(PointerEvent::Wheel {
            dx: 0.0,
            dy: -1.0,
            lines: true,
        });
        assert!(matches!(lines[0], Gesture::Wheel { dy, .. } if dy > 30.0));
    }

    #[test]
    fn a_swipe_from_the_left_edge_goes_back_once() {
        let mut g = g();
        let sc = Scale::fit(1080.0, 1920.0, 1080.0, 1500.0);
        let travel = sc.px(EDGE_SWIPE_TRAVEL_DP);
        let out = feed(
            &mut g,
            &[
                PointerEvent::Down(pt(2.0, 500.0), Pointer::Touch),
                PointerEvent::Move(pt(2.0 + travel * 0.5, 505.0)),
                PointerEvent::Move(pt(2.0 + travel * 1.2, 510.0)),
                PointerEvent::Move(pt(2.0 + travel * 1.5, 510.0)),
                PointerEvent::Up(pt(2.0 + travel * 1.5, 510.0)),
            ],
        );
        assert_eq!(
            out.iter()
                .filter(|e| matches!(e, Gesture::EdgeSwipeBack))
                .count(),
            1
        );
        assert!(!out.iter().any(|e| e.activates()));
    }

    #[test]
    fn a_vertical_drag_from_the_edge_never_turns_into_back() {
        let mut g = g();
        let out = feed(
            &mut g,
            &[
                PointerEvent::Down(pt(2.0, 500.0), Pointer::Touch),
                PointerEvent::Move(pt(4.0, 440.0)),
                PointerEvent::Move(pt(600.0, 430.0)),
            ],
        );
        assert!(!out.contains(&Gesture::EdgeSwipeBack));
        assert!(out.iter().any(|e| matches!(e, Gesture::Drag { .. })));
    }

    #[test]
    fn a_swipe_that_began_as_a_drag_cancels_it_before_going_back() {
        let mut g = g();
        let out = feed(
            &mut g,
            &[
                PointerEvent::Down(pt(2.0, 500.0), Pointer::Touch),
                PointerEvent::Move(pt(30.0, 500.0)),
                PointerEvent::Move(pt(300.0, 500.0)),
            ],
        );
        assert!(matches!(
            out[out.len() - 2..],
            [
                Gesture::DragEnd {
                    cancelled: true,
                    ..
                },
                Gesture::EdgeSwipeBack
            ]
        ));
    }

    #[test]
    fn a_swipe_from_the_middle_is_a_plain_drag() {
        let mut g = g();
        let out = feed(
            &mut g,
            &[
                PointerEvent::Down(pt(400.0, 500.0), Pointer::Touch),
                PointerEvent::Move(pt(700.0, 505.0)),
            ],
        );
        assert!(!out.iter().any(|e| matches!(e, Gesture::EdgeSwipeBack)));
    }

    #[test]
    fn a_cancel_ends_a_drag_without_a_tap() {
        let mut g = g();
        g.handle(PointerEvent::Down(pt(300.0, 300.0), Pointer::Touch));
        g.handle(PointerEvent::Move(pt(300.0, 200.0)));
        let out = g.handle(PointerEvent::Cancel);
        assert!(matches!(
            out[..],
            [Gesture::DragEnd {
                cancelled: true,
                ..
            }]
        ));
        assert!(!g.is_pressed());
    }

    #[test]
    fn a_mouse_uses_the_smaller_slop() {
        let sc = Scale::fit(1080.0, 1920.0, 1080.0, 1500.0);
        let mut g = Gestures::new(sc, 1080.0);
        g.handle(PointerEvent::Down(pt(300.0, 300.0), Pointer::Mouse));
        g.handle(PointerEvent::Move(pt(
            300.0 + sc.pointer_slop() * 1.2,
            300.0,
        )));
        assert!(g.is_dragging());
    }
}
