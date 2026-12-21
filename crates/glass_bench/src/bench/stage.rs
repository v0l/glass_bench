use glass_bench_core::focus::{FocusGrid, Key, RowSpec};
use glass_bench_core::input::{Command, Point};
use glass_bench_core::{Color, Rect, Scale, flow};
use glass_bench_render::{Painter, Renderer, TextStyle};
use glass_bench_ui::{
    CardArt, CardLook, ColumnWidth, FocusAnim, ListMetrics, ListView, Overflow, ScrollState,
    Segment, SegmentWidth, SegmentedConfig, SegmentedState, Skin, SliderLayout, SliderSpec,
    SliderState, SliderTokens, StepperLayout, StepperState, Theme, blur_ramp, button, card,
    column_rects, glass, layout_segments, list_view,
    measure_segments, message, pill, segmented_control, skeleton_row, slider, slider_layout,
    stepper, stepper_layout, tab_bar, toast,
};

use super::cli::ScenarioKind;
use super::images::ImagePool;
use super::ramp::Load;

const TABS: [&str; 5] = ["Search", "Home", "Library", "Live", "Settings"];
const FOCUS_KEYS: [Key; 12] = [
    Key::Right,
    Key::Right,
    Key::Down,
    Key::Right,
    Key::Select,
    Key::Down,
    Key::Left,
    Key::Down,
    Key::Right,
    Key::Up,
    Key::Up,
    Key::Up,
];
const TAB_KEYS: [Key; 7] = [
    Key::Right,
    Key::Select,
    Key::Right,
    Key::Select,
    Key::Down,
    Key::Right,
    Key::Up,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Issued {
    pub keys: u64,
    pub scrolls: u64,
    pub presses: u64,
    pub drags: u64,
    pub releases: u64,
    pub flings: u64,
}

pub fn fold(h: u64, v: f32) -> u64 {
    (h ^ v.to_bits() as u64).wrapping_mul(0x100_0000_01b3)
}

pub(crate) fn hue(i: usize, seed: f32) -> Color {
    let a = i as f32 * 0.61 + seed;
    Color::new(
        0.5 + 0.4 * a.sin(),
        0.5 + 0.4 * (a + 2.1).sin(),
        0.5 + 0.4 * (a + 4.2).sin(),
        1.0,
    )
}

fn scene(dw: f32, dh: f32, factor: f32) -> Painter {
    let mut p = Painter::new(dw * factor, dh * factor);
    p.push_scale_about(0.0, 0.0, factor);
    p
}

pub(crate) fn backdrop(p: &mut Painter, skin: &Skin, w: f32, h: f32) {
    let th = skin.theme;
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    p.gradient(
        Rect::new(0.0, 0.0, w, h),
        0.0,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
}

fn grid_cells(n: usize, area: Rect) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let cols = ((n as f32 * area.w / area.h.max(1.0)).sqrt().ceil() as usize).max(1);
    let rows = n.div_ceil(cols);
    let style = flow::GridStyle::new(flow::repeat(cols, flow::Track::MinFr(0.0, 1.0)))
        .rows(flow::repeat(rows, flow::Track::MinFr(0.0, 1.0)));
    let cells = vec![flow::GridItem::new(flow::Item::auto(0.0, 0.0), flow::Placement::auto()); n];
    flow::grid(area, &style, &cells)
}

#[derive(Default)]
struct Cells(flow::Memo<(usize, Rect), Vec<Rect>>);

impl Cells {
    fn get(&mut self, n: usize, area: Rect) -> &[Rect] {
        self.0.get((n, area), |&(n, area)| grid_cells(n, area))
    }
}

fn control_column(t: &SliderTokens) -> (SliderLayout, StepperLayout) {
    let rows = flow::flex(
        Rect::new(60.0, 400.0, 900.0, 136.0),
        &flow::FlexStyle::column().gap(24.0),
        &[flow::Item::auto(0.0, 56.0), flow::Item::auto(0.0, 56.0)],
    );
    (slider_layout(t, rows[0]), stepper_layout(t, rows[1]))
}

struct Widgets {
    grid: FocusGrid,
    anim: FocusAnim,
    slider: SliderState,
    stepper: StepperState,
    seg: SegmentedState,
    tab: usize,
    toast: f32,
    controls: flow::Memo<SliderTokens, (SliderLayout, StepperLayout)>,
    cards: flow::Memo<f32, Vec<Rect>>,
}

impl Widgets {
    fn new(theme: &Theme) -> Widgets {
        Widgets {
            grid: FocusGrid::new(vec![
                RowSpec::bar(TABS.len()),
                RowSpec::strip(3),
                RowSpec::bar(6),
            ]),
            anim: FocusAnim::themed(theme),
            slider: SliderState::new(theme, SliderSpec::new(0.0, 100.0, 10.0), 40.0),
            stepper: StepperState::new(theme, SliderSpec::new(16.0, 30.0, 0.5), 21.5),
            seg: SegmentedState::new(theme, 6, 0),
            tab: 1,
            toast: 0.0,
            controls: flow::Memo::default(),
            cards: flow::Memo::default(),
        }
    }

    fn step(&mut self, theme: &Theme, frame: u64, per_key: u64, dt: f32, issued: &mut Issued) {
        if frame.is_multiple_of(per_key) {
            let n = frame / per_key;
            let key = FOCUS_KEYS[n as usize % FOCUS_KEYS.len()];
            issued.keys += 1;
            if self.grid.focus().row == 2 {
                self.seg.key(&mut self.grid, 2, key);
            } else {
                let a = self.grid.press(key);
                if a == glass_bench_core::focus::Action::Select && self.grid.focus().row == 0 {
                    self.tab = self.grid.focus().col;
                }
            }
            self.anim.moved_to(self.grid.focus());
            self.anim.sync(&self.grid, false);
            let f = self.grid.focus();
            self.seg.sync_focus((f.row == 2).then_some(f.col));
            let (l, sl) = *self.controls.get(theme.slider, control_column);
            let dir = if n % 4 < 2 { Key::Right } else { Key::Left };
            self.slider.apply(&Command::Key(dir, true), &l);
            self.stepper.apply(&Command::Key(dir, true), &sl);
            self.toast = 1.0;
        }
        self.toast = (self.toast - dt * 0.5).max(0.0);
        self.anim.step(dt, false);
        self.seg.step(dt);
        self.slider.step(dt);
        self.stepper.step(dt);
    }

    fn digest(&self) -> u64 {
        let f = self.grid.focus();
        let mut h = fold(0xcbf2_9ce4_8422_2325, f.row as f32);
        h = fold(h, f.col as f32);
        h = fold(h, self.tab as f32);
        h = fold(h, self.slider.value());
        h = fold(h, self.stepper.value());
        fold(h, self.seg.selected() as f32)
    }

    fn paint(
        &mut self,
        r: &mut Renderer,
        skin: &Skin,
        dw: f32,
        dh: f32,
        clock: f32,
        f: f32,
    ) -> Painter {
        let th = skin.theme;
        let mut p = scene(dw, dh, f);
        backdrop(&mut p, skin, dw, dh);
        p.snapshot_backdrop();
        glass(
            &mut p,
            skin,
            Rect::new(40.0, 24.0, dw - 80.0, 88.0),
            th.radii.panel,
            0.15,
        );
        let focus_row = (self.grid.focus().row == 0).then_some(0);
        tab_bar(
            r, &mut p, skin, &TABS, &self.anim, focus_row, 60.0, 30.0, self.tab,
        );
        let mut x = 60.0;
        for (i, (label, primary)) in [("Play", true), ("More info", false), ("Share", false)]
            .into_iter()
            .enumerate()
        {
            let focus = self.anim.amt(1, i);
            let shine = self.anim.shine_at(1, i, false);
            x += button(
                r, &mut p, skin, label, x, 150.0, focus, shine, primary, th.accent,
            ) + 30.0;
        }
        let mut px = x + 40.0;
        for (i, label) in ["4K", "HDR10", "Atmos", "5.1"].iter().enumerate() {
            px += pill(r, &mut p, skin, px, 150.0, 44.0, label, i == 0) + th.spacing.pill_gap;
        }
        let segs = [
            Segment::new("All").count(120),
            Segment::new("Controls").count(34),
            Segment::new("Sensors").count(8),
            Segment::new("Down").count(2),
            Segment::new("Offline").count(0),
            Segment::new("Archived").count(1100),
        ];
        let cfg = SegmentedConfig {
            overflow: Overflow::Wrap,
            width: SegmentWidth::Content,
            ..Default::default()
        };
        let m = measure_segments(r, skin, &segs, &cfg);
        let l = layout_segments(
            &th.segmented,
            &m,
            Rect::new(60.0, 260.0, dw - 120.0, 0.0),
            &cfg,
        );
        self.seg.fit(&l);
        segmented_control(&mut p, skin, &segs, &l, &self.seg);
        let (sl, st) = *self.controls.get(th.slider, control_column);
        slider(&mut p, skin, &sl, &self.slider, 1.0, "Volume");
        stepper(&mut p, skin, &st, &self.stepper, 0.0, "Size");
        let mut ty = 580.0;
        let samples = [
            (14.0, "Small caption text 0123456789"),
            (22.0, "Body text with accents: cafe, naive, Zurich"),
            (34.0, "Привет мир, Ελληνικά, 日本語のテキスト"),
            (56.0, "Heading text"),
            (84.0, "Big 4K"),
        ];
        for (size, text) in samples {
            p.text(
                60.0,
                ty,
                text,
                TextStyle::new(size, th.type_scale.medium, skin.paper(0.9))
                    .width(dw * 0.5)
                    .lines(1),
            );
            ty += size * 1.3;
        }
        let cards = self.cards.get(dw, |&dw| {
            flow::grid(
                Rect::new(dw * 0.55, 580.0, 520.0, 340.0),
                &flow::GridStyle::new(flow::repeat(2, flow::Track::Px(250.0)))
                    .rows(flow::repeat(2, flow::Track::Px(150.0)))
                    .gap(20.0, 40.0),
                &[flow::GridItem::new(flow::Item::auto(0.0, 0.0), flow::Placement::auto()); 4],
            )
        });
        for (i, &rect) in cards.iter().enumerate() {
            let art = CardArt {
                title: "Sample card",
                from: hue(i, 0.3),
                to: hue(i + 3, 1.0),
                image: None,
                progress: Some(0.2 + 0.2 * i as f32),
                tag: Some("NEW"),
                tag_fill: None,
                note: None,
            };
            let look = CardLook::new(skin, if i == 0 { 1.0 } else { 0.0 });
            card(r, &mut p, skin, rect, &art, &look, clock, &mut |_, _| {});
        }
        skeleton_row(
            &mut p,
            skin,
            60.0,
            dh - 170.0,
            240.0,
            100.0,
            260.0,
            6,
            clock,
        );
        message(
            &mut p,
            skin,
            dw * 0.55,
            290.0,
            "Nothing here yet",
            "Add a source to see it",
        );
        blur_ramp(&mut p, Rect::new(0.0, dh - 60.0, dw, 60.0), 4);
        toast(
            r,
            &mut p,
            skin,
            Rect::new(0.0, 0.0, dw, dh),
            "Saved to library",
            self.toast,
        );
        p
    }
}

#[derive(Default)]
struct Drag {
    last: Option<Point>,
    velocity: f32,
}

struct Scroll {
    big: bool,
    metrics: ListMetrics,
    scroll: ScrollState,
    grid: FocusGrid,
    rail: ScrollState,
    list_drag: Drag,
    rail_drag: Drag,
    list_area: Rect,
    rail_area: Rect,
}

const RAIL_PITCH: f32 = 260.0;
const RAIL_COUNT: usize = 400;

impl Scroll {
    fn new(theme: &Theme, big: bool, dw: f32, dh: f32) -> Scroll {
        let count = if big { 100_000 } else { 1100 };
        let metrics = ListMetrics::new(count, 40.0, 2.0, 2);
        let list_area = Rect::new(60.0, 110.0, dw - 120.0, dh - 330.0);
        let rail_area = Rect::new(60.0, dh - 200.0, dw - 120.0, 170.0);
        let mut scroll = ScrollState::new(theme);
        scroll.set_extent(metrics.content_height(), list_area.h);
        let mut rail = ScrollState::new(theme);
        rail.set_extent(RAIL_COUNT as f32 * RAIL_PITCH, rail_area.w);
        Scroll {
            big,
            metrics,
            scroll,
            grid: FocusGrid::new((0..count).map(|_| RowSpec::strip(1)).collect()),
            rail,
            list_drag: Drag::default(),
            rail_drag: Drag::default(),
            list_area,
            rail_area,
        }
    }

    fn drag_command(scroll: &mut ScrollState, d: &mut Drag, cmd: &Command, dt: f32, axis_x: bool) {
        let pick = |p: &Point| if axis_x { p.x } else { p.y };
        match cmd {
            Command::Press { at, .. } => {
                d.last = Some(*at);
                d.velocity = 0.0;
            }
            Command::Drag(at) => {
                if let Some(last) = d.last {
                    let delta = pick(&last) - pick(at);
                    scroll.scroll_by(delta);
                    d.velocity = delta / dt.max(1e-4);
                }
                d.last = Some(*at);
            }
            Command::Release { .. } if d.last.take().is_some() => scroll.fling(d.velocity),
            _ => {}
        }
    }

    fn step(&mut self, frame: u64, per: u64, dt: f32, issued: &mut Issued) {
        let q = (per / 4).max(1);
        let cycle = frame / per;
        let lf = frame % per;
        let seg = lf / q;
        let first = lf.is_multiple_of(q);
        let dir = if cycle.is_multiple_of(2) { 1.0 } else { -1.0 };
        let in_list = Point {
            x: self.list_area.x + 20.0,
            y: self.list_area.y + 40.0,
        };
        let in_rail = Point {
            x: self.rail_area.x + 20.0,
            y: self.rail_area.y + 40.0,
        };
        match seg {
            0 => {
                let cmd = Command::Scroll {
                    at: in_list,
                    dx: 0.0,
                    dy: 90.0 * dir,
                    touch: false,
                };
                self.scroll.apply(&cmd, self.list_area);
                let cmd = Command::Scroll {
                    at: in_rail,
                    dx: 0.0,
                    dy: 90.0 * dir,
                    touch: false,
                };
                self.rail.apply(&cmd, self.rail_area);
                issued.scrolls += 2;
            }
            1 if first => {
                let boost = if self.big { 60.0 } else { 1.0 };
                self.scroll.fling(5000.0 * dir * boost);
                self.rail.fling(3000.0 * dir);
                issued.flings += 2;
            }
            2 => {
                let k = (lf - 2 * q) as f32;
                let (ly, rx) = (in_list.y - 14.0 * k * dir, in_rail.x - 14.0 * k * dir);
                let cmds = [
                    (
                        first,
                        Command::Press {
                            at: in_list,
                            clicks: 1,
                        },
                        true,
                    ),
                    (
                        first,
                        Command::Press {
                            at: in_rail,
                            clicks: 1,
                        },
                        false,
                    ),
                    (
                        false,
                        Command::Drag(Point {
                            x: in_list.x,
                            y: ly,
                        }),
                        true,
                    ),
                    (
                        false,
                        Command::Drag(Point {
                            x: rx,
                            y: in_rail.y,
                        }),
                        false,
                    ),
                ];
                for (is_press, cmd, list) in cmds {
                    let is_drag = matches!(cmd, Command::Drag(_));
                    if (is_press && matches!(cmd, Command::Press { .. })) || (is_drag && !first) {
                        let (s, d) = if list {
                            (&mut self.scroll, &mut self.list_drag)
                        } else {
                            (&mut self.rail, &mut self.rail_drag)
                        };
                        Self::drag_command(s, d, &cmd, dt, !list);
                        if is_drag {
                            issued.drags += 1;
                        } else {
                            issued.presses += 1;
                        }
                    }
                }
            }
            3 => {
                if first {
                    let rel = Command::Release { at: in_list };
                    Self::drag_command(&mut self.scroll, &mut self.list_drag, &rel, dt, false);
                    Self::drag_command(&mut self.rail, &mut self.rail_drag, &rel, dt, true);
                    issued.releases += 2;
                }
                if lf.is_multiple_of(3) {
                    let key = if dir > 0.0 { Key::Down } else { Key::Up };
                    self.grid.press(key);
                    issued.keys += 1;
                    self.scroll
                        .follow_focus(&self.metrics, &self.grid, self.list_area.h, 8.0);
                }
            }
            _ => {}
        }
        self.scroll.step(dt);
        self.rail.step(dt);
    }

    fn digest(&self) -> u64 {
        let mut h = fold(0xcbf2_9ce4_8422_2325, self.scroll.offset());
        h = fold(h, self.rail.offset());
        h = fold(h, self.grid.focus().row as f32);
        fold(h, self.big as u8 as f32)
    }

    fn paint(
        &self,
        r: &mut Renderer,
        skin: &Skin,
        dw: f32,
        dh: f32,
        clock: f32,
        f: f32,
    ) -> Painter {
        let th = skin.theme;
        let mut p = scene(dw, dh, f);
        backdrop(&mut p, skin, dw, dh);
        let cols = [
            ColumnWidth::Fixed(90.0),
            ColumnWidth::Flex(2.0),
            ColumnWidth::Flex(1.0),
            ColumnWidth::Fixed(100.0),
        ];
        let size = 15.0;
        let head = Rect::new(self.list_area.x, 60.0, self.list_area.w, 40.0);
        for (c, label) in column_rects(head, &cols, th.list.cell_pad, th.list.cell_gap)
            .iter()
            .zip(["No", "Device", "Room", "State"])
        {
            p.text(
                c.x,
                c.y + 8.0,
                label,
                TextStyle::new(size, th.type_scale.bold, skin.paper(0.55)).width(c.w),
            );
        }
        let focus = self.grid.focus().row;
        let view = ListView {
            area: self.list_area,
            metrics: self.metrics,
            columns: &cols,
            focus: Some((focus, 1.0)),
            selected: None,
            loading: None,
        };
        let rooms = ["Kitchen", "Hall", "Garage", "Study", "Attic"];
        let states = ["On", "Off", "Idle"];
        list_view(&mut p, skin, &view, &self.scroll, |p, row| {
            let strings = [
                format!("{:06}", row.index + 1),
                format!("Sensor {}", row.index + 1),
                rooms[row.index % rooms.len()].to_string(),
                states[row.index % states.len()].to_string(),
            ];
            let ink = skin.txt(0.6 + 0.4 * row.focus).mix(th.ink, row.focus);
            for (c, text) in row.cells.iter().zip(strings.iter()) {
                p.text(
                    c.x,
                    c.y + 8.0,
                    text,
                    TextStyle::new(size, th.type_scale.medium, ink)
                        .width(c.w)
                        .lines(1),
                );
            }
        });
        p.push_clip(self.rail_area);
        let first = (self.rail.offset() / RAIL_PITCH) as usize;
        let mut i = first;
        loop {
            let x = self.rail_area.x + i as f32 * RAIL_PITCH - self.rail.offset();
            if x > self.rail_area.right() || i >= RAIL_COUNT {
                break;
            }
            let rect = Rect::new(x, self.rail_area.y + 10.0, 240.0, 150.0);
            let art = CardArt {
                title: "Tile",
                from: hue(i, 0.0),
                to: hue(i + 2, 1.0),
                image: None,
                progress: None,
                tag: None,
                tag_fill: None,
                note: None,
            };
            let look = CardLook::new(skin, 0.0);
            card(r, &mut p, skin, rect, &art, &look, clock, &mut |_, _| {});
            i += 1;
        }
        p.pop_clip();
        p
    }
}

struct Tabs {
    grid: FocusGrid,
    anim: FocusAnim,
    page: usize,
    fade: glass_bench_core::motion::Crossfade,
    saved: [usize; 5],
    switches: u64,
    cells: flow::Memo<f32, Vec<Rect>>,
}

impl Tabs {
    fn new(theme: &Theme) -> Tabs {
        let mut fade = glass_bench_core::motion::Crossfade::new();
        fade.show(1, false);
        Tabs {
            grid: FocusGrid::new(vec![RowSpec::bar(TABS.len()), RowSpec::strip(8)]),
            anim: FocusAnim::themed(theme),
            page: 1,
            fade,
            saved: [0; 5],
            switches: 0,
            cells: flow::Memo::default(),
        }
    }

    fn step(&mut self, frame: u64, dt: f32, issued: &mut Issued) {
        let key = TAB_KEYS[frame as usize % TAB_KEYS.len()];
        issued.keys += 1;
        let before = self.grid.focus();
        let action = self.grid.press(key);
        if action == glass_bench_core::focus::Action::Select && before.row == 0 {
            let next = before.col;
            if next != self.page {
                self.saved[self.page] = self.grid.remembered(1);
                self.grid.set_remembered(1, self.saved[next]);
                self.page = next;
                self.switches += 1;
                self.fade.show(next as u64, false);
            }
        }
        self.anim.moved_to(self.grid.focus());
        self.anim.sync(&self.grid, false);
        self.anim.step(dt, false);
        self.fade.step(dt);
    }

    fn digest(&self) -> u64 {
        let f = self.grid.focus();
        let mut h = fold(0xcbf2_9ce4_8422_2325, f.row as f32);
        h = fold(h, f.col as f32);
        h = fold(h, self.page as f32);
        h = fold(h, self.switches as f32);
        fold(h, self.fade.mix())
    }

    fn page_cards(
        &mut self,
        r: &mut Renderer,
        p: &mut Painter,
        skin: &Skin,
        (page, alpha): (usize, f32),
        dw: f32,
        clock: f32,
    ) {
        p.push_alpha(alpha);
        let cells = self.cells.get(dw, |&dw| {
            flow::grid(
                Rect::new(60.0, 180.0, dw - 120.0, 740.0),
                &flow::GridStyle::new(flow::repeat(8, flow::Track::MinFr(0.0, 1.0)))
                    .rows(flow::repeat(3, flow::Track::Px(220.0)))
                    .gap(0.0, 40.0),
                &[flow::GridItem::new(
                    flow::Item::auto(0.0, 0.0).margin(flow::Edges {
                        right: 12.0,
                        ..flow::Edges::all(0.0)
                    }),
                    flow::Placement::auto(),
                ); 24],
            )
        });
        for row in 0..3 {
            for col in 0..8 {
                let i = page * 100 + row * 8 + col;
                let rect = cells[row * 8 + col];
                let art = CardArt {
                    title: "Item",
                    from: hue(i, page as f32),
                    to: hue(i + 3, 2.0),
                    image: None,
                    progress: None,
                    tag: None,
                    tag_fill: None,
                    note: None,
                };
                let focus =
                    if self.grid.focus().row == 1 && row == 0 && self.grid.focus().col == col {
                        1.0
                    } else {
                        0.0
                    };
                card(
                    r,
                    p,
                    skin,
                    rect,
                    &art,
                    &CardLook::new(skin, focus),
                    clock,
                    &mut |_, _| {},
                );
            }
        }
        p.pop_alpha();
    }

    fn paint(
        &mut self,
        r: &mut Renderer,
        skin: &Skin,
        dw: f32,
        dh: f32,
        clock: f32,
        f: f32,
    ) -> Painter {
        let th = skin.theme;
        let mut p = scene(dw, dh, f);
        backdrop(&mut p, skin, dw, dh);
        p.snapshot_backdrop();
        glass(
            &mut p,
            skin,
            Rect::new(40.0, 24.0, dw - 80.0, 88.0),
            th.radii.panel,
            0.15,
        );
        let focus_row = (self.grid.focus().row == 0).then_some(0);
        tab_bar(
            r, &mut p, skin, &TABS, &self.anim, focus_row, 60.0, 30.0, self.page,
        );
        let mix = self.fade.mix();
        if let Some(from) = self.fade.from {
            self.page_cards(r, &mut p, skin, (from as usize, 1.0 - mix), dw, clock);
        }
        self.page_cards(r, &mut p, skin, (self.page, mix), dw, clock);
        p
    }
}

struct Fx;

impl Fx {
    fn paint(skin: &Skin, w: f32, h: f32, clock: f32) -> Painter {
        let th = skin.theme;
        let mut p = Painter::new(w, h);
        backdrop(&mut p, skin, w, h);
        let u = h / 1080.0;
        for i in 0..48 {
            let a = clock * 0.4 + i as f32 * 0.7;
            let rect = Rect::new(
                w * (0.5 + 0.45 * (a * 0.9).sin()) - 90.0 * u,
                h * (0.5 + 0.45 * (a * 0.7).cos()) - 60.0 * u,
                180.0 * u,
                120.0 * u,
            );
            p.shadow(
                rect,
                20.0 * u,
                36.0 * u,
                Color::BLACK.alpha(0.5),
                0.0,
                10.0 * u,
            );
            p.gradient(
                rect,
                20.0 * u,
                hue(i, 0.0),
                hue(i + 2, 1.0),
                45.0 + i as f32 * 7.0,
            );
            p.glow(rect, 20.0 * u, 28.0 * u, hue(i, 2.0).alpha(0.6));
            p.ring(rect, 20.0 * u, 3.0 * u, Color::WHITE.alpha(0.7));
            if i % 6 == 0 {
                p.radial(
                    rect.inflate(30.0 * u),
                    40.0 * u,
                    th.accent.alpha(0.4),
                    Color::TRANSPARENT,
                );
            }
        }
        p.snapshot_backdrop();
        for i in 0..14 {
            let a = clock * 0.25 + i as f32;
            let rect = Rect::new(
                w * (0.06 + 0.08 * (i % 5) as f32 * 2.2) + 30.0 * u * a.sin(),
                h * (0.08 + 0.3 * (i / 5) as f32) + 20.0 * u * a.cos(),
                w * 0.2,
                h * 0.22,
            );
            glass(&mut p, skin, rect, th.radii.panel * u, 0.2);
            p.text(
                rect.x + 24.0 * u,
                rect.y + 24.0 * u,
                "Frosted panel",
                TextStyle::new(28.0 * u, th.type_scale.bold, skin.paper(0.95))
                    .width(rect.w - 48.0 * u),
            );
        }
        blur_ramp(&mut p, Rect::new(0.0, h - 120.0 * u, w, 120.0 * u), 4);
        p
    }
}

pub struct Stage {
    pub kind: ScenarioKind,
    pub skin: Skin,
    pub issued: Issued,
    pub dt: f32,
    pub clock: f32,
    pub frame: u64,
    pub load: Load,
    pub scene: usize,
    w: f32,
    h: f32,
    sc: Scale,
    widgets: Widgets,
    scroll: Option<Scroll>,
    tabs: Tabs,
    pub pool: ImagePool,
    cells: [Cells; 4],
}

impl Stage {
    pub fn new(kind: ScenarioKind, theme: Theme, w: u32, h: u32, hz: f32) -> Stage {
        let (w, h) = (w as f32, h as f32);
        let sc = Scale::fit(w, h, 1080.0, 1500.0);
        Stage {
            kind,
            skin: Skin::new(theme),
            issued: Issued::default(),
            dt: 1.0 / hz.max(1.0),
            clock: 0.0,
            frame: 0,
            load: Load::step(1),
            scene: 0,
            w,
            h,
            sc,
            widgets: Widgets::new(&theme),
            scroll: None,
            tabs: Tabs::new(&theme),
            pool: ImagePool::new(),
            cells: Default::default(),
        }
    }

    fn per(&self, seconds: f32) -> u64 {
        ((seconds / self.dt).round() as u64).max(1)
    }

    pub fn step(&mut self) {
        let th = self.skin.theme;
        let (dw, dh) = (self.sc.width_dp, self.sc.height_dp);
        let dt = self.dt;
        let frame = self.frame;
        match self.kind {
            ScenarioKind::Widgets => {
                let per_key = self.per(0.2);
                self.widgets.step(&th, frame, per_key, dt, &mut self.issued);
            }
            ScenarioKind::Scroll => {
                let per = self.per(4.0);
                let big = (self.clock / 8.0) as u64 % 2 == 1;
                if self.scroll.as_ref().map(|s| s.big) != Some(big) {
                    self.scroll = Some(Scroll::new(&th, big, dw, dh));
                }
                if let Some(s) = self.scroll.as_mut() {
                    s.step(frame, per, dt, &mut self.issued);
                }
            }
            ScenarioKind::Tabs => self.tabs.step(frame, dt, &mut self.issued),
            _ => {}
        }
        self.frame += 1;
        self.clock += dt;
    }

    pub fn digest(&self) -> u64 {
        match self.kind {
            ScenarioKind::Widgets => self.widgets.digest(),
            ScenarioKind::Scroll => self.scroll.as_ref().map(Scroll::digest).unwrap_or(0),
            ScenarioKind::Tabs => self.tabs.digest(),
            _ => fold(self.frame as f32 as u64, self.clock),
        }
    }

    pub fn scroll_offset(&self) -> Option<f32> {
        self.scroll.as_ref().map(|s| s.scroll.offset())
    }

    pub fn scroll_focus(&self) -> Option<(usize, Range<usize>)> {
        let s = self.scroll.as_ref()?;
        Some((
            s.grid.focus().row,
            s.metrics.visible(s.scroll.offset(), s.list_area.h),
        ))
    }

    pub fn tab_switches(&self) -> u64 {
        self.tabs.switches
    }

    pub fn paint(&mut self, r: &mut Renderer) -> Painter {
        let skin = self.skin;
        let (dw, dh) = (self.sc.width_dp, self.sc.height_dp);
        let (w, h, clock) = (self.w, self.h, self.clock);
        let f = self.sc.factor;
        match self.kind {
            ScenarioKind::Widgets => self.widgets.paint(r, &skin, dw, dh, clock, f),
            ScenarioKind::Scroll => {
                if self.scroll.is_none() {
                    self.scroll = Some(Scroll::new(&skin.theme, false, dw, dh));
                }
                let s = self.scroll.as_ref().unwrap();
                s.paint(r, &skin, dw, dh, clock, f)
            }
            ScenarioKind::Tabs => self.tabs.paint(r, &skin, dw, dh, clock, f),
            ScenarioKind::Fx => Fx::paint(&skin, w, h, clock),
            ScenarioKind::Images => self.paint_images(r),
            ScenarioKind::Ramp => self.paint_ramp(r),
            ScenarioKind::Demo => super::demo::paint(
                r,
                &mut self.pool,
                &skin,
                (w, h),
                clock,
                self.frame,
                self.scene,
            ),
        }
    }

    fn paint_images(&mut self, r: &mut Renderer) -> Painter {
        let skin = self.skin;
        let (w, h, clock) = (self.w, self.h, self.clock);
        let plan = [
            (64, 48),
            (128, 24),
            (256, 12),
            (512, 6),
            (1024, 3),
            (2048, 1),
            (4096, 1),
        ];
        self.pool.ensure(r, &plan);
        let sizes = [64, 256, 512];
        self.pool.churn(r, 2, sizes[self.frame as usize % 3], 24);
        let mut p = Painter::new(w, h);
        backdrop(&mut p, &skin, w, h);
        let live = self.pool.live().to_vec();
        let top = Rect::new(8.0, 8.0, w - 16.0, h * 0.55);
        for (cell, (tex, size)) in self.cells[0].get(live.len(), top).iter().zip(&live) {
            p.image_cover(
                *tex,
                (*size, *size),
                cell.inflate(-2.0),
                6.0,
                (0.5, 0.5),
                Color::WHITE,
            );
        }
        let tile_h = h * 0.3;
        let tile_w = tile_h * 1.5;
        let wall_y = h * 0.6;
        let offset = clock * 300.0;
        let first = (offset / tile_w) as usize;
        let mut k = first;
        while !live.is_empty() && k as f32 * tile_w - offset < w {
            let (tex, size) = live[k % live.len()];
            let rect = Rect::new(k as f32 * tile_w - offset, wall_y, tile_w - 6.0, tile_h);
            p.image_cover(tex, (size, size), rect, 8.0, (0.5, 0.5), Color::WHITE);
            k += 1;
        }
        let churned = self.pool.churned().to_vec();
        for (i, (tex, size)) in churned.iter().enumerate() {
            let rect = Rect::new(8.0 + i as f32 * 52.0, h - 56.0, 48.0, 48.0);
            p.image_cover(*tex, (*size, *size), rect, 4.0, (0.5, 0.5), Color::WHITE);
        }
        p
    }

    fn paint_ramp(&mut self, r: &mut Renderer) -> Painter {
        let skin = self.skin;
        let (w, h, clock) = (self.w, self.h, self.clock);
        let load = self.load;
        self.pool.ensure(r, &[(128, load.textures)]);
        let mut p = Painter::new(w, h);
        backdrop(&mut p, &skin, w, h);
        let area = Rect::new(0.0, 0.0, w, h);
        for (i, c) in self.cells[1].get(load.quads, area).iter().enumerate() {
            let wob = (clock * 2.0 + i as f32 * 0.37).sin() * 0.1 + 0.8;
            p.fill(
                c.inflate(-c.w * (1.0 - wob) * 0.5 - 1.0),
                3.0,
                hue(i, clock * 0.2).alpha(0.8),
            );
        }
        let live = self.pool.live().to_vec();
        for (c, (tex, size)) in self.cells[2]
            .get(live.len(), Rect::new(0.0, h * 0.5, w, h * 0.5))
            .iter()
            .zip(&live)
        {
            p.image_cover(
                *tex,
                (*size, *size),
                c.inflate(-1.0),
                4.0,
                (0.5, 0.5),
                Color::WHITE,
            );
        }
        p.snapshot_backdrop();
        let u = h / 1080.0;
        for i in 0..load.panels {
            let a = clock * 0.3 + i as f32;
            let rect = Rect::new(
                w * (0.05 + 0.9 * ((i * 37 % 100) as f32 / 100.0)) - 80.0 * u + 20.0 * u * a.sin(),
                h * (0.05 + 0.85 * ((i * 53 % 100) as f32 / 100.0)) - 50.0 * u,
                160.0 * u,
                100.0 * u,
            );
            glass(&mut p, &skin, rect, 18.0 * u, 0.2);
        }
        let runs = load.glyphs / 8;
        for (i, c) in self.cells[3].get(runs, area).iter().enumerate() {
            p.text(
                c.x,
                c.y,
                "Aa0Bb1Cc",
                TextStyle::new(
                    (c.h * 0.6).clamp(8.0, 22.0),
                    skin.theme.type_scale.medium,
                    skin.paper(0.9),
                )
                .width(c.w)
                .lines(1),
            );
            let _ = i;
        }
        p
    }
}

use std::ops::Range;

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Rect, b: Rect) -> bool {
        (a.x - b.x).abs() < 1e-3
            && (a.y - b.y).abs() < 1e-3
            && (a.w - b.w).abs() < 1e-3
            && (a.h - b.h).abs() < 1e-3
    }

    #[test]
    fn grid_cells_split_the_area_evenly_in_reading_order() {
        let area = Rect::new(8.0, 8.0, 1264.0, 396.0);
        for n in [1, 5, 24, 77] {
            let cells = grid_cells(n, area);
            let cols = ((n as f32 * area.w / area.h).sqrt().ceil() as usize).max(1);
            let rows = n.div_ceil(cols);
            let (cw, ch) = (area.w / cols as f32, area.h / rows as f32);
            for (i, c) in cells.iter().enumerate() {
                let want = Rect::new(
                    area.x + (i % cols) as f32 * cw,
                    area.y + (i / cols) as f32 * ch,
                    cw,
                    ch,
                );
                assert!(near(*c, want), "{n} {i} {c:?} != {want:?}");
            }
        }
    }

    #[test]
    fn control_column_keeps_the_slider_above_the_stepper() {
        let t = Theme::cinema().slider;
        let (s, st) = control_column(&t);
        assert!(near(s.hit, slider_layout(&t, Rect::new(60.0, 400.0, 900.0, 56.0)).hit));
        assert_eq!(
            st,
            stepper_layout(&t, Rect::new(60.0, 480.0, 900.0, 56.0))
        );
    }
}
