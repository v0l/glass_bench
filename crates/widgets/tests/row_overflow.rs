use glass_bench_core::Rect;
use glass_bench_widgets::{DrawOp, Harness, Id, Look, MenuRow, Query, Responses, Space, Tree};

const LONG: &str = "a row label that is far too long to fit on one line of a narrow window at all";
const ROW: &str = "row";

type Build = fn(&mut Tree);

fn rows() -> [(&'static str, Build); 6] {
    [
        ("list_row", |t| {
            t.list_row(Id::new(ROW)).h(40.0);
            t.label(LONG);
            t.end();
        }),
        ("flex label and trailing value", |t| {
            t.list_row(Id::new(ROW)).h(40.0).gap(Space::Sm);
            t.label(LONG).flex(1.0);
            t.label("Ctrl+Q").dim();
            t.end();
        }),
        ("two long labels", |t| {
            t.list_row(Id::new(ROW)).h(40.0).gap(Space::Sm);
            t.label(LONG);
            t.label(LONG);
            t.end();
        }),
        ("label in a column", |t| {
            t.list_row(Id::new(ROW)).h(56.0);
            t.col().flex(1.0);
            t.label(LONG);
            t.end();
            t.end();
        }),
        ("menu_row", |t| {
            t.menu_row(Id::new(ROW), MenuRow::new(LONG).accel("Ctrl+Shift+Q"));
        }),
        ("person_row", |t| {
            t.person_row(Id::new(ROW), "someone", None, LONG);
        }),
    ]
}

fn painted(build: Build) -> (Rect, Vec<(Rect, usize, String)>) {
    let mut h = Harness::new(Look::cinema(), 320.0, 300.0);
    let mut frame = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col();
        build(t);
        t.end();
    };
    h.settle(&mut frame);
    h.ui.paint_ops();
    let row = h.ui.responses.get(Id::new(ROW)).rect;
    let texts =
        h.ui.ops
            .iter()
            .filter_map(|o| match o {
                DrawOp::Text { x, y, style, s } => Some((
                    Rect::new(
                        *x,
                        *y,
                        style.max_width.unwrap_or(f32::INFINITY),
                        style.size * style.line_height,
                    ),
                    style.max_lines,
                    h.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize].to_string(),
                )),
                _ => None,
            })
            .collect();
    (row, texts)
}

#[test]
fn a_long_row_label_stays_inside_its_row() {
    for (name, build) in rows() {
        let (row, texts) = painted(build);
        assert!(!texts.is_empty(), "{name}: nothing painted");
        for (r, lines, text) in texts {
            assert_eq!(lines, 1, "{name}: {text:?} may wrap past the row");
            assert!(
                r.x >= row.x - 0.5 && r.right() <= row.right() + 0.5,
                "{name}: {text:?} at {r:?} leaves {row:?} sideways"
            );
            assert!(
                r.y >= row.y - 0.5 && r.bottom() <= row.bottom() + 0.5,
                "{name}: {text:?} at {r:?} leaves {row:?} downwards"
            );
        }
    }
}

#[test]
fn a_long_row_label_does_not_run_into_the_text_beside_it() {
    for (name, build) in rows() {
        let (_, texts) = painted(build);
        for (i, a) in texts.iter().enumerate() {
            for b in &texts[i + 1..] {
                assert!(
                    a.0.right() <= b.0.x + 0.5 || b.0.right() <= a.0.x + 0.5,
                    "{name}: {a:?} overlaps {b:?}"
                );
            }
        }
    }
}

#[test]
fn a_row_label_that_asks_to_wrap_keeps_its_lines() {
    let (_, texts) = painted(|t| {
        t.list_row(Id::new(ROW));
        t.label(LONG).flex(1.0).wrap_lines(3);
        t.end();
    });
    assert_eq!(texts[0].1, 3);
}
