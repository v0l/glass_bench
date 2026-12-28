use glass_bench_core::Rect;
use glass_bench_core::input::{Event, Ime, Point, TouchPhase};
use glass_bench_core::text_field::TextState;
use glass_bench_core::text_focus::KeyboardHint;
use smithay_client_toolkit::reexports::protocols::wp::text_input::zv3::client::zwp_text_input_v3::{
    ContentHint, ContentPurpose,
};

const SURROUNDING_MAX: usize = 4000;

pub(crate) struct Touches<S>(Vec<(u64, S, Point)>);

impl<S: Clone + PartialEq> Touches<S> {
    pub(crate) fn new() -> Touches<S> {
        Touches(Vec::new())
    }

    pub(crate) fn down(&mut self, id: u64, surface: S, at: Point) -> Event {
        self.0.retain(|t| t.0 != id);
        self.0.push((id, surface, at));
        touch(id, TouchPhase::Started, at)
    }

    pub(crate) fn surface(&self, id: u64) -> Option<S> {
        self.0.iter().find(|t| t.0 == id).map(|t| t.1.clone())
    }

    pub(crate) fn moved(&mut self, id: u64, at: Point) -> Option<(S, Event)> {
        let t = self.0.iter_mut().find(|t| t.0 == id)?;
        t.2 = at;
        Some((t.1.clone(), touch(id, TouchPhase::Moved, at)))
    }

    pub(crate) fn up(&mut self, id: u64) -> Option<(S, Event)> {
        let i = self.0.iter().position(|t| t.0 == id)?;
        let (id, surface, at) = self.0.remove(i);
        Some((surface, touch(id, TouchPhase::Ended, at)))
    }

    pub(crate) fn cancel(&mut self) -> Vec<(S, Event)> {
        self.0
            .drain(..)
            .map(|(id, surface, at)| (surface, touch(id, TouchPhase::Cancelled, at)))
            .collect()
    }
}

fn touch(id: u64, phase: TouchPhase, at: Point) -> Event {
    Event::Touch { id, phase, at }
}

#[derive(Default)]
pub(crate) struct Composition {
    preedit: Option<(String, Option<(usize, usize)>)>,
    commit: Option<String>,
    delete: (usize, usize),
    composing: bool,
}

impl Composition {
    pub(crate) fn preedit(&mut self, text: Option<String>, begin: i32, end: i32) {
        let cursor = usize::try_from(begin).ok().zip(usize::try_from(end).ok());
        self.preedit = text.map(|t| (t, cursor));
    }

    pub(crate) fn commit(&mut self, text: Option<String>) {
        self.commit = text;
    }

    pub(crate) fn delete(&mut self, before: u32, after: u32) {
        self.delete = (before as usize, after as usize);
    }

    pub(crate) fn done(&mut self, field: Option<&TextState>) -> Vec<Event> {
        let mut out = Vec::new();
        let (before, after) = std::mem::take(&mut self.delete);
        if before + after > 0
            && let Some(field) = field
        {
            out.push(Event::Ime(Ime::Replace(deleted(field, before, after))));
        }
        if let Some(text) = self.commit.take() {
            out.push(Event::Ime(Ime::Commit(text)));
        }
        match self.preedit.take() {
            Some((text, cursor)) if !text.is_empty() => {
                self.composing = true;
                out.push(Event::Ime(Ime::Preedit { text, cursor }));
            }
            _ => out.extend(self.clear()),
        }
        out
    }

    pub(crate) fn clear(&mut self) -> Option<Event> {
        std::mem::take(&mut self.composing).then(|| {
            Event::Ime(Ime::Preedit {
                text: String::new(),
                cursor: None,
            })
        })
    }
}

fn floor(s: &str, at: usize) -> usize {
    let mut at = at.min(s.len());
    while !s.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn ceil(s: &str, at: usize) -> usize {
    let mut at = at.min(s.len());
    while !s.is_char_boundary(at) {
        at += 1;
    }
    at
}

fn deleted(field: &TextState, before: usize, after: usize) -> TextState {
    let text = &field.text;
    let low = floor(text, field.anchor.min(field.caret));
    let high = floor(text, field.anchor.max(field.caret));
    let start = floor(text, low.saturating_sub(before));
    let end = ceil(text, high.saturating_add(after));
    let moved = |at: usize| floor(text, at).saturating_sub(low - start);
    TextState {
        text: [&text[..start], &text[low..high], &text[end..]].concat(),
        anchor: moved(field.anchor),
        caret: moved(field.caret),
        marked: None,
    }
}

pub(crate) fn surrounding(field: &TextState) -> (String, i32, i32) {
    let text = &field.text;
    let caret = floor(text, field.caret);
    let start = ceil(
        text,
        caret
            .saturating_sub(SURROUNDING_MAX / 2)
            .min(text.len().saturating_sub(SURROUNDING_MAX)),
    );
    let end = floor(text, start + SURROUNDING_MAX);
    let at = |v: usize| (floor(text, v).clamp(start, end) - start) as i32;
    (
        text[start..end].to_string(),
        at(field.caret),
        at(field.anchor),
    )
}

#[derive(Clone, PartialEq)]
pub(crate) struct Wanted {
    pub(crate) hint: KeyboardHint,
    pub(crate) field: Option<TextState>,
    pub(crate) caret: Option<(i32, i32, i32, i32)>,
}

pub(crate) fn cursor_rectangle(caret: Rect, scale: f64) -> (i32, i32, i32, i32) {
    let surface = |v: f32| (f64::from(v) / scale).round() as i32;
    (
        surface(caret.x),
        surface(caret.y),
        surface(caret.w).max(1),
        surface(caret.h).max(1),
    )
}

pub(crate) fn content_type(hint: KeyboardHint) -> (ContentHint, ContentPurpose) {
    match hint {
        KeyboardHint::Text | KeyboardHint::Search => (ContentHint::None, ContentPurpose::Normal),
        KeyboardHint::Number => (ContentHint::None, ContentPurpose::Number),
        KeyboardHint::Url => (ContentHint::None, ContentPurpose::Url),
        KeyboardHint::Password => (
            ContentHint::SensitiveData | ContentHint::HiddenText,
            ContentPurpose::Password,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32) -> Point {
        Point { x, y: 1.0 }
    }

    fn field(text: &str, anchor: usize, caret: usize) -> TextState {
        TextState {
            text: text.into(),
            anchor,
            caret,
            marked: None,
        }
    }

    fn preedit(text: &str, cursor: Option<(usize, usize)>) -> Event {
        Event::Ime(Ime::Preedit {
            text: text.into(),
            cursor,
        })
    }

    #[test]
    fn a_finger_keeps_its_surface_and_last_position_until_it_lifts() {
        let mut t = Touches::new();
        assert_eq!(
            t.down(0, 'a', p(1.0)),
            touch(0, TouchPhase::Started, p(1.0))
        );
        t.down(1, 'b', p(2.0));
        assert_eq!(
            t.moved(0, p(3.0)),
            Some(('a', touch(0, TouchPhase::Moved, p(3.0))))
        );
        assert_eq!(t.up(0), Some(('a', touch(0, TouchPhase::Ended, p(3.0)))));
        assert_eq!(t.up(0), None);
        assert_eq!(
            t.cancel(),
            vec![('b', touch(1, TouchPhase::Cancelled, p(2.0)))]
        );
        assert_eq!(t.moved(1, p(4.0)), None);
    }

    #[test]
    fn composed_text_is_previewed_then_committed() {
        let mut c = Composition::default();
        c.preedit(Some("ni".into()), 2, 2);
        assert_eq!(c.done(None), vec![preedit("ni", Some((2, 2)))]);
        c.commit(Some("你".into()));
        assert_eq!(
            c.done(None),
            vec![Event::Ime(Ime::Commit("你".into())), preedit("", None)]
        );
        assert_eq!(c.done(None), Vec::new());
        c.preedit(Some("x".into()), -1, -1);
        assert_eq!(c.done(None), vec![preedit("x", None)]);
        assert_eq!(c.clear(), Some(preedit("", None)));
        assert_eq!(c.clear(), None);
    }

    #[test]
    fn deleting_around_the_caret_replaces_the_field_on_char_boundaries() {
        let mut c = Composition::default();
        c.delete(2, 1);
        c.commit(Some("e".into()));
        assert_eq!(
            c.done(Some(&field("aébc", 3, 3))),
            vec![
                Event::Ime(Ime::Replace(field("ac", 1, 1))),
                Event::Ime(Ime::Commit("e".into())),
            ]
        );
        assert_eq!(deleted(&field("abcdef", 4, 2), 1, 1), field("acdf", 3, 1));
        assert_eq!(deleted(&field("é", 2, 2), 1, 9), field("", 0, 0));
    }

    #[test]
    fn surrounding_text_fits_the_protocol_and_keeps_the_caret() {
        assert_eq!(surrounding(&field("héllo", 1, 3)), ("héllo".into(), 3, 1));
        for caret in [0, 3000, 9000] {
            let long = "é".repeat(4500);
            let (text, at, anchor) = surrounding(&field(&long, caret, caret));
            assert!(text.len() <= SURROUNDING_MAX && text.len() >= SURROUNDING_MAX - 2);
            assert!(text.is_char_boundary(at as usize));
            assert_eq!(at, anchor);
        }
    }

    #[test]
    fn the_cursor_rectangle_is_in_surface_units() {
        let caret = Rect::new(300.0, 30.0, 1.0, 45.0);
        assert_eq!(cursor_rectangle(caret, 1.5), (200, 20, 1, 30));
        assert_eq!(cursor_rectangle(caret, 1.0), (300, 30, 1, 45));
    }

    #[test]
    fn a_password_is_marked_sensitive() {
        let (hint, purpose) = content_type(KeyboardHint::Password);
        assert!(hint.contains(ContentHint::SensitiveData));
        assert_eq!(purpose, ContentPurpose::Password);
    }
}
