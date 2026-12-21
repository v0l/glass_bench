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

pub fn flex(area: Rect, _style: &FlexStyle, items: &[Item]) -> Vec<Rect> {
    vec![area; items.len()]
}

pub fn grid(area: Rect, _style: &GridStyle, items: &[GridItem]) -> Vec<Rect> {
    vec![area; items.len()]
}
