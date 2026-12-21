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
    ContentSize,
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
        Feature::ContentSize,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dim {
    Auto,
    Px(f32),
    Percent(f32),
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
    pub justify: Option<Align>,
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
            justify: None,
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

    pub const fn justify_self(mut self, a: Align) -> Self {
        self.justify = Some(a);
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

type Tree = taffy::TaffyTree<(f32, f32)>;

fn len(v: f32) -> taffy::style::LengthPercentageAuto {
    if v.is_finite() {
        taffy::style::LengthPercentageAuto::length(v)
    } else {
        taffy::style::LengthPercentageAuto::auto()
    }
}

fn dimension(d: Dim) -> taffy::style::Dimension {
    match d {
        Dim::Auto => taffy::style::Dimension::auto(),
        Dim::Px(v) => taffy::style::Dimension::length(v),
        Dim::Percent(p) => taffy::style::Dimension::percent(p),
    }
}

fn align_items(a: Align) -> taffy::style::AlignItems {
    match a {
        Align::Start => taffy::style::AlignItems::START,
        Align::Center => taffy::style::AlignItems::CENTER,
        Align::End => taffy::style::AlignItems::END,
        Align::Stretch => taffy::style::AlignItems::STRETCH,
    }
}

fn align_content(j: Justify) -> taffy::style::AlignContent {
    match j {
        Justify::Start => taffy::style::AlignContent::FLEX_START,
        Justify::Center => taffy::style::AlignContent::CENTER,
        Justify::End => taffy::style::AlignContent::FLEX_END,
        Justify::SpaceBetween => taffy::style::AlignContent::SPACE_BETWEEN,
        Justify::SpaceAround => taffy::style::AlignContent::SPACE_AROUND,
        Justify::SpaceEvenly => taffy::style::AlignContent::SPACE_EVENLY,
    }
}

fn direction(d: Direction) -> taffy::style::FlexDirection {
    match d {
        Direction::Row => taffy::style::FlexDirection::Row,
        Direction::RowReverse => taffy::style::FlexDirection::RowReverse,
        Direction::Column => taffy::style::FlexDirection::Column,
        Direction::ColumnReverse => taffy::style::FlexDirection::ColumnReverse,
    }
}

fn item_style(item: &Item) -> taffy::style::Style {
    use taffy::geometry::{Rect as Sides, Size};
    use taffy::style::{LengthPercentageAuto as Lpa, Position};
    let mut s = taffy::style::Style {
        size: Size {
            width: dimension(item.width),
            height: dimension(item.height),
        },
        min_size: Size {
            width: len(item.min.0),
            height: len(item.min.1),
        },
        max_size: Size {
            width: len(item.max.0),
            height: len(item.max.1),
        },
        flex_grow: item.grow,
        flex_shrink: item.shrink,
        margin: Sides {
            left: Lpa::length(item.margin.left),
            right: Lpa::length(item.margin.right),
            top: Lpa::length(item.margin.top),
            bottom: Lpa::length(item.margin.bottom),
        },
        aspect_ratio: item.aspect,
        align_self: item.align.map(align_items),
        justify_self: item.align.map(align_items),
        ..taffy::style::Style::default()
    };
    if let Some(inset) = item.absolute {
        let side = |v: Option<f32>| v.map_or(Lpa::auto(), Lpa::length);
        s.position = Position::Absolute;
        s.inset = Sides {
            left: side(inset.left),
            right: side(inset.right),
            top: side(inset.top),
            bottom: side(inset.bottom),
        };
    }
    s
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: Option<f32>,
    pub h: Option<f32>,
}

impl Area {
    pub const fn fit(x: f32, y: f32, w: Option<f32>, h: Option<f32>) -> Self {
        Self { x, y, w, h }
    }
}

impl From<Rect> for Area {
    fn from(r: Rect) -> Self {
        Self {
            x: r.x,
            y: r.y,
            w: Some(r.w),
            h: Some(r.h),
        }
    }
}

fn solve(
    area: Area,
    root: taffy::style::Style,
    children: &[(taffy::style::Style, (f32, f32))],
) -> (Vec<Rect>, (f32, f32)) {
    use taffy::geometry::Size;
    use taffy::style::{AvailableSpace, Dimension};
    let mut tree = Tree::with_capacity(children.len() + 1);
    tree.disable_rounding();
    let ids: Vec<_> = children
        .iter()
        .map(|(style, natural)| {
            tree.new_leaf_with_context(style.clone(), *natural)
                .expect("leaf")
        })
        .collect();
    let mut root = root;
    root.size = Size {
        width: area.w.map_or(Dimension::auto(), Dimension::length),
        height: area.h.map_or(Dimension::auto(), Dimension::length),
    };
    let root_id = tree.new_with_children(root, &ids).expect("root");
    tree.compute_layout_with_measure(
        root_id,
        Size {
            width: area
                .w
                .map_or(AvailableSpace::MaxContent, AvailableSpace::Definite),
            height: area
                .h
                .map_or(AvailableSpace::MaxContent, AvailableSpace::Definite),
        },
        |inputs, _, natural, style| {
            let natural = natural.copied().unwrap_or((0.0, 0.0));
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, _| Size {
                    width: known.width.unwrap_or(natural.0),
                    height: known.height.unwrap_or(natural.1),
                },
            )
        },
    )
    .expect("layout");
    let root_size = tree.layout(root_id).expect("layout of root").size;
    let rects = ids
        .iter()
        .map(|id| {
            let l = tree.layout(*id).expect("layout of leaf");
            Rect::new(
                area.x + l.location.x,
                area.y + l.location.y,
                l.size.width,
                l.size.height,
            )
        })
        .collect();
    (rects, (root_size.width, root_size.height))
}

pub fn flex(area: Rect, style: &FlexStyle, items: &[Item]) -> Vec<Rect> {
    flex_fit(area.into(), style, items).0
}

#[derive(Clone, Debug)]
pub struct Memo<K, V> {
    slot: Option<(K, V)>,
}

impl<K, V> Default for Memo<K, V> {
    fn default() -> Self {
        Self { slot: None }
    }
}

impl<K: PartialEq, V> Memo<K, V> {
    pub fn get(&mut self, key: K, solve: impl FnOnce(&K) -> V) -> &V {
        if self.slot.as_ref().is_none_or(|(k, _)| *k != key) {
            let value = solve(&key);
            self.slot = Some((key, value));
        }
        &self.slot.as_ref().expect("memo filled").1
    }
}

pub fn content_size(style: &FlexStyle, items: &[Item], main: Option<f32>) -> (f32, f32) {
    let horizontal = matches!(style.direction, Direction::Row | Direction::RowReverse);
    let (w, h) = if horizontal {
        (main, None)
    } else {
        (None, main)
    };
    let area = Area {
        x: 0.0,
        y: 0.0,
        w,
        h,
    };
    flex_fit(area, style, items).1
}

pub fn flex_fit(area: Area, style: &FlexStyle, items: &[Item]) -> (Vec<Rect>, (f32, f32)) {
    use taffy::geometry::Size;
    use taffy::style::{Display, FlexWrap, LengthPercentage};
    let horizontal = matches!(style.direction, Direction::Row | Direction::RowReverse);
    let (column_gap, row_gap) = if horizontal {
        (style.gap_main, style.gap_cross)
    } else {
        (style.gap_cross, style.gap_main)
    };
    let root = taffy::style::Style {
        display: Display::Flex,
        flex_direction: direction(style.direction),
        flex_wrap: if style.wrap {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        gap: Size {
            width: LengthPercentage::length(column_gap),
            height: LengthPercentage::length(row_gap),
        },
        justify_content: align_content(style.justify),
        align_items: align_items(style.align_items),
        align_content: if style.align_content_stretch {
            taffy::style::AlignContent::STRETCH
        } else {
            align_content(style.align_content)
        },
        ..taffy::style::Style::default()
    };
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| items[i].order);
    let children: Vec<_> = order
        .iter()
        .map(|&i| (item_style(&items[i]), items[i].natural))
        .collect();
    let (placed, size) = solve(area, root, &children);
    let mut out = vec![Rect::default(); items.len()];
    for (slot, rect) in order.into_iter().zip(placed) {
        out[slot] = rect;
    }
    (out, size)
}

fn track(t: Track) -> taffy::style::TrackSizingFunction {
    use taffy::style::{MaxTrackSizingFunction as Max, MinTrackSizingFunction as Min};
    match t {
        Track::Px(p) => taffy::style_helpers::length(p),
        Track::Fr(f) => taffy::style_helpers::fr(f),
        Track::Auto => taffy::style_helpers::auto(),
        Track::MinMax(lo, hi) => taffy::style_helpers::minmax(Min::length(lo), Max::length(hi)),
        Track::MinFr(lo, f) => taffy::style_helpers::minmax(Min::length(lo), Max::fr(f)),
    }
}

fn template(tracks: &[Track]) -> Vec<taffy::style::GridTemplateComponent<String>> {
    tracks
        .iter()
        .map(|t| taffy::style::GridTemplateComponent::Single(track(*t)))
        .collect()
}

pub fn grid(area: Rect, style: &GridStyle, items: &[GridItem]) -> Vec<Rect> {
    grid_fit(area.into(), style, items).0
}

pub fn grid_fit(area: Area, style: &GridStyle, items: &[GridItem]) -> (Vec<Rect>, (f32, f32)) {
    use taffy::geometry::{Line, Size};
    use taffy::style::{Display, GridPlacement, LengthPercentage};
    let root = taffy::style::Style {
        display: Display::Grid,
        grid_template_columns: template(&style.columns),
        grid_template_rows: template(&style.rows),
        grid_auto_rows: vec![track(style.auto_row)],
        gap: Size {
            width: LengthPercentage::length(style.gap_x),
            height: LengthPercentage::length(style.gap_y),
        },
        justify_items: align_items(style.justify_items),
        align_items: align_items(style.align_items),
        ..taffy::style::Style::default()
    };
    let axis = |at: Option<usize>, span: usize| Line {
        start: at.map_or(GridPlacement::Auto, |i| {
            taffy::style_helpers::line(i as i16 + 1)
        }),
        end: taffy::style_helpers::span(span.max(1) as u16),
    };
    let children: Vec<_> = items
        .iter()
        .map(|g| {
            let mut s = item_style(&g.item);
            s.justify_self = g.item.justify.map(align_items);
            s.grid_column = axis(g.at.col, g.at.col_span);
            s.grid_row = axis(g.at.row, g.at.row_span);
            (s, g.item.natural)
        })
        .collect();
    solve(area, root, &children)
}
