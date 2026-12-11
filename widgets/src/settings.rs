use glass_bench_core::settings::{
    Layout, Outcome, Row, RowKind, SettingsModel, Value, layout_for_size,
};

use crate::id::Id;
use crate::response::Responses;
use crate::tree::{Align, Role, Space, Tree};
use glass_bench_ui::look::Surface;

pub const ROW_DP: f32 = 56.0;
pub const ROW_GAP_DP: f32 = 6.0;
pub const PITCH_DP: f32 = ROW_DP + ROW_GAP_DP;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Categories,
    Path(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsChange {
    Changed { path: String, value: Value },
    Run(String),
    EditText(String),
    Opened(String),
}

pub struct SettingsScreen {
    pub model: SettingsModel,
    pub page: Page,
    pub list: Id,
    pub fill: bool,
    pub events: Vec<SettingsChange>,
}

pub fn row_id(path: &str) -> Id {
    let mut id = Id::new("settings-row");
    for part in path.split('/') {
        id = id.child(part);
    }
    id
}

fn page_id(page: &str, row: &str) -> Id {
    let mut id = Id::new("settings-row");
    for part in page.split('/') {
        id = id.child(part);
    }
    id.child(row)
}

pub fn category_id(i: usize) -> Id {
    Id::new("settings-category").index(i as u32)
}

impl SettingsScreen {
    pub fn new(model: SettingsModel) -> Self {
        Self {
            model,
            page: Page::Categories,
            list: Id::new("settings-list"),
            fill: true,
            events: Vec::new(),
        }
    }

    pub fn open(&mut self, path: &str) {
        self.page = Page::Path(path.to_string());
    }

    pub fn rows(&self) -> Vec<(String, Row)> {
        match &self.page {
            Page::Categories => Vec::new(),
            Page::Path(p) => match self.model.page(p) {
                Some((_, rows)) => rows
                    .iter()
                    .map(|r| (format!("{p}/{}", r.id), r.clone()))
                    .collect(),
                None => Vec::new(),
            },
        }
    }

    fn page_rows(&self) -> &[Row] {
        match &self.page {
            Page::Categories => &[],
            Page::Path(p) => self.model.page(p).map(|(_, r)| r).unwrap_or(&[]),
        }
    }

    pub fn row_count(&self) -> usize {
        match &self.page {
            Page::Categories => self.model.categories().len(),
            Page::Path(_) => self.page_rows().len(),
        }
    }

    pub fn apply(&mut self, responses: &Responses) {
        if !responses.any_event() {
            return;
        }
        match self.page.clone() {
            Page::Categories => {
                for i in 0..self.model.categories().len() {
                    if responses.acted(category_id(i)) {
                        let id = self.model.categories()[i].id.clone();
                        self.page = Page::Path(id.clone());
                        self.events.push(SettingsChange::Opened(id));
                    }
                }
            }
            Page::Path(page) => {
                let ids: Vec<(Id, String)> = self
                    .page_rows()
                    .iter()
                    .map(|r| (page_id(&page, &r.id), format!("{page}/{}", r.id)))
                    .collect();
                let rows: Vec<Row> = self.page_rows().to_vec();
                for ((id, path), row) in ids.into_iter().zip(rows) {
                    let r = responses.get(id);
                    let stepped = r.step != 0;
                    let out = match row.kind {
                        RowKind::Toggle(_) | RowKind::Choice { .. } | RowKind::Number { .. }
                            if stepped =>
                        {
                            self.model.adjust(&path, r.step)
                        }
                        RowKind::Toggle(_) | RowKind::Choice { .. } if r.acted() => {
                            self.model.activate(&path)
                        }
                        RowKind::Text(_) | RowKind::Action | RowKind::Link(_) if r.acted() => {
                            self.model.activate(&path)
                        }
                        _ => Outcome::Nothing,
                    };
                    match out {
                        Outcome::Changed(c) => self.events.push(SettingsChange::Changed {
                            path: c.path,
                            value: c.value,
                        }),
                        Outcome::Run(p) => self.events.push(SettingsChange::Run(p)),
                        Outcome::EditText(p) => self.events.push(SettingsChange::EditText(p)),
                        Outcome::Opened(p) => {
                            self.page = Page::Path(p.clone());
                            self.events.push(SettingsChange::Opened(p));
                        }
                        Outcome::Nothing => {}
                    }
                }
            }
        }
    }

    pub fn title(&self) -> &str {
        match &self.page {
            Page::Categories => "Settings",
            Page::Path(p) => self.model.page(p).map(|(t, _)| t).unwrap_or(""),
        }
    }

    pub fn build(&self, t: &mut Tree, window: (usize, usize)) {
        let narrow = layout_for_size(t.width, t.height) == Layout::Stack;
        t.col().gap(Space::Md).pad(Space::Md).align(Align::Stretch);
        t.label(self.title()).role(Role::Title);
        let count = self.row_count();
        t.vlist(self.list, count, PITCH_DP, window)
            .row_gap(ROW_GAP_DP)
            .flex(if self.fill { 1.0 } else { 0.0 });
        match &self.page {
            Page::Categories => {
                for i in window.0..window.1.min(count) {
                    let c = &self.model.categories()[i];
                    t.list_row(category_id(i)).h(ROW_DP);
                    t.label(&c.label).flex(1.0);
                    t.label(">").role(Role::Hint);
                    t.end();
                }
            }
            Page::Path(page) => {
                for (i, row) in self
                    .page_rows()
                    .iter()
                    .enumerate()
                    .take(window.1)
                    .skip(window.0)
                {
                    let _ = i;
                    self.row(t, page_id(page, &row.id), row, narrow);
                }
            }
        }
        t.end();
        t.end();
    }

    fn row(&self, t: &mut Tree, id: Id, row: &Row, narrow: bool) {
        t.list_row(id).h(ROW_DP).surface(Surface::Row).steppable();
        t.label(&row.label).flex(1.0);
        match &row.kind {
            RowKind::Toggle(on) => {
                t.toggle(id.child("value"), *on).passive();
            }
            RowKind::Choice { options, selected } if !narrow => {
                t.segmented_options(id.child("value"), options, *selected)
                    .passive();
            }
            RowKind::Choice { options, selected } => {
                let shown = options.get(*selected).map(String::as_str).unwrap_or("");
                t.label(shown).role(Role::Hint).dim();
            }
            RowKind::Number {
                value,
                min,
                max,
                step,
            } => {
                let slider_w = t.value_slider_w[usize::from(narrow)];
                t.slider(id.child("value"), *value, *min, *max, *step)
                    .w(slider_w)
                    .passive();
            }
            RowKind::Text(text) => {
                t.label(text).role(Role::Hint).dim();
            }
            RowKind::Action => {}
            RowKind::Link(_) => {
                t.label(">").role(Role::Hint);
            }
        }
        t.end();
    }
}
