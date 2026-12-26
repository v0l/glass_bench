use glass_bench_core::Rect;
use glass_bench_core::input::{Event, KeyName};
use glass_bench_widgets::{Align, Harness, Id, Look, Query, Responses, Space, Tree};

const PITCH: f32 = 112.0;
const COLS: usize = 4;
const HEAD_H: f32 = 300.0;
const VIEW_W: f32 = 800.0;
const VIEW_H: f32 = 600.0;

fn page() -> Id {
    Id::new("page")
}
fn grid() -> Id {
    Id::new("grid")
}
fn head() -> Id {
    Id::new("head")
}
fn cell(i: usize) -> Id {
    Id::new("cell").index(i as u32)
}

fn screen(t: &mut Tree, q: &Query, count: usize, built: &mut Vec<usize>) {
    built.clear();
    t.scroll(page()).expand();
    t.col().align(Align::Stretch);
    t.custom(head(), 0.0, HEAD_H).w(-1.0);
    let window = q.grid_window(grid(), count, COLS, PITCH);
    t.vgrid(grid(), count, COLS, PITCH, window).gap(Space::Md);
    for i in window.0..window.1 {
        t.card(cell(i));
        t.end();
        built.push(i);
    }
    t.end();
    t.end();
    t.end();
}

struct Run {
    h: Harness,
    count: usize,
    built: Vec<usize>,
}

impl Run {
    fn new(count: usize) -> Run {
        let mut run = Run {
            h: Harness::new(Look::cinema(), VIEW_W, VIEW_H),
            count,
            built: Vec::new(),
        };
        run.settle();
        run
    }

    fn step(&mut self) {
        let (count, built) = (self.count, &mut self.built);
        self.h
            .step(1.0 / 60.0, &mut |t: &mut Tree, _: &Responses, q: &Query| {
                screen(t, q, count, built)
            });
    }

    fn settle(&mut self) {
        for _ in 0..90 {
            self.step();
        }
    }

    fn wheel(&mut self, lines: f32) {
        self.h.move_to(VIEW_W / 2.0, VIEW_H / 2.0);
        self.h.wheel(lines);
        self.step();
    }

    fn scroll_to_end(&mut self) {
        for _ in 0..4000 {
            self.wheel(20.0);
        }
        self.settle();
    }

    fn visible(&self) -> Vec<usize> {
        self.built
            .iter()
            .copied()
            .filter(|i| {
                let r = self.h.rect(cell(*i));
                r.bottom() > 0.0 && r.y < VIEW_H
            })
            .collect()
    }
}

#[test]
fn built_cells_do_not_depend_on_the_item_count() {
    let small = Run::new(100);
    let large = Run::new(5000);
    assert_eq!(small.built, large.built);
    assert!(small.built.len() < 40, "{}", small.built.len());
}

#[test]
fn cells_sit_in_columns_below_what_is_above_the_grid() {
    let run = Run::new(5000);
    let first: Rect = run.h.rect(cell(0));
    let next_row = run.h.rect(cell(COLS));
    assert_eq!(first.y, HEAD_H);
    assert_eq!(next_row.y, HEAD_H + PITCH);
    assert_eq!(next_row.x, first.x);
    assert!(run.h.rect(cell(1)).x > first.right());
}

#[test]
fn the_frame_that_scrolls_already_has_the_cells_it_shows() {
    let mut run = Run::new(5000);
    for _ in 0..200 {
        run.wheel(6.0);
        let shown = run.visible();
        let first = *shown.first().expect("a blank frame while scrolling");
        let top = run.h.rect(cell(first)).y;
        let bottom = run.h.rect(cell(*shown.last().unwrap())).bottom();
        assert!(top <= HEAD_H.max(PITCH), "gap at the top: {top}");
        assert!(bottom >= VIEW_H - PITCH, "gap at the bottom: {bottom}");
    }
}

#[test]
fn scrolling_to_the_end_reaches_the_last_item() {
    let mut run = Run::new(5001);
    run.scroll_to_end();
    assert_eq!(run.built.last(), Some(&5000));
    let last = run.h.rect(cell(5000));
    assert!(last.bottom() <= VIEW_H + 0.5, "{last:?}");
    assert!(run.built.len() < 40, "{}", run.built.len());
}

#[test]
fn the_scroll_position_stays_when_items_arrive() {
    let mut run = Run::new(400);
    for _ in 0..10 {
        run.wheel(10.0);
    }
    run.settle();
    let offset = run.h.ui.offset(page());
    let seen = run.visible();
    assert!(offset > 0.0);
    run.count = 5000;
    run.step();
    run.settle();
    assert_eq!(run.h.ui.offset(page()), offset);
    assert_eq!(run.visible(), seen);
}

#[test]
fn keys_walk_past_the_first_screenful() {
    let mut run = Run::new(5000);
    for _ in 0..40 {
        run.h.key(KeyName::Down);
        run.settle();
    }
    let focus = run.h.focus().expect("focus is lost");
    let at = run
        .built
        .iter()
        .find(|i| cell(**i) == focus)
        .copied()
        .expect("the focused cell is not built");
    assert!(at / COLS >= 30, "row {}", at / COLS);
    assert!(run.visible().contains(&at));
    for _ in 0..40 {
        run.h.key(KeyName::Up);
        run.settle();
    }
    assert_eq!(run.h.focus(), Some(cell(0)));
}

#[test]
fn a_grid_without_a_scroll_fills_the_window() {
    let mut h = Harness::new(Look::cinema(), VIEW_W, VIEW_H);
    let mut built = 0;
    h.queue = Vec::<Event>::new();
    h.settle(&mut |t: &mut Tree, _: &Responses, q: &Query| {
        let window = q.grid_window(grid(), 5000, COLS, PITCH);
        built = window.1 - window.0;
        t.vgrid(grid(), 5000, COLS, PITCH, window);
        t.end();
    });
    assert!(built > 0 && built < 40, "{built}");
}
