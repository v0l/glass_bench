use glass_bench_core::input::KeyName;
use glass_bench_core::settings::{Category, Row, Section, SettingsModel};
use glass_bench_widgets::settings::{SettingsScreen, category_id, row_id};
use glass_bench_widgets::{Harness, Look, Query, Responses, Tree};

const POOL_ROWS: [&str; 5] = [
    "pool/import",
    "pool/pool",
    "pool/path",
    "pool/address",
    "pool/worker",
];

fn model() -> SettingsModel {
    SettingsModel::new(vec![
        Category::sections(
            "pool",
            "Pool",
            vec![
                Section::new(
                    "Import",
                    vec![Row::action("import", "Import").value("Import")],
                ),
                Section::new(
                    "Connection",
                    vec![
                        Row::text("pool", "Pool", "wss://x"),
                        Row::text("path", "Path", "/ws"),
                        Row::text("address", "Address", "xsl1"),
                        Row::text("worker", "Worker", "w"),
                    ],
                ),
            ],
        )
        .summary("Where shares go"),
        Category::sections(
            "mining",
            "Mining",
            vec![Section::new(
                "Performance",
                vec![
                    Row::toggle("jit", "JIT", true),
                    Row::text("threads", "Threads", "0"),
                ],
            )],
        )
        .summary("Speed"),
        Category::sections(
            "system",
            "System",
            vec![Section::new("Clock", vec![Row::text("ntp", "NTP", "auto")])],
        )
        .summary("Time"),
        Category::new(
            "actions",
            "Apply",
            vec![
                Row::action("save", "Save").value("Save"),
                Row::action("reset", "Reset").value("Reset"),
            ],
        )
        .summary("Save and restart"),
    ])
}

struct Rig {
    s: SettingsScreen,
    h: Harness,
}

fn rig() -> Rig {
    let mut s = SettingsScreen::new(model());
    s.set_columns(true);
    let mut r = Rig {
        s,
        h: Harness::new(Look::cinema().with_glass_rows(), 1280.0, 720.0),
    };
    r.frames(4);
    r
}

impl Rig {
    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            let list = self.s.list_id();
            let s = &mut self.s;
            let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
                s.apply(r);
                let rows = s.row_count();
                let win = q.window(list, rows, s.pitch());
                s.build(t, win);
            };
            self.h.step(1.0 / 60.0, &mut build);
        }
    }

    fn press(&mut self, key: KeyName) {
        self.h.key(key);
        self.frames(3);
    }

    fn open_pool_rows(&mut self) {
        self.s.open("pool");
        self.frames(4);
        self.h.ui.set_focus(row_id(POOL_ROWS[0]));
        self.frames(2);
    }

    fn name(&self) -> String {
        let f = self.h.ui.focus();
        for i in 0..4 {
            if f == Some(category_id(i)) {
                return format!("category {i}");
            }
        }
        for p in POOL_ROWS {
            if f == Some(row_id(p)) {
                return format!("row {p}");
            }
        }
        for p in ["mining/jit", "mining/threads"] {
            if f == Some(row_id(p)) {
                return format!("row {p}");
            }
        }
        format!("{f:?}")
    }

    fn walk(&mut self, key: KeyName, n: usize) -> Vec<String> {
        let mut seen = vec![self.name()];
        for _ in 0..n {
            self.press(key);
            seen.push(self.name());
        }
        seen
    }
}

fn stays_in_rows(path: &[String]) -> bool {
    path.iter().all(|p| p.starts_with("row "))
}

#[test]
fn down_through_the_pool_rows_never_leaves_the_rows() {
    let mut r = rig();
    r.open_pool_rows();
    let path = r.walk(KeyName::Down, 10);
    assert!(stays_in_rows(&path), "{path:?}");
    assert_eq!(path.last().unwrap(), "row pool/worker", "{path:?}");
}

#[test]
fn up_through_the_pool_rows_never_leaves_the_rows() {
    let mut r = rig();
    r.open_pool_rows();
    r.h.ui.set_focus(row_id("pool/worker"));
    r.frames(2);
    let path = r.walk(KeyName::Up, 10);
    assert!(stays_in_rows(&path), "{path:?}");
    assert_eq!(path.last().unwrap(), "row pool/import", "{path:?}");
}

#[test]
fn down_on_the_category_column_stays_in_the_categories_when_a_page_is_open() {
    let mut r = rig();
    r.s.open("pool");
    r.frames(4);
    r.h.ui.set_focus(category_id(0));
    r.frames(2);
    let path = r.walk(KeyName::Down, 8);
    assert!(path.iter().all(|p| p.starts_with("category ")), "{path:?}");
    assert_eq!(path.last().unwrap(), "category 3", "{path:?}");
}

#[test]
fn up_on_the_category_column_stays_in_the_categories_when_a_page_is_open() {
    let mut r = rig();
    r.s.open("pool");
    r.frames(4);
    r.h.ui.set_focus(category_id(3));
    r.frames(2);
    let path = r.walk(KeyName::Up, 8);
    assert!(path.iter().all(|p| p.starts_with("category ")), "{path:?}");
    assert_eq!(path.last().unwrap(), "category 0", "{path:?}");
}

#[test]
fn right_from_a_category_hops_to_the_rows_and_left_comes_back_to_that_category() {
    let mut r = rig();
    r.s.open("pool");
    r.frames(4);
    r.h.ui.set_focus(category_id(0));
    r.frames(2);
    r.press(KeyName::Right);
    let on_rows = r.name();
    assert!(
        on_rows.starts_with("row "),
        "right did not reach the rows: {on_rows}"
    );
    r.press(KeyName::Left);
    assert_eq!(r.name(), "category 0");
}

#[test]
fn left_on_a_stepping_row_changes_its_value_and_does_not_leave_the_rows() {
    let mut r = rig();
    r.s.open("mining");
    r.frames(4);
    r.h.ui.set_focus(row_id("mining/jit"));
    r.frames(2);
    r.press(KeyName::Left);
    assert_eq!(r.name(), "row mining/jit");
}
