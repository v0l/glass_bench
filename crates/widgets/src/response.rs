use glasswork_core::Rect;
use glasswork_core::prelude::*;

use crate::id::Id;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Response {
    pub id: Id,
    pub rect: Rect,
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub clicked: bool,
    pub double_clicked: bool,
    pub long_pressed: bool,
    pub activated: bool,
    pub dragged: bool,
    pub changed: bool,
    pub cancelled: bool,
    pub value: f32,
    pub index: u32,
    pub step: i32,
}

impl Response {
    pub fn has_event(&self) -> bool {
        self.clicked
            || self.long_pressed
            || self.activated
            || self.dragged
            || self.changed
            || self.cancelled
            || self.step != 0
    }

    pub fn acted(&self) -> bool {
        self.clicked || self.activated
    }

    fn clear_events(&mut self) {
        self.clicked = false;
        self.double_clicked = false;
        self.long_pressed = false;
        self.activated = false;
        self.dragged = false;
        self.changed = false;
        self.cancelled = false;
        self.step = 0;
    }

    fn take_events(&mut self, from: &Response) {
        self.clicked = from.clicked;
        self.double_clicked = from.double_clicked;
        self.long_pressed = from.long_pressed;
        self.activated = from.activated;
        self.dragged = from.dragged;
        self.changed = from.changed;
        self.cancelled = from.cancelled;
        self.step = from.step;
        self.value = from.value;
        self.index = from.index;
    }
}

#[derive(Default)]
pub struct Responses {
    pub(crate) items: Vec<Response>,
    pub(crate) carry: Vec<Response>,
}

impl Responses {
    pub fn get(&self, id: Id) -> Response {
        self.items
            .iter()
            .find(|r| r.id == id)
            .copied()
            .unwrap_or(Response {
                id,
                ..Response::default()
            })
    }

    pub fn iter(&self) -> impl Iterator<Item = &Response> {
        self.items.iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clicked(&self, id: Id) -> bool {
        self.get(id).clicked
    }

    pub fn double_clicked(&self, id: Id) -> bool {
        self.get(id).double_clicked
    }

    pub fn activated(&self, id: Id) -> bool {
        self.get(id).activated
    }

    pub fn acted(&self, id: Id) -> bool {
        self.get(id).acted()
    }

    pub fn changed(&self, id: Id) -> bool {
        self.get(id).changed
    }

    pub fn cancelled(&self, id: Id) -> bool {
        self.get(id).cancelled
    }

    pub fn focused(&self, id: Id) -> bool {
        self.get(id).focused
    }

    pub fn value(&self, id: Id) -> f32 {
        self.get(id).value
    }

    pub fn index(&self, id: Id) -> u32 {
        self.get(id).index
    }

    pub fn any_event(&self) -> bool {
        self.items.iter().any(|r| r.has_event())
    }

    pub(crate) fn clear_events(&mut self) {
        for r in &mut self.items {
            r.clear_events();
        }
    }

    pub(crate) fn event_mut(&mut self, id: Id) -> Option<&mut Response> {
        self.items.iter_mut().find(|r| r.id == id)
    }

    pub(crate) fn stash_events(&mut self) {
        self.carry.clear();
        for r in &self.items {
            if r.has_event() {
                self.carry.push(*r);
            }
        }
    }

    pub(crate) fn restore_events(&mut self) {
        for c in &self.carry {
            if let Some(r) = self.items.iter_mut().find(|r| r.id == c.id) {
                r.take_events(c);
            }
        }
    }
}
