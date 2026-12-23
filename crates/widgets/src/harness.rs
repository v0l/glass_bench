use glass_bench_core::Scale;
use glass_bench_core::input::{Button, Event, Ime, KeyName, Mods, Point};
use glass_bench_core::nav::NavStack;
use glass_bench_core::prelude::*;

use crate::id::Id;
use crate::layout::{FixedMeasure, Measurer};
use crate::response::Response;
use crate::tree::Tree;
use crate::ui::{FrameInfo, Ui};
use glass_bench_ui::look::Look;

pub struct Harness<M: Measurer = FixedMeasure> {
    pub ui: Ui,
    pub nav: NavStack<u32>,
    pub meas: M,
    pub queue: Vec<Event>,
    pub last: FrameInfo,
    pub frames: u32,
}

impl Harness {
    pub fn new(look: Look, width: f32, height: f32) -> Harness {
        let scale = Scale {
            factor: 1.0,
            width_dp: width,
            height_dp: height,
        };
        Harness {
            ui: Ui::new(look, scale),
            nav: NavStack::new(0),
            meas: FixedMeasure::default(),
            queue: Vec::new(),
            last: FrameInfo::default(),
            frames: 0,
        }
    }

    pub fn measured_by<M: Measurer>(self, meas: M) -> Harness<M> {
        Harness {
            ui: self.ui,
            nav: self.nav,
            meas,
            queue: self.queue,
            last: self.last,
            frames: self.frames,
        }
    }
}

impl<M: Measurer> Harness<M> {
    pub fn step(
        &mut self,
        dt: f32,
        build: &mut dyn FnMut(&mut Tree, &crate::response::Responses, &crate::ui::Query),
    ) -> FrameInfo {
        let events = core::mem::take(&mut self.queue);
        self.last = self
            .ui
            .frame(&mut self.nav, &events, dt, &mut self.meas, build);
        self.frames += 1;
        self.last
    }

    pub fn settle(
        &mut self,
        build: &mut dyn FnMut(&mut Tree, &crate::response::Responses, &crate::ui::Query),
    ) {
        for _ in 0..4 {
            self.step(1.0 / 60.0, build);
        }
    }

    pub fn run_seconds(
        &mut self,
        secs: f32,
        build: &mut dyn FnMut(&mut Tree, &crate::response::Responses, &crate::ui::Query),
    ) {
        let n = (secs * 60.0).round() as u32;
        for _ in 0..n {
            self.step(1.0 / 60.0, build);
        }
    }

    pub fn key(&mut self, key: KeyName) {
        self.key_with(key, Mods::default());
    }

    pub fn key_with(&mut self, key: KeyName, mods: Mods) {
        for down in [true, false] {
            self.queue.push(Event::Key {
                key,
                down,
                mods,
                repeat: false,
            });
        }
    }

    pub fn ime_preedit(&mut self, text: &str, cursor: Option<(usize, usize)>) {
        self.queue.push(Event::Ime(Ime::Preedit {
            text: text.to_string(),
            cursor,
        }));
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.queue.push(Event::PointerMoved(Point { x, y }));
    }

    pub fn tap(&mut self, x: f32, y: f32) {
        self.queue.push(Event::PointerMoved(Point { x, y }));
        self.queue.push(Event::PointerButton {
            button: Button::Left,
            down: true,
        });
        self.queue.push(Event::PointerButton {
            button: Button::Left,
            down: false,
        });
    }

    pub fn touch_tap(&mut self, x: f32, y: f32) {
        use glass_bench_core::input::TouchPhase;
        let at = Point { x, y };
        self.queue.push(Event::Touch {
            id: 1,
            phase: TouchPhase::Started,
            at,
        });
        self.queue.push(Event::Touch {
            id: 1,
            phase: TouchPhase::Ended,
            at,
        });
    }

    pub fn wheel(&mut self, lines: f32) {
        self.queue.push(Event::Wheel {
            dx: 0.0,
            dy: -lines,
            lines: true,
            mods: Mods::default(),
        });
    }

    pub fn type_text(&mut self, s: &str) {
        self.queue.push(Event::Text(s.to_string()));
    }

    pub fn ime_commit(&mut self, s: &str) {
        self.queue.push(Event::Ime(Ime::Commit(s.to_string())));
    }

    pub fn back(&mut self) {
        self.key(KeyName::Escape);
    }

    pub fn response(&self, id: Id) -> Response {
        self.ui.responses.get(id)
    }

    pub fn rect(&self, id: Id) -> glass_bench_core::Rect {
        self.ui.responses.get(id).rect
    }

    pub fn focus(&self) -> Option<Id> {
        self.ui.focus()
    }

    pub fn set_focus_for_test(&mut self, id: Id) {
        self.ui.set_focus(id);
    }

    pub fn focus_order(&self) -> Vec<Id> {
        let mut v: Vec<_> = self
            .ui
            .tree
            .nodes
            .iter()
            .filter(|n| n.focusable())
            .collect();
        v.sort_by(|a, b| {
            let (ca, cb) = (a.rect.y + a.rect.h * 0.5, b.rect.y + b.rect.h * 0.5);
            ca.total_cmp(&cb).then(a.rect.x.total_cmp(&b.rect.x))
        });
        v.into_iter().map(|n| n.id).collect()
    }
}
