use core::cell::Cell;
use glass_bench_core::prelude::*;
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
pub const DETAIL_DP: f32 = 28.0;
pub const TWO_LINE_PITCH_DP: f32 = PITCH_DP + DETAIL_DP;
const COLUMN_PAD_DP: f32 = 24.0;
const COLUMN_GAP_DP: f32 = 16.0;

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
    pub picker: Option<String>,
    pub columns: bool,
    pub peek: usize,
    glyphs: fn(&str) -> Option<glass_bench_ui::Glyph>,
    stacked_pitch: Cell<Option<f32>>,
}

fn control_width(t: &Tree, row: &Row) -> Option<f32> {
    let m = &t.metrics;
    match &row.kind {
        RowKind::Choice { options, .. } if fits_segmented(options) => {
            let longest = options.iter().map(|o| o.chars().count()).max()?;
            let cell = m.text_width(longest, Role::Button) + m.seg_pad * 2.0;
            Some((cell + m.seg_gap) * options.len() as f32)
        }
        RowKind::Number { max, step, .. } => {
            let digits = format!("{max}{}", if step.fract() == 0.0 { "" } else { ".0" });
            let unit = row.unit.as_deref().map_or(0, |u| u.chars().count() + 1);
            let value = m.text_width(digits.chars().count() + unit, Role::Hint);
            Some(value + m.space(Space::Sm) + t.value_slider_w[1])
        }
        _ => None,
    }
}

fn row_must_stack(t: &Tree, row: &Row) -> bool {
    let m = &t.metrics;
    let room = t.width - (m.space(Space::Md) * 2.0) * 2.0 - m.space(Space::Sm);
    let label = m.text_width(row.label.chars().count(), Role::Body);
    control_width(t, row).is_some_and(|w| label + w > room)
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

pub fn option_id(i: usize) -> Id {
    Id::new("settings-option").index(i as u32)
}

fn mark_of<'b>(key: &str, buf: &'b mut [u8; 4]) -> &'b str {
    match key.chars().next() {
        Some(c) => c.to_uppercase().next().unwrap_or(c).encode_utf8(buf),
        None => "",
    }
}

fn fits_segmented(options: &[String]) -> bool {
    options.len() <= 5 && options.iter().map(|o| o.chars().count()).sum::<usize>() <= 10
}

fn parent_of(path: &str) -> Option<&str> {
    path.rfind('/').map(|i| &path[..i])
}

impl SettingsScreen {
    pub fn new(model: SettingsModel) -> Self {
        Self {
            model,
            page: Page::Categories,
            list: Id::new("settings-list"),
            fill: true,
            events: Vec::new(),
            picker: None,
            columns: false,
            peek: 0,
            glyphs: |_| None,
            stacked_pitch: Cell::new(None),
        }
    }

    pub fn set_columns(&mut self, wide: bool) {
        self.columns = wide;
    }

    pub fn set_peek(&mut self, category: usize) {
        self.peek = category.min(self.model.categories().len().saturating_sub(1));
    }

    fn shown_page(&self) -> Option<&str> {
        match &self.page {
            Page::Path(p) => Some(p),
            Page::Categories if self.columns => self
                .model
                .categories()
                .get(self.peek)
                .map(|c| c.id.as_str()),
            Page::Categories => None,
        }
    }

    fn previewing(&self) -> bool {
        self.columns && self.page == Page::Categories && self.picker.is_none()
    }

    pub fn category_list_id(&self) -> Id {
        self.list.child("categories")
    }

    pub fn active_category(&self) -> usize {
        let Some(p) = self.shown_page() else {
            return 0;
        };
        let top = p.split('/').next().unwrap_or_default();
        self.model
            .categories()
            .iter()
            .position(|c| c.id == top)
            .unwrap_or(0)
    }

    pub fn category_count(&self) -> usize {
        self.model.categories().len()
    }

    pub fn category_pitch(&self) -> f32 {
        if self.model.categories().iter().any(|c| c.summary.is_some()) {
            TWO_LINE_PITCH_DP
        } else {
            PITCH_DP
        }
    }

    pub fn open(&mut self, path: &str) {
        self.picker = None;
        self.page = Page::Path(path.to_string());
    }

    pub fn back(&mut self) -> bool {
        if self.picker.take().is_some() {
            return true;
        }
        match self.page.clone() {
            Page::Categories => false,
            Page::Path(p) => {
                if parent_of(&p).is_none() {
                    self.peek = self.active_category();
                }
                self.page = match parent_of(&p) {
                    Some(parent) => Page::Path(parent.to_string()),
                    None => Page::Categories,
                };
                true
            }
        }
    }

    pub fn rows(&self) -> Vec<(String, Row)> {
        if self.picker.is_some() {
            return Vec::new();
        }
        match self.shown_page() {
            None => Vec::new(),
            Some(p) => match self.model.page(p) {
                Some((_, rows)) => rows
                    .iter()
                    .map(|r| (format!("{p}/{}", r.id), r.clone()))
                    .collect(),
                None => Vec::new(),
            },
        }
    }

    fn page_rows(&self) -> &[Row] {
        if self.picker.is_some() {
            return &[];
        }
        match self.shown_page() {
            None => &[],
            Some(p) => self.model.page(p).map(|(_, r)| r).unwrap_or(&[]),
        }
    }

    fn options(&self) -> &[String] {
        match &self.picker {
            Some(p) => self.model.picker(p).map(|(_, o, _)| o).unwrap_or(&[]),
            None => &[],
        }
    }

    pub fn row_count(&self) -> usize {
        if self.picker.is_some() {
            return self.options().len();
        }
        if self.columns {
            return self.page_rows().len();
        }
        match &self.page {
            Page::Categories => self.model.categories().len(),
            Page::Path(_) => self.page_rows().len(),
        }
    }

    fn two_line(&self) -> bool {
        if self.picker.is_some() {
            return false;
        }
        if self.columns {
            return self
                .page_rows()
                .iter()
                .any(|r| r.detail.is_some() && !matches!(r.kind, RowKind::Heading));
        }
        match &self.page {
            Page::Categories => self.model.categories().iter().any(|c| c.summary.is_some()),
            Page::Path(_) => self
                .page_rows()
                .iter()
                .any(|r| r.detail.is_some() && !matches!(r.kind, RowKind::Heading)),
        }
    }

    pub fn list_id(&self) -> Id {
        if self.picker.is_some() {
            self.list.child("picker")
        } else {
            self.list
        }
    }

    pub fn pitch(&self) -> f32 {
        let lines = if self.two_line() {
            TWO_LINE_PITCH_DP
        } else {
            PITCH_DP
        };
        lines.max(self.stacked_pitch.get().unwrap_or(0.0))
    }

    fn fit_rows(&self, t: &Tree, narrow: bool) {
        let m = &t.metrics;
        let label = m.text(Role::Body).0 * m.line;
        let around = m.seg_h + m.space(Space::Sm) * 2.0 + m.space(Space::Xs) + ROW_GAP_DP;
        let tallest = self
            .page_rows()
            .iter()
            .filter(|r| narrow && row_must_stack(t, r))
            .map(|r| label + around + if r.detail.is_some() { DETAIL_DP } else { 0.0 })
            .reduce(f32::max);
        self.stacked_pitch.set(tallest);
    }

    fn row_h(&self) -> f32 {
        self.pitch() - ROW_GAP_DP
    }

    pub fn apply(&mut self, responses: &Responses) {
        if !responses.any_event() {
            return;
        }
        if self.columns && self.picker.is_none() {
            for i in 0..self.model.categories().len() {
                if responses.acted(category_id(i)) {
                    let id = self.model.categories()[i].id.clone();
                    self.page = Page::Path(id.clone());
                    self.events.push(SettingsChange::Opened(id));
                    return;
                }
            }
        }
        if let Some(path) = self.picker.clone() {
            for i in 0..self.options().len() {
                if responses.acted(option_id(i)) {
                    let out = self.model.set(&path, Value::Index(i));
                    self.picker = None;
                    if out {
                        self.events.push(SettingsChange::Changed {
                            path,
                            value: Value::Index(i),
                        });
                    }
                    return;
                }
            }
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
                        RowKind::Text(_)
                        | RowKind::Action
                        | RowKind::Link(_)
                        | RowKind::Picker { .. }
                            if r.acted() =>
                        {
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
                            if self.model.picker(&p).is_some() {
                                self.picker = Some(p.clone());
                            } else {
                                self.page = Page::Path(p.clone());
                            }
                            self.events.push(SettingsChange::Opened(p));
                        }
                        Outcome::Nothing => {}
                    }
                }
            }
        }
    }

    pub fn title(&self) -> &str {
        if let Some(p) = &self.picker {
            return self
                .model
                .picker(p)
                .map(|(r, _, _)| r.label.as_str())
                .unwrap_or("");
        }
        match &self.page {
            Page::Categories if self.columns => self
                .shown_page()
                .and_then(|p| self.model.page(p))
                .map(|(t, _)| t)
                .unwrap_or(""),
            Page::Categories => "Settings",
            Page::Path(p) => self.model.page(p).map(|(t, _)| t).unwrap_or(""),
        }
    }

    pub fn build(&self, t: &mut Tree, window: (usize, usize)) {
        self.build_with(t, window, &mut |_, _, _| {});
    }

    pub fn build_with(
        &self,
        t: &mut Tree,
        window: (usize, usize),
        custom: &mut dyn FnMut(&mut Tree, &Row, Id),
    ) {
        let narrow = layout_for_size(t.width, t.height) == Layout::Stack;
        self.fit_rows(t, narrow);
        let side = self.columns;
        if side {
            let rows_min = t.value_slider_w[0];
            let cap = t.width - 2.0 * COLUMN_PAD_DP - COLUMN_GAP_DP - rows_min;
            t.row().gap(Space::Md).pad(Space::Md).align(Align::Stretch);
            self.category_column(t, cap);
            t.col().flex(1.0).gap(Space::Md).align(Align::Stretch);
        } else {
            t.col().gap(Space::Md).pad(Space::Md).align(Align::Stretch);
        }
        t.label(self.title()).role(Role::Title);
        let count = self.row_count();
        let rh = self.row_h();
        let list = self.list_id();
        t.vlist(list, count, self.pitch(), window)
            .row_gap(ROW_GAP_DP)
            .focus_group()
            .flex(if self.fill { 1.0 } else { 0.0 });
        if let Some(path) = &self.picker {
            if let Some((_, options, selected)) = self.model.picker(path) {
                for (i, o) in options
                    .iter()
                    .enumerate()
                    .take(window.1.min(count))
                    .skip(window.0)
                {
                    self.option(t, i, o, i == selected, rh);
                }
            }
        } else {
            match &self.page {
                Page::Categories if !self.columns => {
                    for i in window.0..window.1.min(count) {
                        self.category(t, i, rh);
                    }
                }
                _ => {
                    let page = self.shown_page().unwrap_or_default();
                    for row in self.page_rows().iter().take(window.1).skip(window.0) {
                        self.row(t, page, row, narrow, rh, custom);
                    }
                }
            }
        }
        t.end();
        t.end();
        if side {
            t.end();
        }
    }

    pub fn set_glyphs(&mut self, glyphs: fn(&str) -> Option<glass_bench_ui::Glyph>) {
        self.glyphs = glyphs;
    }

    fn tile(&self, t: &mut Tree, icon: &str, tint: Option<u32>) {
        let mut buf = [0u8; 4];
        let tile = match (self.glyphs)(icon) {
            Some(glyph) => t.glyph_tile(glyph),
            None => t.tile(mark_of(icon, &mut buf)),
        };
        if let Some(rgb) = tint {
            tile.tint(rgb);
        }
    }

    fn category_column(&self, t: &mut Tree, max_width: f32) {
        let active = self.active_category();
        let count = self.model.categories().len().max(1) as f32;
        let fit = (t.height - 2.0 * COLUMN_PAD_DP) / count - ROW_GAP_DP;
        let full = self.category_pitch() - ROW_GAP_DP;
        let rh = fit.clamp(glass_bench_core::scale::MIN_TOUCH_DP, full);
        let two = rh >= full - 0.5;
        t.scroll(self.category_list_id())
            .max_w(max_width)
            .focus_group()
            .align(Align::Stretch);
        t.col().gap(Space::Xs).align(Align::Stretch);
        for (i, c) in self.model.categories().iter().enumerate() {
            t.list_row(category_id(i))
                .h(rh)
                .gap(Space::Sm)
                .selected(i == active);
            if let Some(icon) = &c.icon {
                self.tile(t, icon, c.tint);
            }
            match (&c.summary, two) {
                (Some(s), true) => {
                    t.col();
                    t.label(&c.label).role(Role::Button).wrap_lines(1);
                    t.label(s).role(Role::Hint).dim().wrap_lines(1);
                    t.end();
                }
                _ => {
                    t.label(&c.label).wrap_lines(1);
                }
            }
            t.end();
        }
        t.end();
        t.end();
    }

    fn option(&self, t: &mut Tree, i: usize, text: &str, selected: bool, rh: f32) {
        let mut b = t
            .list_row(option_id(i))
            .h(rh)
            .gap(Space::Sm)
            .surface(Surface::Row);
        if selected {
            b = b.default_focus();
        }
        let _ = b;
        t.label(text).flex(1.0);
        if selected {
            t.dot();
        }
        t.end();
    }

    fn category(&self, t: &mut Tree, i: usize, rh: f32) {
        let c = &self.model.categories()[i];
        t.list_row(category_id(i)).h(rh).gap(Space::Md);
        if let Some(icon) = &c.icon {
            self.tile(t, icon, c.tint);
        }
        match &c.summary {
            Some(s) => {
                t.col().flex(1.0);
                t.label(&c.label).wrap_lines(1);
                t.label(s).role(Role::Hint).dim().wrap_lines(1);
                t.end();
            }
            None => {
                t.label(&c.label).flex(1.0).wrap_lines(1);
            }
        }
        t.chevron();
        t.end();
    }

    fn row(
        &self,
        t: &mut Tree,
        page: &str,
        row: &Row,
        narrow: bool,
        rh: f32,
        custom: &mut dyn FnMut(&mut Tree, &Row, Id),
    ) {
        let id = page_id(page, &row.id);
        let preview = self.previewing();
        match &row.kind {
            RowKind::Heading => {
                t.row().h(rh).pad_xy(Space::Md, Space::Xs).align(Align::End);
                t.label(&row.label).role(Role::Hint).flex(1.0);
                t.end();
                return;
            }
            RowKind::Custom => {
                let slot = t.row().h(rh).align(Align::Center).index();
                custom(t, row, id);
                t.fill_slot(slot);
                t.end();
                return;
            }
            RowKind::Info(_) => {
                t.row()
                    .h(rh)
                    .pad_xy(Space::Md, Space::Sm)
                    .gap(Space::Sm)
                    .align(Align::Center);
            }
            _ => {
                let steps = matches!(
                    row.kind,
                    RowKind::Toggle(_) | RowKind::Choice { .. } | RowKind::Number { .. }
                );
                let b = t.list_row(id).h(rh).gap(Space::Sm).surface(Surface::Row);
                let b = if steps { b.steppable() } else { b };
                if preview {
                    b.passive();
                }
            }
        }
        let stack = narrow && row_must_stack(t, row);
        if stack {
            t.col().flex(1.0).gap(Space::Xs).align(Align::Stretch);
        }
        match &row.detail {
            Some(d) => {
                t.col().flex(if stack { 0.0 } else { 1.0 });
                t.label(&row.label);
                t.label(d).role(Role::Hint).dim().wrap_lines(1);
                t.end();
            }
            None => {
                t.label(&row.label).flex(if stack { 0.0 } else { 1.0 });
            }
        }
        if stack {
            t.row().gap(Space::Sm).align(Align::Center);
        }
        match &row.kind {
            RowKind::Toggle(on) => {
                t.toggle(id.child("value"), *on).passive();
            }
            RowKind::Choice { options, selected } if !narrow || fits_segmented(options) => {
                t.segmented_options(id.child("value"), options, *selected)
                    .flex(if stack { 1.0 } else { 0.0 })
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
                let unit = row.unit.as_deref().unwrap_or("");
                t.label_number_unit(*value, *step, unit)
                    .role(Role::Hint)
                    .dim();
                let slider_w = t.value_slider_w[usize::from(narrow)];
                t.slider(id.child("value"), *value, *min, *max, *step)
                    .w(slider_w)
                    .flex(if stack { 1.0 } else { 0.0 })
                    .passive();
            }
            RowKind::Text(text) => {
                t.label(text).role(Role::Hint).dim();
            }
            RowKind::Info(text) => {
                t.label(text).role(Role::Hint).dim();
            }
            RowKind::Action => {
                if let Some(v) = &row.value {
                    t.label(v).role(Role::Hint).dim();
                }
            }
            RowKind::Link(_) => {
                if let Some(v) = &row.value {
                    t.label(v).role(Role::Hint).dim();
                }
                t.chevron();
            }
            RowKind::Picker { options, selected } => {
                let shown = options.get(*selected).map(String::as_str).unwrap_or("");
                t.label(shown).role(Role::Hint).dim();
                t.chevron();
            }
            RowKind::Heading | RowKind::Custom => {}
        }
        if stack {
            t.end();
            t.end();
        }
        t.end();
    }
}
