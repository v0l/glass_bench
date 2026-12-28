use glass_bench_core::Rect;
use glass_bench_core::prelude::*;
use glass_bench_core::text_focus::KeyboardHint;

use crate::id::Id;
use crate::layout::Metrics;
use glass_bench_ui::SurfaceStyle;
use glass_bench_ui::effects::Tone;
use glass_bench_ui::look::Surface;
use glass_bench_ui::read_default_theme;
use glass_bench_ui::{ChartAxisStyle, ChartTipStyle, Icon};

pub const NIL: u32 = u32::MAX;
pub const UNSET: f32 = -1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Picture,
    Svg,
    Qr,
    Chart,
    Col,
    Row,
    Stack,
    Grid,
    Wrap,
    Spacer,
    Label,
    Button,
    Toggle,
    Slider,
    Segmented,
    Field,
    Progress,
    Scroll,
    VList,
    VGrid,
    Dialog,
    Menu,
    Custom,
    ScrollIndicator,
    Glyph,
}

pub const GLYPH_CHEVRON: u32 = 0;
pub const GLYPH_DOT: u32 = 1;
pub const GLYPH_TILE: u32 = 2;
pub const GLYPH_METER: u32 = 3;
pub const GLYPH_BUSY: u32 = 4;
pub const GLYPH_MARK: u32 = 5;
pub const GLYPH_SPARK: u32 = 6;
pub const GLYPH_RULE: u32 = 7;
pub const GLYPH_CHECK: u32 = 8;
pub const GLYPH_RADIO: u32 = 9;
pub const GLYPH_ICON: u32 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuMark {
    #[default]
    None,
    Check(bool),
    Radio(bool),
    Icon(Icon),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuRow<'a> {
    pub text: &'a str,
    pub mark: MenuMark,
    pub accel: &'a str,
    pub submenu: bool,
    pub disabled: bool,
}

impl<'a> MenuRow<'a> {
    pub fn new(text: &'a str) -> Self {
        MenuRow {
            text,
            ..MenuRow::default()
        }
    }

    pub fn mark(mut self, mark: MenuMark) -> Self {
        self.mark = mark;
        self
    }

    pub fn accel(mut self, accel: &'a str) -> Self {
        self.accel = accel;
        self
    }

    pub fn submenu(mut self) -> Self {
        self.submenu = true;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}
pub const BUSY: f32 = -1.0;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Lock,
    Hd,
    Star,
}

impl Mark {
    pub fn index(self) -> u32 {
        self as u32
    }

    pub fn of(i: u32) -> Mark {
        match i {
            0 => Mark::Lock,
            1 => Mark::Hd,
            _ => Mark::Star,
        }
    }
}
pub const METER_BARS: usize = 4;

pub fn meter_lit(level: f32) -> usize {
    cells_lit(level, METER_BARS)
}

pub fn cells_lit(level: f32, cells: usize) -> usize {
    if level <= 0.0 {
        0
    } else {
        ((level.min(1.0) * cells as f32).ceil() as usize).clamp(1, cells)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Inherit,
    Start,
    Center,
    End,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Body,
    Title,
    Hint,
    Button,
    Display,
    Caption,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    None,
    Xs,
    Sm,
    Md,
    Lg,
}

pub const FOCUSABLE: u16 = 1;
pub const DISABLED: u16 = 2;
pub const DEFAULT_FOCUS: u16 = 4;
pub const KEYED: u16 = 8;
pub const DIM: u16 = 16;
pub const DISMISS: u16 = 32;
pub const WRAP: u16 = 64;
pub const STEP: u16 = 128;
pub const STEPPER: u16 = 256;
pub const OFFSET: u16 = 512;
pub const BADGE: u16 = 1024;
pub const SCALED: u16 = 2048;
pub const GROUP: u16 = 4096;
pub const HEADER: u16 = 8192;
pub const MARKS: u16 = 16384;
pub const FLOATING: u16 = 32768;

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub kind: Kind,
    pub id: Id,
    pub parent: u32,
    pub first: u32,
    pub last: u32,
    pub next: u32,
    pub end: u32,
    pub nchild: u32,
    pub w: f32,
    pub h: f32,
    pub min_w: f32,
    pub min_h: f32,
    pub max_w: f32,
    pub max_h: f32,
    pub pad_x: Space,
    pub pad_y: Space,
    pub gap: Space,
    pub flex: f32,
    pub cross: Align,
    pub self_x: Align,
    pub self_y: Align,
    pub flags: u16,
    pub surface: Option<Surface>,
    pub ov: u32,
    pub order: i16,
    pub role: Role,
    pub alpha: f32,
    pub text: (u32, u32),
    pub value: f32,
    pub lo: f32,
    pub hi: f32,
    pub step: f32,
    pub count: u32,
    pub sel: u32,
    pub rect: Rect,
    pub size: (f32, f32),
    pub memo: (f32, f32),
    pub memo_ok: bool,
    pub aux: (f32, f32),
    pub dx: f32,
    pub keyboard: Option<KeyboardHint>,
    pub tone: Option<Tone>,
    pub fill_alpha: Option<f32>,
    pub square_top: bool,
    pub bx: u32,
    pub part: u32,
    pub anchor: u32,
    pub rich: Rich,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rich {
    pub runs: (u32, u32),
    pub segs: (u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RichRun {
    pub text: (u32, u32),
    pub part: u32,
    pub id: Id,
    pub media: Option<(Kind, (u32, u32))>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RichSeg {
    pub run: u32,
    pub text: (u32, u32),
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Node {
    fn new(kind: Kind, id: Id, parent: u32) -> Node {
        Node {
            kind,
            id,
            parent,
            first: NIL,
            last: NIL,
            next: NIL,
            end: 0,
            nchild: 0,
            w: UNSET,
            h: UNSET,
            min_w: UNSET,
            min_h: UNSET,
            max_w: UNSET,
            max_h: UNSET,
            pad_x: Space::None,
            pad_y: Space::None,
            gap: Space::None,
            flex: 0.0,
            cross: Align::Stretch,
            self_x: Align::Inherit,
            self_y: Align::Inherit,
            flags: 0,
            surface: None,
            ov: NIL,
            order: 0,
            role: Role::Body,
            alpha: 1.0,
            text: (0, 0),
            value: 0.0,
            lo: 0.0,
            hi: 1.0,
            step: 0.0,
            count: 0,
            sel: 0,
            rect: Rect::default(),
            size: (0.0, 0.0),
            memo: (f32::NAN, f32::NAN),
            memo_ok: false,
            aux: (0.0, 0.0),
            dx: 0.0,
            bx: NIL,
            part: NIL,
            anchor: NIL,
            rich: Rich::default(),
            keyboard: None,
            tone: None,
            fill_alpha: None,
            square_top: false,
        }
    }

    pub fn focusable(&self) -> bool {
        self.flags & FOCUSABLE != 0 && self.flags & DISABLED == 0
    }

    pub fn disabled(&self) -> bool {
        self.flags & DISABLED != 0
    }

    pub fn container(&self) -> bool {
        matches!(
            self.kind,
            Kind::Col
                | Kind::Row
                | Kind::Stack
                | Kind::Grid
                | Kind::Wrap
                | Kind::Scroll
                | Kind::VList
                | Kind::VGrid
                | Kind::Dialog
                | Kind::Menu
        )
    }

    pub fn modal(&self) -> bool {
        matches!(self.kind, Kind::Dialog | Kind::Menu)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Override {
    pub surface: Surface,
    pub style: SurfaceStyle,
    pub parent: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Collision {
    pub id: Id,
    pub first: u32,
    pub second: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartSlot {
    pub values: (u32, u32),
    pub labels: (u32, u32),
    pub tight: bool,
    pub series: (u32, u32),
    pub order: (u32, u32),
    pub axis: Option<ChartAxisStyle>,
    pub tip: Option<ChartTipStyle>,
    pub tip_widths: (u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartSeriesSlot {
    pub name: (u32, u32),
    pub values: (u32, u32),
    pub color: glass_bench_core::Color,
}

pub struct Tree {
    pub nodes: Vec<Node>,
    pub text: String,
    pub charts: Vec<ChartSlot>,
    pub chart_values: Vec<f32>,
    pub chart_labels: Vec<(u32, u32)>,
    pub chart_series: Vec<ChartSeriesSlot>,
    pub chart_order: Vec<usize>,
    pub marks: Vec<Icon>,
    pub samples: Vec<f32>,
    pub overrides: Vec<Override>,
    pub boxes: Vec<crate::boxes::BoxStyle>,
    pub parts: glass_bench_ui::parts::Parts,
    pub part_names: Vec<&'static str>,
    pub rich_runs: Vec<RichRun>,
    pub rich_segs: Vec<RichSeg>,
    pub names: Vec<(u32, String)>,
    pub inspect: bool,
    pub collisions: Vec<Collision>,
    pub strict: bool,
    pub width: f32,
    pub height: f32,
    pub inset: [f32; 4],
    pub value_slider_w: [f32; 2],
    pub metrics: Metrics,
    pub indicator_cross: f32,
    pub flow: crate::layout::FlowCache,
    open: Vec<u32>,
    scope: u32,
    table: Vec<u32>,
    vlist_window: (u32, u32),
}

pub struct B<'t> {
    pub(crate) t: &'t mut Tree,
    pub(crate) n: u32,
}

impl Default for Tree {
    fn default() -> Self {
        Tree::new()
    }
}

impl Tree {
    pub fn new() -> Tree {
        Tree {
            nodes: Vec::new(),
            text: String::new(),
            charts: Vec::new(),
            chart_values: Vec::new(),
            chart_labels: Vec::new(),
            chart_series: Vec::new(),
            chart_order: Vec::new(),
            marks: Vec::new(),
            samples: Vec::new(),
            overrides: Vec::new(),
            boxes: Vec::new(),
            parts: glass_bench_ui::parts::Parts::EMPTY,
            part_names: Vec::new(),
            rich_runs: Vec::new(),
            rich_segs: Vec::new(),
            names: Vec::new(),
            inspect: false,
            collisions: Vec::new(),
            strict: cfg!(debug_assertions),
            width: 0.0,
            height: 0.0,
            inset: [0.0; 4],
            value_slider_w: [280.0, 140.0],
            metrics: read_default_theme(Metrics::of),
            indicator_cross: 14.0,
            flow: crate::layout::FlowCache::default(),
            open: Vec::new(),
            scope: NIL,
            table: Vec::new(),
            vlist_window: (0, 0),
        }
    }

    pub fn begin(&mut self, width: f32, height: f32, inset: [f32; 4]) {
        self.nodes.clear();
        self.text.clear();
        self.charts.clear();
        self.chart_values.clear();
        self.chart_labels.clear();
        self.chart_series.clear();
        self.chart_order.clear();
        self.marks.clear();
        self.samples.clear();
        self.overrides.clear();
        self.boxes.clear();
        self.part_names.clear();
        self.rich_runs.clear();
        self.rich_segs.clear();
        self.names.clear();
        self.collisions.clear();
        self.open.clear();
        self.scope = NIL;
        self.width = width;
        self.height = height;
        self.inset = inset;
        let want = (self.nodes.capacity().max(64) * 2).next_power_of_two();
        if self.table.len() < want {
            self.table.resize(want, 0);
        }
        for s in self.table.iter_mut() {
            *s = 0;
        }
        let mut root = Node::new(Kind::Stack, Id::new("root"), NIL);
        root.end = 1;
        self.nodes.push(root);
        self.open.push(0);
    }

    pub fn finish(&mut self) {
        while self.open.len() > 1 {
            self.end();
        }
        let n = self.nodes.len() as u32;
        self.nodes[0].end = n;
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node_text(&self, n: &Node) -> &str {
        &self.text[n.text.0 as usize..(n.text.0 + n.text.1) as usize]
    }

    pub fn find(&self, id: Id) -> Option<u32> {
        self.nodes.iter().position(|n| n.id == id).map(|i| i as u32)
    }

    pub(crate) fn intern(&mut self, s: &str) -> (u32, u32) {
        let start = self.text.len() as u32;
        self.text.push_str(s);
        (start, s.len() as u32)
    }

    fn register(&mut self, idx: u32) {
        let mut id = self.nodes[idx as usize].id;
        let mask = self.table.len() - 1;
        let mut slot = (id.0 as usize).wrapping_mul(0x9e37_79b1) & mask;
        let mut probes = 0;
        loop {
            let e = self.table[slot];
            if e == 0 {
                self.table[slot] = idx + 1;
                return;
            }
            let other = e - 1;
            if self.nodes[other as usize].id == id {
                self.collisions.push(Collision {
                    id,
                    first: other,
                    second: idx,
                });
                assert!(
                    !self.strict,
                    "duplicate widget id {:?}: nodes {} and {} share it, key each by item id",
                    id, other, idx
                );
                let dup = self.collisions.len() as u32;
                id = id.child("dup").index(dup);
                self.nodes[idx as usize].id = id;
                slot = (id.0 as usize).wrapping_mul(0x9e37_79b1) & mask;
                probes = 0;
                continue;
            }
            slot = (slot + 1) & mask;
            probes += 1;
            if probes > mask {
                return;
            }
        }
    }

    pub(crate) fn push(&mut self, kind: Kind) -> B<'_> {
        let parent = *self.open.last().unwrap_or(&0);
        let (pid, pkind, k, pcount) = {
            let p = &self.nodes[parent as usize];
            (p.id, p.kind, p.nchild, p.count)
        };
        let windowed = matches!(pkind, Kind::VList | Kind::VGrid);
        let id = if windowed {
            pid.index(pcount.wrapping_add(k))
        } else {
            pid.index(k)
        };
        let idx = self.nodes.len() as u32;
        let mut n = Node::new(kind, id, parent);
        n.ov = self.scope;
        if windowed {
            n.sel = pcount.wrapping_add(k);
        }
        self.nodes.push(n);
        let last = self.nodes[parent as usize].last;
        if last == NIL {
            self.nodes[parent as usize].first = idx;
        } else {
            self.nodes[last as usize].next = idx;
        }
        let p = &mut self.nodes[parent as usize];
        p.last = idx;
        p.nchild += 1;
        B { t: self, n: idx }
    }

    fn open_node(&mut self, kind: Kind) -> B<'_> {
        let b = self.push(kind);
        let n = b.n;
        b.t.open.push(n);
        B { t: b.t, n }
    }

    pub fn end(&mut self) {
        if self.open.len() > 1
            && let Some(i) = self.open.pop()
        {
            self.nodes[i as usize].end = self.nodes.len() as u32;
        }
    }

    pub fn col(&mut self) -> B<'_> {
        self.open_node(Kind::Col)
    }

    pub fn row(&mut self) -> B<'_> {
        self.open_node(Kind::Row)
    }

    pub fn header_bar(&mut self, id: Id) -> B<'_> {
        let mut b = self.open_node(Kind::Row).id(id);
        b.node().flags |= HEADER;
        b.align(Align::Center)
    }

    pub fn floating_bar(&mut self) -> B<'_> {
        let mut b = self.open_node(Kind::Row);
        b.node().flags |= FLOATING;
        b.align(Align::Center)
    }

    pub fn stack(&mut self) -> B<'_> {
        self.open_node(Kind::Stack)
    }

    pub fn grid(&mut self, cols: u32) -> B<'_> {
        let mut b = self.open_node(Kind::Grid);
        b.node().count = cols;
        b
    }

    pub fn wrap(&mut self) -> B<'_> {
        self.open_node(Kind::Wrap)
    }

    pub fn scroll_x(&mut self, id: Id) -> B<'_> {
        let mut b = self.scroll(id);
        b.node().count = 1;
        b
    }

    pub fn scroll(&mut self, id: Id) -> B<'_> {
        self.open_node(Kind::Scroll).id(id)
    }

    pub fn dialog(&mut self, id: Id) -> B<'_> {
        let mut b = self.open_node(Kind::Dialog).id(id);
        b.node().flags |= KEYED;
        b.node().value = 1.0;
        b.align_self(Align::Stretch, Align::Stretch).surface_none()
    }

    pub fn menu(&mut self, id: Id, anchor: Id) -> B<'_> {
        let a = self.find(anchor).unwrap_or(NIL);
        let mut b = self.open_node(Kind::Menu).id(id);
        let n = b.node();
        n.flags |= KEYED | DISMISS;
        n.anchor = a;
        b.align_self(Align::Stretch, Align::Stretch).surface_none()
    }

    pub fn toasts(&mut self, views: &[glass_bench_ui::ToastView], max_lines: usize) {
        let widest = (self.width * 0.5).max(self.width.min(420.0));
        self.col()
            .align_self(Align::Center, Align::End)
            .align(Align::Center)
            .gap(Space::Sm)
            .pad(Space::Lg);
        for v in views.iter().rev() {
            let id = Id::new("toast").index(v.id as u32);
            self.toast(id).max_w(widest).alpha(v.alpha);
            self.label(&v.text).wrap_lines(max_lines);
            if let Some(a) = &v.action {
                self.button(id.child("action"), a);
            }
            self.end();
        }
        self.end();
    }

    pub fn vlist(&mut self, id: Id, count: usize, row_dp: f32, window: (usize, usize)) -> B<'_> {
        let start = window.0.min(count);
        let stop = window.1.min(count).max(start);
        self.vlist_window = (start as u32, stop as u32);
        let mut b = self.open_node(Kind::VList).id(id);
        let n = b.node();
        n.count = start as u32;
        n.value = count as f32;
        n.aux = (row_dp, stop as f32);
        b
    }

    pub fn vgrid(
        &mut self,
        id: Id,
        count: usize,
        cols: usize,
        row_dp: f32,
        window: (usize, usize),
    ) -> B<'_> {
        let start = window.0.min(count);
        let stop = window.1.min(count).max(start);
        let mut b = self.open_node(Kind::VGrid).id(id);
        let n = b.node();
        n.count = start as u32;
        n.value = count as f32;
        n.lo = stop as f32;
        n.aux = (row_dp, cols.max(1) as f32);
        b
    }

    pub fn spacer(&mut self) -> B<'_> {
        self.push(Kind::Spacer).flex(1.0)
    }

    pub fn label(&mut self, text: &str) -> B<'_> {
        let r = self.intern(text);
        let in_row = self
            .open
            .iter()
            .any(|&i| self.nodes[i as usize].surface == Some(Surface::Row));
        let mut b = self.push(Kind::Label);
        let n = b.node();
        n.text = r;
        if in_row {
            n.flags |= WRAP;
            n.count = 1;
        }
        b
    }

    pub fn badge(&mut self, text: &str) -> B<'_> {
        let mut b = self.label(text);
        let n = b.node();
        n.flags = n.flags & !WRAP | BADGE;
        n.role = Role::Button;
        b
    }

    pub fn button(&mut self, id: Id, text: &str) -> B<'_> {
        let r = self.intern(text);
        let mut b = self.push(Kind::Button).id(id).focusable();
        let n = b.node();
        n.text = r;
        n.surface = Some(Surface::Pill);
        n.role = Role::Button;
        b
    }

    pub fn toggle(&mut self, id: Id, on: bool) -> B<'_> {
        let mut b = self.push(Kind::Toggle).id(id).focusable();
        let n = b.node();
        n.value = if on { 1.0 } else { 0.0 };
        n.surface = Some(Surface::Track);
        b
    }

    pub fn slider(&mut self, id: Id, value: f32, lo: f32, hi: f32, step: f32) -> B<'_> {
        let mut b = self.push(Kind::Slider).id(id).focusable();
        let n = b.node();
        n.value = value;
        n.lo = lo;
        n.hi = hi;
        n.step = step;
        n.surface = Some(Surface::Track);
        b
    }

    pub fn segmented(&mut self, id: Id, labels: &str, selected: usize) -> B<'_> {
        let r = self.intern(labels);
        let mut b = self.push(Kind::Segmented).id(id).focusable();
        let n = b.node();
        n.text = r;
        n.sel = selected as u32;
        n.count = labels.split('\n').count() as u32;
        n.surface = Some(Surface::Track);
        b
    }

    pub fn stepper(&mut self, id: Id, labels: &str, done: usize, current: Option<usize>) -> B<'_> {
        let mut b = self.segmented(id, labels, current.unwrap_or(usize::MAX));
        b = b.passive();
        let n = b.node();
        n.flags |= STEPPER;
        n.aux = (done as f32, current.is_some() as u32 as f32);
        b
    }

    pub fn segmented_options(&mut self, id: Id, options: &[String], selected: usize) -> B<'_> {
        let start = self.text.len() as u32;
        for (i, o) in options.iter().enumerate() {
            if i > 0 {
                self.text.push('\n');
            }
            self.text.push_str(o);
        }
        let len = self.text.len() as u32 - start;
        let mut b = self.push(Kind::Segmented).id(id).focusable();
        let n = b.node();
        n.text = (start, len);
        n.sel = selected as u32;
        n.count = options.len().max(1) as u32;
        n.surface = Some(Surface::Track);
        b
    }

    pub fn label_number(&mut self, value: f32, step: f32) -> B<'_> {
        self.label_number_unit(value, step, "")
    }

    pub fn label_number_unit(&mut self, value: f32, step: f32, unit: &str) -> B<'_> {
        use core::fmt::Write;
        let start = self.text.len() as u32;
        if step.fract() == 0.0 && value.fract() == 0.0 {
            let _ = write!(self.text, "{}", value as i64);
        } else {
            let _ = write!(self.text, "{value:.1}");
        }
        if !unit.is_empty() {
            self.text.push(' ');
            self.text.push_str(unit);
        }
        let len = self.text.len() as u32 - start;
        let mut b = self.push(Kind::Label);
        b.node().text = (start, len);
        b
    }

    pub fn field(&mut self, id: Id, placeholder: &str) -> B<'_> {
        let r = self.intern(placeholder);
        let mut b = self.push(Kind::Field).id(id).focusable();
        let n = b.node();
        n.text = r;
        n.surface = Some(Surface::Field);
        b
    }

    pub fn card(&mut self, id: Id) -> B<'_> {
        let mut b = self.open_node(Kind::Col).id(id).focusable();
        b.node().surface = Some(Surface::Raised);
        b.pad(Space::Md)
    }

    pub(crate) fn fill_slot(&mut self, slot: u32) {
        let row = self.nodes[slot as usize];
        if row.nchild != 1 {
            return;
        }
        let only = &mut self.nodes[row.first as usize];
        if only.w == UNSET && only.flex == 0.0 {
            only.flex = 1.0;
        }
    }

    pub fn list_row(&mut self, id: Id) -> B<'_> {
        let mut b = self.open_node(Kind::Row).id(id).focusable();
        b.node().surface = Some(Surface::Row);
        b.pad_xy(Space::Md, Space::Sm).align(Align::Center)
    }

    pub fn panel(&mut self) -> B<'_> {
        let mut b = self.open_node(Kind::Col);
        b.node().surface = Some(Surface::Panel);
        b.pad(Space::Md)
    }

    pub fn toast(&mut self, id: Id) -> B<'_> {
        let mut b = self.open_node(Kind::Row).id(id);
        b.node().surface = Some(Surface::Overlay);
        b.pad_xy(Space::Lg, Space::Sm).align(Align::Center)
    }

    pub fn progress(&mut self, value: f32) -> B<'_> {
        let mut b = self.push(Kind::Progress);
        let n = b.node();
        n.value = value;
        n.surface = Some(Surface::Track);
        b
    }

    pub fn custom(&mut self, id: Id, w_dp: f32, h_dp: f32) -> B<'_> {
        self.push(Kind::Custom).id(id).size(w_dp, h_dp)
    }

    pub fn min_target(&self) -> f32 {
        self.metrics.min_target
    }

    pub fn sparkline(&mut self, values: &[f32], range: Option<(f32, f32)>) -> B<'_> {
        let start = self.samples.len();
        self.samples.extend_from_slice(values);
        let mut b = self.push(Kind::Glyph);
        let n = b.node();
        n.sel = GLYPH_SPARK;
        n.aux = (start as f32, values.len() as f32);
        if let Some((lo, hi)) = range {
            n.lo = lo;
            n.hi = hi;
            n.step = 1.0;
        }
        b
    }

    pub fn separator(&mut self) -> B<'_> {
        let mut b = self.push(Kind::Glyph);
        b.node().sel = GLYPH_RULE;
        b
    }

    pub fn menu_column(&mut self, mark: MenuMark) {
        let w = self.metrics.menu_column_w;
        let (sel, on, icon) = match mark {
            MenuMark::None => {
                self.push(Kind::Spacer).w(w);
                return;
            }
            MenuMark::Check(on) => (GLYPH_CHECK, on, None),
            MenuMark::Radio(on) => (GLYPH_RADIO, on, None),
            MenuMark::Icon(icon) => (GLYPH_ICON, true, Some(icon)),
        };
        let at = self.marks.len();
        self.marks.extend(icon);
        let mut b = self.push(Kind::Glyph).w(w);
        let n = b.node();
        n.sel = sel;
        n.value = if on { 1.0 } else { 0.0 };
        n.aux = (at as f32, 0.0);
    }

    pub fn menu_title(&mut self, text: &str) {
        let row_h = self.metrics.menu_row_h;
        self.row()
            .h(row_h)
            .pad_xy(Space::Sm, Space::None)
            .gap(Space::Sm)
            .align(Align::Center);
        self.menu_column(MenuMark::None);
        self.label(text).role(Role::Title).flex(1.0);
        self.end();
    }

    pub fn menu_row(&mut self, id: Id, row: MenuRow) -> B<'_> {
        let h = self.metrics.menu_row_h;
        let dim = self.metrics.menu_dim;
        let b = self
            .list_row(id)
            .h(h)
            .pad_xy(Space::Sm, Space::None)
            .gap(Space::Sm)
            .disabled(row.disabled)
            .alpha(if row.disabled { dim } else { 1.0 });
        let at = b.index();
        self.menu_column(row.mark);
        self.label(row.text).flex(1.0);
        if !row.accel.is_empty() {
            self.label(row.accel).dim();
        }
        if row.submenu {
            self.chevron();
        }
        self.end();
        B { t: self, n: at }
    }

    pub fn chevron(&mut self) -> B<'_> {
        let mut b = self.push(Kind::Glyph);
        b.node().sel = GLYPH_CHEVRON;
        b
    }

    pub fn dot(&mut self) -> B<'_> {
        let mut b = self.push(Kind::Glyph);
        b.node().sel = GLYPH_DOT;
        b
    }

    pub fn tile(&mut self, mark: &str) -> B<'_> {
        let r = self.intern(mark);
        let mut b = self.push(Kind::Glyph);
        let n = b.node();
        n.sel = GLYPH_TILE;
        n.text = r;
        b
    }

    pub fn glyph_tile(&mut self, glyph: glass_bench_ui::Glyph) -> B<'_> {
        let mut b = self.tile("");
        b.node().count = glyph as u32 + 1;
        b
    }

    pub fn mark(&mut self, mark: Mark) -> B<'_> {
        let mut b = self.push(Kind::Glyph);
        let n = b.node();
        n.sel = GLYPH_MARK;
        n.count = mark.index();
        b
    }

    pub fn busy(&mut self) -> B<'_> {
        let mut b = self.push(Kind::Glyph);
        b.node().sel = GLYPH_BUSY;
        b
    }

    pub fn progress_busy(&mut self) -> B<'_> {
        let mut b = self.progress(0.0);
        b.node().value = BUSY;
        b
    }

    pub fn meter(&mut self, level: f32) -> B<'_> {
        let mut b = self.push(Kind::Glyph);
        let n = b.node();
        n.sel = GLYPH_METER;
        n.value = level.clamp(0.0, 1.0);
        b
    }

    pub fn scroll_indicator(&mut self, id: Id, target: Id, horizontal: bool) -> B<'_> {
        let cross = self.indicator_cross;
        let mut b = self.push(Kind::ScrollIndicator).id(id);
        let n = b.node();
        n.sel = target.0;
        n.count = horizontal as u32;
        n.surface = Some(Surface::Thumb);
        if horizontal {
            n.h = cross;
            n.self_x = Align::Stretch;
            n.self_y = Align::End;
        } else {
            n.w = cross;
            n.self_x = Align::End;
            n.self_y = Align::Stretch;
        }
        b
    }

    pub fn push_effects(&mut self, surface: Surface, style: SurfaceStyle) {
        let idx = self.overrides.len() as u32;
        self.overrides.push(Override {
            surface,
            style,
            parent: self.scope,
        });
        self.scope = idx;
    }

    pub fn pop_effects(&mut self) {
        if self.scope != NIL {
            self.scope = self.overrides[self.scope as usize].parent;
        }
    }

    pub fn resolve_style(&self, ov: u32, surface: Surface) -> Option<&SurfaceStyle> {
        let mut cur = ov;
        while cur != NIL {
            let o = &self.overrides[cur as usize];
            if o.surface == surface {
                return Some(&o.style);
            }
            cur = o.parent;
        }
        None
    }
}

impl<'t> B<'t> {
    pub(crate) fn node(&mut self) -> &mut Node {
        &mut self.t.nodes[self.n as usize]
    }

    pub fn index(&self) -> u32 {
        self.n
    }

    pub fn id(mut self, id: Id) -> Self {
        if !id.is_none() {
            self.node().id = id;
        }
        self.node().flags |= KEYED;
        self.t.register(self.n);
        self
    }

    pub fn w(mut self, dp: f32) -> Self {
        self.node().w = dp;
        self
    }

    pub fn h(mut self, dp: f32) -> Self {
        self.node().h = dp;
        self
    }

    pub fn size(self, w: f32, h: f32) -> Self {
        self.w(w).h(h)
    }

    pub fn min_w(mut self, dp: f32) -> Self {
        self.node().min_w = dp;
        self
    }

    pub fn min_h(mut self, dp: f32) -> Self {
        self.node().min_h = dp;
        self
    }

    pub fn max_w(mut self, dp: f32) -> Self {
        self.node().max_w = dp;
        self
    }

    pub fn max_h(mut self, dp: f32) -> Self {
        self.node().max_h = dp;
        self
    }

    pub fn pad(mut self, s: Space) -> Self {
        let n = self.node();
        n.pad_x = s;
        n.pad_y = s;
        self
    }

    pub fn pad_xy(mut self, x: Space, y: Space) -> Self {
        let n = self.node();
        n.pad_x = x;
        n.pad_y = y;
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.node().tone = Some(tone);
        self
    }

    pub fn fill_alpha(mut self, a: f32) -> Self {
        self.node().fill_alpha = Some(a);
        self
    }

    pub fn cells(mut self, cells: u32) -> Self {
        self.node().count = cells;
        self
    }

    pub fn square_top(mut self) -> Self {
        self.node().square_top = true;
        self
    }

    pub fn marks(mut self, marks: &[Icon]) -> Self {
        let start = self.t.marks.len();
        self.t.marks.extend_from_slice(marks);
        let n = self.node();
        n.flags |= MARKS;
        n.aux = (start as f32, marks.len() as f32);
        self
    }

    pub fn gap(mut self, s: Space) -> Self {
        self.node().gap = s;
        self
    }

    pub fn flex(mut self, f: f32) -> Self {
        self.node().flex = f;
        self
    }

    pub fn expand(self) -> Self {
        self.flex(1.0)
    }

    pub fn align(mut self, a: Align) -> Self {
        self.node().cross = a;
        self
    }

    pub fn align_self(mut self, x: Align, y: Align) -> Self {
        let n = self.node();
        n.self_x = x;
        n.self_y = y;
        self
    }

    pub fn center(self) -> Self {
        self.align_self(Align::Center, Align::Center)
    }

    pub fn surface(mut self, s: Surface) -> Self {
        self.node().surface = Some(s);
        self
    }

    pub fn surface_none(mut self) -> Self {
        self.node().surface = None;
        self
    }

    pub fn effects(mut self, style: SurfaceStyle) -> Self {
        let surface = self.node().surface;
        if let Some(surface) = surface {
            let idx = self.t.overrides.len() as u32;
            let parent = self.node().ov;
            self.t.overrides.push(Override {
                surface,
                style,
                parent,
            });
            self.node().ov = idx;
        }
        self
    }

    pub fn focusable(mut self) -> Self {
        self.node().flags |= FOCUSABLE;
        self
    }

    pub fn focus_group(mut self) -> Self {
        self.node().flags |= GROUP;
        self
    }

    pub fn keyboard(mut self, hint: KeyboardHint) -> Self {
        self.node().keyboard = Some(hint);
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        if on {
            self.node().flags |= DISABLED;
        }
        self
    }

    pub fn default_focus(mut self) -> Self {
        self.node().flags |= DEFAULT_FOCUS;
        self
    }

    pub fn order(mut self, n: i16) -> Self {
        self.node().order = n;
        self
    }

    pub fn alpha(mut self, a: f32) -> Self {
        self.node().alpha = a;
        self
    }

    pub fn role(mut self, r: Role) -> Self {
        self.node().role = r;
        self
    }

    pub fn dim(mut self) -> Self {
        self.node().flags |= DIM;
        self
    }

    pub fn row_gap(mut self, dp: f32) -> Self {
        self.node().step = dp;
        self
    }

    pub fn passive(mut self) -> Self {
        self.node().flags &= !FOCUSABLE;
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.node().value = if on { 1.0 } else { 0.0 };
        self
    }

    pub fn tint(mut self, rgb: u32) -> Self {
        self.node().value = rgb as f32;
        self
    }

    pub fn text_size(mut self, px: f32) -> Self {
        self.node().lo = px.max(0.0);
        self
    }

    pub fn steppable(mut self) -> Self {
        self.node().flags |= STEP;
        self
    }

    pub fn scrim(mut self, amount: f32) -> Self {
        self.node().value = amount.clamp(0.0, 1.0);
        self
    }

    pub fn scroll_offset(mut self, dp: f32) -> Self {
        let n = self.node();
        n.flags |= OFFSET;
        n.value = dp.max(0.0);
        self
    }

    pub fn scaled(mut self) -> Self {
        self.node().flags |= SCALED;
        self
    }

    pub fn shift_x(mut self, dp: f32) -> Self {
        self.node().dx = dp;
        self
    }

    pub fn dismissable(mut self) -> Self {
        self.node().flags |= DISMISS;
        self
    }

    pub fn wrap_lines(mut self, max_lines: usize) -> Self {
        let n = self.node();
        n.flags |= WRAP;
        n.count = max_lines.max(1) as u32;
        self
    }

    pub fn multiline(mut self, rows: u32) -> Self {
        self.node().count = rows.max(1);
        self
    }
}
