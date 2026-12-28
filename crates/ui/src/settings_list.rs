use glass_bench_core::Rect;
use glass_bench_core::focus::Key;
use glass_bench_core::nav::{BackOutcome, NavStack};
use glass_bench_core::prelude::*;
use glass_bench_core::router::Hits;
use glass_bench_core::scroll::{Axis, FocusVia};
use glass_bench_core::settings::{
    Category, Hit, Layout, Outcome, Row, RowKind, SettingsModel, Value, layout_for_size,
};
use glass_bench_core::text_focus::TextFocus;
use glass_bench_paint::{Painter, TextAlign};

use crate::components::{pill_focus, selected_fill};
use crate::scroll_view::{ScrollController, ScrollOffset, ScrollViewStyle, scroll_view};
use crate::theme::{SettingsTokens, Skin, Theme};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsFrame {
    pub layout: Layout,
    pub categories: Rect,
    pub rows: Rect,
    pub row_h: f32,
    pub gap: f32,
}

pub fn settings_frame(area: Rect) -> SettingsFrame {
    settings_frame_with(&Theme::cinema().settings, area)
}

pub fn settings_frame_with(t: &SettingsTokens, area: Rect) -> SettingsFrame {
    settings_frame_floored(t, glass_bench_core::scale::MIN_TOUCH_DP, area)
}

pub fn settings_frame_floored(t: &SettingsTokens, min_target: f32, area: Rect) -> SettingsFrame {
    let layout = layout_for_size(area.w, area.h);
    let row_h = t.row_h.max(min_target);
    let gap = t.gap;
    match layout {
        Layout::Columns => {
            let cw = (area.w * t.column_share).clamp(t.column_min, t.column_max);
            let cg = t.column_gap;
            SettingsFrame {
                layout,
                categories: Rect::new(area.x, area.y, cw, area.h),
                rows: Rect::new(area.x + cw + cg, area.y, area.w - cw - cg, area.h),
                row_h,
                gap,
            }
        }
        Layout::Stack => SettingsFrame {
            layout,
            categories: area,
            rows: area,
            row_h,
            gap,
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    Categories,
    Page(String),
    Search,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsEvent {
    Changed { path: String, value: Value },
    Run(String),
    EditText(String),
}

pub struct SettingsView {
    pub model: SettingsModel,
    nav: NavStack<Screen>,
    focus: usize,
    scroll: ScrollController,
    query: String,
    events: Vec<SettingsEvent>,
    frame: Option<SettingsFrame>,
    pub hits: Hits,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Category(usize),
    Row { path: String, row: Row },
    Hit(Hit),
}

impl SettingsView {
    pub fn new(theme: &crate::theme::Theme, model: SettingsModel) -> Self {
        Self {
            model,
            nav: NavStack::new(Screen::Categories),
            focus: 0,
            scroll: ScrollController::new(theme, Axis::Vertical),
            query: String::new(),
            events: Vec::new(),
            frame: None,
            hits: Hits::default(),
        }
    }

    pub fn screen(&self) -> &Screen {
        self.nav.current()
    }

    pub fn depth(&self) -> usize {
        self.nav.depth()
    }

    pub fn nav(&self) -> &NavStack<Screen> {
        &self.nav
    }

    pub fn focus(&self) -> usize {
        self.focus
    }

    pub fn scroll(&self) -> &ScrollController {
        &self.scroll
    }

    pub fn scroll_mut(&mut self) -> &mut ScrollController {
        &mut self.scroll
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn take_events(&mut self) -> Vec<SettingsEvent> {
        core::mem::take(&mut self.events)
    }

    fn wide(&self) -> bool {
        self.frame.is_some_and(|f| f.layout == Layout::Columns)
    }

    pub fn entries(&self) -> Vec<Entry> {
        match self.nav.current() {
            Screen::Categories => (0..self.model.categories().len())
                .map(Entry::Category)
                .collect(),
            Screen::Page(path) => self.page_entries(path),
            Screen::Search => self
                .model
                .search(&self.query)
                .into_iter()
                .map(Entry::Hit)
                .collect(),
        }
    }

    fn wide_category(&self) -> usize {
        match self.nav.screens().nth(1) {
            Some(Screen::Page(path)) => self
                .model
                .categories()
                .iter()
                .position(|c| path == &c.id || path.starts_with(&format!("{}/", c.id)))
                .unwrap_or(0),
            _ => 0,
        }
    }

    fn open_category(&mut self, i: usize) {
        let Some(c) = self.model.categories().get(i) else {
            return;
        };
        let id = c.id.clone();
        self.nav.reset_to_root();
        self.nav.push(Screen::Page(id));
        self.focus = 0;
        self.scroll.scroller_mut().scroll_to(0.0);
    }

    fn page_entries(&self, path: &str) -> Vec<Entry> {
        match self.model.page(path) {
            Some((_, rows)) => rows
                .iter()
                .map(|r| Entry::Row {
                    path: format!("{path}/{}", r.id),
                    row: r.clone(),
                })
                .collect(),
            None => Vec::new(),
        }
    }

    pub fn open(&mut self, path: &str) -> bool {
        let Some(link) = self.model.resolve(path) else {
            return false;
        };
        self.nav.reset_to_root();
        let mut acc = String::new();
        for part in link.page.split('/') {
            if !acc.is_empty() {
                acc.push('/');
            }
            acc.push_str(part);
            self.nav.push(Screen::Page(acc.clone()));
        }
        self.focus = match &link.row {
            Some(id) => self
                .page_entries(&link.page)
                .iter()
                .position(|e| matches!(e, Entry::Row { row, .. } if &row.id == id))
                .unwrap_or(0),
            None => 0,
        };
        self.scroll.scroller_mut().scroll_to(0.0);
        true
    }

    pub fn search(&mut self, q: &str) {
        self.query = q.to_string();
        if matches!(self.nav.current(), Screen::Search) {
            self.nav.replace(Screen::Search);
        } else {
            self.nav
                .push_with(Screen::Search, glass_bench_core::nav::BackPill::Shown);
        }
        self.focus = 0;
    }

    pub fn move_focus(&mut self, key: Key) -> bool {
        let n = self.entries().len();
        if n == 0 {
            return false;
        }
        let before = self.focus;
        match key {
            Key::Up => self.focus = self.focus.saturating_sub(1),
            Key::Down => self.focus = (self.focus + 1).min(n - 1),
            _ => return false,
        }
        if self.focus != before {
            self.follow(FocusVia::Key);
        }
        self.focus != before
    }

    fn follow(&mut self, via: FocusVia) {
        let Some(f) = self.frame else { return };
        let pitch = f.row_h + f.gap;
        self.scroll
            .focus_item(self.focus as f32 * pitch, f.row_h, via);
    }

    pub fn press(&mut self, key: Key, text: &mut TextFocus) -> bool {
        match key {
            Key::Up | Key::Down => self.move_focus(key),
            Key::Left | Key::Right => self.adjust(if key == Key::Right { 1 } else { -1 }),
            Key::Select => self.activate(),
            Key::Back => {
                if self.wide() && self.nav.depth() <= 2 {
                    return false;
                }
                let out = self.nav.back(text);
                self.focus = 0;
                self.scroll.scroller_mut().scroll_to(0.0);
                out != BackOutcome::Exit
            }
        }
    }

    fn selected_path(&self) -> Option<String> {
        match self.entries().get(self.focus)? {
            Entry::Row { path, .. } => Some(path.clone()),
            Entry::Hit(h) => Some(h.path.clone()),
            Entry::Category(_) => None,
        }
    }

    fn adjust(&mut self, dir: i32) -> bool {
        let Some(path) = self.selected_path() else {
            return false;
        };
        let out = self.model.adjust(&path, dir);
        self.report(out)
    }

    pub fn activate(&mut self) -> bool {
        match self.entries().get(self.focus).cloned() {
            Some(Entry::Category(i)) => {
                let id = self.model.categories()[i].id.clone();
                self.nav.push(Screen::Page(id));
                self.focus = 0;
                self.scroll.scroller_mut().scroll_to(0.0);
                true
            }
            Some(Entry::Row { path, .. }) => {
                let out = self.model.activate(&path);
                self.report(out)
            }
            Some(Entry::Hit(h)) => self.open(&h.path),
            None => false,
        }
    }

    fn report(&mut self, out: Outcome) -> bool {
        match out {
            Outcome::Changed(c) => {
                self.events.push(SettingsEvent::Changed {
                    path: c.path,
                    value: c.value,
                });
                true
            }
            Outcome::Run(p) => {
                self.events.push(SettingsEvent::Run(p));
                true
            }
            Outcome::EditText(p) => {
                self.events.push(SettingsEvent::EditText(p));
                true
            }
            Outcome::Opened(p) => {
                self.nav.push(Screen::Page(p));
                self.focus = 0;
                self.scroll.scroller_mut().scroll_to(0.0);
                true
            }
            Outcome::Nothing => false,
        }
    }

    pub fn tap(&mut self, x: f32, y: f32) -> bool {
        use glass_bench_core::router::Target;
        match self.hits.at(x, y) {
            Some(Target::Item(i, _)) if i >= 10_000 => {
                self.open_category(i - 10_000);
                true
            }
            Some(Target::Item(i, _)) => {
                self.focus = i;
                self.follow(FocusVia::Tap);
                self.activate()
            }
            _ => false,
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.scroll.step(dt);
    }

    pub fn title(&self) -> String {
        match self.nav.current() {
            Screen::Categories => "Settings".into(),
            Screen::Search => "Search".into(),
            Screen::Page(p) => self
                .model
                .page(p)
                .map(|(t, _)| t.to_string())
                .unwrap_or_default(),
        }
    }

    pub fn paint(&mut self, p: &mut Painter, s: &Skin, area: Rect) {
        let frame = settings_frame_floored(&s.theme.settings, s.theme.spacing.min_target, area);
        self.frame = Some(frame);
        if frame.layout == Layout::Columns && matches!(self.nav.current(), Screen::Categories) {
            self.open_category(0);
        }
        let th = &s.theme;
        self.hits.begin();
        let entries = self.entries();
        let pitch = frame.row_h + frame.gap;
        let rows_area = match frame.layout {
            Layout::Columns => frame.rows,
            Layout::Stack => Rect::new(
                area.x,
                area.y + frame.row_h + s.theme.settings.search_gap,
                area.w,
                area.h - frame.row_h - s.theme.settings.search_gap,
            ),
        };
        let size = (frame.row_h * th.settings.text_share).round();
        let wide = frame.layout == Layout::Columns;
        if wide {
            let cats = self.model.categories();
            let sel = self.wide_category();
            for (i, c) in cats.iter().enumerate() {
                let r = Rect::new(
                    frame.categories.x,
                    frame.categories.y + i as f32 * pitch,
                    frame.categories.w,
                    frame.row_h,
                );
                paint_category(p, s, r, c, size, i == sel);
                self.hits.item(r, None, 10_000 + i, 0);
            }
        } else {
            p.text(
                area.x,
                area.y + (frame.row_h - size * th.type_scale.line_height) * 0.5,
                &self.title(),
                th.type_scale
                    .style(
                        size * th.settings.title_grow,
                        th.type_scale.bold,
                        s.paper(th.settings.title_alpha),
                    )
                    .width(area.w)
                    .lines(1),
            );
        }
        let content = entries.len() as f32 * pitch;
        self.scroll.set_extent(content, rows_area.h);
        let focus = self.focus;
        let off_scroll = self.scroll.clone();
        let mut hits = Vec::new();
        scroll_view(
            p,
            s,
            rows_area,
            &off_scroll,
            ScrollViewStyle::themed(&s.theme),
            |p, content_rect| {
                for (i, e) in entries.iter().enumerate() {
                    let r = Rect::new(
                        content_rect.x,
                        content_rect.y + i as f32 * pitch,
                        content_rect.w,
                        frame.row_h,
                    );
                    if r.bottom() < rows_area.y || r.y > rows_area.bottom() {
                        continue;
                    }
                    let f = if i == focus && !(wide && matches!(e, Entry::Category(_))) {
                        1.0
                    } else {
                        0.0
                    };
                    paint_entry(p, s, r, e, &self.model, size, f);
                    if let Some(vis) = r.intersect(&rows_area) {
                        hits.push((vis, i));
                    }
                }
            },
        );
        for (r, i) in hits {
            self.hits.item(r, None, i, 0);
        }
        let _ = off_scroll.offset();
    }
}

fn paint_category(p: &mut Painter, s: &Skin, r: Rect, c: &Category, size: f32, selected: bool) {
    let th = &s.theme;
    if selected {
        let look = th.selected_look(th.list.selected_alpha);
        selected_fill(p, s, r, th.list.row_radius, look, 1.0);
    }
    p.text(
        r.x + th.list.cell_pad,
        r.y + (r.h - size * th.type_scale.line_height) * 0.5,
        &c.label,
        th.type_scale
            .style(
                size,
                th.type_scale.medium,
                s.paper(if selected {
                    th.settings.label_selected_alpha
                } else {
                    th.settings.label_alpha
                }),
            )
            .width(r.w - th.list.cell_pad * 2.0)
            .lines(1),
    );
}

pub fn toggle_track(th: &crate::theme::Theme, row: Rect) -> Rect {
    let w = row.h * th.settings.toggle_w_ratio;
    let h = row.h * 0.5;
    let right = row.right() - th.list.cell_pad;
    Rect::new(right - w, row.y + (row.h - h) * 0.5, w, h)
}

fn paint_entry(
    p: &mut Painter,
    s: &Skin,
    r: Rect,
    e: &Entry,
    model: &SettingsModel,
    size: f32,
    f: f32,
) {
    let th = &s.theme;
    let t = &th.list;
    pill_focus(p, s, r, t.row_radius, f, t.zebra_alpha, t.focus_glow);
    let on_row = s.flipped(if s.pointer { 0.0 } else { f });
    let ink = s.paper(0.92).mix(th.ink, if s.pointer { 0.0 } else { f });
    let dim = s.secondary().mix(th.ink, if s.pointer { 0.0 } else { f });
    let (label, value, chevron, toggle) = match e {
        Entry::Category(i) => (
            model.categories()[*i].label.clone(),
            String::new(),
            true,
            None,
        ),
        Entry::Row { row, .. } => (
            row.label.clone(),
            row.summary(),
            matches!(row.kind, RowKind::Link(_)),
            if let RowKind::Toggle(on) = row.kind {
                Some(on)
            } else {
                None
            },
        ),
        Entry::Hit(h) => (h.label.clone(), h.trail.clone(), false, None),
    };
    let pad = t.cell_pad;
    let value_x = r.x + r.w * 0.5;
    let trail_x = if toggle.is_some() {
        toggle_track(th, r).x
    } else if chevron {
        r.right() - pad - size
    } else if !value.is_empty() {
        value_x
    } else {
        r.right()
    };
    let label_w = (r.w * th.settings.label_width_share).min(trail_x - r.x - pad * 2.0);
    p.text(
        r.x + pad,
        r.y + (r.h - size * th.type_scale.line_height) * 0.5,
        &label,
        th.type_scale
            .style(size, th.type_scale.medium, ink)
            .width(label_w.max(0.0))
            .lines(1),
    );
    let right = r.right() - pad;
    if let Some(on) = toggle {
        let track = toggle_track(th, r);
        let h = track.h;
        p.fill(
            track,
            h * 0.5,
            if on {
                on_row.paper(th.settings.toggle_on_alpha)
            } else {
                on_row.paper(th.settings.toggle_off_alpha)
            },
        );
        let d = h - th.settings.knob_inset * 2.0;
        let kx = if on {
            track.right() - d - th.settings.knob_inset
        } else {
            track.x + th.settings.knob_inset
        };
        p.fill(
            Rect::new(kx, track.y + th.settings.knob_inset, d, d),
            d * 0.5,
            if on {
                on_row.ink(1.0)
            } else {
                on_row.paper(th.settings.knob_off_alpha)
            },
        );
    } else if chevron {
        p.text(
            right - size,
            r.y + (r.h - size * th.type_scale.line_height) * 0.5,
            ">",
            th.type_scale
                .style(size, th.type_scale.bold, dim)
                .width(size)
                .lines(1)
                .align(TextAlign::Right),
        );
    } else if !value.is_empty() {
        p.text(
            value_x,
            r.y + (r.h - size * th.type_scale.line_height) * 0.5,
            &value,
            th.type_scale
                .style(size, th.type_scale.regular, dim)
                .width(r.w * 0.5 - pad)
                .lines(1)
                .align(TextAlign::Right),
        );
    }
}
