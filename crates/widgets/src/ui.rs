use glasswork_core::Rect;
use glasswork_core::focus::{Align as FocusAlign, FocusGrid, Jump, Key, RowSpec};
use glasswork_core::input::{Command, Context, Event, Input as CoreInput, Point, TouchPhase};
use glasswork_core::motion::{Spring, SpringConfig};
use glasswork_core::nav::{BackOutcome, NavStack};
use glasswork_core::prelude::*;
use glasswork_core::scale::COMPACT_WIDTH_DP;
use glasswork_core::scroll::{
    FocusVia, ScrollConfig, ScrollKey, ScrollSource, ScrollTarget, Scroller,
};
use glasswork_core::text_field::{Edit, TextField, TextState};
use glasswork_core::text_focus::{KeyboardHint, TextFocus};
use glasswork_core::{Color, Control, SafeArea, Scale};
use glasswork_paint::{Painter, TextAlign, TextMetrics, TextStyle};

use crate::id::Id;
use crate::layout::{Layout, Measurer, Metrics, Offsets};
use crate::response::{Response, Responses};
use crate::tree::{Kind, NIL, Node, Tree};
use glasswork_ui::effects::{Cmd, Colors, Cost, SurfaceStyle, Tone, Weights, expand_stack};
use glasswork_ui::look::{Look, Surface};
use glasswork_ui::{Icon, Skin, Sparkline, header_bar_fills, sparkline_area, sparkline_points};

#[derive(Clone, Copy, Debug)]
struct Anim {
    id: Id,
    seen: u32,
    hover: Spring,
    focus: Spring,
    press: Spring,
    val: Spring,
}

#[derive(Clone, Copy)]
struct Fade {
    id: Id,
    seen: u32,
    last: f32,
    active_at: f32,
}

#[derive(Clone, Copy)]
struct IndicatorDrag {
    node: Id,
    grab: f32,
}

struct ScrollEntry {
    id: Id,
    sc: Scroller,
    seen: u32,
    end_anchor: bool,
}

struct FieldEntry {
    id: Id,
    f: TextField,
    seen: u32,
    state: glasswork_ui::TextInputState,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldGeometry {
    pub text_x: f32,
    pub caret: Rect,
    pub selection: Option<Rect>,
    pub preedit: Option<Rect>,
    pub lines: Vec<FieldLine>,
    pub selection_lines: Vec<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldLine {
    pub start: u32,
    pub end: u32,
    pub rect: Rect,
}

#[derive(Clone, Copy, Default)]
struct Memo {
    key: u32,
    len: u32,
    size: (f32, f32),
}

const MEMO_SLOTS: usize = 1024;

struct Cached<'a> {
    inner: &'a mut dyn Measurer,
    table: &'a mut Vec<Memo>,
    used: &'a mut usize,
    tabular: bool,
}

impl Measurer for Cached<'_> {
    fn measure_styled(&mut self, text: &str, style: &TextStyle) -> TextMetrics {
        let mut style = *style;
        style.tabular |= self.tabular;
        self.inner.measure_styled(text, &style)
    }

    fn measure_editing(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        self.inner
            .measure_editing_digits(text, size, weight, self.tabular)
    }

    fn measure_editing_digits(&mut self, text: &str, size: f32, weight: u16, tabular: bool) -> f32 {
        self.inner
            .measure_editing_digits(text, size, weight, self.tabular || tabular)
    }

    fn measure(&mut self, text: &str, size: f32, weight: u16, max_w: f32) -> (f32, f32) {
        let mut h: u32 = 0x811c_9dc5;
        for b in text.as_bytes() {
            h = (h ^ *b as u32).wrapping_mul(0x0100_0193);
        }
        for v in [
            size.to_bits(),
            weight as u32,
            max_w.to_bits(),
            u32::from(self.tabular),
        ] {
            h = (h ^ v).wrapping_mul(0x0100_0193);
            h ^= h >> 15;
        }
        let key = h | 1;
        let mask = MEMO_SLOTS - 1;
        let mut slot = h as usize & mask;
        for _ in 0..8 {
            let e = self.table[slot];
            if e.key == key && e.len == text.len() as u32 {
                return e.size;
            }
            if e.key == 0 {
                break;
            }
            slot = (slot + 1) & mask;
        }
        let out = if self.tabular && !text.is_empty() {
            let style = crate::layout::plain_style(size, weight, max_w).tabular();
            let m = self.inner.measure_styled(text, &style);
            (m.width, m.height)
        } else {
            self.inner.measure(text, size, weight, max_w)
        };
        if *self.used > MEMO_SLOTS * 3 / 4 {
            for e in self.table.iter_mut() {
                *e = Memo::default();
            }
            *self.used = 0;
            slot = h as usize & mask;
        }
        for _ in 0..8 {
            if self.table[slot].key == 0 {
                self.table[slot] = Memo {
                    key,
                    len: text.len() as u32,
                    size: out,
                };
                *self.used += 1;
                break;
            }
            slot = (slot + 1) & mask;
        }
        out
    }
}

struct Offs<'a>(&'a [ScrollEntry]);

impl Offsets for Offs<'_> {
    fn offset(&self, id: Id) -> f32 {
        self.0
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.sc.display_offset())
            .unwrap_or(0.0)
    }

    fn at_end(&self, id: Id) -> bool {
        self.0
            .iter()
            .find(|e| e.id == id)
            .is_none_or(|e| at_end(&e.sc))
    }
}

fn at_end(sc: &Scroller) -> bool {
    !sc.is_dragging() && sc.overscroll() == 0.0 && sc.target() >= sc.max() - 0.5
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawOp {
    Snapshot,
    Fx(Cmd),
    Text {
        x: f32,
        y: f32,
        style: TextStyle,
        s: (u32, u32),
    },
    Rect {
        rect: Rect,
        radius: f32,
        color: Color,
    },
    Icon {
        rect: Rect,
        icon: Icon,
        color: Color,
    },
    Glyph {
        rect: Rect,
        glyph: glasswork_ui::Glyph,
        color: Color,
    },
    Stops {
        rect: Rect,
        radius: f32,
        stops: [Color; 3],
        angle: f32,
    },
    Picture {
        rect: Rect,
        radius: f32,
        back: Color,
        s: (u32, u32),
    },
    Svg {
        rect: Rect,
        radius: f32,
        color: Color,
        s: (u32, u32),
    },
    Line {
        a: (f32, f32),
        b: (f32, f32),
        width: f32,
        color: Color,
    },
    PushClip(Rect),
    PopClip,
    PushScale {
        cx: f32,
        cy: f32,
        s: f32,
    },
    PopScale,
    PushAlpha(f32),
    PopAlpha,
    Point {
        x: f32,
        y: f32,
    },
    Area {
        bottom: f32,
        look: Sparkline,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameInfo {
    pub builds: u32,
    pub nodes: usize,
    pub back: Option<BackKind>,
    pub dialog_cancelled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackKind {
    Popped,
    ClosedKeyboard,
    Exit,
    Dialog,
}

pub struct Query<'a> {
    ui: &'a Ui,
}

impl Query<'_> {
    pub fn field_text(&self, id: Id) -> &str {
        self.ui.field_text(id)
    }

    pub fn focused(&self) -> Option<Id> {
        self.ui.focus
    }

    pub fn window(&self, list: Id, count: usize, row_dp: f32) -> (usize, usize) {
        self.ui.window(list, count, row_dp)
    }

    pub fn offset(&self, id: Id) -> f32 {
        self.ui.offset(id)
    }

    pub fn grid_window(&self, grid: Id, count: usize, cols: usize, row_dp: f32) -> (usize, usize) {
        self.ui.grid_window(grid, count, cols, row_dp)
    }

    pub fn tile_window(&self, grid: Id, count: usize) -> crate::parted::Tiles {
        self.ui.tile_window(grid, count)
    }

    pub fn clock(&self) -> f32 {
        self.ui.clock
    }
}

pub struct Ui {
    pub look: Look,
    pub scale: Scale,
    pub tree: Tree,
    pub responses: Responses,
    pub text: TextFocus,
    pub reduced: bool,
    pub safe: [f32; 4],
    seen_bottom: f32,
    bare_bottom: f32,
    keyboard_raised: bool,
    pub clipboard_out: Option<String>,
    pub want_paste: bool,
    pub want_primary_paste: bool,
    pasted_into: Option<Id>,
    pub ops: Vec<DrawOp>,
    pub ops_text: String,
    pub info: FrameInfo,
    #[cfg(feature = "qr")]
    pub(crate) qr_memo: Vec<crate::parted::QrMemo>,
    input: CoreInput,
    focus: Option<Id>,
    focus_row: Option<(Id, u32)>,
    group_memory: Vec<(Id, Id)>,
    hovered: Id,
    pressed: Id,
    pointer: bool,
    pub(crate) keyed: bool,
    pointer_override: Option<bool>,
    anims: Vec<Anim>,
    cursor: usize,
    scrolls: Vec<ScrollEntry>,
    fades: Vec<Fade>,
    indicator_drag: Option<IndicatorDrag>,
    finger: Option<Point>,
    touching: bool,
    touch_slider: Option<Id>,
    fields: Vec<FieldEntry>,
    step_widths: Vec<(Id, u32, f32)>,
    frame_no: u32,
    clock: f32,
    modal: Option<(u32, u32)>,
    focus_before_modal: Option<Id>,
    field_geo: Vec<(Id, FieldGeometry)>,
    field_xs: Vec<f32>,
    field_ys: Vec<f32>,
    field_bounds: Vec<usize>,
    row_ids: Vec<(Id, u32, Id)>,
    grids: Vec<GridEntry>,
    tiles: Vec<crate::parted::TileRows>,
    pub dialog_op: Option<usize>,
    pub inspect: bool,
    hits: Vec<(u32, Rect)>,
    targets: Vec<crate::hit::Target>,
    areas: Vec<Rect>,
    cmds: Vec<Cmd>,
    focus_moved_by_key: bool,
    pub cost: Cost,
    probe: Node,
    tones: Colors,
    memo: Vec<Memo>,
    memo_used: usize,
    clip_end: Vec<u32>,
    scale_end: Vec<u32>,
    alpha_end: Vec<u32>,
}

const MAX_REBUILDS: u32 = 1;

struct GridEntry {
    id: Id,
    scroll: Option<Id>,
    top: f32,
    view: f32,
    cols: usize,
    pitch: f32,
    count: usize,
    built: (usize, usize),
}

fn grid_rows(offset: f32, view: f32, top: f32, rows: usize, pitch: f32) -> (usize, usize) {
    if rows == 0 || pitch <= 0.0 {
        return (0, rows);
    }
    let first = ((offset - top) / pitch).floor().max(0.0) as usize;
    let last = ((offset - top + view) / pitch).ceil().max(0.0) as usize;
    let lo = first.min(rows - 1);
    (lo, last.clamp(lo + 1, rows))
}

fn grid_items(rows: (usize, usize), cols: usize, count: usize) -> (usize, usize) {
    ((rows.0 * cols).min(count), (rows.1 * cols).min(count))
}

pub fn row_window(offset: f32, view: f32, count: usize, row_dp: f32) -> (usize, usize) {
    let first = (offset / row_dp).floor().max(0.0) as usize;
    let last = ((offset + view) / row_dp).ceil() as usize + 1;
    let lo = first.saturating_sub(1);
    let hi = (last + 1).min(count);
    (lo.min(count), hi)
}

fn spring_cfg(look: &Look) -> SpringConfig {
    SpringConfig {
        stiffness: look.theme.motion.focus_stiffness,
        damping: look.theme.motion.focus_damping,
    }
}

impl Ui {
    pub fn new(look: Look, scale: Scale) -> Ui {
        let reduced = look.theme.reduced_motion;
        Ui {
            look,
            scale,
            tree: Tree::new(),
            responses: Responses::default(),
            text: TextFocus::new(),
            reduced,
            safe: [0.0; 4],
            seen_bottom: 0.0,
            bare_bottom: 0.0,
            keyboard_raised: false,
            clipboard_out: None,
            want_paste: false,
            want_primary_paste: false,
            pasted_into: None,
            ops: Vec::new(),
            ops_text: String::new(),
            info: FrameInfo::default(),
            #[cfg(feature = "qr")]
            qr_memo: Vec::new(),
            input: CoreInput::new(false),
            focus: None,
            focus_row: None,
            group_memory: Vec::new(),
            hovered: Id::NONE,
            pressed: Id::NONE,
            pointer: false,
            keyed: false,
            pointer_override: None,
            anims: Vec::new(),
            cursor: 0,
            scrolls: Vec::new(),
            fades: Vec::new(),
            indicator_drag: None,
            finger: None,
            touching: false,
            touch_slider: None,
            fields: Vec::new(),
            step_widths: Vec::new(),
            frame_no: 0,
            clock: 0.0,
            modal: None,
            focus_before_modal: None,
            field_geo: Vec::new(),
            field_xs: Vec::new(),
            field_ys: Vec::new(),
            field_bounds: Vec::new(),
            row_ids: Vec::new(),
            grids: Vec::new(),
            tiles: Vec::new(),
            dialog_op: None,
            inspect: false,
            hits: Vec::new(),
            targets: Vec::new(),
            areas: Vec::new(),
            cmds: Vec::new(),
            focus_moved_by_key: false,
            cost: Cost::default(),
            probe: Node::probe(),
            tones: look.colors(),
            memo: vec![Memo::default(); MEMO_SLOTS],
            memo_used: 0,
            clip_end: Vec::new(),
            scale_end: Vec::new(),
            alpha_end: Vec::new(),
        }
    }

    pub fn clock(&self) -> f32 {
        self.clock
    }

    pub fn hovered(&self) -> Id {
        self.hovered
    }

    pub fn focus(&self) -> Option<Id> {
        self.focus
    }

    pub fn set_focus(&mut self, id: Id) {
        self.focus = Some(id);
        let node = self.find_node(id);
        self.focus_row = node.and_then(|i| self.row_of(i));
        if let Some(i) = node {
            self.remember_in_group(i);
        }
    }

    pub fn set_pointer_override(&mut self, on: Option<bool>) {
        self.pointer_override = on;
        if let Some(v) = on {
            self.pointer = v;
        }
    }

    pub fn pointer_mode(&self) -> bool {
        self.pointer
    }

    pub fn metrics(&self) -> Metrics {
        Metrics::of(&self.look.theme)
    }

    pub fn dp_size(&self) -> (f32, f32) {
        (self.scale.width_dp, self.scale.height_dp)
    }

    pub fn field_text(&self, id: Id) -> &str {
        self.fields
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.f.text())
            .unwrap_or("")
    }

    pub fn field_mut(&mut self, id: Id) -> &mut TextField {
        let pos = self.fields.iter().position(|e| e.id == id);
        let i = match pos {
            Some(i) => i,
            None => {
                self.fields.push(FieldEntry {
                    id,
                    f: TextField::new(256),
                    seen: self.frame_no,
                    state: glasswork_ui::TextInputState::new(&self.look.theme),
                });
                self.fields.len() - 1
            }
        };
        &mut self.fields[i].f
    }

    pub fn offset(&self, id: Id) -> f32 {
        self.scrolls
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.sc.offset())
            .unwrap_or(0.0)
    }

    pub fn start_scroll(&mut self, id: Id, offset: f32) {
        self.scroller_mut(id).start_at(offset);
    }

    pub fn page(&self, id: Id) -> Option<usize> {
        self.scroller(id)
            .filter(|s| !s.is_dragging())
            .and_then(|s| s.page_index())
    }

    pub fn page_by(&mut self, id: Id, pages: i32) -> bool {
        self.scroller_mut(id).page_by(pages)
    }

    pub fn set_end_anchor(&mut self, list: Id, on: bool) {
        self.scroller_mut(list);
        if let Some(e) = self.scrolls.iter_mut().find(|e| e.id == list) {
            e.end_anchor = on;
            if !on {
                e.sc.set_insets(0.0, 0.0);
            }
        }
    }

    pub fn scroller(&self, id: Id) -> Option<&Scroller> {
        self.scrolls.iter().find(|e| e.id == id).map(|e| &e.sc)
    }

    fn scroller_mut(&mut self, id: Id) -> &mut Scroller {
        let pos = self.scrolls.iter().position(|e| e.id == id);
        let i = match pos {
            Some(i) => i,
            None => {
                let cfg = ScrollConfig {
                    target: ScrollTarget::new(self.look.theme.spacing.scroll_anchor),
                    reduced: self.reduced,
                    ..ScrollConfig::default()
                };
                self.scrolls.push(ScrollEntry {
                    id,
                    sc: Scroller::new(cfg),
                    seen: self.frame_no,
                    end_anchor: false,
                });
                self.scrolls.len() - 1
            }
        };
        &mut self.scrolls[i].sc
    }

    pub fn window(&self, list: Id, count: usize, row_dp: f32) -> (usize, usize) {
        let off = self.offset(list);
        let view = self
            .scrolls
            .iter()
            .find(|e| e.id == list)
            .map(|e| e.sc.viewport())
            .filter(|v| *v > 0.0)
            .unwrap_or(self.scale.height_dp);
        let (mut lo, hi) = row_window(off, view, count, row_dp);
        if let Some((fl, fi)) = self.focus_row
            && fl == list
        {
            let fi = fi as usize;
            if fi + 2 >= lo && fi <= hi {
                lo = lo.min(fi.saturating_sub(1));
            }
        }
        (lo.min(count), hi)
    }

    pub fn grid_window(&self, grid: Id, count: usize, cols: usize, row_dp: f32) -> (usize, usize) {
        let cols = cols.max(1);
        let rows = count.div_ceil(cols);
        let (off, view, top) = match self.grids.iter().find(|g| g.id == grid) {
            Some(g) => (
                g.scroll.map_or(0.0, |s| self.shown_offset(s)),
                g.view,
                g.top,
            ),
            None => (0.0, self.scale.height_dp, 0.0),
        };
        let (lo, hi) = grid_rows(off, view, top, rows, row_dp);
        let (mut lo, hi) = (lo.saturating_sub(1), (hi + 1).min(rows));
        if let Some((fl, fi)) = self.focus_row
            && fl == grid
        {
            let row = fi as usize / cols;
            if row + 2 >= lo && row <= hi {
                lo = lo.min(row.saturating_sub(1));
            }
        }
        grid_items((lo, hi), cols, count)
    }

    fn shown_offset(&self, id: Id) -> f32 {
        Offs(&self.scrolls).offset(id)
    }

    pub fn hit_rect(&self, i: usize) -> Rect {
        let grown = self.hits.binary_search_by_key(&(i as u32), |h| h.0);
        grown.map_or(self.tree.nodes[i].rect, |k| self.hits[k].1)
    }

    fn least_hit(&self, n: &Node) -> f32 {
        if !n.focusable() {
            return 0.0;
        }
        let style = self.tree.part_of(n).and_then(|p| self.tree.parts.get(p));
        style.and_then(|s| s.hit).unwrap_or(0.0)
    }

    fn record_hits(&mut self) {
        self.hits.clear();
        if self.tree.nodes.iter().all(|n| self.least_hit(n) <= 0.0) {
            return;
        }
        let mut targets = core::mem::take(&mut self.targets);
        targets.clear();
        for (i, n) in self.tree.nodes.iter().enumerate() {
            if !n.focusable() || n.rect.w <= 0.0 {
                continue;
            }
            let mut layer = n.parent;
            while layer != NIL && !self.tree.nodes[layer as usize].modal() {
                layer = self.tree.nodes[layer as usize].parent;
            }
            targets.push(crate::hit::Target {
                rect: n.rect,
                least: self.least_hit(n),
                index: i,
                end: n.end as usize,
                layer: layer as usize,
            });
        }
        crate::hit::hit_areas(&targets, &mut self.areas);
        let grown = targets.iter().zip(&self.areas);
        self.hits.extend(
            grown
                .filter(|(t, area)| **area != t.rect)
                .map(|(t, area)| (t.index as u32, *area)),
        );
        self.targets = targets;
    }

    fn grown_at(&self, x: f32, y: f32, within: Option<u32>) -> Option<u32> {
        let (lo, hi) = self.scope();
        let inside = within.map(|v| (v + 1, self.tree.nodes[v as usize].end));
        let away = |i: u32| crate::hit::distance(self.tree.nodes[i as usize].rect, x, y);
        self.hits
            .iter()
            .filter(|(i, area)| {
                (lo..hi).contains(&(*i as usize))
                    && inside.is_none_or(|(from, to)| (from..to).contains(i))
                    && area.contains(x, y)
                    && self.reaches(*i, x, y)
            })
            .map(|h| h.0)
            .min_by(|a, b| away(*a).total_cmp(&away(*b)))
    }

    fn reaches(&self, i: u32, x: f32, y: f32) -> bool {
        let mut p = self.tree.nodes[i as usize].parent;
        while p != NIL {
            let a = &self.tree.nodes[p as usize];
            p = a.parent;
            let seen = match a.kind {
                Kind::Scroll if a.count == 1 => x >= a.rect.x && x < a.rect.right(),
                Kind::Scroll | Kind::VList => y >= a.rect.y && y < a.rect.bottom(),
                _ => true,
            };
            if !seen {
                return false;
            }
        }
        true
    }

    fn record_grids(&mut self) {
        let mut grids = core::mem::take(&mut self.grids);
        grids.clear();
        for n in &self.tree.nodes {
            if n.kind != Kind::VGrid {
                continue;
            }
            let mut p = n.parent;
            while p != NIL && self.tree.nodes[p as usize].kind != Kind::Scroll {
                p = self.tree.nodes[p as usize].parent;
            }
            let (scroll, top, view) = if p == NIL {
                (None, n.rect.y, self.scale.height_dp)
            } else {
                let s = &self.tree.nodes[p as usize];
                let off = self.shown_offset(s.id);
                (Some(s.id), n.rect.y - s.rect.y + off, s.rect.h)
            };
            grids.push(GridEntry {
                id: n.id,
                scroll,
                top,
                view,
                cols: n.aux.1 as usize,
                pitch: n.aux.0,
                count: n.value as usize,
                built: (n.count as usize, n.lo as usize),
            });
        }
        self.grids = grids;
        self.record_tiles();
    }

    fn record_tiles(&mut self) {
        for i in 0..self.tree.nodes.len() {
            let n = self.tree.nodes[i];
            let Some(b) = (n.kind == Kind::Grid && n.bx != NIL)
                .then(|| self.tree.boxes[n.bx as usize])
                .filter(|b| b.min_column.is_some() && n.aux.1 > 0.0)
            else {
                continue;
            };
            let cols = crate::boxes::auto_fill_columns(
                n.rect.w,
                b.least_column(n.rect.w).unwrap_or(1.0),
                b.gap.0,
            );
            let mut p = n.parent;
            while p != NIL && self.tree.nodes[p as usize].kind != Kind::Scroll {
                p = self.tree.nodes[p as usize].parent;
            }
            let (scroll, top, view) = if p == NIL {
                (None, n.rect.y, self.scale.height_dp)
            } else {
                let s = &self.tree.nodes[p as usize];
                (
                    Some(s.id),
                    n.rect.y - s.rect.y + self.shown_offset(s.id),
                    s.rect.h,
                )
            };
            let known = self.tiles.iter().position(|t| t.id == n.id);
            let mut t = known.map(|k| self.tiles.swap_remove(k)).unwrap_or_default();
            let count = n.hi as usize;
            if t.cols != cols || t.count != count {
                t.heights.clear();
            }
            let first = n.aux.0 as usize;
            t.heights.resize(count.div_ceil(cols), None);
            let mut row = vec![0.0f32; count.div_ceil(cols)];
            let mut c = n.first;
            let mut k = first;
            while c != NIL {
                let cn = &self.tree.nodes[c as usize];
                let r = k / cols;
                if let Some(h) = row.get_mut(r) {
                    *h = h.max(cn.rect.h);
                    t.heights[r] = Some(*h);
                }
                k += 1;
                c = cn.next;
            }
            (t.id, t.cols, t.count, t.gap) = (n.id, cols, count, b.gap.1);
            (t.top, t.view, t.scroll) = (top, view, scroll);
            t.built = (first, n.aux.1 as usize);
            self.tiles.push(t);
        }
    }

    pub fn tile_window(&self, grid: Id, count: usize) -> crate::parted::Tiles {
        if self.inspect {
            return crate::parted::Tiles {
                first: 0,
                end: count,
                before: 0.0,
                after: 0.0,
            };
        }
        let fallback = crate::parted::TileRows {
            cols: 1,
            view: self.scale.height_dp,
            ..Default::default()
        };
        let mut t = self
            .tiles
            .iter()
            .find(|t| t.id == grid)
            .cloned()
            .unwrap_or(fallback);
        if t.count != count {
            t.heights.clear();
            t.count = count;
        }
        let (first, end, before, after) = t.window(t.scroll.map_or(0.0, |s| self.shown_offset(s)));
        crate::parted::Tiles {
            first: (first * t.cols).min(count),
            end: (end * t.cols).min(count),
            before,
            after,
        }
    }

    fn tiles_behind(&self) -> bool {
        self.tiles.iter().any(|t| {
            self.tree.find(t.id).is_some() && {
                let w = self.tile_window(t.id, t.count);
                w.first < t.built.0 || w.end > t.built.1
            }
        })
    }

    fn grids_behind(&self) -> bool {
        self.grids.iter().any(|g| {
            let off = g.scroll.map_or(0.0, |s| self.shown_offset(s));
            let rows = g.count.div_ceil(g.cols);
            let need = grid_items(
                grid_rows(off, g.view, g.top, rows, g.pitch),
                g.cols,
                g.count,
            );
            need.0 < g.built.0 || need.1 > g.built.1
        })
    }

    pub fn indicator(&self, id: Id, track: f32, min_thumb: f32) -> Option<(f32, f32)> {
        self.scroller(id)?.thumb(track, min_thumb)
    }

    fn compact(&self) -> bool {
        self.scale.width_dp < COMPACT_WIDTH_DP
    }

    fn indicator_bar(&self) -> f32 {
        let t = &self.look.theme.list;
        if self.compact() {
            t.bar_touch_width
        } else {
            t.bar_width
        }
    }

    fn indicator_cross(&self) -> f32 {
        let wide = self.indicator_bar() + self.look.theme.list.bar_inset * 2.0;
        if self.compact() {
            wide.max(self.look.theme.spacing.min_target)
        } else {
            wide
        }
    }

    fn indicator_geometry(&self, i: u32) -> Option<(Rect, Rect)> {
        let n = &self.tree.nodes[i as usize];
        let sc = self.scroller(Id(n.sel))?;
        let t = &self.look.theme.list;
        let bar = self.indicator_bar();
        let r = n.rect;
        let (track, len) = if n.count == 1 {
            let w = (r.w - t.bar_inset * 2.0).max(0.0);
            (
                Rect::new(r.x + t.bar_inset, r.bottom() - t.bar_inset - bar, w, bar),
                w,
            )
        } else {
            let h = (r.h - t.bar_inset * 2.0).max(0.0);
            (
                Rect::new(r.right() - t.bar_inset - bar, r.y + t.bar_inset, bar, h),
                h,
            )
        };
        let (at, size) = sc.thumb(len, t.min_thumb)?;
        let thumb = if n.count == 1 {
            Rect::new(track.x + at, track.y, size, bar)
        } else {
            Rect::new(track.x, track.y + at, bar, size)
        };
        Some((track, thumb))
    }

    fn indicator_hit(&self, x: f32, y: f32) -> Option<u32> {
        let (lo, hi) = self.scope();
        (lo..hi).rev().map(|i| i as u32).find(|&i| {
            let n = &self.tree.nodes[i as usize];
            n.kind == Kind::ScrollIndicator
                && n.rect.contains(x, y)
                && self.indicator_geometry(i).is_some()
        })
    }

    fn indicator_press(&mut self, i: u32, at: Point) {
        let n = self.tree.nodes[i as usize];
        let Some((_, thumb)) = self.indicator_geometry(i) else {
            return;
        };
        let (pos, start, end) = if n.count == 1 {
            (at.x, thumb.x, thumb.right())
        } else {
            (at.y, thumb.y, thumb.bottom())
        };
        self.pressed = n.id;
        if let Some(r) = self.event(n.id) {
            r.pressed = true;
        }
        if pos >= start && pos <= end {
            self.indicator_drag = Some(IndicatorDrag {
                node: n.id,
                grab: pos - start,
            });
        }
    }

    fn indicator_drag_to(&mut self, d: IndicatorDrag, at: Point) {
        let Some(i) = self.find_node(d.node) else {
            return;
        };
        let n = self.tree.nodes[i as usize];
        let Some((track, thumb)) = self.indicator_geometry(i) else {
            return;
        };
        let (pos, begin, len, size) = if n.count == 1 {
            (at.x, track.x, track.w, thumb.w)
        } else {
            (at.y, track.y, track.h, thumb.h)
        };
        let room = (len - size).max(f32::EPSILON);
        let frac = ((pos - d.grab - begin) / room).clamp(0.0, 1.0);
        let target = Id(n.sel);
        let sc = self.scroller_mut(target);
        let want = frac * sc.max();
        let delta = want - sc.offset();
        sc.scroll_by(ScrollSource::Wheel, delta);
        let value = sc.offset();
        if delta != 0.0
            && let Some(r) = self.event(n.id)
        {
            r.changed = true;
            r.dragged = true;
            r.value = value;
        }
    }

    fn indicator_click(&mut self, i: u32, at: Point) {
        let n = self.tree.nodes[i as usize];
        let Some((_, thumb)) = self.indicator_geometry(i) else {
            return;
        };
        let (pos, start, end) = if n.count == 1 {
            (at.x, thumb.x, thumb.right())
        } else {
            (at.y, thumb.y, thumb.bottom())
        };
        let dir = if pos < start {
            -1
        } else if pos > end {
            1
        } else {
            0
        };
        if let Some(r) = self.event(n.id) {
            r.clicked = true;
        }
        if dir == 0 {
            return;
        }
        let sc = self.scroller_mut(Id(n.sel));
        let line = sc.viewport() * 0.1;
        sc.scroll_key(ScrollKey::Page(dir), line);
        let value = sc.target();
        if let Some(r) = self.event(n.id) {
            r.changed = true;
            r.value = value;
        }
    }

    fn fade_alpha(&self, id: Id) -> f32 {
        if self.reduced {
            return 1.0;
        }
        let t = &self.look.theme.list;
        match self.fades.iter().find(|f| f.id == id) {
            Some(f) => (1.0 - (self.clock - f.active_at - t.bar_hold) / t.bar_fade).clamp(0.0, 1.0),
            None => 1.0,
        }
    }

    fn update_fades(&mut self) {
        let frame = self.frame_no;
        let clock = self.clock;
        for i in 0..self.tree.nodes.len() {
            let n = self.tree.nodes[i];
            if n.kind != Kind::ScrollIndicator {
                continue;
            }
            let (off, moving) = self
                .scroller(Id(n.sel))
                .map(|s| (s.display_offset(), s.is_moving()))
                .unwrap_or((0.0, false));
            let held = self.hovered == n.id || self.pressed == n.id || moving;
            match self.fades.iter().position(|f| f.id == n.id) {
                Some(k) => {
                    let f = &mut self.fades[k];
                    if held || f.last != off {
                        f.active_at = clock;
                    }
                    f.last = off;
                    f.seen = frame;
                }
                None => self.fades.push(Fade {
                    id: n.id,
                    seen: frame,
                    last: off,
                    active_at: clock,
                }),
            }
        }
        self.fades.retain(|f| f.seen == frame);
    }

    pub fn focus_row(&mut self, list: Id, index: usize, row_dp: f32) {
        let id = self
            .row_ids
            .iter()
            .find(|(l, i, _)| *l == list && *i == index as u32)
            .map(|(_, _, id)| *id)
            .unwrap_or_else(|| list.index(index as u32));
        self.focus = Some(id);
        self.focus_row = Some((list, index as u32));
        let start = index as f32 * row_dp;
        let gap = self
            .find_node(list)
            .map(|i| self.tree.nodes[i as usize].step)
            .unwrap_or(0.0);
        self.scroller_mut(list)
            .focus_item(start, row_dp - gap, FocusVia::Key);
    }

    pub fn scroll_to_row(&mut self, list: Id, index: usize, row_dp: f32) {
        let start = index as f32 * row_dp;
        let gap = self
            .find_node(list)
            .map(|i| self.tree.nodes[i as usize].step)
            .unwrap_or(0.0);
        self.scroller_mut(list)
            .focus_item(start, row_dp - gap, FocusVia::Key);
    }

    pub fn frame<S: Clone>(
        &mut self,
        nav: &mut NavStack<S>,
        events: &[Event],
        dt: f32,
        meas: &mut dyn Measurer,
        build: &mut dyn FnMut(&mut Tree, &Responses, &Query),
    ) -> FrameInfo {
        self.frame_no = self.frame_no.wrapping_add(1);
        self.clock += dt;
        self.info = FrameInfo::default();
        self.pointer = self.pointer_override.unwrap_or(matches!(
            self.input.device(),
            glasswork_core::input::Device::Pointer
        ));
        for e in &mut self.scrolls {
            e.sc.set_reduced(self.reduced);
            e.sc.step(dt);
        }
        for f in self.fields.iter_mut() {
            f.state.step(dt);
        }
        self.responses.clear_events();
        if let Some(id) = self.pasted_into.take()
            && let Some(r) = self.event(id)
        {
            r.changed = true;
        }

        self.build_pass(meas, build);
        self.info.builds = 1;
        self.sync_state(true, meas);
        self.fill_responses();

        for e in events {
            match e {
                Event::Key { .. } => self.keyed = true,
                Event::PointerButton { .. } | Event::Touch { .. } => self.keyed = false,
                _ => {}
            }
        }
        let cmds = self.collect_commands(events, dt);
        for c in &cmds {
            self.route(nav, c);
        }
        if !self.touching {
            self.touch_slider = None;
            let clock = self.clock;
            for e in &mut self.scrolls {
                e.sc.drag_end(clock);
            }
        }

        if (self.responses.any_event() || self.grids_behind() || self.tiles_behind())
            && self.info.builds <= MAX_REBUILDS
        {
            self.responses.stash_events();
            self.build_pass(meas, build);
            self.info.builds += 1;
            self.sync_state(false, meas);
            self.fill_responses();
            self.responses.restore_events();
        }
        self.follow_keyboard();
        self.finish_frame(dt);
        self.info.nodes = self.tree.nodes.len();
        self.info
    }

    fn follow_keyboard(&mut self) {
        let bottom = self.safe[3];
        let moved = bottom != self.seen_bottom;
        self.seen_bottom = bottom;
        if !self.text.keyboard_visible() {
            self.bare_bottom = bottom;
            self.keyboard_raised = false;
            return;
        }
        if bottom > self.bare_bottom {
            self.keyboard_raised = true;
        } else if self.keyboard_raised {
            self.keyboard_raised = false;
            self.text.close_keyboard();
            return;
        }
        if moved
            && let Some(owner) = self.text.owner()
            && let Some(i) = self.tree.nodes.iter().position(|n| n.id.0 as u64 == owner)
        {
            self.reveal(i as u32, true);
        }
    }

    fn build_pass(
        &mut self,
        meas: &mut dyn Measurer,
        build: &mut dyn FnMut(&mut Tree, &Responses, &Query),
    ) {
        let mut tree = core::mem::take(&mut self.tree);
        let (w, h) = (self.scale.width_dp, self.scale.height_dp);
        tree.begin(w, h, self.safe);
        let sp = &self.look.theme.spacing;
        tree.value_slider_w = [sp.value_slider_w, sp.value_slider_narrow_w];
        tree.metrics = Metrics::of(&self.look.theme);
        tree.parts = self.look.theme.parts;
        tree.inspect = self.inspect;
        tree.indicator_cross = self.indicator_cross();
        {
            let q = Query { ui: self };
            build(&mut tree, &self.responses, &q);
        }
        tree.finish();
        let m = Metrics::of(&self.look.theme);
        {
            let offs = Offs(&self.scrolls);
            let mut cached = Cached {
                inner: meas,
                table: &mut self.memo,
                used: &mut self.memo_used,
                tabular: self.look.theme.type_scale.tabular,
            };
            let mut l = Layout {
                tree: &mut tree,
                m: &m,
                meas: &mut cached,
                offsets: &offs,
            };
            l.run();
        }
        self.tree = tree;
        self.record_grids();
        self.record_hits();
    }

    fn sync_state(&mut self, first: bool, meas: &mut dyn Measurer) {
        let frame = self.frame_no;
        let mut modal = None;
        self.row_ids.clear();
        for i in 0..self.tree.nodes.len() {
            let n = self.tree.nodes[i];
            match n.kind {
                Kind::VGrid => {
                    let mut c = n.first;
                    while c != NIL {
                        let cn = &self.tree.nodes[c as usize];
                        self.row_ids
                            .push((n.id, cn.sel, first_focusable_id(&self.tree, c)));
                        c = cn.next;
                    }
                }
                Kind::Scroll | Kind::VList => {
                    if n.kind == Kind::VList {
                        let mut c = n.first;
                        while c != NIL {
                            let cn = &self.tree.nodes[c as usize];
                            self.row_ids
                                .push((n.id, cn.sel, first_focusable_id(&self.tree, c)));
                            c = cn.next;
                        }
                    }
                    let (content, view) = if n.kind == Kind::Scroll {
                        (n.aux.0, n.aux.1)
                    } else {
                        (n.value * n.aux.0 + self.m_pad_y(&n) * 2.0, n.rect.h)
                    };
                    let id = n.id;
                    let row = if n.kind == Kind::VList {
                        (n.aux.0 - n.step).max(0.0)
                    } else {
                        0.0
                    };
                    let anchor = self.look.theme.spacing.scroll_anchor;
                    let boxed = self.tree.boxes.get(n.bx as usize).copied();
                    let from_end = boxed.is_some_and(|b| b.from_end);
                    let sc = self.scroller_mut(id);
                    sc.set_page(boxed.and_then(|b| b.page));
                    let pinned = from_end && at_end(sc);
                    sc.set_target(ScrollTarget::new(anchor));
                    sc.set_extent(content, view);
                    if pinned && sc.offset() < sc.max() {
                        sc.restore(glasswork_core::scroll::ScrollSnapshot { offset: sc.max() });
                    }
                    if let Some(e) = self.scrolls.iter_mut().find(|e| e.id == id) {
                        if e.end_anchor {
                            let trailing = e.sc.config().target.trailing_for(row, view);
                            e.sc.set_insets(0.0, trailing);
                        }
                        e.seen = frame;
                    }
                }
                Kind::Field => {
                    let id = n.id;
                    let hint = n.keyboard;
                    let field = self.field_mut(id);
                    if let Some(hint) = hint {
                        field.set_keyboard(hint);
                    }
                    field.set_multiline(n.count > 0);
                    if let Some(e) = self.fields.iter_mut().find(|e| e.id == id) {
                        e.seen = frame;
                    }
                }
                Kind::Dialog | Kind::Menu => modal = Some((i as u32, n.end)),
                _ => {}
            }
        }
        let had = self.modal.is_some();
        self.modal = modal;
        if modal.is_some() && !had {
            self.focus_before_modal = self.focus;
        }
        if first {
            self.repair_focus();
            if modal.is_none()
                && had
                && let Some(f) = self.focus_before_modal.take()
                && self
                    .find_node(f)
                    .is_some_and(|i| self.tree.nodes[i as usize].focusable())
            {
                self.focus = Some(f);
            }
        }
        self.update_field_geometry(meas);
        self.measure_steps(meas);
        self.measure_chart_tips(meas);
    }

    fn m_pad_y(&self, n: &Node) -> f32 {
        Metrics::of(&self.look.theme).space(n.pad_y)
    }

    fn in_scope(&self, i: u32) -> bool {
        match self.modal {
            Some((a, b)) => i >= a && i < b,
            None => true,
        }
    }

    fn find_node(&self, id: Id) -> Option<u32> {
        self.tree.find(id)
    }

    pub fn field_geometry(&self, id: Id) -> Option<FieldGeometry> {
        self.field_geo
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, g)| g.clone())
    }

    pub fn ime_caret(&self) -> Option<Rect> {
        let owner = self.text.owner().filter(|_| self.text.keyboard_visible())?;
        let (_, g) = self.field_geo.iter().find(|(i, _)| i.0 as u64 == owner)?;
        Some(g.caret)
    }

    fn measure_steps(&mut self, meas: &mut dyn Measurer) {
        self.step_widths.clear();
        let (size, weight) = Metrics::of(&self.look.theme).text(Role::Button);
        for n in &self.tree.nodes {
            if n.kind != Kind::Segmented || n.flags & crate::tree::STEPPER == 0 {
                continue;
            }
            let text = &self.tree.text[n.text.0 as usize..(n.text.0 + n.text.1) as usize];
            for (k, part) in text.split('\n').enumerate() {
                let (w, _) = meas.measure(part, size, weight, f32::INFINITY);
                self.step_widths.push((n.id, k as u32, w));
            }
        }
    }

    fn update_field_geometry(&mut self, meas: &mut dyn Measurer) {
        self.field_geo.clear();
        self.field_xs.clear();
        self.field_ys.clear();
        self.field_bounds.clear();
        let m = Metrics::of(&self.look.theme);
        let theme = self.look.theme;
        let t = &theme.text_input;
        let weight = theme.type_scale.medium;
        for i in 0..self.tree.nodes.len() {
            let n = self.tree.nodes[i];
            if n.kind != Kind::Field || self.focus != Some(n.id) {
                continue;
            }
            let Some(pos) = self.fields.iter().position(|f| f.id == n.id) else {
                continue;
            };
            let (size, line_h, side) = crate::layout::field_text(&self.tree, &m, &n);
            let lines = n.count;
            let text = if lines > 0 {
                Rect::new(
                    n.rect.x + side,
                    n.rect.y + side,
                    (n.rect.w - side * 2.0).max(1.0),
                    lines as f32 * line_h,
                )
            } else {
                Rect::new(
                    n.rect.x + side,
                    n.rect.y + (n.rect.h - line_h) * 0.5,
                    (n.rect.w - side * 2.0).max(1.0),
                    line_h,
                )
            };
            let layout = glasswork_ui::TextInputLayout {
                bounds: n.rect,
                text,
                size,
                line_h,
            };
            let display = self.fields[pos].f.display();
            let mut measure = crate::layout::FieldMeasure {
                meas: &mut *meas,
                style: crate::layout::field_style(&self.tree, &m, &n, Color::WHITE),
            };
            let mut adapter = theme.type_scale.measure(&mut measure);
            let mut state = self.fields[pos].state;
            state.set_tabular(theme.type_scale.tabular);
            if lines > 0 {
                state.fit_wrapped(&mut adapter, &layout, &display, weight);
            } else {
                state.fit(&mut adapter, t, &layout, &display, weight);
            }
            self.fields[pos].state = state;
            let geo = if lines > 0 {
                let wrap =
                    glasswork_ui::text_input_wrap(&mut adapter, &theme, &layout, &display, &state);
                let bounds = display.boundaries();
                let mut field_lines = Vec::with_capacity(wrap.lines.len());
                for (k, l) in wrap.lines.iter().enumerate() {
                    let y = wrap.top + k as f32 * layout.line_h;
                    field_lines.push(FieldLine {
                        start: l.start as u32,
                        end: l.end as u32,
                        rect: Rect::new(wrap.left, y, layout.text.w, layout.line_h),
                    });
                    for &b in &bounds {
                        if b < l.start || b > l.end {
                            continue;
                        }
                        let w = glasswork_ui::TextMeasure::width(
                            &mut adapter,
                            &display.text[l.start..b],
                            size,
                            weight,
                        );
                        self.field_bounds.push(b);
                        self.field_xs.push(wrap.left + w);
                        self.field_ys.push(y);
                    }
                }
                Some(FieldGeometry {
                    text_x: wrap.left,
                    caret: wrap.caret,
                    selection: None,
                    preedit: wrap.underline,
                    selection_lines: wrap.selection,
                    lines: field_lines,
                })
            } else {
                let g = glasswork_ui::text_input_geometry(
                    &mut adapter,
                    &theme,
                    &layout,
                    &display,
                    &state,
                );
                for b in display.boundaries() {
                    let w = glasswork_ui::TextMeasure::width(
                        &mut adapter,
                        &display.text[..b],
                        size,
                        weight,
                    );
                    self.field_bounds.push(b);
                    self.field_xs.push(g.text_x + w);
                    self.field_ys.push(g.caret.y);
                }
                Some(FieldGeometry {
                    text_x: g.text_x,
                    caret: g.caret,
                    selection: g.selection,
                    preedit: g.underline,
                    lines: Vec::new(),
                    selection_lines: Vec::new(),
                })
            };
            if let Some(geo) = geo {
                self.field_geo.push((n.id, geo));
            }
        }
    }
    fn index_in_field(&self, id: Id, x: f32, y: f32) -> Option<usize> {
        let pos = self.fields.iter().position(|f| f.id == id)?;
        let mut best = None;
        let mut best_d = (f32::MAX, f32::MAX);
        for ((b, bx), by) in self
            .field_bounds
            .iter()
            .zip(&self.field_xs)
            .zip(&self.field_ys)
        {
            let d = ((by - y).abs(), (bx - x).abs());
            if d < best_d {
                best_d = d;
                best = Some(*b);
            }
        }
        Some(self.fields[pos].f.index_from_display(best?))
    }

    fn repair_focus(&mut self) {
        let valid = |ui: &Ui, id: Id| -> bool {
            match ui.find_node(id) {
                Some(i) => ui.tree.nodes[i as usize].focusable() && ui.in_scope(i),
                None => false,
            }
        };
        if let Some(f) = self.focus {
            if valid(self, f) {
                return;
            }
            if self.find_node(f).is_none()
                && let Some((list, _)) = self.focus_row
                && self.find_node(list).is_some()
                && self.modal.is_none()
            {
                return;
            }
        }
        let mut pick = None;
        let mut first = None;
        let (lo, hi) = match self.modal {
            Some((a, b)) => (a as usize, b as usize),
            None => (0, self.tree.nodes.len()),
        };
        for n in self.tree.nodes.iter().take(hi).skip(lo) {
            if n.focusable() {
                if first.is_none() {
                    first = Some(n.id);
                }
                if n.flags & crate::tree::DEFAULT_FOCUS != 0 {
                    pick = Some(n.id);
                    break;
                }
            }
        }
        let old = self.focus;
        self.focus = pick.or(first);
        self.focus_row = None;
        if let Some(f) = self.focus
            && let Some(i) = self.find_node(f)
        {
            self.focus_row = self.row_of(i);
        }
        if old != self.focus
            && let Some(o) = old
        {
            self.text.release(o.0 as u64);
        }
    }

    fn fill_responses(&mut self) {
        self.responses.items.clear();
        for n in &self.tree.nodes {
            if n.rich.runs.1 > 0 {
                let runs = n.rich.runs.0 as usize;
                for (k, run) in self.tree.rich_runs[runs..runs + n.rich.runs.1 as usize]
                    .iter()
                    .enumerate()
                {
                    if run.id.is_none() {
                        continue;
                    }
                    let r = (n.rich.runs.0 as usize + k) as u32;
                    let segs = n.rich.segs.0 as usize;
                    let rect = self.tree.rich_segs[segs..segs + n.rich.segs.1 as usize]
                        .iter()
                        .filter(|s| s.run == r)
                        .map(|s| Rect::new(n.rect.x + s.x, n.rect.y + s.y, s.w, s.h))
                        .reduce(|a, b| {
                            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
                            let w = a.right().max(b.right()) - x;
                            Rect::new(x, y, w, a.bottom().max(b.bottom()) - y)
                        })
                        .unwrap_or(n.rect);
                    self.responses.items.push(Response {
                        id: run.id,
                        rect,
                        hovered: self.hovered == run.id,
                        pressed: self.pressed == run.id,
                        ..Response::default()
                    });
                }
            }
            if n.flags & crate::tree::KEYED == 0 {
                continue;
            }
            self.responses.items.push(Response {
                id: n.id,
                rect: n.rect,
                hovered: self.hovered == n.id,
                pressed: self.pressed == n.id,
                focused: self.focus == Some(n.id),
                value: n.value,
                index: n.sel,
                ..Response::default()
            });
        }
    }

    fn collect_commands(&mut self, events: &[Event], dt: f32) -> Vec<Command> {
        let focused_field = self
            .focus
            .and_then(|f| self.find_node(f))
            .is_some_and(|i| self.tree.nodes[i as usize].kind == Kind::Field);
        let multiline = self.text.owner().is_some_and(|o| {
            self.tree
                .nodes
                .iter()
                .any(|n| n.id.0 as u64 == o && n.kind == Kind::Field && n.count > 0)
        });
        let ctx = Context {
            text_field: focused_field || self.text.typing(),
            multiline,
        };
        self.input.set_width(self.scale.width_dp);
        self.input.set_safe_area(SafeArea::from(self.safe));
        let mut out = self.input.tick(dt);
        for e in events {
            let mut e = e.clone();
            self.to_dp(&mut e);
            if let Event::Touch { phase, at, .. } = e {
                self.touching = matches!(phase, TouchPhase::Started | TouchPhase::Moved);
                if phase == TouchPhase::Started {
                    self.touch_slider = self
                        .hit(at, true)
                        .map(|i| self.tree.nodes[i as usize])
                        .filter(|n| n.kind == Kind::Slider && !n.disabled())
                        .map(|n| n.id);
                }
            }
            match e {
                Event::Touch {
                    phase: TouchPhase::Cancelled,
                    ..
                }
                | Event::PointerMoved(_)
                | Event::PointerLeft => self.finger = None,
                Event::Touch { at, .. } => self.finger = Some(at),
                _ => {}
            }
            out.extend(self.input.handle(e, ctx));
        }
        out
    }

    fn to_dp(&self, e: &mut Event) {
        let k = self.scale.factor;
        let fix = |p: &mut Point| {
            p.x /= k;
            p.y /= k;
        };
        match e {
            Event::PointerMoved(p) => fix(p),
            Event::Touch { at, .. } => fix(at),
            _ => {}
        }
    }

    fn pt(&self, p: Point) -> (f32, f32) {
        (p.x, p.y)
    }

    fn visible_at(&self, i: u32, x: f32, y: f32) -> bool {
        let n = &self.tree.nodes[i as usize];
        n.rect.contains(x, y) && self.scroll_views(i).all(|view| view.contains(x, y))
    }

    fn scroll_views(&self, i: u32) -> impl Iterator<Item = Rect> + '_ {
        let mut p = self.tree.nodes[i as usize].parent;
        core::iter::from_fn(move || {
            while p != NIL {
                let a = &self.tree.nodes[p as usize];
                p = a.parent;
                if matches!(a.kind, Kind::Scroll | Kind::VList) {
                    return Some(a.rect);
                }
            }
            None
        })
    }

    pub(crate) fn chart_hover(&self, i: u32) -> Option<(f32, f32)> {
        if self
            .modal
            .is_some_and(|(start, end)| !(start..end).contains(&i))
        {
            return None;
        }
        let at = self
            .finger
            .or_else(|| self.input.pointer_present().then(|| self.input.pointer()))?;
        self.visible_at(i, at.x, at.y).then_some((at.x, at.y))
    }

    pub fn keyboard_raised(&self) -> bool {
        self.keyboard_raised
    }

    pub fn text_input(&self) -> Option<(KeyboardHint, TextState)> {
        let owner = self.text.owner().filter(|_| self.text.keyboard_visible())?;
        let e = self.fields.iter().find(|e| e.id.0 as u64 == owner)?;
        Some((e.f.keyboard(), e.f.state()))
    }

    pub fn clip_of(&self, id: Id) -> Rect {
        let window = Rect::new(0.0, 0.0, self.scale.width_dp, self.scale.height_dp);
        let Some(i) = self.tree.find(id) else {
            return window;
        };
        self.scroll_views(i).fold(window, |clip, view| {
            clip.intersect(&view)
                .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0))
        })
    }

    fn control_at(&self, i: u32) -> Id {
        let mut c = i;
        while c != NIL {
            let n = &self.tree.nodes[c as usize];
            if n.flags & crate::tree::FOCUSABLE != 0 || n.surface == Some(Surface::Row) {
                return n.id;
            }
            c = n.parent;
        }
        self.tree.nodes[i as usize].id
    }

    fn rich_at(&self, x: f32, y: f32) -> Option<Id> {
        let (lo, hi) = match self.modal {
            Some((a, b)) => (a as usize, b as usize),
            None => (0, self.tree.nodes.len()),
        };
        for i in (lo..hi).rev() {
            let n = &self.tree.nodes[i];
            if n.rich.segs.1 == 0 || !self.visible_at(i as u32, x, y) {
                continue;
            }
            let segs = n.rich.segs.0 as usize;
            for seg in &self.tree.rich_segs[segs..segs + n.rich.segs.1 as usize] {
                let run = self.tree.rich_runs[seg.run as usize];
                if run.id.is_none() {
                    continue;
                }
                let r = Rect::new(n.rect.x + seg.x, n.rect.y + seg.y, seg.w, seg.h);
                if r.contains(x, y) {
                    return Some(run.id);
                }
            }
        }
        None
    }

    fn hit(&self, p: Point, only_focusable: bool) -> Option<u32> {
        let (x, y) = self.pt(p);
        let (lo, hi) = match self.modal {
            Some((a, b)) => (a as usize, b as usize),
            None => (0, self.tree.nodes.len()),
        };
        let shown = (lo..hi).rev().map(|i| i as u32).find(|&i| {
            let n = &self.tree.nodes[i as usize];
            (!only_focusable || n.flags & crate::tree::FOCUSABLE != 0)
                && (n.kind != Kind::ScrollIndicator || self.indicator_geometry(i).is_some())
                && self.visible_at(i, x, y)
        });
        let control = shown.and_then(|i| {
            let mut c = i;
            while c != NIL && !self.tree.nodes[c as usize].focusable() {
                c = self.tree.nodes[c as usize].parent;
            }
            (c != NIL).then_some(c)
        });
        self.grown_at(x, y, control).or(shown)
    }

    fn event(&mut self, id: Id) -> Option<&mut Response> {
        self.responses.event_mut(id)
    }

    fn row_of(&self, i: u32) -> Option<(Id, u32)> {
        let mut c = i;
        loop {
            let p = self.tree.nodes[c as usize].parent;
            if p == NIL {
                return None;
            }
            if matches!(self.tree.nodes[p as usize].kind, Kind::VList | Kind::VGrid) {
                return Some((
                    self.tree.nodes[p as usize].id,
                    self.tree.nodes[c as usize].sel,
                ));
            }
            c = p;
        }
    }

    fn set_focus_node(&mut self, i: u32, via_key: bool) {
        let n = self.tree.nodes[i as usize];
        let old = self.focus;
        self.focus = Some(n.id);
        self.focus_row = self.row_of(i);
        self.remember_in_group(i);
        if old != self.focus
            && let Some(o) = old
        {
            self.text.release(o.0 as u64);
        }
        for r in &mut self.responses.items {
            r.focused = Some(r.id) == self.focus;
        }
        if via_key {
            self.focus_moved_by_key = true;
        }
        self.reveal(i, via_key);
    }

    fn reveal(&mut self, i: u32, key: bool) {
        let n = self.tree.nodes[i as usize];
        let mut p = n.parent;
        while p != NIL {
            let a = self.tree.nodes[p as usize];
            if matches!(a.kind, Kind::Scroll | Kind::VList) {
                let via = if key { FocusVia::Key } else { FocusVia::Tap };
                let off = self
                    .scrolls
                    .iter()
                    .find(|e| e.id == a.id)
                    .map(|e| e.sc.display_offset())
                    .unwrap_or(0.0);
                let start = n.rect.y - a.rect.y + off;
                if a.kind == Kind::Scroll && a.count == 1 {
                    let start = n.rect.x - a.rect.x + off;
                    self.scroller_mut(a.id).focus_item(start, n.rect.w, via);
                } else {
                    self.scroller_mut(a.id).focus_item(start, n.rect.h, via);
                    return;
                }
            }
            p = a.parent;
        }
    }

    fn route<S: Clone>(&mut self, nav: &mut NavStack<S>, c: &Command) {
        match c {
            Command::Hover(p) => {
                let h = self
                    .rich_at(p.x, p.y)
                    .or_else(|| self.hit(*p, false).map(|i| self.control_at(i)));
                self.hovered = h.unwrap_or(Id::NONE);
                for r in &mut self.responses.items {
                    r.hovered = r.id == self.hovered;
                }
            }
            Command::Press { at, .. } => {
                if let Some(id) = self.rich_at(at.x, at.y) {
                    self.pressed = id;
                    if let Some(r) = self.event(id) {
                        r.pressed = true;
                    }
                } else if let Some(i) = self.indicator_hit(at.x, at.y) {
                    self.indicator_press(i, *at);
                } else if let Some(i) = self.hit(*at, true) {
                    let n = self.tree.nodes[i as usize];
                    if !n.disabled() {
                        self.pressed = n.id;
                        if let Some(r) = self.event(n.id) {
                            r.pressed = true;
                        }
                        if n.kind == Kind::Slider {
                            self.slide(i, at.x);
                        }
                    }
                }
            }
            Command::Drag(p) => {
                if let Some(d) = self.indicator_drag {
                    self.indicator_drag_to(d, *p);
                } else if let Some(i) = self.find_node(self.pressed)
                    && self.tree.nodes[i as usize].kind == Kind::Slider
                {
                    self.slide(i, p.x);
                }
            }
            Command::Release { .. } => {
                self.indicator_drag = None;
                self.pressed = Id::NONE;
                for r in &mut self.responses.items {
                    r.pressed = false;
                }
            }
            Command::Click { at, clicks } => {
                self.click(*at);
                if *clicks == 2
                    && let Some(i) = self.hit(*at, true)
                {
                    let id = self.tree.nodes[i as usize].id;
                    if let Some(r) = self.event(id).filter(|r| r.clicked) {
                        r.double_clicked = true;
                    }
                }
            }
            Command::LongSelect { at } => {
                if let Some(i) = self.hit(*at, true) {
                    let id = self.tree.nodes[i as usize].id;
                    if let Some(r) = self.event(id) {
                        r.long_pressed = true;
                    }
                }
            }
            Command::Back | Command::Key(Key::Back, true) => self.back(nav),
            Command::Key(k, true) => self.key(*k),
            Command::Tab(fwd) => self.tab(*fwd),
            Command::Jump(j) => self.jump(*j),
            Command::Scroll { at, dx, dy, touch } => self.scroll(*at, *dx, *dy, *touch),
            Command::Edit(e) => self.edit(e.clone()),
            Command::Submit => self.submit(),
            Command::Copy => {
                if let Some(id) = self.text.owner() {
                    self.clipboard_out = self
                        .fields
                        .iter()
                        .find(|f| f.id.0 as u64 == id)
                        .and_then(|f| f.f.copy_text());
                }
            }
            Command::Cut => {
                if let Some(id) = self.text.owner() {
                    self.clipboard_out = self
                        .fields
                        .iter_mut()
                        .find(|f| f.id.0 as u64 == id)
                        .and_then(|f| f.f.cut_text());
                }
            }
            Command::Paste => self.want_paste = true,
            Command::PastePrimary { at } => {
                if let Some(i) = self.hit(*at, true)
                    && self.tree.nodes[i as usize].kind == Kind::Field
                    && !self.tree.nodes[i as usize].disabled()
                {
                    self.click(*at);
                    self.want_primary_paste = true;
                }
            }
            _ => {}
        }
    }

    pub fn paste(&mut self, s: &str) {
        self.want_paste = false;
        self.want_primary_paste = false;
        self.edit(Edit::Paste(s.to_string()));
        self.pasted_into = self
            .text
            .owner()
            .and_then(|o| self.fields.iter().find(|f| f.id.0 as u64 == o))
            .map(|f| f.id);
    }

    fn slide(&mut self, i: u32, x: f32) {
        let n = self.tree.nodes[i as usize];
        let inset = match self.flat_track(i) {
            Some(_) => 0.0,
            None => self.look.theme.slider.thumb_d * 0.5,
        };
        let track = (n.rect.w - inset * 2.0).max(1.0);
        let t = ((x - n.rect.x - inset) / track).clamp(0.0, 1.0);
        let v = snap(n.lo + (n.hi - n.lo) * t, n.lo, n.hi, n.step);
        self.slider_set(i, v);
    }

    fn slider_set(&mut self, i: u32, v: f32) {
        let n = self.tree.nodes[i as usize];
        if v == n.value {
            return;
        }
        self.tree.nodes[i as usize].value = v;
        if let Some(r) = self.event(n.id) {
            r.changed = true;
            r.dragged = true;
            r.value = v;
        }
    }

    fn activate(&mut self, i: u32) {
        let n = self.tree.nodes[i as usize];
        if n.disabled() {
            return;
        }
        match n.kind {
            Kind::Toggle => {
                let v = if n.value > 0.5 { 0.0 } else { 1.0 };
                if let Some(r) = self.event(n.id) {
                    r.changed = true;
                    r.value = v;
                    r.activated = true;
                }
            }
            Kind::Field => {
                let hint = self.field_mut(n.id).keyboard();
                self.text.focus(n.id.0 as u64, hint);
                if let Some(r) = self.event(n.id) {
                    r.activated = true;
                }
            }
            Kind::Slider | Kind::Segmented => {
                if let Some(r) = self.event(n.id) {
                    r.activated = true;
                }
            }
            _ => {
                if let Some(r) = self.event(n.id) {
                    r.activated = true;
                }
            }
        }
    }

    fn scrim_tap(&mut self, at: Point) {
        let Some((d, _)) = self.modal else {
            return;
        };
        let dlg = self.tree.nodes[d as usize];
        if dlg.flags & crate::tree::DISMISS == 0 {
            return;
        }
        let inside_panel = {
            let mut c = dlg.first;
            let mut hit = false;
            while c != NIL {
                let cn = &self.tree.nodes[c as usize];
                if cn.rect.contains(at.x, at.y) {
                    hit = true;
                }
                c = cn.next;
            }
            hit
        };
        if !inside_panel && let Some(r) = self.event(dlg.id) {
            r.cancelled = true;
        }
    }

    fn click(&mut self, at: Point) {
        if let Some(id) = self.rich_at(at.x, at.y) {
            if let Some(r) = self.event(id) {
                r.clicked = true;
            }
            return;
        }
        if let Some(i) = self.indicator_hit(at.x, at.y) {
            self.indicator_click(i, at);
            return;
        }
        let Some(i) = self.hit(at, true) else {
            if let Some(f) = self.text.owner() {
                self.text.release(f);
            }
            self.scrim_tap(at);
            return;
        };
        let n = self.tree.nodes[i as usize];
        if n.disabled() {
            return;
        }
        self.set_focus_node(i, false);
        if let Some(r) = self.event(n.id) {
            r.clicked = true;
        }
        match n.kind {
            Kind::Segmented => {
                let cell = self.segment_at(i, at.x);
                if cell != n.sel {
                    self.tree.nodes[i as usize].sel = cell;
                    if let Some(r) = self.event(n.id) {
                        r.changed = true;
                        r.index = cell;
                        r.value = cell as f32;
                    }
                }
            }
            Kind::Slider => self.slide(i, at.x),
            Kind::Field => {
                let hint = self.field_mut(n.id).keyboard();
                self.text.summon(n.id.0 as u64, hint);
                let id = n.id;
                self.field_mut(id);
                if self.field_geometry(id).is_some()
                    && let Some(idx) = self.index_in_field(id, at.x, at.y)
                {
                    self.field_mut(id).apply(Edit::Caret {
                        index: idx,
                        extend: false,
                    });
                }
            }
            _ => self.activate(i),
        }
    }

    fn segment_at(&self, i: u32, x: f32) -> u32 {
        let n = &self.tree.nodes[i as usize];
        let cells = n.count.max(1);
        let t = ((x - n.rect.x) / n.rect.w.max(1.0)).clamp(0.0, 0.9999);
        (t * cells as f32) as u32
    }

    fn back<S: Clone>(&mut self, nav: &mut NavStack<S>) {
        if self.text.close_keyboard() {
            self.info.back = Some(BackKind::ClosedKeyboard);
            return;
        }
        if let Some((d, _)) = self.modal {
            let id = self.tree.nodes[d as usize].id;
            if let Some(r) = self.event(id) {
                r.cancelled = true;
            }
            self.info.dialog_cancelled = true;
            self.info.back = Some(BackKind::Dialog);
            return;
        }
        self.info.back = Some(match nav.back(&mut self.text) {
            BackOutcome::Popped => BackKind::Popped,
            BackOutcome::ClosedKeyboard => BackKind::ClosedKeyboard,
            BackOutcome::Exit => BackKind::Exit,
        });
    }

    fn focused_index(&self) -> Option<u32> {
        self.focus.and_then(|f| self.find_node(f))
    }

    fn key(&mut self, k: Key) {
        if self.focus.is_none() {
            self.repair_focus();
            return;
        }
        if k == Key::Select {
            if let Some(i) = self.focused_index() {
                self.activate(i);
            }
            return;
        }
        let Some(i) = self.focused_index() else {
            self.list_step(k);
            return;
        };
        let n = self.tree.nodes[i as usize];
        if matches!(k, Key::Left | Key::Right) && !n.disabled() {
            let dir = if k == Key::Right { 1.0 } else { -1.0 };
            match n.kind {
                Kind::Slider => {
                    let span = n.hi - n.lo;
                    let step = if n.step > 0.0 { n.step } else { span / 20.0 };
                    let v = snap(n.value + dir * step, n.lo, n.hi, n.step);
                    self.slider_set(i, v);
                    return;
                }
                Kind::Segmented => {
                    let next = n.sel as i32 + dir as i32;
                    if next >= 0 && (next as u32) < n.count {
                        self.tree.nodes[i as usize].sel = next as u32;
                        if let Some(r) = self.event(n.id) {
                            r.changed = true;
                            r.index = next as u32;
                            r.value = next as f32;
                        }
                    }
                    return;
                }
                _ if n.flags & crate::tree::STEP != 0 => {
                    if let Some(r) = self.event(n.id) {
                        r.step = dir as i32;
                    }
                    return;
                }
                _ => {}
            }
        }
        if matches!(k, Key::Up | Key::Down)
            && n.kind == Kind::Field
            && n.count > 0
            && self.text.is_focused(n.id.0 as u64)
            && self.field_line_step(n.id, k)
        {
            return;
        }
        if matches!(k, Key::Up | Key::Down) && self.list_step(k) {
            return;
        }
        self.grid_move(i, k);
    }

    fn field_line_step(&mut self, id: Id, k: Key) -> bool {
        let Some(geo) = self.field_geometry(id) else {
            return false;
        };
        if geo.lines.is_empty() {
            return false;
        }
        let cy = geo.caret.y + geo.caret.h * 0.5;
        let cx = geo.caret.x;
        let mut cur = 0;
        let mut best = f32::MAX;
        for (i, l) in geo.lines.iter().enumerate() {
            let d = (l.rect.y + l.rect.h * 0.5 - cy).abs();
            if d < best {
                best = d;
                cur = i;
            }
        }
        let dir: i32 = if k == Key::Up { -1 } else { 1 };
        let target = (cur as i32 + dir).clamp(0, geo.lines.len() as i32 - 1) as usize;
        if target == cur {
            return true;
        }
        let y = geo.lines[target].rect.y;
        let mut bound = None;
        let mut best_x = f32::MAX;
        for ((b, bx), by) in self
            .field_bounds
            .iter()
            .zip(&self.field_xs)
            .zip(&self.field_ys)
        {
            if (*by - y).abs() > 0.5 {
                continue;
            }
            let dx = (*bx - cx).abs();
            if dx < best_x {
                best_x = dx;
                bound = Some(*b);
            }
        }
        let Some(b) = bound else {
            return true;
        };
        let idx = self.field_mut(id).index_from_display(b);
        self.field_mut(id).apply(Edit::Caret {
            index: idx,
            extend: false,
        });
        true
    }

    fn list_step(&mut self, k: Key) -> bool {
        let Some((list, idx)) = self.focus_row else {
            return false;
        };
        let Some(li) = self.find_node(list) else {
            return false;
        };
        let ln = self.tree.nodes[li as usize];
        let count = ln.value as u32;
        if ln.kind == Kind::VGrid {
            return self.cell_step(li, idx, k);
        }
        let step: i32 = match k {
            Key::Down => 1,
            Key::Up => -1,
            _ => return true,
        };
        let mut cand = idx as i32 + step;
        let next = loop {
            if cand < 0 || cand >= count as i32 {
                return true;
            }
            if self.row_takes_focus(li, cand as u32) {
                break cand as u32;
            }
            cand += step;
        };
        let row = ln.aux.0;
        self.focus_row(list, next as usize, row);
        self.focus_moved_by_key = true;
        true
    }

    fn cell_step(&mut self, grid: u32, idx: u32, k: Key) -> bool {
        let n = self.tree.nodes[grid as usize];
        let (count, cols) = (n.value as u32, n.aux.1 as u32);
        let next = match k {
            Key::Up => idx.checked_sub(cols),
            Key::Down if idx / cols + 1 < count.div_ceil(cols) => Some((idx + cols).min(count - 1)),
            _ => None,
        };
        let Some(next) = next else {
            return false;
        };
        let mut c = n.first;
        while c != NIL {
            let cn = self.tree.nodes[c as usize];
            if cn.sel == next {
                let end = cn.end.max(c + 1);
                return match (c..end).find(|i| self.tree.nodes[*i as usize].focusable()) {
                    Some(i) => {
                        self.set_focus_node(i, true);
                        true
                    }
                    None => false,
                };
            }
            c = cn.next;
        }
        false
    }

    fn row_takes_focus(&self, list: u32, index: u32) -> bool {
        let mut c = self.tree.nodes[list as usize].first;
        while c != NIL {
            let cn = &self.tree.nodes[c as usize];
            if cn.sel == index {
                let end = cn.end.max(c + 1);
                return (c..end).any(|i| self.tree.nodes[i as usize].focusable());
            }
            c = cn.next;
        }
        true
    }

    fn scope(&self) -> (usize, usize) {
        match self.modal {
            Some((a, b)) => (a as usize, b as usize),
            None => (0, self.tree.nodes.len()),
        }
    }

    fn focusables(&self) -> Vec<u32> {
        let (lo, hi) = self.scope();
        (lo..hi)
            .filter(|&i| self.tree.nodes[i].focusable())
            .map(|i| i as u32)
            .collect()
    }

    fn cy(&self, i: u32) -> f32 {
        let r = self.tree.nodes[i as usize].rect;
        r.y + r.h * 0.5
    }

    fn group_of(&self, i: u32) -> Option<u32> {
        let mut c = self.tree.nodes[i as usize].parent;
        while c != NIL {
            if self.tree.nodes[c as usize].flags & crate::tree::GROUP != 0 {
                return Some(c);
            }
            c = self.tree.nodes[c as usize].parent;
        }
        None
    }

    fn groups(&self) -> Vec<u32> {
        let (lo, hi) = self.scope();
        (lo..hi)
            .filter(|&i| self.tree.nodes[i].flags & crate::tree::GROUP != 0)
            .map(|i| i as u32)
            .collect()
    }

    fn group_cells(&self, group: Option<u32>) -> Vec<u32> {
        self.focusables()
            .into_iter()
            .filter(|&c| self.group_of(c) == group)
            .collect()
    }

    fn hop_group(&mut self, from: u32, k: Key) -> bool {
        let Some(g) = self.group_of(from) else {
            return false;
        };
        let at = self.tree.nodes[g as usize].rect;
        let here = self.tree.nodes[from as usize].rect;
        let mid_y = here.y + here.h * 0.5;
        let mut best: Option<(u32, f32)> = None;
        for other in self.groups() {
            if other == g || self.group_cells(Some(other)).is_empty() {
                continue;
            }
            let r = self.tree.nodes[other as usize].rect;
            let beyond = match k {
                Key::Right => r.x >= at.right() - 0.5,
                Key::Left => r.right() <= at.x + 0.5,
                _ => false,
            };
            if !beyond {
                continue;
            }
            let gap = match k {
                Key::Right => r.x - at.right(),
                _ => at.x - r.right(),
            };
            if best.is_none_or(|(_, b)| gap < b) {
                best = Some((other, gap));
            }
        }
        let Some((target, _)) = best else {
            return false;
        };
        let cells = self.group_cells(Some(target));
        let pick = self.remembered_in(target, &cells).unwrap_or_else(|| {
            cells
                .iter()
                .copied()
                .min_by(|&a, &b| {
                    (self.cy(a) - mid_y)
                        .abs()
                        .total_cmp(&(self.cy(b) - mid_y).abs())
                })
                .unwrap_or(cells[0])
        });
        self.set_focus_node(pick, true);
        true
    }

    fn remembered_in(&self, group: u32, cells: &[u32]) -> Option<u32> {
        let id = self
            .group_memory
            .iter()
            .find(|(g, _)| *g == self.tree.nodes[group as usize].id)?
            .1;
        cells
            .iter()
            .copied()
            .find(|&c| self.tree.nodes[c as usize].id == id)
    }

    fn remember_in_group(&mut self, cell: u32) {
        let Some(g) = self.group_of(cell) else {
            return;
        };
        let gid = self.tree.nodes[g as usize].id;
        let cid = self.tree.nodes[cell as usize].id;
        match self.group_memory.iter_mut().find(|(i, _)| *i == gid) {
            Some(m) => m.1 = cid,
            None => self.group_memory.push((gid, cid)),
        }
    }

    fn grid_move(&mut self, from: u32, k: Key) {
        let group = self.group_of(from);
        let mut cells = match group {
            Some(_) => self.group_cells(group),
            None => self.focusables(),
        };
        cells.sort_by(|&a, &b| {
            let (ra, rb) = (
                self.tree.nodes[a as usize].rect,
                self.tree.nodes[b as usize].rect,
            );
            self.cy(a)
                .total_cmp(&self.cy(b))
                .then(ra.x.total_cmp(&rb.x))
        });
        let mut rows: Vec<Vec<u32>> = Vec::new();
        let mut row_cy = f32::NAN;
        let mut row_h = 0.0;
        for &c in &cells {
            let cy = self.cy(c);
            if rows.is_empty() || cy - row_cy > row_h * 0.5 {
                rows.push(Vec::new());
                row_cy = cy;
                row_h = self.tree.nodes[c as usize].rect.h;
            }
            if let Some(r) = rows.last_mut() {
                r.push(c);
            }
        }
        let (mut minx, mut maxx) = (f32::MAX, f32::MIN);
        for &c in &cells {
            let r = self.tree.nodes[c as usize].rect;
            minx = minx.min(r.x);
            maxx = maxx.max(r.right());
        }
        let range = (maxx - minx).max(1.0);
        let specs: Vec<RowSpec> = rows
            .iter()
            .map(|r| {
                let spans = r
                    .iter()
                    .map(|&c| {
                        let rect = self.tree.nodes[c as usize].rect;
                        ((rect.x - minx) / range, (rect.right() - minx) / range)
                    })
                    .collect();
                RowSpec::strip(r.len()).with_spans(spans)
            })
            .collect();
        let mut grid = FocusGrid::new(specs).aligned(FocusAlign::Column);
        let mut at = None;
        for (ri, r) in rows.iter().enumerate() {
            if let Some(ci) = r.iter().position(|&c| c == from) {
                at = Some((ri, ci));
            }
        }
        let Some((ri, ci)) = at else {
            return;
        };
        grid.set_focus(ri, ci);
        let action = grid.press(k);
        if matches!(k, Key::Left | Key::Right)
            && matches!(action, glasswork_core::focus::Action::Blocked(_))
            && self.hop_group(from, k)
        {
            return;
        }
        let f = grid.focus();
        let to = rows[f.row][f.col];
        if to != from {
            self.set_focus_node(to, true);
        }
    }

    fn tab(&mut self, fwd: bool) {
        let mut cells = self.focusables();
        let group_pos = |s: &Self, c: u32| -> (usize, f32) {
            match s.group_of(c) {
                Some(g) => {
                    let r = s.tree.nodes[g as usize].rect;
                    (g as usize + 1, r.y)
                }
                None => (0, 0.0),
            }
        };
        cells.sort_by(|&a, &b| {
            let (na, nb) = (&self.tree.nodes[a as usize], &self.tree.nodes[b as usize]);
            let ord = (na.order == 0).cmp(&(nb.order == 0));
            let (ga, gb) = (group_pos(self, a), group_pos(self, b));
            ord.then(na.order.cmp(&nb.order))
                .then(ga.0.cmp(&gb.0))
                .then(self.cy(a).total_cmp(&self.cy(b)))
                .then(na.rect.x.total_cmp(&nb.rect.x))
        });
        let Some(i) = self.focused_index() else {
            self.repair_focus();
            return;
        };
        let Some(p) = cells.iter().position(|&c| c == i) else {
            return;
        };
        let to = if fwd {
            cells.get(p + 1)
        } else {
            p.checked_sub(1).and_then(|q| cells.get(q))
        };
        if let Some(&t) = to {
            self.set_focus_node(t, true);
        }
    }

    fn jump(&mut self, j: Jump) {
        let mut cells = self.focusables();
        cells.sort_by(|&a, &b| {
            self.cy(a).total_cmp(&self.cy(b)).then(
                self.tree.nodes[a as usize]
                    .rect
                    .x
                    .total_cmp(&self.tree.nodes[b as usize].rect.x),
            )
        });
        let to = match j {
            Jump::First => cells.first().copied(),
            Jump::Last => cells.last().copied(),
            _ => None,
        };
        if let Some(t) = to {
            self.set_focus_node(t, true);
        }
    }

    fn scroll(&mut self, at: Point, dx: f32, dy: f32, touch: bool) {
        let (x, y) = self.pt(at);
        let (lo, hi) = self.scope();
        let across = dx.abs() > dy.abs();
        if touch
            && across
            && self.touching
            && let Some(i) = self.touch_slider.and_then(|id| self.find_node(id))
        {
            self.slide(i, x);
            return;
        }
        let found = (lo..hi).rev().find(|&i| {
            let n = &self.tree.nodes[i];
            matches!(n.kind, Kind::Scroll | Kind::VList)
                && n.rect.contains(x, y)
                && (n.kind == Kind::Scroll && n.count == 1) == across
        });
        if let Some(i) = found {
            let id = self.tree.nodes[i].id;
            let src = if touch {
                ScrollSource::TouchDrag
            } else {
                ScrollSource::Wheel
            };
            let delta = if across { dx } else { dy };
            let (held, clock) = (self.touching, self.clock);
            let sc = self.scroller_mut(id);
            match (touch && sc.page_index().is_some(), held) {
                (true, true) => sc.drag_move(delta, clock),
                (true, false) => {}
                (false, _) => {
                    sc.scroll_by(src, delta);
                }
            }
        }
    }

    fn edit(&mut self, e: Edit) {
        let owner = match self.text.owner() {
            Some(o) => Some(o),
            None => {
                let f = self.focused_index();
                match f {
                    Some(i) if self.tree.nodes[i as usize].kind == Kind::Field => {
                        let id = self.tree.nodes[i as usize].id;
                        let hint = self.field_mut(id).keyboard();
                        self.text.focus(id.0 as u64, hint);
                        Some(id.0 as u64)
                    }
                    _ => None,
                }
            }
        };
        let Some(o) = owner else {
            return;
        };
        let Some(pos) = self.fields.iter().position(|f| f.id.0 as u64 == o) else {
            return;
        };
        self.fields[pos].f.apply(e);
        let id = self.fields[pos].id;
        if let Some(r) = self.event(id) {
            r.changed = true;
        }
    }

    fn submit(&mut self) {
        if let Some(o) = self.text.owner()
            && let Some(f) = self.fields.iter().find(|f| f.id.0 as u64 == o)
        {
            let id = f.id;
            if let Some(r) = self.event(id) {
                r.activated = true;
            }
            self.text.release(o);
        }
    }

    fn finish_frame(&mut self, dt: f32) {
        let frame = self.frame_no;
        if self.focus_moved_by_key {
            self.focus_moved_by_key = false;
        }
        let cfg = spring_cfg(&self.look);
        let reduced = self.reduced;
        let nodes = &self.tree.nodes;
        let focus = self.focus;
        let (hovered, pressed) = (self.hovered, self.pressed);
        let anims = &mut self.anims;
        let cursor = &mut self.cursor;
        for n in nodes.iter() {
            if n.surface.is_none() && n.flags & crate::tree::FOCUSABLE == 0 {
                continue;
            }
            let a = find_anim(anims, cursor, n.id, frame, cfg, n, focus == Some(n.id));
            let t = |on: bool| if on { 1.0 } else { 0.0 };
            a.hover.set_target(t(hovered == n.id));
            a.focus.set_target(t(focus == Some(n.id)));
            a.press.set_target(t(pressed == n.id));
            let v = match n.kind {
                Kind::Slider => (n.value - n.lo) / (n.hi - n.lo).max(f32::EPSILON),
                Kind::Segmented => n.sel as f32,
                Kind::Progress => n.value,
                _ => n.value,
            };
            a.val.set_target(v);
            for s in [&mut a.hover, &mut a.focus, &mut a.press, &mut a.val] {
                if reduced {
                    let tg = s.target;
                    s.snap(tg);
                } else {
                    s.step(dt);
                }
            }
        }
        self.anims.retain(|a| a.seen == frame);
        self.update_fades();
        self.scrolls.retain(|e| e.seen == frame || e.seen == 0);
        let keep_fields = self.text.owner();
        self.fields
            .retain(|f| f.seen == frame || Some(f.id.0 as u64) == keep_fields);
    }

    pub fn is_animating(&self) -> bool {
        self.anims.iter().any(|a| {
            !(a.hover.is_settled()
                && a.focus.is_settled()
                && a.press.is_settled()
                && a.val.is_settled())
        }) || self.scrolls.iter().any(|e| e.sc.is_moving())
            || self.fading()
    }

    pub fn needs_redraw(&self) -> bool {
        if self.is_animating() || self.caret_blinking() {
            return true;
        }
        !self.reduced
            && self.tree.nodes.iter().any(|n| {
                (n.kind == Kind::Progress && n.value == crate::tree::BUSY)
                    || (n.kind == Kind::Glyph && n.sel == crate::tree::GLYPH_BUSY)
            })
    }

    fn caret_blinking(&self) -> bool {
        !self.reduced
            && self.text.caret_blink()
            && self
                .fields
                .iter()
                .any(|f| self.text.is_focused(f.id.0 as u64) && f.state.is_animating())
    }

    fn fading(&self) -> bool {
        let t = &self.look.theme.list;
        !self.reduced
            && self
                .fades
                .iter()
                .any(|f| self.clock - f.active_at < t.bar_hold + t.bar_fade)
    }

    pub fn weights(&self, n: &Node) -> Weights {
        let a = self.anims.iter().find(|a| a.id == n.id);
        let (h, f, p) = match a {
            Some(a) => (a.hover.value, a.focus.value, a.press.value),
            None => (0.0, 0.0, 0.0),
        };
        Weights {
            hover: if self.pointer { h } else { 0.0 },
            focus: f,
            pressed: p,
            active: match n.kind {
                Kind::Toggle => n.value,
                Kind::Row if n.surface == Some(Surface::Row) => n.value,
                Kind::Button if n.surface == Some(Surface::Pill) => n.value.clamp(0.0, 1.0),
                _ => 0.0,
            },
            disabled: if n.disabled() { 1.0 } else { 0.0 },
            pointer: self.pointer,
        }
    }

    fn anim_val(&self, id: Id, fallback: f32) -> f32 {
        self.anims
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.val.value)
            .unwrap_or(fallback)
    }

    fn radius_for(&self, s: Surface, r: Rect) -> f32 {
        let t = &self.look.theme;
        let half = r.h.min(r.w) * 0.5;
        match s {
            Surface::Panel => t.radii.panel.min(half),
            Surface::Overlay => half.min(t.radii.panel),
            Surface::Raised => t.radii.card.min(half),
            Surface::Field => t.text_input.radius.min(half),
            Surface::Row => t.list.row_radius.min(half),
            Surface::Pill => t.radii.pill.min(half),
            Surface::Track => t.radii.track.min(half),
            Surface::Thumb => t.radii.thumb.min(half),
        }
    }

    fn style_of(&self, ov: u32, s: Surface) -> &SurfaceStyle {
        self.tree.resolve_style(ov, s).unwrap_or(self.look.style(s))
    }

    fn solidity(&self, ov: u32, s: Surface, w: &Weights) -> f32 {
        self.style_of(ov, s).solidity(w) * self.look.theme.focus.text_flip
    }

    fn toggle_thumb(&self, r: Rect, v: f32) -> Rect {
        let inset = Metrics::of(&self.look.theme).inset;
        let d = r.h - inset * 2.0;
        let x = r.x + inset + (r.w - d - inset * 2.0) * v;
        Rect::new(x, r.y + inset, d, d)
    }

    fn slider_track(&self, r: Rect) -> Rect {
        let m = Metrics::of(&self.look.theme);
        Rect::new(
            r.x + m.thumb * 0.5,
            r.y + (r.h - m.track) * 0.5,
            (r.w - m.thumb).max(1.0),
            m.track,
        )
    }

    fn slider_thumb(&self, r: Rect, v: f32) -> Rect {
        let d = Metrics::of(&self.look.theme).thumb;
        let tr = self.slider_track(r);
        Rect::new(tr.x + tr.w * v - d * 0.5, r.y + (r.h - d) * 0.5, d, d)
    }

    fn segment_cell(&self, r: Rect, count: u32, at: f32) -> Rect {
        let inset = Metrics::of(&self.look.theme).inset;
        let cw = r.w / count.max(1) as f32;
        Rect::new(
            r.x + cw * at + inset * 0.5,
            r.y + inset * 0.5,
            cw - inset,
            r.h - inset,
        )
    }

    fn card_growth(&self, n: &Node, w: &Weights) -> f32 {
        if n.surface != Some(Surface::Raised) || w.focus <= 0.001 {
            return 1.0;
        }
        let wanted = 1.0 + self.look.theme.card.focus_scale_gain * w.focus;
        self.growth_within_clip(n.parent, n.rect, wanted)
    }

    fn growth_within_clip(&self, parent: u32, r: Rect, wanted: f32) -> f32 {
        let mut room = Rect::new(0.0, 0.0, self.scale.width_dp, self.scale.height_dp);
        let mut at = parent;
        while at != NIL {
            let n = &self.tree.nodes[at as usize];
            if matches!(n.kind, Kind::Scroll | Kind::VList) {
                room = room
                    .intersect(&self.look.theme.ring_room(n.rect))
                    .unwrap_or(room);
            }
            at = n.parent;
        }
        let ringed = self.look.theme.ring_room(r);
        let (cx, cy) = r.center();
        let most_x = (cx - room.x).min(room.right() - cx) / (ringed.w * 0.5);
        let most_y = (cy - room.y).min(room.bottom() - cy) / (ringed.h * 0.5);
        wanted.min(most_x).min(most_y).max(1.0)
    }

    fn focus_ring(&mut self, rect: Rect, w: &Weights) {
        let t = &self.look.theme.focus;
        let lit = t.pointer_ring_alpha * w.focus.clamp(0.0, 1.0);
        let alpha = lit.max(t.hover_ring_alpha * w.hover.clamp(0.0, 1.0));
        if alpha <= 0.0 {
            return;
        }
        let ring = self.look.theme.pointer_ring();
        let radius = self.radius_for(Surface::Track, rect) + ring.grow;
        let grown = rect.inflate(ring.grow);
        self.ops.push(DrawOp::Fx(Cmd::Ring {
            rect: grown,
            radius,
            width: ring.width,
            color: self.tones.paper.alpha(alpha),
        }));
    }

    fn surface(&mut self, n: &Node, rect: Rect, w: &Weights) {
        let Some(s) = n.surface else {
            return;
        };
        let stack = self.style_of(n.ov, s).resolve(w);
        self.cmds.clear();
        let radius = self.radius_for(s, rect);
        let mut face = rect;
        if n.square_top {
            let out = stack.outsets(1.0);
            self.ops.push(DrawOp::PushClip(Rect::new(
                rect.x - out.left,
                rect.y,
                rect.w + out.left + out.right,
                rect.h + out.bottom,
            )));
            face.y -= radius;
            face.h += radius;
        }
        expand_stack(
            &stack,
            face,
            radius,
            1.0,
            &self.tones,
            self.look.quality,
            &mut self.cmds,
        );
        for c in &self.cmds {
            self.ops.push(DrawOp::Fx(*c));
        }
        if n.square_top {
            self.ops.push(DrawOp::PopClip);
        }
        let c = Cost::of(&self.cmds);
        self.cost.blur += c.blur;
        self.cost.shadow += c.shadow;
        self.cost.glow += c.glow;
        self.cost.fill += c.fill;
    }

    fn surface_at(&mut self, s: Surface, ov: u32, rect: Rect, w: &Weights) {
        let mut n = self.probe;
        n.surface = Some(s);
        n.ov = ov;
        self.surface(&n, rect, w);
    }

    pub(crate) fn tree_text_op(
        &mut self,
        x: f32,
        y: f32,
        range: (u32, u32),
        part: Option<(u32, u32)>,
        style: TextStyle,
    ) {
        let (a, b) = match part {
            Some((o, l)) => (range.0 + o, l),
            None => range,
        };
        let mut style = style;
        style.tabular |= self.look.theme.type_scale.tabular;
        let start = self.ops_text.len() as u32;
        self.ops_text
            .push_str(&self.tree.text[a as usize..(a + b) as usize]);
        self.ops.push(DrawOp::Text {
            x,
            y,
            style,
            s: (start, b),
        });
    }

    pub(crate) fn text_op(&mut self, x: f32, y: f32, s: &str, style: TextStyle) {
        let mut style = style;
        style.tabular |= self.look.theme.type_scale.tabular;
        let start = self.ops_text.len() as u32;
        self.ops_text.push_str(s);
        self.ops.push(DrawOp::Text {
            x,
            y,
            style,
            s: (start, s.len() as u32),
        });
    }

    fn painted_surface(&self, n: &Node) -> Option<Surface> {
        let dressed = n.kind == Kind::Field
            && self
                .tree
                .part_text(n, glasswork_core::Color::WHITE)
                .is_some();
        n.surface.filter(|_| !dressed)
    }

    fn flip_at(&self, from: u32) -> f32 {
        let mut flip = 0.0;
        let mut c = from;
        while c != NIL {
            let n = &self.tree.nodes[c as usize];
            if let (Kind::Row | Kind::Button | Kind::Field, Some(s)) =
                (n.kind, self.painted_surface(n))
            {
                let k = self.solidity(n.ov, s, &self.weights(n));
                flip = flip * (1.0 - k) + (1.0 - flip) * k;
            }
            c = n.parent;
        }
        flip
    }

    pub fn paint_ops(&mut self) {
        self.dialog_op = None;
        self.ops.clear();
        self.ops_text.clear();
        #[cfg(feature = "qr")]
        for m in &mut self.qr_memo {
            m.used = false;
        }
        self.cost = Cost::default();
        let m = Metrics::of(&self.look.theme);
        let n_nodes = self.tree.nodes.len();
        let mut clip_end = core::mem::take(&mut self.clip_end);
        let mut scale_end = core::mem::take(&mut self.scale_end);
        let mut alpha_end = core::mem::take(&mut self.alpha_end);
        clip_end.clear();
        scale_end.clear();
        alpha_end.clear();
        for i in 0..n_nodes {
            while let Some(&e) = alpha_end.last() {
                if (i as u32) >= e {
                    self.ops.push(DrawOp::PopAlpha);
                    alpha_end.pop();
                } else {
                    break;
                }
            }
            while let Some(&e) = clip_end.last() {
                if (i as u32) >= e {
                    self.ops.push(DrawOp::PopClip);
                    clip_end.pop();
                } else {
                    break;
                }
            }
            while let Some(&e) = scale_end.last() {
                if (i as u32) >= e {
                    self.ops.push(DrawOp::PopScale);
                    scale_end.pop();
                } else {
                    break;
                }
            }
            let n = self.tree.nodes[i];
            let r = n.rect;
            if n.alpha < 1.0 && n.container() {
                self.ops.push(DrawOp::PushAlpha(n.alpha));
                alpha_end.push(n.end);
            }
            let w = self.weights(&n);
            let base = self.look.colors();
            self.tones = base.flipped(self.flip_at(n.parent));
            let flip = self.flip_at(i as u32);
            let paper = base.flipped(flip).paper;
            match n.kind {
                Kind::Dialog => {
                    self.dialog_op = Some(self.ops.len());
                    if n.value > 0.0 {
                        let rect = Rect::new(0.0, 0.0, self.scale.width_dp, self.scale.height_dp);
                        let amount = self.look.theme.panel.scrim_blur * n.value;
                        let blur = amount > 0.0 && self.look.quality.profile().blur;
                        if blur {
                            self.ops.push(DrawOp::Snapshot);
                            self.ops.push(DrawOp::Fx(Cmd::Blur {
                                rect,
                                radius: 0.0,
                                amount,
                            }));
                        }
                        self.ops.push(DrawOp::Rect {
                            rect,
                            radius: 0.0,
                            color: glasswork_ui::dialog::scrim_colour(&self.look.theme, n.value),
                        });
                        if blur {
                            self.ops.push(DrawOp::Snapshot);
                        }
                    }
                }
                Kind::Scroll | Kind::VList => {
                    let exact = self
                        .part_style(i as u32)
                        .is_some_and(|s| s.clip == Some(true));
                    let room = if exact {
                        r
                    } else {
                        self.look.theme.ring_room(r)
                    };
                    self.ops.push(DrawOp::PushClip(room));
                    clip_end.push(n.end);
                }
                Kind::Picture | Kind::Svg => self.part_media(i as u32),
                Kind::Label if self.part_label(i as u32) => {}
                Kind::Col | Kind::Row | Kind::Stack | Kind::Grid | Kind::Wrap | Kind::VGrid => {
                    self.part_box(i as u32);
                    if n.part != NIL
                        && self
                            .part_style(i as u32)
                            .is_some_and(|s| s.clip == Some(true))
                    {
                        self.ops.push(DrawOp::PushClip(r));
                        clip_end.push(n.end);
                    }
                    if n.surface.is_some() {
                        if n.surface == Some(Surface::Raised) && w.focus > 0.001 {
                            let (cx, cy) = r.center();
                            self.ops.push(DrawOp::PushScale {
                                cx,
                                cy,
                                s: self.card_growth(&n, &w),
                            });
                            scale_end.push(n.end);
                        }
                        self.surface(&n, r, &w);
                    }
                    if n.flags & crate::tree::HEADER != 0 {
                        let skin = Skin::new(self.look.theme);
                        for (rect, color) in
                            header_bar_fills(&m.header, &skin, r).into_iter().flatten()
                        {
                            self.ops.push(DrawOp::Rect {
                                rect,
                                radius: 0.0,
                                color,
                            });
                        }
                    }
                }
                Kind::Label => {
                    let (role_size, weight) = m.text(n.role);
                    let size = if n.lo > 0.0 { n.lo } else { role_size };
                    if n.flags & crate::tree::BADGE != 0 {
                        let fill = if n.value >= 1.0 {
                            Color::hex(n.value as u32)
                        } else {
                            self.look.theme.accent
                        };
                        self.ops.push(DrawOp::Rect {
                            rect: r,
                            radius: self.look.theme.radii.pill.min(r.h * 0.5),
                            color: fill.alpha(n.alpha),
                        });
                        let st = TextStyle::new(size, weight, self.look.theme.ink.alpha(n.alpha))
                            .width(r.w)
                            .lines(1)
                            .align(TextAlign::Center);
                        let y = r.y + (r.h - size * m.line) * 0.5;
                        self.tree_text_op(r.x, y, n.text, None, st);
                    } else {
                        let pad = Metrics::of(&self.look.theme);
                        let (px, py) = (pad.space(n.pad_x), pad.space(n.pad_y));
                        let a = if n.flags & crate::tree::DIM != 0 {
                            let t = &self.look.theme;
                            t.text_alpha(t.text.dim)
                        } else {
                            0.92
                        };
                        let ink = if n.value >= 1.0 {
                            Color::hex(n.value as u32)
                        } else {
                            paper
                        };
                        let mut st = TextStyle::new(size, weight, ink.alpha(a * n.alpha))
                            .width((r.w - px * 2.0).max(0.0));
                        if n.flags & crate::tree::WRAP != 0 {
                            st = st.lines(n.count.max(1) as usize);
                        }
                        self.tree_text_op(r.x + px, r.y + py, n.text, None, st);
                    }
                }
                Kind::Button => {
                    self.surface(&n, r, &w);
                    let (size, weight) = m.text(n.role);
                    let st = TextStyle::new(size, weight, paper.alpha(0.95))
                        .width(r.w)
                        .lines(1)
                        .align(TextAlign::Center);
                    let y = r.y + (r.h - size * m.line) * 0.5;
                    self.tree_text_op(r.x, y, n.text, None, st);
                }
                Kind::Toggle => {
                    let v = self.anim_val(n.id, n.value);
                    let mut tw = w;
                    tw.active = v;
                    let mut track = n;
                    track.surface = Some(Surface::Track);
                    self.surface(&track, r, &tw);
                    self.focus_ring(r, &w);
                    self.tones = self.tones.flipped(self.solidity(n.ov, Surface::Track, &tw));
                    let thumb = self.toggle_thumb(r, v);
                    let mut th = n;
                    th.surface = Some(Surface::Thumb);
                    let mut tw2 = w;
                    tw2.active = 0.0;
                    self.surface(&th, thumb, &tw2);
                }
                Kind::Slider if self.flat_track(i as u32).is_some() => {
                    self.paint_flat_track(i as u32)
                }
                Kind::Slider => {
                    let v = self.anim_val(n.id, 0.0).clamp(0.0, 1.0);
                    let mut fw = w;
                    fw.active = 0.0;
                    self.surface_at(Surface::Pill, n.ov, r, &fw);
                    self.tones = self.tones.flipped(self.solidity(n.ov, Surface::Pill, &fw));
                    let tr = self.slider_track(r);
                    let rest = Weights::rest();
                    self.surface_at(Surface::Track, n.ov, tr, &rest);
                    let fill = Rect::new(tr.x, tr.y, tr.w * v, tr.h);
                    let mut aw = rest;
                    aw.active = 1.0;
                    self.surface_at(Surface::Track, n.ov, fill, &aw);
                    let thumb = self.slider_thumb(r, v);
                    let tw = Weights {
                        focus: w.focus,
                        pressed: w.pressed,
                        pointer: w.pointer,
                        ..Weights::default()
                    };
                    self.surface_at(Surface::Thumb, n.ov, thumb, &tw);
                }
                Kind::Segmented => {
                    let stepper = n.flags & crate::tree::STEPPER != 0;
                    let cells = n.count.max(1) as f32;
                    let rest = Weights::rest();
                    self.surface(&n, r, &rest);
                    self.focus_ring(r, &w);
                    let cw = r.w / cells;
                    let has_current = !stepper || n.aux.1 > 0.0;
                    let sel = self.anim_val(n.id, n.sel as f32);
                    let cell = self.segment_cell(r, n.count, sel);
                    let sw = Weights {
                        active: 1.0,
                        ..Weights::default()
                    };
                    if has_current {
                        self.surface_at(Surface::Track, n.ov, cell, &sw);
                    }
                    let lit = self
                        .tones
                        .flipped(self.solidity(n.ov, Surface::Track, &sw))
                        .paper;
                    let (size, weight) = m.text(Role::Button);
                    let mut off = 0u32;
                    for k in 0..n.count {
                        let tail = &self.tree.text
                            [(n.text.0 + off) as usize..(n.text.0 + n.text.1) as usize];
                        let len = tail.find('\n').unwrap_or(tail.len()) as u32;
                        let done = stepper && (k as f32) < n.aux.0;
                        let current = has_current && k == n.sel;
                        let a = if stepper && !current {
                            if done { 0.9 } else { self.look.theme.text.dim }
                        } else {
                            0.95
                        };
                        let ink = if current { lit } else { paper };
                        let st = TextStyle::new(size, weight, ink.alpha(a))
                            .width(cw)
                            .align(TextAlign::Center);
                        let mark = (n.flags & crate::tree::MARKS != 0 && k < n.aux.1 as u32)
                            .then(|| self.tree.marks[n.aux.0 as usize + k as usize]);
                        let mut y = r.y + (r.h - size * m.line) * 0.5;
                        if let Some(icon) = mark {
                            let side = self.look.theme.segmented.mark_size;
                            let top = r.y + (r.h - m.mark_stack - size * m.line) * 0.5;
                            self.ops.push(DrawOp::Icon {
                                rect: Rect::new(
                                    r.x + cw * (k as f32 + 0.5) - side * 0.5,
                                    top,
                                    side,
                                    side,
                                ),
                                icon,
                                color: ink.alpha(a),
                            });
                            y = top + m.mark_stack;
                        }
                        if stepper && done && !current {
                            let text_w = self
                                .step_widths
                                .iter()
                                .find(|(id, at, _)| *id == n.id && *at == k)
                                .map_or(0.0, |(_, _, w)| *w);
                            let lead = size + m.xs;
                            let x = r.x + cw * k as f32;
                            self.ops.push(DrawOp::Icon {
                                rect: Rect::new(
                                    x + (cw - lead - text_w) * 0.5,
                                    y + size * (m.line - 1.0) * 0.5,
                                    size,
                                    size,
                                ),
                                icon: Icon::Check,
                                color: ink.alpha(a),
                            });
                            self.tree_text_op(x + lead * 0.5, y, n.text, Some((off, len)), st);
                        } else {
                            self.tree_text_op(r.x + cw * k as f32, y, n.text, Some((off, len)), st);
                        }
                        off += len + 1;
                    }
                }
                Kind::Field => {
                    let dressed = self.tree.part_text(&n, paper);
                    let field = crate::layout::field_style(&self.tree, &m, &n, paper);
                    let dress = |color: Color| TextStyle { color, ..field };
                    if self.painted_surface(&n).is_some() {
                        self.surface(&n, r, &w);
                    }
                    let size = field.size;
                    let line = dressed.map_or(m.line, |d| d.line_height);
                    let pad = if dressed.is_some() { 0.0 } else { m.md };
                    let typed = self
                        .fields
                        .iter()
                        .find(|f| f.id == n.id)
                        .map(|f| f.f.display());
                    let y = r.y + (r.h - size * line) * 0.5;
                    let rows = n.count;
                    let focused = self.text.is_focused(n.id.0 as u64);
                    let geo = self.field_geometry(n.id);
                    let clip = if rows > 0 {
                        Rect::new(
                            r.x + pad,
                            r.y + pad,
                            (r.w - pad * 2.0).max(1.0),
                            (r.h - pad * 2.0).max(1.0),
                        )
                    } else {
                        Rect::new(r.x + pad, r.y, (r.w - pad * 2.0).max(1.0), r.h)
                    };
                    match typed {
                        Some(d) if !d.text.is_empty() => {
                            self.ops.push(DrawOp::PushClip(clip));
                            let tx = geo.as_ref().map(|g| g.text_x).unwrap_or(r.x + pad);
                            for sel in geo
                                .as_ref()
                                .into_iter()
                                .flat_map(|g| g.selection_lines.iter().copied())
                            {
                                self.ops.push(DrawOp::Rect {
                                    rect: sel,
                                    radius: m.small_radius,
                                    color: self
                                        .look
                                        .theme
                                        .accent
                                        .alpha(self.look.theme.text_input.selection_alpha),
                                });
                            }
                            if let Some(sel) = geo.as_ref().and_then(|g| g.selection) {
                                self.ops.push(DrawOp::Rect {
                                    rect: sel,
                                    radius: m.small_radius,
                                    color: self
                                        .look
                                        .theme
                                        .accent
                                        .alpha(self.look.theme.text_input.selection_alpha),
                                });
                            }
                            let st = dress(paper.alpha(0.95)).width(r.w * 20.0);
                            let mut drawn = false;
                            if let Some(g) = geo.as_ref() {
                                for l in &g.lines {
                                    let slice = &d.text[l.start as usize..l.end as usize];
                                    if slice.is_empty() {
                                        continue;
                                    }
                                    self.text_op(l.rect.x, l.rect.y, slice, st);
                                    drawn = true;
                                }
                            }
                            if !drawn {
                                self.text_op(tx, y, &d.text, st);
                            }
                            if let Some(u) = geo.as_ref().and_then(|g| g.preedit) {
                                self.ops.push(DrawOp::Rect {
                                    rect: u,
                                    radius: 0.0,
                                    color: paper.alpha(0.95),
                                });
                            }
                            if focused
                                && d.selection.is_none()
                                && let Some(g) = geo.as_ref()
                            {
                                self.ops.push(DrawOp::Rect {
                                    rect: g.caret,
                                    radius: 1.0,
                                    color: self.look.theme.text_input.caret.resolve(
                                        self.look.theme.paper,
                                        self.look.theme.ink,
                                        self.look.theme.paper,
                                    ),
                                });
                            }
                            self.ops.push(DrawOp::PopClip);
                        }
                        _ => {
                            let faint = self.look.theme.text_input.placeholder_alpha;
                            let faint = self.look.theme.text_alpha(faint);
                            let st = TextStyle {
                                keep_edge_spaces: false,
                                ..dress(paper.alpha(faint))
                            }
                            .width(r.w - pad * 2.0)
                            .lines(if rows > 0 {
                                rows as usize
                            } else {
                                1
                            });
                            let py = if rows > 0 { r.y + pad } else { y };
                            self.tree_text_op(r.x + pad, py, n.text, None, st);
                            if focused && let Some(g) = geo.as_ref() {
                                self.ops.push(DrawOp::Rect {
                                    rect: g.caret,
                                    radius: 1.0,
                                    color: self.look.theme.text_input.caret.resolve(
                                        self.look.theme.paper,
                                        self.look.theme.ink,
                                        self.look.theme.paper,
                                    ),
                                });
                            }
                        }
                    }
                }
                Kind::Progress => {
                    let rest = Weights::rest();
                    let mut aw = rest;
                    aw.active = 1.0;
                    let cells = n.count;
                    let gap = self.look.theme.chart.cell_gap;
                    let cell = |k: u32| {
                        let w = (r.w - gap * (cells - 1) as f32).max(0.0) / cells as f32;
                        Rect::new(r.x + (w + gap) * k as f32, r.y, w, r.h)
                    };
                    if n.value == crate::tree::BUSY {
                        self.surface(&n, r, &rest);
                        let bar = if self.reduced {
                            Rect::new(r.x, r.y, r.w * 0.4, r.h)
                        } else {
                            let sweep = (self.clock * 0.7).rem_euclid(1.6) / 1.6;
                            let w = r.w * 0.32;
                            let x = r.x - w + (r.w + w) * sweep;
                            let left = x.max(r.x);
                            let right = (x + w).min(r.right());
                            Rect::new(left, r.y, (right - left).max(0.0), r.h)
                        };
                        if bar.w > 0.0 {
                            self.progress_fill(&n, bar, &aw);
                        }
                    } else if cells > 0 {
                        let lit = crate::tree::cells_lit(n.value, cells as usize) as u32;
                        for k in 0..cells {
                            if k < lit {
                                self.progress_fill(&n, cell(k), &aw);
                            } else {
                                self.surface(&n, cell(k), &rest);
                            }
                        }
                    } else {
                        self.surface(&n, r, &rest);
                        let fill = Rect::new(r.x, r.y, r.w * n.value.clamp(0.0, 1.0), r.h);
                        self.progress_fill(&n, fill, &aw);
                    }
                }
                Kind::ScrollIndicator => {
                    let alpha = self.fade_alpha(n.id) * n.alpha;
                    if alpha > 0.0
                        && let Some((track, thumb)) = self.indicator_geometry(i as u32)
                    {
                        self.ops.push(DrawOp::PushAlpha(alpha));
                        self.surface_at(Surface::Track, n.ov, track, &Weights::rest());
                        let tw = Weights {
                            hover: w.hover,
                            pressed: w.pressed,
                            pointer: w.pointer,
                            ..Weights::default()
                        };
                        self.surface_at(Surface::Thumb, n.ov, thumb, &tw);
                        self.ops.push(DrawOp::PopAlpha);
                    }
                }
                Kind::Menu => {}
                #[cfg(feature = "qr")]
                Kind::Qr => self.part_qr(i as u32),
                #[cfg(not(feature = "qr"))]
                Kind::Qr => {}
                Kind::Chart => self.part_chart(i as u32),
                Kind::Glyph => self.glyph(&n, r, paper, flip, &m),
                Kind::Spacer | Kind::Custom => {}
            }
        }
        while clip_end.pop().is_some() {
            self.ops.push(DrawOp::PopClip);
        }
        while scale_end.pop().is_some() {
            self.ops.push(DrawOp::PopScale);
        }
        while alpha_end.pop().is_some() {
            self.ops.push(DrawOp::PopAlpha);
        }
        for i in 0..self.tree.nodes.len() {
            if self.tree.nodes[i].kind == Kind::Chart {
                self.part_chart_tip(i as u32);
            }
        }
        #[cfg(feature = "qr")]
        self.qr_memo.retain(|m| m.used);
        self.alpha_end = alpha_end;
        self.clip_end = clip_end;
        self.scale_end = scale_end;
    }

    fn progress_fill(&mut self, n: &Node, rect: Rect, w: &Weights) {
        match n.tone {
            Some(tone) => self.ops.push(DrawOp::Rect {
                rect,
                radius: self.radius_for(Surface::Track, rect),
                color: self.tones.tone(tone),
            }),
            None => self.surface(n, rect, w),
        }
    }

    fn glyph(&mut self, n: &Node, r: Rect, paper: Color, flip: f32, m: &Metrics) {
        match n.sel {
            crate::tree::GLYPH_SPARK => {
                let (start, len) = (n.aux.0 as usize, n.aux.1 as usize);
                let range = (n.step > 0.0).then_some((n.lo, n.hi));
                let points = sparkline_points(r, &self.tree.samples[start..start + len], range);
                self.ops.extend(points.map(|(x, y)| DrawOp::Point { x, y }));
                let chart = &self.look.theme.chart;
                let color = self
                    .tones
                    .tone(n.tone.unwrap_or(Tone::Accent))
                    .alpha(n.alpha);
                self.ops.push(DrawOp::Area {
                    bottom: r.bottom(),
                    look: Sparkline {
                        color,
                        fill_alpha: n.fill_alpha.unwrap_or(chart.spark_fill_alpha),
                        line_w: chart.spark_line_w,
                        range,
                    },
                });
            }
            crate::tree::GLYPH_RULE => {
                let t = &self.look.theme.menu;
                self.ops.push(DrawOp::Rect {
                    rect: Rect::new(r.x, r.y + (r.h - t.separator_w) * 0.5, r.w, t.separator_w),
                    radius: 0.0,
                    color: paper.alpha(t.separator_alpha * n.alpha),
                });
            }
            crate::tree::GLYPH_CHECK | crate::tree::GLYPH_RADIO | crate::tree::GLYPH_ICON => {
                let t = &self.look.theme.menu;
                let (side, stroke) = (t.mark_size, t.mark_stroke);
                let (cx, cy) = r.center();
                let square = Rect::new(cx - side * 0.5, cy - side * 0.5, side, side);
                let color = paper.alpha(0.95 * n.alpha);
                let on = n.value > 0.0;
                let radius = self.look.theme.spacing.small_radius;
                if n.sel == crate::tree::GLYPH_RADIO {
                    if on {
                        self.ops.push(DrawOp::Rect {
                            rect: square.inflate(-side * 0.25),
                            radius: side * 0.25,
                            color,
                        });
                    }
                } else if n.sel == crate::tree::GLYPH_CHECK {
                    self.ops.push(DrawOp::Fx(Cmd::Ring {
                        rect: square,
                        radius,
                        width: stroke,
                        color,
                    }));
                    if on {
                        self.ops.push(DrawOp::Icon {
                            rect: square,
                            icon: Icon::Check,
                            color,
                        });
                    }
                } else if let Some(&icon) = self.tree.marks.get(n.aux.0 as usize) {
                    self.ops.push(DrawOp::Icon {
                        rect: square,
                        icon,
                        color,
                    });
                }
            }
            crate::tree::GLYPH_CHEVRON => {
                let stroke = (r.h * 0.14).max(2.0);
                let steps = 8;
                let color = paper.alpha(0.6 * n.alpha);
                for j in 0..=steps {
                    let f = j as f32 / steps as f32;
                    let tri = if f <= 0.5 { f * 2.0 } else { 2.0 - f * 2.0 };
                    let x = r.x + (r.w - stroke) * tri;
                    let y = r.y + (r.h - stroke) * f;
                    self.ops.push(DrawOp::Rect {
                        rect: Rect::new(x, y, stroke, stroke),
                        radius: stroke * 0.5,
                        color,
                    });
                }
            }
            crate::tree::GLYPH_MARK => {
                let ink = if n.value >= 1.0 {
                    Color::hex(n.value as u32)
                } else {
                    paper
                };
                let color = ink.alpha(n.alpha);
                match crate::tree::Mark::of(n.count) {
                    crate::tree::Mark::Lock => {
                        self.ops.push(DrawOp::Fx(Cmd::Ring {
                            rect: Rect::new(r.x + 3.0, r.y, 12.0, 14.0),
                            radius: 6.0,
                            width: 2.5,
                            color,
                        }));
                        self.ops.push(DrawOp::Rect {
                            rect: Rect::new(r.x, r.y + 8.0, 18.0, 14.0),
                            radius: 3.0,
                            color,
                        });
                    }
                    crate::tree::Mark::Hd => {
                        self.ops.push(DrawOp::Fx(Cmd::Ring {
                            rect: Rect::new(r.x, r.y, 38.0, 24.0),
                            radius: 7.0,
                            width: 2.0,
                            color,
                        }));
                        let st = TextStyle::new(16.0, 800, color)
                            .width(38.0)
                            .align(TextAlign::Center)
                            .lines(1);
                        self.text_op(r.x, r.y + 2.0, "HD", st);
                    }
                    crate::tree::Mark::Star => {
                        let (cx, cy) = r.center();
                        let rad = r.w.min(r.h) * 0.5;
                        star_rows(cx, cy, rad, |rect| {
                            self.ops.push(DrawOp::Rect {
                                rect,
                                radius: 0.0,
                                color,
                            })
                        });
                    }
                }
            }
            crate::tree::GLYPH_BUSY => {
                let d = r.h.min(r.w / 3.0 * 0.7);
                let slot = r.w / 3.0;
                for i in 0..3 {
                    let phase = if self.reduced {
                        0.6
                    } else {
                        0.5 + 0.5 * (self.clock * 4.0 - i as f32 * 0.9).sin()
                    };
                    self.ops.push(DrawOp::Rect {
                        rect: Rect::new(
                            r.x + slot * i as f32 + (slot - d) * 0.5,
                            r.y + (r.h - d) * 0.5,
                            d,
                            d,
                        ),
                        radius: d * 0.5,
                        color: paper.alpha((0.25 + 0.7 * phase) * n.alpha),
                    });
                }
            }
            crate::tree::GLYPH_METER => {
                let n_bars = crate::tree::METER_BARS;
                let lit = crate::tree::meter_lit(n.value);
                let slot = r.w / n_bars as f32;
                let bw = slot * 0.64;
                for b in 0..n_bars {
                    let bh = r.h * (0.4 + 0.6 * b as f32 / (n_bars - 1) as f32);
                    let a = if b < lit { 0.92 } else { 0.2 };
                    self.ops.push(DrawOp::Rect {
                        rect: Rect::new(r.x + slot * b as f32, r.bottom() - bh, bw, bh),
                        radius: bw * 0.25,
                        color: paper.alpha(a * n.alpha),
                    });
                }
            }
            crate::tree::GLYPH_DOT => {
                let d = r.w.min(r.h);
                let on_ground = if self.look.theme.high_contrast {
                    1.0
                } else {
                    flip
                };
                self.ops.push(DrawOp::Rect {
                    rect: Rect::new(r.x + (r.w - d) * 0.5, r.y + (r.h - d) * 0.5, d, d),
                    radius: d * 0.5,
                    color: self.look.theme.accent.mix(paper, on_ground).alpha(n.alpha),
                });
            }
            _ => {
                let fill = if n.value > 0.0 {
                    Color::hex(n.value as u32).alpha(n.alpha)
                } else {
                    self.look.theme.accent.alpha(0.28 * n.alpha)
                };
                let scaled = n.flags & crate::tree::SCALED != 0;
                let radius = if scaled {
                    r.h * 0.22
                } else {
                    m.small_radius * 2.0
                };
                self.ops.push(DrawOp::Rect {
                    rect: r,
                    radius,
                    color: fill,
                });
                let (size, weight) = if scaled {
                    (
                        (r.h * 0.34).round().max(m.text(Role::Hint).0),
                        m.text(Role::Display).1,
                    )
                } else {
                    let (size, weight) = m.text(Role::Body);
                    (size.min(r.h / m.line), weight)
                };
                let tile_ink = if n.value > 0.0 {
                    let wanted = Color::WHITE.alpha(0.92);
                    Skin::new(self.look.theme).ink_on(Color::hex(n.value as u32), wanted)
                } else {
                    paper
                };
                let drawn = (n.count as usize)
                    .checked_sub(1)
                    .and_then(|i| glasswork_ui::GLYPHS.get(i));
                if let Some(&glyph) = drawn {
                    self.ops.push(DrawOp::Glyph {
                        rect: r,
                        glyph,
                        color: tile_ink.alpha(0.92 * n.alpha),
                    });
                    return;
                }
                let st = TextStyle::new(size, weight, tile_ink.alpha(0.92 * n.alpha))
                    .width(r.w)
                    .lines(1)
                    .align(TextAlign::Center);
                let y = r.y + (r.h - size * m.line) * 0.5;
                self.tree_text_op(r.x, y, n.text, None, st);
            }
        }
    }

    fn spoken(&self, i: usize) -> String {
        let end = self.tree.nodes[i].end.max(i as u32 + 1) as usize;
        self.tree.nodes[i..end]
            .iter()
            .map(|n| &self.tree.text[n.text.0 as usize..(n.text.0 + n.text.1) as usize])
            .find(|s| !s.is_empty())
            .map(|s| s.replace('\n', " "))
            .unwrap_or_default()
    }

    pub fn controls(&self) -> Vec<Control> {
        let factor = self.scale.factor;
        let mut out = Vec::new();
        for (i, n) in self.tree.nodes.iter().enumerate() {
            let (cx, cy) = n.rect.center();
            let value = matches!(
                n.kind,
                Kind::Button | Kind::Toggle | Kind::Slider | Kind::Segmented
            );
            let dot = n.kind == Kind::Glyph && n.sel == crate::tree::GLYPH_DOT;
            if !(n.focusable() || value || dot) || !self.visible_at(i as u32, cx, cy) {
                continue;
            }
            let surface = n.surface.map_or("", Surface::name);
            let w = self.weights(n);
            let lit = |v: f32| v > 0.5;
            let label = self.spoken(i);
            let stepper = n.flags & crate::tree::STEPPER != 0;
            let k = self.card_growth(n, &w);
            out.push(
                Control::new(
                    format!("{:?} {label}", n.kind),
                    n.rect.scale_about_center(k).scaled(factor),
                )
                .group(format!("{:?} {surface}", n.kind))
                .focused(lit(w.focus))
                .hovered(lit(w.hover))
                .pressed(lit(w.pressed))
                .active(lit(w.active) || dot),
            );
            let thumb = match n.kind {
                Kind::Toggle => Some(self.toggle_thumb(n.rect, self.anim_val(n.id, n.value))),
                Kind::Slider if self.flat_track(i as u32).is_none() => {
                    let v = self.anim_val(n.id, 0.0).clamp(0.0, 1.0);
                    Some(self.slider_thumb(n.rect, v))
                }
                _ => None,
            };
            if let Some(thumb) = thumb {
                out.push(
                    Control::new(format!("{:?} thumb", n.kind), thumb.scaled(factor))
                        .group(format!("thumb {i}")),
                );
            }
            if n.kind == Kind::Segmented {
                for (k, text) in label_parts(&self.tree.text, n.text).enumerate() {
                    let on = k as u32 == n.sel && (!stepper || n.aux.1 > 0.0);
                    let cell = self.segment_cell(n.rect, n.count, k as f32);
                    out.push(
                        Control::new(format!("Segment {text}"), cell.scaled(factor))
                            .group(format!("segments {i}"))
                            .active(on),
                    );
                }
            }
        }
        out
    }

    pub fn paint(&mut self, p: &mut Painter) {
        self.paint_ops();
        replay_ops(&self.ops, &self.ops_text, p, self.scale.factor);
    }
}

use crate::tree::Role;

impl Node {
    pub(crate) fn probe() -> Node {
        let mut t = Tree::new();
        t.begin(0.0, 0.0, [0.0; 4]);
        t.nodes[0]
    }
}

fn label_parts(text: &str, at: (u32, u32)) -> core::str::Split<'_, char> {
    text[at.0 as usize..(at.0 + at.1) as usize].split('\n')
}

fn first_focusable_id(t: &Tree, row: u32) -> Id {
    let end = t.nodes[row as usize].end.max(row + 1);
    for i in row..end {
        if t.nodes[i as usize].flags & crate::tree::FOCUSABLE != 0 {
            return t.nodes[i as usize].id;
        }
    }
    t.nodes[row as usize].id
}

fn find_anim<'a>(
    anims: &'a mut Vec<Anim>,
    cursor: &mut usize,
    id: Id,
    frame: u32,
    cfg: SpringConfig,
    n: &Node,
    focused: bool,
) -> &'a mut Anim {
    let hit = if anims.get(*cursor).is_some_and(|a| a.id == id) {
        Some(*cursor)
    } else {
        anims.iter().position(|a| a.id == id)
    };
    let i = match hit {
        Some(i) => i,
        None => {
            let v = match n.kind {
                Kind::Slider => (n.value - n.lo) / (n.hi - n.lo).max(f32::EPSILON),
                Kind::Segmented => n.sel as f32,
                _ => n.value,
            };
            anims.push(Anim {
                id,
                seen: frame,
                hover: Spring::new(0.0, cfg),
                focus: Spring::new(if focused { 1.0 } else { 0.0 }, cfg),
                press: Spring::new(0.0, cfg),
                val: Spring::new(v, cfg),
            });
            anims.len() - 1
        }
    };
    *cursor = i + 1;
    anims[i].seen = frame;
    &mut anims[i]
}

fn snap(v: f32, lo: f32, hi: f32, step: f32) -> f32 {
    let v = v.clamp(lo, hi);
    if step <= 0.0 {
        return v;
    }
    let k = ((v - lo) / step).round();
    (lo + k * step).clamp(lo, hi)
}

fn star_rows(cx: f32, cy: f32, r: f32, mut row: impl FnMut(Rect)) {
    let pts: Vec<(f32, f32)> = (0..10)
        .map(|i| {
            let a = -core::f32::consts::FRAC_PI_2 + i as f32 * core::f32::consts::PI / 5.0;
            let rad = if i % 2 == 0 { r } else { r * 0.42 };
            (cx + rad * a.cos(), cy + rad * a.sin())
        })
        .collect();
    let step = 1.5;
    let mut y = cy - r;
    while y < cy + r * 0.82 {
        let mut xs: Vec<f32> = Vec::new();
        for i in 0..pts.len() {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[(i + 1) % pts.len()];
            if (y0 <= y && y1 > y) || (y1 <= y && y0 > y) {
                xs.push(x0 + (y - y0) / (y1 - y0) * (x1 - x0));
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        for pair in xs.as_chunks::<2>().0 {
            row(Rect::new(pair[0], y, pair[1] - pair[0], step + 0.3));
        }
        y += step;
    }
}

pub trait Media {
    fn picture(&mut self, p: &mut Painter, source: &str, rect: Rect, radius: f32, back: Color);
    fn svg(&mut self, p: &mut Painter, name: &str, rect: Rect, radius: f32, color: Color);
}

pub struct NoMedia;

impl Media for NoMedia {
    fn picture(&mut self, p: &mut Painter, _: &str, rect: Rect, radius: f32, back: Color) {
        p.fill(rect, radius, back);
    }

    fn svg(&mut self, _: &mut Painter, _: &str, _: Rect, _: f32, _: Color) {}
}

pub fn replay_ops(ops: &[DrawOp], text: &str, p: &mut Painter, factor: f32) {
    replay_ops_with(ops, text, p, factor, &mut NoMedia);
}

pub fn replay_ops_with(
    ops: &[DrawOp],
    text: &str,
    p: &mut Painter,
    factor: f32,
    media: &mut dyn Media,
) {
    p.push_scale_about(0.0, 0.0, factor);
    let mut points = Vec::new();
    for op in ops {
        match *op {
            DrawOp::Point { x, y } => points.push((x, y)),
            DrawOp::Area { bottom, look } => {
                sparkline_area(p, core::mem::take(&mut points), bottom, &look)
            }
            DrawOp::Fx(c) => glasswork_ui::effects::replay(core::slice::from_ref(&c), p),
            DrawOp::Text { x, y, style, s } => {
                p.text(x, y, &text[s.0 as usize..(s.0 + s.1) as usize], style);
            }
            DrawOp::Rect {
                rect,
                radius,
                color,
            } => p.fill(rect, radius, color),
            DrawOp::Glyph { rect, glyph, color } => {
                glasswork_ui::glyph(p, rect, glyph, color);
            }
            DrawOp::Icon { rect, icon, color } => {
                glasswork_ui::icon_fit(p, rect, icon, color);
            }
            DrawOp::Stops {
                rect,
                radius,
                stops,
                angle,
            } => p.gradient_stops(rect, radius, stops, angle),
            DrawOp::Picture {
                rect,
                radius,
                back,
                s,
            } => {
                let source = &text[s.0 as usize..(s.0 + s.1) as usize];
                media.picture(p, source, rect, radius, back);
            }
            DrawOp::Svg {
                rect,
                radius,
                color,
                s,
            } => {
                let name = &text[s.0 as usize..(s.0 + s.1) as usize];
                media.svg(p, name, rect, radius, color);
            }
            DrawOp::Snapshot => p.snapshot_backdrop(),
            DrawOp::Line { a, b, width, color } => p.line(a, b, width, color),
            DrawOp::PushClip(r) => p.push_clip(r),
            DrawOp::PopClip => p.pop_clip(),
            DrawOp::PushScale { cx, cy, s } => p.push_scale_about(cx, cy, s),
            DrawOp::PopScale => p.pop_transform(),
            DrawOp::PushAlpha(a) => p.push_alpha(a),
            DrawOp::PopAlpha => p.pop_alpha(),
        }
    }
    p.pop_transform();
}
