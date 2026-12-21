use crate::geom::Rect;
use crate::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feature {
    FlexDirection,
    FlexWrap,
    FlexGrow,
    FlexShrink,
    FlexBasis,
    FlexGap,
    JustifyContent,
    AlignItems,
    AlignSelf,
    AlignContent,
    Order,
    Margins,
    MinMax,
    AspectRatio,
    PercentSizes,
    AbsolutePositioning,
    GridTracks,
    GridAutoAndMinMax,
    GridRepeat,
    GridSpans,
    GridNamedAreas,
    GridAutoPlacement,
    GridGap,
    GridCellAlignment,
}

impl Feature {
    pub const ALL: &'static [Feature] = &[
        Feature::FlexDirection,
        Feature::FlexWrap,
        Feature::FlexGrow,
        Feature::FlexShrink,
        Feature::FlexBasis,
        Feature::FlexGap,
        Feature::JustifyContent,
        Feature::AlignItems,
        Feature::AlignSelf,
        Feature::AlignContent,
        Feature::Order,
        Feature::Margins,
        Feature::MinMax,
        Feature::AspectRatio,
        Feature::PercentSizes,
        Feature::AbsolutePositioning,
        Feature::GridTracks,
        Feature::GridAutoAndMinMax,
        Feature::GridRepeat,
        Feature::GridSpans,
        Feature::GridNamedAreas,
        Feature::GridAutoPlacement,
        Feature::GridGap,
        Feature::GridCellAlignment,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dim {
    Auto,
    Px(f32),
    Percent(f32),
}

impl Dim {
    fn resolve(self, container: f32) -> Option<f32> {
        match self {
            Dim::Auto => None,
            Dim::Px(v) => Some(v),
            Dim::Percent(p) => Some(container * p),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

impl Direction {
    fn horizontal(self) -> bool {
        matches!(self, Direction::Row | Direction::RowReverse)
    }

    fn reversed(self) -> bool {
        matches!(self, Direction::RowReverse | Direction::ColumnReverse)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Edges {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Edges {
    pub const fn all(v: f32) -> Self {
        Self {
            left: v,
            top: v,
            right: v,
            bottom: v,
        }
    }

    pub const fn xy(x: f32, y: f32) -> Self {
        Self {
            left: x,
            top: y,
            right: x,
            bottom: y,
        }
    }

    pub fn shrink(&self, r: Rect) -> Rect {
        Rect::new(
            r.x + self.left,
            r.y + self.top,
            (r.w - self.left - self.right).max(0.0),
            (r.h - self.top - self.bottom).max(0.0),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Inset {
    pub left: Option<f32>,
    pub top: Option<f32>,
    pub right: Option<f32>,
    pub bottom: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    pub width: Dim,
    pub height: Dim,
    pub natural: (f32, f32),
    pub min: (f32, f32),
    pub max: (f32, f32),
    pub grow: f32,
    pub shrink: f32,
    pub margin: Edges,
    pub align: Option<Align>,
    pub order: i16,
    pub aspect: Option<f32>,
    pub absolute: Option<Inset>,
}

impl Item {
    pub const fn auto(natural_w: f32, natural_h: f32) -> Self {
        Self {
            width: Dim::Auto,
            height: Dim::Auto,
            natural: (natural_w, natural_h),
            min: (0.0, 0.0),
            max: (f32::INFINITY, f32::INFINITY),
            grow: 0.0,
            shrink: 1.0,
            margin: Edges::all(0.0),
            align: None,
            order: 0,
            aspect: None,
            absolute: None,
        }
    }

    pub const fn sized(w: f32, h: f32) -> Self {
        let mut i = Self::auto(0.0, 0.0);
        i.width = Dim::Px(w);
        i.height = Dim::Px(h);
        i
    }

    pub const fn width(mut self, d: Dim) -> Self {
        self.width = d;
        self
    }

    pub const fn height(mut self, d: Dim) -> Self {
        self.height = d;
        self
    }

    pub const fn grow(mut self, g: f32) -> Self {
        self.grow = g;
        self
    }

    pub const fn shrink(mut self, s: f32) -> Self {
        self.shrink = s;
        self
    }

    pub const fn margin(mut self, m: Edges) -> Self {
        self.margin = m;
        self
    }

    pub const fn align_self(mut self, a: Align) -> Self {
        self.align = Some(a);
        self
    }

    pub const fn order(mut self, o: i16) -> Self {
        self.order = o;
        self
    }

    pub const fn aspect(mut self, ratio: f32) -> Self {
        self.aspect = Some(ratio);
        self
    }

    pub const fn min(mut self, w: f32, h: f32) -> Self {
        self.min = (w, h);
        self
    }

    pub const fn max(mut self, w: f32, h: f32) -> Self {
        self.max = (w, h);
        self
    }

    pub const fn absolute(mut self, inset: Inset) -> Self {
        self.absolute = Some(inset);
        self
    }

    fn axis(&self, horizontal: bool) -> AxisItem {
        let (dim, nat, min, max, m0, m1) = if horizontal {
            (
                self.width,
                self.natural.0,
                self.min.0,
                self.max.0,
                self.margin.left,
                self.margin.right,
            )
        } else {
            (
                self.height,
                self.natural.1,
                self.min.1,
                self.max.1,
                self.margin.top,
                self.margin.bottom,
            )
        };
        AxisItem {
            dim,
            natural: nat,
            min,
            max,
            margin: m0 + m1,
            margin_start: m0,
        }
    }
}

#[derive(Clone, Copy)]
struct AxisItem {
    dim: Dim,
    natural: f32,
    min: f32,
    max: f32,
    margin: f32,
    margin_start: f32,
}

impl AxisItem {
    fn clamp(&self, v: f32) -> f32 {
        v.min(self.max).max(self.min)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlexStyle {
    pub direction: Direction,
    pub wrap: bool,
    pub gap_main: f32,
    pub gap_cross: f32,
    pub justify: Justify,
    pub align_items: Align,
    pub align_content: Justify,
    pub align_content_stretch: bool,
}

impl FlexStyle {
    pub const fn row() -> Self {
        Self {
            direction: Direction::Row,
            wrap: false,
            gap_main: 0.0,
            gap_cross: 0.0,
            justify: Justify::Start,
            align_items: Align::Stretch,
            align_content: Justify::Start,
            align_content_stretch: true,
        }
    }

    pub const fn column() -> Self {
        let mut s = Self::row();
        s.direction = Direction::Column;
        s
    }

    pub const fn direction(mut self, d: Direction) -> Self {
        self.direction = d;
        self
    }

    pub const fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    pub const fn gap(mut self, g: f32) -> Self {
        self.gap_main = g;
        self.gap_cross = g;
        self
    }

    pub const fn gaps(mut self, main: f32, cross: f32) -> Self {
        self.gap_main = main;
        self.gap_cross = cross;
        self
    }

    pub const fn justify(mut self, j: Justify) -> Self {
        self.justify = j;
        self
    }

    pub const fn align_items(mut self, a: Align) -> Self {
        self.align_items = a;
        self
    }

    pub const fn align_content(mut self, j: Justify) -> Self {
        self.align_content = j;
        self.align_content_stretch = false;
        self
    }
}

fn distribute(free: f32, n: usize, j: Justify) -> (f32, f32) {
    let nf = n as f32;
    if free <= 0.0 || n == 0 {
        return match j {
            Justify::Center | Justify::SpaceAround | Justify::SpaceEvenly => (free * 0.5, 0.0),
            Justify::End => (free, 0.0),
            _ => (0.0, 0.0),
        };
    }
    match j {
        Justify::Start => (0.0, 0.0),
        Justify::Center => (free * 0.5, 0.0),
        Justify::End => (free, 0.0),
        Justify::SpaceBetween => {
            if n > 1 {
                (0.0, free / (nf - 1.0))
            } else {
                (0.0, 0.0)
            }
        }
        Justify::SpaceAround => (free / nf * 0.5, free / nf),
        Justify::SpaceEvenly => (free / (nf + 1.0), free / (nf + 1.0)),
    }
}

fn align_offset(a: Align, free: f32) -> f32 {
    match a {
        Align::Center => free * 0.5,
        Align::End => free,
        _ => 0.0,
    }
}

struct Flexed {
    index: usize,
    main: f32,
    margin_main: f32,
}

fn resolve_line(
    line: &[usize],
    items: &[Item],
    horizontal: bool,
    avail: f32,
    gap: f32,
) -> Vec<Flexed> {
    let n = line.len();
    let base: Vec<f32> = line
        .iter()
        .map(|&i| {
            let a = items[i].axis(horizontal);
            a.dim.resolve(avail).unwrap_or(a.natural).max(0.0)
        })
        .collect();
    let hyp: Vec<f32> = line
        .iter()
        .zip(&base)
        .map(|(&i, &b)| items[i].axis(horizontal).clamp(b))
        .collect();
    let margins: Vec<f32> = line
        .iter()
        .map(|&i| items[i].axis(horizontal).margin)
        .collect();
    let gaps = gap * n.saturating_sub(1) as f32;
    let hyp_sum: f32 = hyp.iter().zip(&margins).map(|(h, m)| h + m).sum();
    let growing = hyp_sum + gaps < avail;
    let factor = |k: usize| {
        if growing {
            items[line[k]].grow
        } else {
            items[line[k]].shrink * base[k]
        }
    };
    let mut target = hyp.clone();
    let mut frozen: Vec<bool> = (0..n)
        .map(|k| {
            factor(k) <= 0.0 || (growing && base[k] > hyp[k]) || (!growing && base[k] < hyp[k])
        })
        .collect();
    while frozen.iter().any(|f| !f) {
        let used: f32 = (0..n)
            .map(|k| if frozen[k] { target[k] } else { base[k] } + margins[k])
            .sum();
        let mut free = avail - gaps - used;
        let weight: f32 = (0..n).filter(|&k| !frozen[k]).map(factor).sum();
        if growing && weight < 1.0 && (free * weight).abs() < free.abs() {
            free *= weight;
        }
        let mut violation = 0.0f32;
        let mut clamped = vec![0.0f32; n];
        let mut wanted = vec![0.0f32; n];
        for k in 0..n {
            if frozen[k] {
                continue;
            }
            let want = (base[k] + free * factor(k) / weight).max(0.0);
            wanted[k] = want;
            clamped[k] = items[line[k]].axis(horizontal).clamp(want);
            violation += clamped[k] - want;
        }
        for k in 0..n {
            if frozen[k] {
                continue;
            }
            target[k] = clamped[k];
            let hit = violation == 0.0
                || (violation > 0.0 && clamped[k] > wanted[k])
                || (violation < 0.0 && clamped[k] < wanted[k]);
            if hit {
                frozen[k] = true;
            }
        }
    }
    line.iter()
        .enumerate()
        .map(|(k, &i)| Flexed {
            index: i,
            main: target[k],
            margin_main: margins[k],
        })
        .collect()
}

pub fn flex(area: Rect, style: &FlexStyle, items: &[Item]) -> Vec<Rect> {
    let horizontal = style.direction.horizontal();
    let (avail_main, avail_cross) = if horizontal {
        (area.w, area.h)
    } else {
        (area.h, area.w)
    };
    let mut out = vec![Rect::new(area.x, area.y, 0.0, 0.0); items.len()];
    let mut flow: Vec<usize> = (0..items.len())
        .filter(|&i| items[i].absolute.is_none())
        .collect();
    flow.sort_by_key(|&i| items[i].order);

    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut used = 0.0f32;
    let mut current: Vec<usize> = Vec::new();
    for &i in &flow {
        let a = items[i].axis(horizontal);
        let outer = a.clamp(a.dim.resolve(avail_main).unwrap_or(a.natural).max(0.0)) + a.margin;
        if style.wrap && !current.is_empty() && used + style.gap_main + outer > avail_main {
            lines.push(core::mem::take(&mut current));
            used = 0.0;
        }
        used += if current.is_empty() {
            outer
        } else {
            style.gap_main + outer
        };
        current.push(i);
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }

    struct Placed {
        index: usize,
        main: f32,
        margin_main: f32,
        cross: f32,
        margin_cross: f32,
        margin_cross_start: f32,
        margin_main_start: f32,
    }

    let mut resolved: Vec<Vec<Placed>> = Vec::new();
    let mut line_cross: Vec<f32> = Vec::new();
    for line in &lines {
        let flexed = resolve_line(line, items, horizontal, avail_main, style.gap_main);
        let mut row = Vec::new();
        let mut tallest = 0.0f32;
        for f in flexed {
            let it = &items[f.index];
            let ca = it.axis(!horizontal);
            let ma = it.axis(horizontal);
            let explicit = ca.dim.resolve(avail_cross);
            let derived = it.aspect.and_then(|r| {
                if r > 0.0 {
                    Some(if horizontal { f.main / r } else { f.main * r })
                } else {
                    None
                }
            });
            let cross = explicit.or(derived).unwrap_or(ca.natural).max(0.0);
            let cross = ca.clamp(cross);
            tallest = tallest.max(cross + ca.margin);
            row.push(Placed {
                index: f.index,
                main: f.main,
                margin_main: f.margin_main,
                cross,
                margin_cross: ca.margin,
                margin_cross_start: ca.margin_start,
                margin_main_start: ma.margin_start,
            });
        }
        line_cross.push(tallest);
        resolved.push(row);
    }

    let nlines = resolved.len();
    let cross_gaps = style.gap_cross * nlines.saturating_sub(1) as f32;
    let mut cross_start = 0.0f32;
    let mut cross_between = style.gap_cross;
    if !style.wrap {
        line_cross[0] = avail_cross;
    } else {
        let total: f32 = line_cross.iter().sum::<f32>() + cross_gaps;
        let free = avail_cross - total;
        if style.align_content_stretch {
            if free > 0.0 {
                let add = free / nlines as f32;
                for c in line_cross.iter_mut() {
                    *c += add;
                }
            }
        } else {
            let (lead, between) = distribute(free, nlines, style.align_content);
            cross_start = lead;
            cross_between += between;
        }
    }

    let mut cross_pos = cross_start;
    for (li, row) in resolved.iter().enumerate() {
        let sum_main: f32 = row.iter().map(|p| p.main + p.margin_main).sum();
        let gaps = style.gap_main * row.len().saturating_sub(1) as f32;
        let free = avail_main - sum_main - gaps;
        let (lead, between) = distribute(free, row.len(), style.justify);
        let mut pos = lead;
        for p in row {
            let it = &items[p.index];
            let align = it.align.unwrap_or(style.align_items);
            let ca = it.axis(!horizontal);
            let line = line_cross[li];
            let stretch = align == Align::Stretch && ca.dim == Dim::Auto && it.aspect.is_none();
            let cross_len = if stretch {
                ca.clamp((line - p.margin_cross).max(0.0))
            } else {
                p.cross
            };
            let off = if stretch {
                0.0
            } else {
                align_offset(align, line - p.margin_cross - cross_len)
            };
            let m0 = pos + p.margin_main_start;
            let c0 = cross_pos + p.margin_cross_start + off;
            let (mut main_at, mut cross_at) = (m0, c0);
            if style.direction.reversed() {
                main_at = avail_main - (m0 + p.main);
            }
            if cross_at.is_nan() {
                cross_at = 0.0;
            }
            out[p.index] = if horizontal {
                Rect::new(area.x + main_at, area.y + cross_at, p.main, cross_len)
            } else {
                Rect::new(area.x + cross_at, area.y + main_at, cross_len, p.main)
            };
            pos += p.main + p.margin_main + style.gap_main + between;
        }
        cross_pos += line_cross[li] + cross_between;
    }

    for (i, it) in items.iter().enumerate() {
        if let Some(inset) = it.absolute {
            out[i] = place_absolute(area, it, &inset);
        }
    }
    out
}

fn place_absolute(area: Rect, it: &Item, inset: &Inset) -> Rect {
    let axis = |start: Option<f32>, end: Option<f32>, dim: Dim, natural: f32, len: f32| {
        let size = match (dim.resolve(len), start, end) {
            (Some(s), _, _) => s,
            (None, Some(a), Some(b)) => (len - a - b).max(0.0),
            _ => natural,
        };
        let at = match (start, end) {
            (Some(a), _) => a,
            (None, Some(b)) => len - b - size,
            _ => 0.0,
        };
        (at, size)
    };
    let (x, w) = axis(inset.left, inset.right, it.width, it.natural.0, area.w);
    let (y, h) = axis(inset.top, inset.bottom, it.height, it.natural.1, area.h);
    Rect::new(area.x + x, area.y + y, w, h)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    Px(f32),
    Fr(f32),
    Auto,
    MinMax(f32, f32),
    MinFr(f32, f32),
}

pub fn repeat(n: usize, t: Track) -> Vec<Track> {
    vec![t; n]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Placement {
    pub col: Option<usize>,
    pub row: Option<usize>,
    pub col_span: usize,
    pub row_span: usize,
}

impl Placement {
    pub const fn auto() -> Self {
        Self {
            col: None,
            row: None,
            col_span: 1,
            row_span: 1,
        }
    }

    pub const fn at(col: usize, row: usize) -> Self {
        Self {
            col: Some(col),
            row: Some(row),
            col_span: 1,
            row_span: 1,
        }
    }

    pub const fn span(mut self, cols: usize, rows: usize) -> Self {
        self.col_span = cols;
        self.row_span = rows;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Areas {
    rows: Vec<Vec<String>>,
}

impl Areas {
    pub fn parse(template: &[&str]) -> Self {
        Self {
            rows: template
                .iter()
                .map(|r| r.split_whitespace().map(ToString::to_string).collect())
                .collect(),
        }
    }

    pub fn placement(&self, name: &str) -> Option<Placement> {
        let mut found: Option<(usize, usize, usize, usize)> = None;
        for (r, row) in self.rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                if cell == name {
                    found = Some(match found {
                        None => (c, r, c, r),
                        Some((c0, r0, c1, r1)) => (c0.min(c), r0.min(r), c1.max(c), r1.max(r)),
                    });
                }
            }
        }
        found.map(|(c0, r0, c1, r1)| Placement::at(c0, r0).span(c1 - c0 + 1, r1 - r0 + 1))
    }

    pub fn columns(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }

    pub fn rows(&self) -> usize {
        self.rows.len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridItem {
    pub item: Item,
    pub at: Placement,
}

impl GridItem {
    pub const fn new(item: Item, at: Placement) -> Self {
        Self { item, at }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridStyle {
    pub columns: Vec<Track>,
    pub rows: Vec<Track>,
    pub auto_row: Track,
    pub gap_x: f32,
    pub gap_y: f32,
    pub justify_items: Align,
    pub align_items: Align,
}

impl GridStyle {
    pub fn new(columns: Vec<Track>) -> Self {
        Self {
            columns,
            rows: Vec::new(),
            auto_row: Track::Auto,
            gap_x: 0.0,
            gap_y: 0.0,
            justify_items: Align::Stretch,
            align_items: Align::Stretch,
        }
    }

    pub fn rows(mut self, rows: Vec<Track>) -> Self {
        self.rows = rows;
        self
    }

    pub fn auto_row(mut self, t: Track) -> Self {
        self.auto_row = t;
        self
    }

    pub fn gap(mut self, x: f32, y: f32) -> Self {
        self.gap_x = x;
        self.gap_y = y;
        self
    }

    pub fn justify_items(mut self, a: Align) -> Self {
        self.justify_items = a;
        self
    }

    pub fn align_items(mut self, a: Align) -> Self {
        self.align_items = a;
        self
    }
}

struct Occupancy {
    cols: usize,
    cells: Vec<bool>,
}

impl Occupancy {
    fn ensure(&mut self, rows: usize) {
        if self.cells.len() < rows * self.cols {
            self.cells.resize(rows * self.cols, false);
        }
    }

    fn free(&mut self, c: usize, r: usize, cs: usize, rs: usize) -> bool {
        if c + cs > self.cols {
            return false;
        }
        self.ensure(r + rs);
        (r..r + rs).all(|y| (c..c + cs).all(|x| !self.cells[y * self.cols + x]))
    }

    fn take(&mut self, c: usize, r: usize, cs: usize, rs: usize) {
        self.ensure(r + rs);
        for y in r..r + rs {
            for x in c..c + cs {
                self.cells[y * self.cols + x] = true;
            }
        }
    }
}

pub fn grid_place(
    columns: usize,
    rows_hint: usize,
    items: &[GridItem],
) -> Vec<(usize, usize, usize, usize)> {
    let cols = columns.max(1);
    let mut occ = Occupancy {
        cols,
        cells: vec![false; cols * rows_hint],
    };
    let mut spots: Vec<Option<(usize, usize, usize, usize)>> = vec![None; items.len()];
    let spans = |g: &GridItem| (g.at.col_span.clamp(1, cols), g.at.row_span.max(1));
    for (k, g) in items.iter().enumerate() {
        if g.item.absolute.is_some() {
            continue;
        }
        if let (Some(c), Some(r)) = (g.at.col, g.at.row) {
            let (cs, rs) = spans(g);
            let c = c.min(cols - cs);
            occ.take(c, r, cs, rs);
            spots[k] = Some((c, r, cs, rs));
        }
    }
    let (mut cur_r, mut cur_c) = (0usize, 0usize);
    for (k, g) in items.iter().enumerate() {
        if spots[k].is_some() || g.item.absolute.is_some() {
            continue;
        }
        let (cs, rs) = spans(g);
        let spot = match (g.at.col, g.at.row) {
            (Some(c), None) => {
                let c = c.min(cols - cs);
                let mut r = 0;
                while !occ.free(c, r, cs, rs) {
                    r += 1;
                }
                (c, r)
            }
            (None, Some(r)) => {
                let mut c = 0;
                while !occ.free(c, r, cs, rs) {
                    c += 1;
                    if c + cs > cols {
                        c = cols - cs;
                        break;
                    }
                }
                (c, r)
            }
            _ => {
                let (mut r, mut c) = (cur_r, cur_c);
                loop {
                    if occ.free(c, r, cs, rs) {
                        break;
                    }
                    c += 1;
                    if c + cs > cols {
                        c = 0;
                        r += 1;
                    }
                }
                cur_r = r;
                cur_c = c + cs;
                if cur_c >= cols {
                    cur_c = 0;
                    cur_r = r + 1;
                }
                (c, r)
            }
        };
        occ.take(spot.0, spot.1, cs, rs);
        spots[k] = Some((spot.0, spot.1, cs, rs));
    }
    spots
        .into_iter()
        .map(|s| s.unwrap_or((0, 0, 0, 0)))
        .collect()
}

fn solve_tracks(tracks: &[Track], content: &[f32], gap: f32, avail: f32) -> Vec<f32> {
    let n = tracks.len();
    let mut size: Vec<f32> = (0..n)
        .map(|i| match tracks[i] {
            Track::Px(p) => p,
            Track::Fr(_) => 0.0,
            Track::Auto => content[i],
            Track::MinMax(lo, hi) => content[i].clamp(lo, hi),
            Track::MinFr(lo, _) => lo,
        })
        .collect();
    let gaps = gap * n.saturating_sub(1) as f32;
    let fr = |t: &Track| match t {
        Track::Fr(f) | Track::MinFr(_, f) => *f,
        _ => 0.0,
    };
    let fr_total: f32 = tracks.iter().map(fr).sum();
    if fr_total > 0.0 {
        let fixed: f32 = (0..n)
            .filter(|&i| fr(&tracks[i]) == 0.0)
            .map(|i| size[i])
            .sum();
        let mut frozen: Vec<bool> = (0..n).map(|i| fr(&tracks[i]) == 0.0).collect();
        let mut unit = 0.0f32;
        for _ in 0..=n {
            let taken: f32 = (0..n)
                .filter(|&i| frozen[i] && fr(&tracks[i]) > 0.0)
                .map(|i| size[i])
                .sum();
            let weight: f32 = (0..n).filter(|&i| !frozen[i]).map(|i| fr(&tracks[i])).sum();
            if weight <= 0.0 {
                break;
            }
            let left = (avail - gaps - fixed - taken).max(0.0);
            unit = left / weight.max(1.0);
            if weight < 1.0 {
                unit = left / 1.0;
            }
            let mut changed = false;
            for i in 0..n {
                if !frozen[i] && fr(&tracks[i]) * unit < size[i] {
                    frozen[i] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for i in 0..n {
            if !frozen[i] {
                size[i] = fr(&tracks[i]) * unit;
            }
        }
    } else {
        let free = avail - gaps - size.iter().sum::<f32>();
        let stretch: Vec<usize> = (0..n)
            .filter(|&i| matches!(tracks[i], Track::Auto))
            .collect();
        if free > 0.0 && !stretch.is_empty() {
            let add = free / stretch.len() as f32;
            for i in stretch {
                size[i] += add;
            }
        }
    }
    size
}

fn offsets(sizes: &[f32], gap: f32) -> Vec<f32> {
    let mut at = 0.0;
    sizes
        .iter()
        .map(|s| {
            let o = at;
            at += s + gap;
            o
        })
        .collect()
}

pub fn grid(area: Rect, style: &GridStyle, items: &[GridItem]) -> Vec<Rect> {
    let ncols = style.columns.len().max(1);
    let spots = grid_place(ncols, style.rows.len(), items);
    let nrows = spots
        .iter()
        .map(|&(_, r, _, rs)| r + rs)
        .max()
        .unwrap_or(0)
        .max(style.rows.len());
    let columns: Vec<Track> = if style.columns.is_empty() {
        vec![Track::Fr(1.0)]
    } else {
        style.columns.clone()
    };
    let row_tracks: Vec<Track> = (0..nrows)
        .map(|r| style.rows.get(r).copied().unwrap_or(style.auto_row))
        .collect();

    let measure =
        |tracks: &[Track], horizontal: bool, gap: f32, avail: f32, widths: Option<&[f32]>| {
            let mut content = vec![0.0f32; tracks.len()];
            for pass_span in [false, true] {
                for (k, g) in items.iter().enumerate() {
                    let (c, r, cs, rs) = spots[k];
                    if cs == 0 || g.item.absolute.is_some() {
                        continue;
                    }
                    let (start, span) = if horizontal { (c, cs) } else { (r, rs) };
                    if (span > 1) != pass_span {
                        continue;
                    }
                    let a = g.item.axis(horizontal);
                    let known = if horizontal {
                        None
                    } else {
                        widths.map(|w| {
                            w[c..c + cs].iter().sum::<f32>() + style.gap_x * (cs - 1) as f32
                        })
                    };
                    let nat = match a.dim {
                        Dim::Px(p) => p,
                        Dim::Percent(p) => avail * p,
                        Dim::Auto => {
                            if !horizontal {
                                if let (Some(w), Some(ratio)) = (known, g.item.aspect) {
                                    w / ratio
                                } else {
                                    a.natural
                                }
                            } else {
                                a.natural
                            }
                        }
                    };
                    let need = a.clamp(nat) + a.margin;
                    if span == 1 {
                        content[start] = content[start].max(need);
                    } else {
                        let cur: f32 = content[start..start + span].iter().sum::<f32>()
                            + gap * (span - 1) as f32;
                        if need > cur {
                            let add = (need - cur) / span as f32;
                            for t in &mut content[start..start + span] {
                                *t += add;
                            }
                        }
                    }
                }
            }
            solve_tracks(tracks, &content, gap, avail)
        };

    let widths = measure(&columns, true, style.gap_x, area.w, None);
    let heights = measure(&row_tracks, false, style.gap_y, area.h, Some(&widths));
    let xs = offsets(&widths, style.gap_x);
    let ys = offsets(&heights, style.gap_y);

    items
        .iter()
        .enumerate()
        .map(|(k, g)| {
            let it = &g.item;
            if let Some(inset) = it.absolute {
                return place_absolute(area, it, &inset);
            }
            let (c, r, cs, rs) = spots[k];
            let cell_w = widths[c..c + cs].iter().sum::<f32>() + style.gap_x * (cs - 1) as f32;
            let cell_h = heights[r..r + rs].iter().sum::<f32>() + style.gap_y * (rs - 1) as f32;
            let cell = it
                .margin
                .shrink(Rect::new(area.x + xs[c], area.y + ys[r], cell_w, cell_h));
            let align = it.align.unwrap_or(style.align_items);
            let (w, x) = cell_axis(it, true, style.justify_items, cell.w, None);
            let known_w = w;
            let (h, y) = cell_axis(it, false, align, cell.h, Some(known_w));
            Rect::new(cell.x + x, cell.y + y, w, h)
        })
        .collect()
}

fn cell_axis(
    it: &Item,
    horizontal: bool,
    align: Align,
    len: f32,
    width: Option<f32>,
) -> (f32, f32) {
    let a = it.axis(horizontal);
    let derived = if !horizontal {
        match (width, it.aspect) {
            (Some(w), Some(r)) if r > 0.0 => Some(w / r),
            _ => None,
        }
    } else {
        None
    };
    let explicit = a.dim.resolve(len).or(derived);
    let size = match (explicit, align) {
        (Some(s), _) => a.clamp(s),
        (None, Align::Stretch) => a.clamp(len),
        (None, _) => a.clamp(a.natural),
    };
    (size, align_offset(align, len - size))
}
