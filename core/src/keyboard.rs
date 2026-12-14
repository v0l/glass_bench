use crate::prelude::*;
use crate::focus::{Action, Align, FocusGrid, Key, Nav, RowSpec};
use crate::text_field::{Edit, TextField};

pub const MAX_LEN: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Char(char),
    Shift,
    Toggle,
    Space,
    Delete,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    Done,
    Back,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyLayout {
    pub rows: Vec<String>,
    pub actions: Vec<(Cell, f32)>,
    pub key_w: f32,
    pub key_gap: f32,
}

impl KeyLayout {
    pub fn qwerty() -> Self {
        Self {
            rows: [
                "1234567890",
                "qwertyuiop",
                "asdfghjkl-",
                "zxcvbnm._@",
                "!#$%&*+/:?",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            actions: vec![
                (Cell::Shift, 1.8),
                (Cell::Toggle, 1.8),
                (Cell::Space, 2.8),
                (Cell::Delete, 1.8),
                (Cell::Done, 2.8),
            ],
            key_w: 1.0,
            key_gap: 0.125,
        }
    }

    pub fn digits() -> Self {
        Self {
            rows: ["123", "456", "789", "0.-"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            actions: vec![(Cell::Delete, 1.0), (Cell::Done, 2.0)],
            key_w: 1.0,
            key_gap: 0.125,
        }
    }

    pub fn cols(&self) -> usize {
        self.rows
            .iter()
            .map(|r| r.chars().count())
            .max()
            .unwrap_or(0)
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn action_row(&self) -> usize {
        self.rows.len()
    }

    pub fn width(&self) -> f32 {
        let n = self.cols() as f32;
        n * self.key_w + (n - 1.0).max(0.0) * self.key_gap
    }

    pub fn key_span(&self, col: usize) -> (f32, f32) {
        let x = col as f32 * (self.key_w + self.key_gap);
        (x, x + self.key_w)
    }

    pub fn action_spans(&self) -> Vec<(f32, f32)> {
        let total: f32 = self.actions.iter().map(|a| a.1).sum();
        let gaps = self.key_gap * (self.actions.len().saturating_sub(1)) as f32;
        let unit = (self.width() - gaps) / total.max(0.001);
        let mut x = 0.0;
        self.actions
            .iter()
            .map(|(_, w)| {
                let s = (x, x + w * unit);
                x += w * unit + self.key_gap;
                s
            })
            .collect()
    }
}

#[derive(Clone, Debug)]
pub struct Keyboard {
    pub field: TextField,
    pub shift: bool,
    pub done_label: String,
    layout: KeyLayout,
    grid: FocusGrid,
}

impl Keyboard {
    pub fn new(layout: KeyLayout, secret: bool, done_label: &str) -> Keyboard {
        let cols = layout.cols();
        let key_spans: Vec<(f32, f32)> = (0..cols).map(|c| layout.key_span(c)).collect();
        let mut specs: Vec<RowSpec> = layout
            .rows
            .iter()
            .map(|r| RowSpec::strip(r.chars().count()).with_spans(key_spans.clone()))
            .collect();
        specs.push(RowSpec::strip(layout.actions.len()).with_spans(layout.action_spans()));
        let mut grid = FocusGrid::new(specs).aligned(Align::Column);
        grid.set_focus(layout.rows.len().min(2).saturating_sub(1), 0);
        Keyboard {
            field: if secret {
                TextField::new(MAX_LEN).secret()
            } else {
                TextField::new(MAX_LEN)
            },
            shift: false,
            done_label: done_label.into(),
            layout,
            grid,
        }
    }

    pub fn qwerty(secret: bool, done_label: &str) -> Keyboard {
        Keyboard::new(KeyLayout::qwerty(), secret, done_label)
    }

    pub fn with_text(mut self, text: &str) -> Keyboard {
        self.field.set_text(text);
        self
    }

    pub fn layout(&self) -> &KeyLayout {
        &self.layout
    }

    pub fn grid(&self) -> &FocusGrid {
        &self.grid
    }

    pub fn focus(&self) -> (usize, usize) {
        let f = self.grid.focus();
        (f.row, f.col)
    }

    pub fn cell(&self, row: usize, col: usize) -> Option<Cell> {
        if row == self.layout.action_row() {
            return self.layout.actions.get(col).map(|a| a.0);
        }
        let c = self.layout.rows.get(row)?.chars().nth(col)?;
        Some(Cell::Char(if self.shift {
            c.to_uppercase().next().unwrap_or(c)
        } else {
            c
        }))
    }

    pub fn label(&self, cell: Cell) -> String {
        match cell {
            Cell::Char(c) => c.to_string(),
            Cell::Shift => "Shift".into(),
            Cell::Space => "Space".into(),
            Cell::Delete => "Delete".into(),
            Cell::Toggle if self.field.is_secret() => {
                if self.field.reveal { "Hide" } else { "Show" }.into()
            }
            Cell::Toggle => "Clear".into(),
            Cell::Done => self.done_label.clone(),
        }
    }

    pub fn text(&self) -> &str {
        self.field.text()
    }

    pub fn shown(&self) -> String {
        self.field.display().text
    }

    pub fn focus_cell(&mut self, row: usize, col: usize) -> bool {
        self.grid.focus_at(row, col)
    }

    pub fn navigate(&mut self, n: Nav) -> bool {
        self.grid.navigate(n)
    }

    pub fn press(&mut self, key: Key) -> Outcome {
        match self.grid.press(key) {
            Action::Back => Outcome::Back,
            Action::Select => {
                let (r, c) = self.focus();
                match self.cell(r, c) {
                    Some(Cell::Done) => Outcome::Done,
                    Some(cell) => {
                        self.apply(cell);
                        Outcome::None
                    }
                    None => Outcome::None,
                }
            }
            _ => Outcome::None,
        }
    }

    pub fn tap(&mut self, row: usize, col: usize) -> Outcome {
        self.grid.focus_at(row, col);
        self.press(Key::Select)
    }

    fn apply(&mut self, cell: Cell) {
        match cell {
            Cell::Char(c) => {
                self.type_char(c);
                self.shift = false;
            }
            Cell::Shift => self.shift = !self.shift,
            Cell::Space => self.type_char(' '),
            Cell::Delete => self.backspace(),
            Cell::Toggle if self.field.is_secret() => self.field.reveal = !self.field.reveal,
            Cell::Toggle => self.field.clear(),
            Cell::Done => {}
        }
    }

    pub fn type_char(&mut self, c: char) {
        self.field.apply(Edit::Insert(c.to_string()));
    }

    pub fn edit(&mut self, e: Edit) {
        self.field.apply(e);
    }

    pub fn backspace(&mut self) {
        self.field.apply(Edit::Backspace { word: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kb() -> Keyboard {
        Keyboard::qwerty(false, "Next")
    }

    fn select_at(k: &mut Keyboard, row: usize, col: usize) -> Outcome {
        k.tap(row, col)
    }

    #[test]
    fn letters_digits_and_symbols_are_typed_with_select() {
        let mut k = kb();
        select_at(&mut k, 1, 0);
        select_at(&mut k, 0, 3);
        select_at(&mut k, 4, 0);
        assert_eq!(k.text(), "q4!");
    }

    #[test]
    fn shift_applies_to_one_letter_then_resets() {
        let mut k = kb();
        let a = k.layout().action_row();
        select_at(&mut k, a, 0);
        assert!(k.shift);
        select_at(&mut k, 1, 0);
        select_at(&mut k, 1, 0);
        assert_eq!(k.text(), "Qq");
        assert!(!k.shift);
    }

    #[test]
    fn secret_text_is_masked_until_shown() {
        let mut k = Keyboard::qwerty(true, "Join").with_text("abc");
        let a = k.layout().action_row();
        assert_eq!(k.shown(), "\u{2022}\u{2022}\u{2022}");
        select_at(&mut k, a, 1);
        assert_eq!(k.shown(), "abc");
        assert_eq!(k.label(Cell::Toggle), "Hide");
    }

    #[test]
    fn plain_fields_clear_instead_of_reveal() {
        let mut k = kb().with_text("abc");
        let a = k.layout().action_row();
        assert_eq!(k.label(Cell::Toggle), "Clear");
        select_at(&mut k, a, 1);
        assert!(k.text().is_empty());
    }

    #[test]
    fn delete_removes_and_done_and_back_are_reported() {
        let mut k = kb().with_text("ab");
        let a = k.layout().action_row();
        select_at(&mut k, a, 3);
        assert_eq!(k.text(), "a");
        assert_eq!(select_at(&mut k, a, 4), Outcome::Done);
        assert_eq!(k.press(Key::Back), Outcome::Back);
    }

    #[test]
    fn typed_characters_keep_unicode_drop_controls_and_are_capped() {
        let mut k = kb();
        k.type_char('a');
        k.type_char('\n');
        k.type_char('\u{e9}');
        for _ in 0..MAX_LEN + 200 {
            k.type_char('x');
        }
        assert!(k.text().starts_with("a\u{e9}x"));
        assert_eq!(k.text().chars().count(), MAX_LEN);
    }

    #[test]
    fn the_cap_holds_a_linux_path_max_path_and_a_2048_character_url() {
        const { assert!(MAX_LEN >= 4096) };
        let mut k = kb();
        for _ in 0..4000 {
            k.type_char('p');
        }
        assert_eq!(k.text().chars().count(), 4000);
    }

    #[test]
    fn a_paste_goes_through_the_same_field() {
        let mut k = kb();
        k.edit(Edit::Paste("hello world".into()));
        assert_eq!(k.text(), "hello world");
    }

    #[test]
    fn down_then_up_returns_to_the_same_key_from_every_key() {
        let a = kb().layout().action_row();
        for r in 0..=a {
            let len = if r == a { 5 } else { 10 };
            for c in 0..len {
                let mut k = kb();
                k.focus_cell(r, c);
                if r < a {
                    k.press(Key::Down);
                    k.press(Key::Up);
                } else {
                    k.press(Key::Up);
                    k.press(Key::Down);
                }
                assert_eq!(k.focus(), (r, c), "from row {r} col {c}");
            }
        }
    }

    #[test]
    fn the_bottom_letter_row_maps_to_the_action_cell_under_it() {
        let expected = [0, 0, 1, 2, 2, 2, 3, 4, 4, 4];
        let last = kb().layout().row_count() - 1;
        let a = kb().layout().action_row();
        for (c, want) in expected.iter().enumerate() {
            let mut k = kb();
            k.focus_cell(last, c);
            k.press(Key::Down);
            assert_eq!(k.focus(), (a, *want), "column {c}");
        }
    }

    #[test]
    fn the_action_row_is_as_wide_as_the_letter_rows() {
        let l = KeyLayout::qwerty();
        let last = l.action_spans().last().unwrap().1;
        assert!((last - l.width()).abs() < 1e-4);
    }

    #[test]
    fn a_digit_pad_is_a_layout_not_a_new_keyboard() {
        let mut k = Keyboard::new(KeyLayout::digits(), false, "Go");
        k.tap(0, 0);
        k.tap(3, 0);
        k.tap(4, 1);
        assert_eq!(k.text(), "10");
        assert_eq!(k.tap(4, 1), Outcome::Done);
    }

    #[test]
    fn arrows_move_between_rows_and_the_action_row() {
        let mut k = kb();
        assert_eq!(k.focus(), (1, 0));
        k.press(Key::Right);
        k.press(Key::Down);
        assert_eq!(k.focus(), (2, 1));
        for _ in 0..4 {
            k.press(Key::Down);
        }
        assert_eq!(k.focus().0, k.layout().action_row());
        assert_eq!(k.press(Key::Down), Outcome::None);
    }
}
