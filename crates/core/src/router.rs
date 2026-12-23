use crate::focus::{Key, Nav};
use crate::geom::Rect;
use crate::input::{Command, Point};
use crate::nav::{BackOutcome, NavStack};
use crate::prelude::*;
use crate::scroll::{FocusVia, ScrollConfig, ScrollSnapshot, ScrollSource, Scroller, TimedGlide};
use crate::text_field::{Edit, TextField};
use crate::text_focus::TextFocus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Item(usize, usize),
    Tab(usize),
    Field,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub rect: Rect,
    pub whole: bool,
    pub target: Target,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldGeom {
    pub rect: Rect,
    pub text_x: f32,
    pub caret_x: f32,
    pub edges: Vec<(usize, f32)>,
}

impl FieldGeom {
    pub fn display_index_at(&self, x: f32) -> usize {
        let rel = x - self.text_x;
        let mut best = (0usize, f32::MAX);
        for (byte, edge) in &self.edges {
            let d = (edge - rel).abs();
            if d < best.1 {
                best = (*byte, d);
            }
        }
        best.0
    }
}

#[derive(Clone, Debug)]
pub struct Hits {
    slots: Vec<Slot>,
    field_geom: Option<FieldGeom>,
    held: core::cell::Cell<bool>,
    rows: core::cell::RefCell<Scroller>,
}

impl Default for Hits {
    fn default() -> Self {
        Self::with_scroller(Scroller::new(ScrollConfig::default()))
    }
}

impl Hits {
    pub fn with_scroller(rows: Scroller) -> Self {
        Self {
            slots: Vec::new(),
            field_geom: None,
            held: core::cell::Cell::new(false),
            rows: core::cell::RefCell::new(rows),
        }
    }

    pub fn row_scroller(&self) -> core::cell::RefMut<'_, Scroller> {
        self.rows.borrow_mut()
    }

    pub fn row_offset(&self) -> f32 {
        self.rows.borrow().offset()
    }

    pub fn follow_rows(&self, target: f32, count: usize, shown: usize, reduced: bool) -> f32 {
        let mut s = self.rows.borrow_mut();
        s.set_reduced(reduced);
        s.set_extent(count as f32, shown as f32);
        if !self.held.get() {
            s.scroll_to(target);
        }
        s.offset()
    }

    pub fn scroll_rows(&self, delta_rows: f32, touch: bool, wheel: Option<TimedGlide>) -> bool {
        let mut s = self.rows.borrow_mut();
        self.held.set(true);
        if touch {
            return s.scroll_by(ScrollSource::TouchDrag, delta_rows);
        }
        let before = s.target();
        s.scroll_to_with(before + delta_rows, wheel);
        s.target() != before
    }

    pub fn step_rows(&self, dt: f32) {
        self.rows.borrow_mut().step(dt);
    }

    pub fn reset_rows(&self) {
        self.rows
            .borrow_mut()
            .restore(ScrollSnapshot { offset: 0.0 });
        self.held.set(false);
    }

    pub fn begin(&mut self) {
        self.slots.clear();
        self.field_geom = None;
    }

    pub fn set_field(&mut self, geom: FieldGeom) {
        self.push(geom.rect, None, Target::Field);
        self.field_geom = Some(geom);
    }

    pub fn field_geom(&self) -> Option<&FieldGeom> {
        self.field_geom.as_ref()
    }

    pub fn hold_scroll(&self) {
        self.held.set(true);
    }

    pub fn follow_focus(&self) {
        self.held.set(false);
    }

    pub fn held(&self) -> bool {
        self.held.get()
    }

    pub fn row_at(&self, y: f32) -> Option<usize> {
        self.slots.iter().rev().find_map(|s| match s.target {
            Target::Item(r, _) if y >= s.rect.y && y <= s.rect.bottom() => Some(r),
            _ => None,
        })
    }

    pub fn first_row(&self) -> Option<usize> {
        self.items().map(|(r, _, _)| r).min()
    }

    pub fn items(&self) -> impl Iterator<Item = (usize, usize, Rect)> + '_ {
        self.slots.iter().filter_map(|s| match s.target {
            Target::Item(r, c) => Some((r, c, s.rect)),
            _ => None,
        })
    }

    pub fn shown_items(&self) -> impl Iterator<Item = (usize, usize, Rect)> + '_ {
        self.slots.iter().filter_map(|s| match s.target {
            Target::Item(r, c) if s.whole => Some((r, c, s.rect)),
            _ => None,
        })
    }

    pub fn tabs(&self) -> impl Iterator<Item = (usize, Rect)> + '_ {
        self.slots.iter().filter_map(|s| match s.target {
            Target::Tab(i) => Some((i, s.rect)),
            _ => None,
        })
    }

    pub fn item(&mut self, rect: Rect, clip: Option<Rect>, row: usize, col: usize) {
        self.push(rect, clip, Target::Item(row, col));
    }

    pub fn tab(&mut self, rect: Rect, index: usize) {
        self.push(rect, None, Target::Tab(index));
    }

    pub fn field(&mut self, rect: Rect) {
        self.push(rect, None, Target::Field);
    }

    fn push(&mut self, rect: Rect, clip: Option<Rect>, target: Target) {
        let whole = clip.is_none_or(|c| rect.intersect(&c) == Some(rect));
        let rect = match clip {
            Some(c) => match rect.intersect(&c) {
                Some(r) => r,
                None => return,
            },
            None => rect,
        };
        self.slots.push(Slot {
            rect,
            whole,
            target,
        });
    }

    pub fn at(&self, x: f32, y: f32) -> Option<Target> {
        self.slots
            .iter()
            .rev()
            .find(|s| s.rect.contains(x, y))
            .map(|s| s.target)
    }

    pub fn rect_of(&self, row: usize, col: usize) -> Option<Rect> {
        self.slots.iter().find_map(|s| match s.target {
            Target::Item(r, c) if r == row && c == col => Some(s.rect),
            _ => None,
        })
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Ignored,
    Handled,
    Back,
    Submitted,
}

pub trait Surface {
    fn hits(&self) -> &Hits;
    fn focus_at(&mut self, row: usize, col: usize, via: FocusVia) -> bool;
    fn navigate(&mut self, n: Nav) -> bool;
    fn press(&mut self, key: Key) -> Reaction;
    fn select_tab(&mut self, _index: usize) -> bool {
        false
    }
    fn scroll(&mut self, _at: Point, _dx: f32, _dy: f32, _touch: bool) -> bool {
        false
    }
    fn type_ahead(&mut self, _c: char) -> bool {
        false
    }
    fn field(&self) -> Option<&TextField> {
        None
    }
    fn field_mut(&mut self) -> Option<&mut TextField> {
        None
    }
    fn edit(&mut self, e: Edit) -> bool {
        match self.field_mut() {
            Some(f) => {
                f.apply(e);
                true
            }
            None => false,
        }
    }
    fn submit(&mut self) -> Reaction {
        Reaction::Ignored
    }
    fn wants_pointer(&self) -> bool {
        true
    }
    fn modal(&self) -> bool {
        true
    }
    fn close_keyboard(&mut self) -> bool {
        false
    }
}

pub type Layers<'a> = [&'a mut dyn Surface];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Routed {
    Nothing,
    Handled,
    Back,
    Submitted,
    Activated,
    Exit,
}

pub fn text_entry_active(layers: &Layers, text: &TextFocus) -> bool {
    text.typing() || layers.iter().any(|l| l.field().is_some())
}

pub fn active_field<'a>(layers: &'a Layers<'_>) -> Option<&'a TextField> {
    layers.iter().find_map(|l| l.field())
}

fn top_with_pointer<'a, 'b>(layers: &'a mut Layers<'b>) -> Option<&'a mut (dyn Surface + 'b)> {
    for l in layers.iter_mut() {
        if l.wants_pointer() {
            return Some(&mut **l);
        }
    }
    None
}

fn top<'a, 'b>(layers: &'a mut Layers<'b>) -> Option<&'a mut (dyn Surface + 'b)> {
    layers.first_mut().map(|l| &mut **l)
}

fn handled(r: Option<bool>) -> Routed {
    if r == Some(true) {
        Routed::Handled
    } else {
        Routed::Nothing
    }
}

pub fn hover(layers: &mut Layers, p: Point) -> Routed {
    let Some(l) = top_with_pointer(layers) else {
        return Routed::Nothing;
    };
    match l.hits().at(p.x, p.y) {
        Some(Target::Item(r, c)) => {
            l.focus_at(r, c, FocusVia::Hover);
            Routed::Handled
        }
        _ => Routed::Nothing,
    }
}

pub fn click(layers: &mut Layers, text: &mut TextFocus, p: Point) -> Routed {
    let Some(l) = top_with_pointer(layers) else {
        return Routed::Nothing;
    };
    match l.hits().at(p.x, p.y) {
        Some(Target::Item(r, c)) => {
            l.focus_at(r, c, FocusVia::Tap);
            match l.press(Key::Select) {
                Reaction::Back => Routed::Back,
                Reaction::Submitted => Routed::Submitted,
                _ => Routed::Activated,
            }
        }
        Some(Target::Tab(i)) => {
            if l.select_tab(i) {
                Routed::Activated
            } else {
                Routed::Nothing
            }
        }
        Some(Target::Field) => {
            if l.field().is_some() {
                text.reopen_keyboard();
                Routed::Handled
            } else {
                Routed::Nothing
            }
        }
        None => Routed::Nothing,
    }
}

pub fn key(layers: &mut Layers, k: Key, pressed: bool) -> Routed {
    if !pressed {
        return Routed::Nothing;
    }
    let Some(l) = top(layers) else {
        return Routed::Nothing;
    };
    match l.press(k) {
        Reaction::Ignored => Routed::Nothing,
        Reaction::Handled => Routed::Handled,
        Reaction::Back => Routed::Back,
        Reaction::Submitted => Routed::Submitted,
    }
}

pub fn navigate(layers: &mut Layers, n: Nav) -> Routed {
    handled(top(layers).map(|l| l.navigate(n)))
}

pub fn scroll(layers: &mut Layers, at: Point, dx: f32, dy: f32, touch: bool) -> Routed {
    handled(top_with_pointer(layers).map(|l| l.scroll(at, dx, dy, touch)))
}

pub fn edit(layers: &mut Layers, text: &mut TextFocus, e: Edit) -> Routed {
    let _ = text;
    for l in layers.iter_mut() {
        if l.field().is_some() {
            l.edit(e);
            return Routed::Handled;
        }
        if l.modal() {
            break;
        }
    }
    Routed::Nothing
}

pub fn submit(layers: &mut Layers) -> Routed {
    for l in layers.iter_mut() {
        if l.field().is_some() {
            return match l.submit() {
                Reaction::Submitted => Routed::Submitted,
                Reaction::Back => Routed::Back,
                Reaction::Handled => Routed::Handled,
                Reaction::Ignored => Routed::Nothing,
            };
        }
        if l.modal() {
            break;
        }
    }
    Routed::Nothing
}

fn field_index_at(layer: &dyn Surface, p: Point) -> Option<usize> {
    let geom = layer.hits().field_geom()?;
    let field = layer.field()?;
    Some(field.index_from_display(geom.display_index_at(p.x)))
}

fn field_layer<'a, 'b>(layers: &'a mut Layers<'b>) -> Option<&'a mut (dyn Surface + 'b)> {
    layers
        .iter_mut()
        .find(|l| l.field().is_some())
        .map(|l| &mut **l)
}

pub fn field_press(layers: &mut Layers, p: Point, clicks: u8) -> Routed {
    let Some(l) = field_layer(layers) else {
        return Routed::Nothing;
    };
    let inside = l
        .hits()
        .field_geom()
        .is_some_and(|g| g.rect.contains(p.x, p.y));
    let Some(index) = field_index_at(&*l, p).filter(|_| inside) else {
        return Routed::Nothing;
    };
    l.edit(Edit::Caret {
        index,
        extend: false,
    });
    match clicks {
        2 => l.edit(Edit::SelectWord),
        3 => l.edit(Edit::SelectAll),
        _ => false,
    };
    Routed::Handled
}

pub fn field_drag(layers: &mut Layers, p: Point) -> Routed {
    let Some(l) = field_layer(layers) else {
        return Routed::Nothing;
    };
    let Some(index) = field_index_at(&*l, p) else {
        return Routed::Nothing;
    };
    l.edit(Edit::Caret {
        index,
        extend: true,
    });
    Routed::Handled
}

pub fn type_ahead(layers: &mut Layers, c: char) -> Routed {
    handled(top(layers).map(|l| l.type_ahead(c)))
}

pub fn back<S: Clone>(layers: &mut Layers, nav: &mut NavStack<S>, text: &mut TextFocus) -> Routed {
    if text.close_keyboard() {
        return Routed::Handled;
    }
    if let Some(l) = top(layers)
        && l.close_keyboard()
    {
        return Routed::Handled;
    }
    if let Some(l) = top(layers)
        && l.press(Key::Back) == Reaction::Handled
    {
        return Routed::Handled;
    }
    match nav.back(text) {
        BackOutcome::Popped => Routed::Back,
        BackOutcome::ClosedKeyboard => Routed::Handled,
        BackOutcome::Exit => Routed::Exit,
    }
}

pub fn command<S: Clone>(
    layers: &mut Layers,
    nav: &mut NavStack<S>,
    text: &mut TextFocus,
    cmd: &Command,
) -> Routed {
    match cmd {
        Command::Hover(p) => hover(layers, *p),
        Command::Click { at, .. } => click(layers, text, *at),
        Command::Key(Key::Back, true) => back(layers, nav, text),
        Command::Back => back(layers, nav, text),
        Command::Key(k, down) => key(layers, *k, *down),
        Command::Tab(fwd) => navigate(layers, Nav::Tab(*fwd)),
        Command::Jump(j) => navigate(layers, Nav::Jump(*j)),
        Command::Scroll { at, dx, dy, touch } => scroll(layers, *at, *dx, *dy, *touch),
        Command::Edit(e) => edit(layers, text, e.clone()),
        Command::Submit => submit(layers),
        Command::TypeAhead(c) => type_ahead(layers, *c),
        _ => Routed::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus::{Action, FocusGrid, RowSpec};
    use crate::text_focus::KeyboardHint;

    struct Page {
        grid: FocusGrid,
        hits: Hits,
        log: Vec<String>,
        field: Option<TextField>,
        pointer: bool,
        modal: bool,
        scrolled: f32,
    }

    impl Page {
        fn new(rows: usize) -> Self {
            let mut hits = Hits::default();
            for r in 0..rows {
                hits.item(Rect::new(0.0, r as f32 * 50.0, 200.0, 40.0), None, r, 0);
            }
            Self {
                grid: FocusGrid::new((0..rows).map(|_| RowSpec::strip(1)).collect()),
                hits,
                log: Vec::new(),
                field: None,
                pointer: true,
                modal: true,
                scrolled: 0.0,
            }
        }
    }

    impl Surface for Page {
        fn hits(&self) -> &Hits {
            &self.hits
        }

        fn focus_at(&mut self, row: usize, col: usize, via: FocusVia) -> bool {
            self.log.push(format!("focus {row} {via:?}"));
            self.grid.focus_at(row, col)
        }

        fn navigate(&mut self, n: Nav) -> bool {
            self.grid.navigate(n)
        }

        fn press(&mut self, key: Key) -> Reaction {
            match self.grid.press(key) {
                Action::Back => Reaction::Back,
                Action::Select => {
                    self.log.push("select".into());
                    Reaction::Handled
                }
                Action::Moved => Reaction::Handled,
                _ => Reaction::Ignored,
            }
        }

        fn scroll(&mut self, _: Point, _: f32, dy: f32, _: bool) -> bool {
            self.scrolled += dy;
            true
        }

        fn field(&self) -> Option<&TextField> {
            self.field.as_ref()
        }

        fn field_mut(&mut self) -> Option<&mut TextField> {
            self.field.as_mut()
        }

        fn submit(&mut self) -> Reaction {
            Reaction::Submitted
        }

        fn wants_pointer(&self) -> bool {
            self.pointer
        }

        fn modal(&self) -> bool {
            self.modal
        }
    }

    fn pt(x: f32, y: f32) -> Point {
        Point { x, y }
    }

    #[test]
    fn hover_only_focuses_with_the_hover_rule_and_never_activates() {
        let mut a = Page::new(3);
        let mut layers: Vec<&mut dyn Surface> = vec![&mut a];
        assert_eq!(hover(&mut layers, pt(10.0, 60.0)), Routed::Handled);
        assert_eq!(a.log, vec!["focus 1 Hover"]);
        assert_eq!(a.scrolled, 0.0);
    }

    #[test]
    fn a_tap_focuses_and_activates_without_a_hover_first() {
        let mut a = Page::new(3);
        let mut t = TextFocus::new();
        let mut layers: Vec<&mut dyn Surface> = vec![&mut a];
        assert_eq!(
            click(&mut layers, &mut t, pt(10.0, 110.0)),
            Routed::Activated
        );
        assert_eq!(a.log, vec!["focus 2 Tap", "select"]);
    }

    #[test]
    fn only_the_top_layer_receives_input() {
        let mut under = Page::new(3);
        let mut over = Page::new(1);
        {
            let mut layers: Vec<&mut dyn Surface> = vec![&mut over, &mut under];
            click(&mut layers, &mut TextFocus::new(), pt(10.0, 5.0));
            key(&mut layers, Key::Down, true);
            scroll(&mut layers, pt(1.0, 1.0), 0.0, 30.0, false);
        }
        assert_eq!(over.scrolled, 30.0);
        assert_eq!(under.scrolled, 0.0);
        assert!(under.log.is_empty());
    }

    #[test]
    fn a_layer_that_refuses_the_pointer_is_skipped_for_pointer_commands_only() {
        let mut under = Page::new(2);
        let mut over = Page::new(1);
        over.pointer = false;
        {
            let mut layers: Vec<&mut dyn Surface> = vec![&mut over, &mut under];
            hover(&mut layers, pt(10.0, 60.0));
            key(&mut layers, Key::Select, true);
        }
        assert_eq!(under.log, vec!["focus 1 Hover"]);
        assert_eq!(over.log, vec!["select"]);
    }

    #[test]
    fn text_edits_reach_the_top_field_through_one_path() {
        let mut page = Page::new(1);
        let mut dialog = Page::new(1);
        dialog.field = Some(TextField::new(20));
        {
            let mut layers: Vec<&mut dyn Surface> = vec![&mut dialog, &mut page];
            let mut t = TextFocus::new();
            assert!(text_entry_active(&layers, &t));
            edit(&mut layers, &mut t, Edit::Insert("hi".into()));
            assert_eq!(active_field(&layers).unwrap().text(), "hi");
            assert_eq!(submit(&mut layers), Routed::Submitted);
        }
        assert!(page.field.is_none());
    }

    #[test]
    fn a_press_in_the_field_places_the_caret_and_a_double_press_selects_a_word() {
        let mut page = Page::new(1);
        let mut f = TextField::new(40);
        f.set_text("abc def");
        page.field = Some(f);
        page.hits.set_field(FieldGeom {
            rect: Rect::new(0.0, 300.0, 200.0, 40.0),
            text_x: 10.0,
            caret_x: 10.0,
            edges: (0..=7).map(|i| (i, i as f32 * 10.0)).collect(),
        });
        let mut layers: Vec<&mut dyn Surface> = vec![&mut page];
        assert_eq!(
            field_press(&mut layers, pt(500.0, 310.0), 1),
            Routed::Nothing
        );
        assert_eq!(
            field_press(&mut layers, pt(10.0 + 51.0, 310.0), 1),
            Routed::Handled
        );
        assert_eq!(layers[0].field().unwrap().caret(), 5);
        assert_eq!(
            field_press(&mut layers, pt(10.0 + 51.0, 310.0), 2),
            Routed::Handled
        );
        assert_eq!(
            layers[0].field().unwrap().copy_text().as_deref(),
            Some("def")
        );
        assert_eq!(
            field_drag(&mut layers, pt(10.0 + 71.0, 310.0)),
            Routed::Handled
        );
        assert_eq!(layers[0].field().unwrap().caret(), 7);
    }

    #[test]
    fn an_edit_with_no_field_is_dropped() {
        let mut page = Page::new(1);
        let mut layers: Vec<&mut dyn Surface> = vec![&mut page];
        assert_eq!(
            edit(&mut layers, &mut TextFocus::new(), Edit::SelectAll),
            Routed::Nothing
        );
    }

    #[test]
    fn a_layer_that_owns_a_keyboard_closes_it_before_back_reaches_the_stack() {
        struct Typing {
            inner: Page,
            open: bool,
        }
        impl Surface for Typing {
            fn hits(&self) -> &Hits {
                self.inner.hits()
            }
            fn focus_at(&mut self, row: usize, col: usize, via: FocusVia) -> bool {
                self.inner.focus_at(row, col, via)
            }
            fn navigate(&mut self, n: Nav) -> bool {
                self.inner.navigate(n)
            }
            fn press(&mut self, key: Key) -> Reaction {
                self.inner.press(key)
            }
            fn close_keyboard(&mut self) -> bool {
                core::mem::replace(&mut self.open, false)
            }
        }
        let mut layer = Typing {
            inner: Page::new(1),
            open: true,
        };
        let mut nav = NavStack::new("home");
        nav.push("form");
        let mut t = TextFocus::new();
        let mut layers: Vec<&mut dyn Surface> = vec![&mut layer];
        assert_eq!(back(&mut layers, &mut nav, &mut t), Routed::Handled);
        assert_eq!(nav.depth(), 2);
        assert_eq!(back(&mut layers, &mut nav, &mut t), Routed::Back);
        assert_eq!(nav.depth(), 1);
    }

    #[test]
    fn back_closes_the_keyboard_then_asks_the_layer_then_pops_then_exits() {
        let mut page = Page::new(1);
        let mut nav = NavStack::new("home");
        let mut t = TextFocus::new();
        nav.push("detail");
        t.focus(1, KeyboardHint::Text);
        let mut layers: Vec<&mut dyn Surface> = vec![&mut page];
        assert_eq!(back(&mut layers, &mut nav, &mut t), Routed::Handled);
        assert_eq!(nav.depth(), 2);
        assert_eq!(back(&mut layers, &mut nav, &mut t), Routed::Back);
        assert_eq!(nav.depth(), 1);
        assert_eq!(back(&mut layers, &mut nav, &mut t), Routed::Exit);
    }

    #[test]
    fn command_routes_each_kind_to_one_function() {
        let mut page = Page::new(3);
        let mut nav = NavStack::new("home");
        let mut t = TextFocus::new();
        let mut layers: Vec<&mut dyn Surface> = vec![&mut page];
        assert_eq!(
            command(
                &mut layers,
                &mut nav,
                &mut t,
                &Command::Key(Key::Down, true)
            ),
            Routed::Handled
        );
        assert_eq!(
            command(&mut layers, &mut nav, &mut t, &Command::Hover(pt(5.0, 5.0))),
            Routed::Handled
        );
        assert_eq!(
            command(&mut layers, &mut nav, &mut t, &Command::Back),
            Routed::Exit
        );
        assert_eq!(
            command(&mut layers, &mut nav, &mut t, &Command::Quit),
            Routed::Nothing
        );
    }

    #[test]
    fn a_clipped_slot_cannot_be_hit_outside_its_clip() {
        let mut h = Hits::default();
        h.item(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Some(Rect::new(0.0, 0.0, 100.0, 40.0)),
            0,
            0,
        );
        assert_eq!(h.at(5.0, 30.0), Some(Target::Item(0, 0)));
        assert_eq!(h.at(5.0, 60.0), None);
        assert_eq!(h.rect_of(0, 0).unwrap().h, 40.0);
    }

    #[test]
    fn hits_carry_caret_edges_row_lookup_and_the_hold_flag() {
        let mut h = Hits::default();
        h.item(Rect::new(0.0, 100.0, 50.0, 40.0), None, 3, 0);
        h.item(Rect::new(60.0, 100.0, 50.0, 40.0), None, 3, 1);
        h.item(Rect::new(0.0, 150.0, 50.0, 40.0), None, 4, 0);
        h.tab(Rect::new(0.0, 0.0, 30.0, 20.0), 1);
        assert_eq!(h.row_at(120.0), Some(3));
        assert_eq!(h.row_at(400.0), None);
        assert_eq!(h.first_row(), Some(3));
        assert_eq!(h.items().count(), 3);
        assert_eq!(h.tabs().count(), 1);
        assert!(!h.held());
        h.hold_scroll();
        assert!(h.held());
        h.follow_focus();
        assert!(!h.held());
        let geom = FieldGeom {
            rect: Rect::new(0.0, 300.0, 200.0, 40.0),
            text_x: 10.0,
            caret_x: 30.0,
            edges: vec![(0, 0.0), (1, 12.0), (2, 25.0)],
        };
        h.set_field(geom.clone());
        assert_eq!(h.at(5.0, 310.0), Some(Target::Field));
        assert_eq!(h.field_geom(), Some(&geom));
        assert_eq!(geom.display_index_at(10.0 + 13.0), 1);
        assert_eq!(geom.display_index_at(500.0), 2);
        h.begin();
        assert!(h.field_geom().is_none());
        assert!(h.is_empty());
        assert_eq!(h.first_row(), None);
    }

    #[test]
    fn hits_own_the_row_scroller_and_a_wheel_or_drag_holds_it() {
        let h = Hits::default();
        assert_eq!(h.follow_rows(34.0, 40, 6, true), 34.0);
        assert_eq!(h.follow_rows(34.0, 10, 6, true), 4.0);
        assert!(h.scroll_rows(-2.0, true, None));
        assert!(h.held());
        assert_eq!(h.row_offset(), 2.0);
        assert_eq!(h.follow_rows(0.0, 80, 6, true), 2.0);
        assert!(h.scroll_rows(500.0, false, None));
        assert_eq!(h.row_scroller().target(), 74.0);
        assert!(!h.scroll_rows(10.0, false, None));
        h.reset_rows();
        assert!(!h.held());
        assert_eq!(h.row_offset(), 0.0);
        h.follow_rows(30.0, 80, 6, true);
        h.step_rows(0.1);
        assert_eq!(h.row_offset(), 30.0);
    }

    #[test]
    fn an_edit_reaches_the_surface_that_owns_the_field_through_its_edit_hook() {
        struct Owner(Vec<Edit>, TextField, Hits);
        impl Surface for Owner {
            fn hits(&self) -> &Hits {
                &self.2
            }
            fn focus_at(&mut self, _: usize, _: usize, _: FocusVia) -> bool {
                false
            }
            fn navigate(&mut self, _: Nav) -> bool {
                false
            }
            fn press(&mut self, _: Key) -> Reaction {
                Reaction::Ignored
            }
            fn field(&self) -> Option<&TextField> {
                Some(&self.1)
            }
            fn edit(&mut self, e: Edit) -> bool {
                self.0.push(e);
                true
            }
        }
        let mut o = Owner(Vec::new(), TextField::new(5), Hits::default());
        {
            let mut layers: Vec<&mut dyn Surface> = vec![&mut o];
            let r = edit(&mut layers, &mut TextFocus::new(), Edit::SelectAll);
            assert_eq!(r, Routed::Handled);
        }
        assert_eq!(o.0, vec![Edit::SelectAll]);
    }

    #[test]
    fn tabs_and_field_targets_are_routed() {
        struct Tabs(Hits, Vec<usize>, TextField);
        impl Surface for Tabs {
            fn hits(&self) -> &Hits {
                &self.0
            }
            fn focus_at(&mut self, _: usize, _: usize, _: FocusVia) -> bool {
                false
            }
            fn navigate(&mut self, _: Nav) -> bool {
                false
            }
            fn press(&mut self, _: Key) -> Reaction {
                Reaction::Ignored
            }
            fn select_tab(&mut self, i: usize) -> bool {
                self.1.push(i);
                true
            }
            fn field(&self) -> Option<&TextField> {
                Some(&self.2)
            }
        }
        let mut h = Hits::default();
        h.tab(Rect::new(0.0, 0.0, 50.0, 20.0), 3);
        h.field(Rect::new(0.0, 100.0, 200.0, 40.0));
        let mut s = Tabs(h, Vec::new(), TextField::new(5));
        let mut t = TextFocus::new();
        t.focus(1, KeyboardHint::Text);
        t.close_keyboard();
        {
            let mut layers: Vec<&mut dyn Surface> = vec![&mut s];
            assert_eq!(
                click(&mut layers, &mut t, pt(10.0, 10.0)),
                Routed::Activated
            );
            assert_eq!(click(&mut layers, &mut t, pt(10.0, 110.0)), Routed::Handled);
        }
        assert_eq!(s.1, vec![3]);
        assert!(t.keyboard_visible());
    }
}
