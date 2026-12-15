use crate::gestures::Gesture;
use crate::prelude::*;
use crate::text_field::Edit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextMenuRequest {
    Open,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TouchEdits {
    pub edits: Vec<Edit>,
    pub menu: Option<TextMenuRequest>,
    pub open_keyboard: bool,
}

pub fn touch_edits(g: &Gesture, index: usize, selecting: bool) -> TouchEdits {
    match g {
        Gesture::Tap(_) => TouchEdits {
            edits: vec![Edit::Caret {
                index,
                extend: false,
            }],
            menu: None,
            open_keyboard: true,
        },
        Gesture::LongPress(_) => TouchEdits {
            edits: vec![
                Edit::Caret {
                    index,
                    extend: false,
                },
                Edit::SelectWord,
            ],
            menu: Some(TextMenuRequest::Open),
            open_keyboard: false,
        },
        Gesture::Drag { .. } if selecting => TouchEdits {
            edits: vec![Edit::Caret {
                index,
                extend: true,
            }],
            ..TouchEdits::default()
        },
        _ => TouchEdits::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Point;
    use crate::text_field::TextField;

    fn p() -> Point {
        Point { x: 0.0, y: 0.0 }
    }

    #[test]
    fn a_tap_places_the_caret_and_opens_the_keyboard() {
        let mut f = TextField::new(40).with_text("hello world");
        let t = touch_edits(&Gesture::Tap(p()), 3, false);
        assert!(t.open_keyboard);
        for e in t.edits {
            f.apply(e);
        }
        assert_eq!(f.caret(), 3);
        assert_eq!(f.selection(), None);
    }

    #[test]
    fn a_long_press_selects_the_word_and_asks_for_the_menu() {
        let mut f = TextField::new(40).with_text("hello world");
        let t = touch_edits(&Gesture::LongPress(p()), 8, false);
        assert_eq!(t.menu, Some(TextMenuRequest::Open));
        for e in t.edits {
            f.apply(e);
        }
        assert_eq!(f.selected_text().as_deref(), Some("world"));
    }

    #[test]
    fn a_drag_after_a_long_press_extends_the_selection() {
        let mut f = TextField::new(40).with_text("hello world");
        for e in touch_edits(&Gesture::LongPress(p()), 1, false).edits {
            f.apply(e);
        }
        let drag = Gesture::Drag {
            dx: 0.0,
            dy: 0.0,
            at: p(),
        };
        for e in touch_edits(&drag, 11, true).edits {
            f.apply(e);
        }
        assert_eq!(f.selected_text().as_deref(), Some("hello world"));
        assert!(touch_edits(&drag, 11, false).edits.is_empty());
    }
}
