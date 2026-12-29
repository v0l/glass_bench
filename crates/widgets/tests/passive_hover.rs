use glasswork_widgets::{Harness, Id, Look, Query, Responses, Tree};

const ROW: Id = Id::new("row");
const MARK: Id = Id::new("mark");

fn build(t: &mut Tree, _: &Responses, _: &Query) {
    t.list_row(ROW).h(60.0).passive();
    t.col();
    t.label("Words inside a column");
    t.end();
    t.custom(MARK, 20.0, 20.0);
    t.end();
}

#[test]
fn a_passive_row_is_hovered_over_its_contents_and_its_free_space() {
    for scale in [1.0, 1.25] {
        let mut h = Harness::new(Look::cinema(), 600.0, 200.0);
        h.ui.scale.factor = scale;
        h.settle(&mut build);
        let row = h.rect(ROW);
        let words =
            h.ui.tree
                .nodes
                .iter()
                .find(|n| n.text.1 > 0)
                .expect("a label")
                .rect;
        let free = (row.right() - 2.0, row.y + 2.0);
        let mark = h.rect(MARK).center();
        for (x, y) in [words.center(), mark, free] {
            h.move_to(x * scale, y * scale);
            h.settle(&mut build);
            assert_eq!(h.ui.hovered(), ROW, "at {x},{y} scale {scale}");
        }
    }
}
