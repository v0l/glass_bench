mod common;
#[path = "../../ui/tests/themes/fixtures.rs"]
mod fixtures;
#[path = "common/menu_scene.rs"]
mod menu_scene;
#[path = "common/parts.rs"]
mod parts;
#[path = "common/rich_scene.rs"]
mod rich_scene;
#[path = "common/widgets_scene.rs"]
#[allow(dead_code)]
mod widgets_scene;

use std::path::PathBuf;
use std::sync::Arc;

use glasswork_game::anim::{Animator, Graph, Motion, Play, State};
use glasswork_game::controls::TouchStick;
use glasswork_game::glam::{Quat, Vec2 as GamePoint, Vec3};
use glasswork_game::level::Level;
use glasswork_game::particles::{Burst, Emitter};
use glasswork_game::physics::Physics;
use glasswork_game::store::{SCHEMA_VERSION, Store};
use glasswork_game::{
    Camera, FirstPerson, Follow, Orbit, Rig, Shot, Side, Subject, ThirdPerson, TopDown,
    no_collision,
};

use glasswork::core::flow::{Edges, FlexStyle, Item, flex};
use glasswork::core::input::TouchPhase;
use glasswork::core::text_field::{Edit, TextField};
use glasswork::render::gpu_timer::merge;
use glasswork::render::image_out::write_png;
use glasswork::render::request_gpu_timestamps;
use glasswork::ui::{
    CaretColour, ColumnWidth, FeedImage, FeedLayout, FeedRowSpec, FeedStack, ListMetrics, ListView,
    Overflow, ScrollState, Segment, SegmentWidth, SegmentedConfig, SegmentedState, SliderSpec,
    SliderState, StepperState, TextInputOptions, TextInputState, ToastConfig, ToastSpec,
    ToastStack, backdrop_gradient, blur_ramp, button, column_rects, feed_stack, glass,
    layout_segments, layout_toasts_broken, list_view, measure_segments, measure_toasts, message,
    pill, segmented_control, skeleton_row, slider, slider_layout, stepper, stepper_layout, tab_bar,
    text_input, text_input_layout, text_input_with, toast, toast_stack,
};
use glasswork::ui::{ChartData, ChartKind, bar_chart, chart_layout, fps_overlay, line_chart};
use glasswork::ui::{MeterLayout, spectrum_bars};
use glasswork::{
    Color, FocusAnim, Gpu, Key, Painter, Rect, Renderer, Scale, Skin, TextStyle, Theme,
};

const TABS: [&str; 5] = ["Search", "Home", "Movies", "Shows", "Settings"];

fn gallery(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let mut p = Painter::new(w, h);
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    p.push_scale_about(0.0, 0.0, sc.factor);
    p.snapshot_backdrop();
    glass(
        &mut p,
        skin,
        Rect::new(96.0, 44.0, 1180.0, 88.0),
        th.radii.panel,
        0.15,
    );
    let mut anim = FocusAnim::new();
    anim.step(0.0, true);
    let mut cache =
        glasswork::ui::TextureCache::new(r.gpu.device.limits().max_buffer_size as usize);
    let swatch = [200u8; 8 * 8 * 4];
    if let Some(t) = cache.insert(r, 1, 8, 8, &swatch) {
        p.image(
            t.id,
            Rect::new(1180.0, 150.0, 96.0, 54.0),
            8.0,
            Rect::new(0.0, 0.0, 1.0, 1.0),
            th.accent,
        );
    }
    tab_bar(r, &mut p, skin, &TABS, &anim, None, 110.0, 48.0, 1);
    let mut x = 110.0;
    for (label, primary) in [("Play", true), ("More info", false)] {
        x += button(
            r, &mut p, skin, label, x, 200.0, 0.0, None, primary, th.accent,
        ) + 40.0;
    }
    button(
        r,
        &mut p,
        skin,
        "Focused",
        x,
        200.0,
        1.0,
        Some(0.5),
        false,
        th.accent,
    );
    message(
        &mut p,
        skin,
        110.0,
        340.0,
        "Nothing here yet",
        "Add a source to see it",
    );
    let mut px = 110.0;
    for (i, label) in ["4K", "HDR10", "Atmos"].iter().enumerate() {
        px += pill(r, &mut p, skin, px, 480.0, 44.0, label, i == 0) + th.spacing.pill_gap;
    }
    skeleton_row(&mut p, skin, 110.0, 600.0, 240.0, 140.0, 260.0, 5, 0.3);
    p.text(
        110.0,
        800.0,
        th.name,
        TextStyle::new(th.type_scale.title, th.type_scale.bold, skin.paper(0.9)),
    );
    blur_ramp(&mut p, Rect::new(0.0, 960.0, 1920.0, 120.0), 4);
    toast(
        r,
        &mut p,
        skin,
        Rect::new(0.0, 0.0, sc.width_dp, sc.height_dp),
        "Saved to library",
        1.0,
    );
    p.pop_transform();
    let _ = Color::WHITE;
    p
}

fn list_scene(skin: &Skin, w: f32, h: f32, row_h: f32, loading: Option<f32>) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    let m = ListMetrics::new(1100, row_h, 2.0, 2);
    let pad = (w * 0.04).min(48.0);
    let split = flex(
        Rect::new(pad, pad, w - pad * 2.0, h - pad * 2.0),
        &FlexStyle::column(),
        &[
            Item::auto(0.0, row_h).shrink(0.0),
            Item::auto(0.0, 0.0).grow(1.0),
        ],
    );
    let (head, area) = (split[0], split[1]);
    let cols = if w < 600.0 {
        vec![ColumnWidth::Fixed(66.0), ColumnWidth::Flex(1.0)]
    } else {
        vec![
            ColumnWidth::Fixed(70.0),
            ColumnWidth::Flex(2.0),
            ColumnWidth::Flex(1.0),
            ColumnWidth::Fixed(90.0),
        ]
    };
    let mut scroll = ScrollState::new(&th);
    scroll.set_extent(m.content_height(), area.h);
    scroll.scroll_by(m.pitch() * 40.0);
    let size = (row_h * 0.38).round();
    let hcells = column_rects(head, &cols, th.list.cell_pad, th.list.cell_gap);
    let labels = ["No", "Device", "Room", "State"];
    for (c, label) in hcells.iter().zip(labels) {
        p.text(
            c.x,
            c.y + (row_h - size * th.type_scale.line_height) * 0.5,
            label,
            TextStyle::new(size, th.type_scale.bold, skin.paper(0.55)).width(c.w),
        );
    }
    let view = ListView {
        area,
        metrics: m,
        columns: &cols,
        focus: Some((44, 1.0)),
        selected: Some(42),
        loading,
    };
    let rooms = ["Kitchen", "Hall", "Garage", "Study", "Attic"];
    let states = ["On", "Off", "Idle"];
    list_view(&mut p, skin, &view, &scroll, |p, row| {
        let strings = [
            format!("{:04}", row.index + 1),
            format!("Sensor {}", row.index + 1),
            rooms[row.index % rooms.len()].to_string(),
            states[row.index % states.len()].to_string(),
        ];
        let ink = skin
            .txt(0.5 + 0.5 * row.focus.max(row.selected as u8 as f32))
            .mix(th.ink, row.focus);
        for (c, text) in row.cells.iter().zip(strings.iter()) {
            p.text(
                c.x,
                c.y + (row_h - size * th.type_scale.line_height) * 0.5,
                text,
                TextStyle::new(size, th.type_scale.medium, ink)
                    .width(c.w)
                    .lines(1),
            );
        }
    });
    p
}

fn controls_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    let pad = (w * 0.06).min(64.0);
    let step = Edges {
        top: 20.0,
        ..Edges::all(0.0)
    };
    let row = Item::auto(0.0, 56.0).shrink(0.0);
    let cells = flex(
        Rect::new(pad, pad, w - pad * 2.0, h),
        &FlexStyle::column().gap(34.0),
        &[row, row, row, row.margin(step), row],
    );
    let rows = [
        (0.0, 0.0, 0.0, "0%"),
        (40.0, 0.0, 1.0, "40%"),
        (100.0, 0.0, 0.0, "100%"),
    ];
    for ((value, _, focus, label), area) in rows.into_iter().zip(&cells) {
        let l = slider_layout(&th.slider, *area);
        let s = SliderState::new(&th, SliderSpec::new(0.0, 100.0, 10.0), value);
        slider(&mut p, skin, &l, &s, focus, label);
    }
    for ((value, focus, label), area) in [(21.5, 1.0, "21.5"), (30.0, 0.0, "30.0")]
        .into_iter()
        .zip(&cells[3..])
    {
        let l = stepper_layout(&th.slider, *area);
        let s = StepperState::new(&th, SliderSpec::new(16.0, 30.0, 0.5), value);
        stepper(&mut p, skin, &l, &s, focus, label);
    }
    p
}

fn crawl_scene(skin: &Skin, r: &mut Renderer, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let words = [
        "Trains run again",
        "Rain by evening",
        "Library opens late on Friday",
    ];
    let style = TextStyle::new(th.type_scale.title, 500, skin.txt(1.0)).lines(1);
    let gap = th.type_scale.title * 2.0;
    let bar = th.type_scale.title * 3.0;
    let steps = [0.0, 60.0, 400.0, 900.0];
    for (row, distance) in steps.into_iter().enumerate() {
        let mut turn = words.iter().cycle();
        let mut next = || {
            let text = *turn.next()?;
            Some((text, r.measure_text(text, &style).width + gap))
        };
        let mut crawl = glasswork::core::crawl::Crawl::new();
        crawl.step(w, 0.0, &mut next);
        crawl.step(w, distance, &mut next);
        let band = Rect::new(0.0, bar * (row as f32 * 1.5 + 0.5), w, bar);
        p.fill(band, 0.0, th.accent.alpha(0.35));
        p.push_clip(band);
        for (x, text) in crawl.placed() {
            p.text(x, band.y + bar * 0.25, text, style);
        }
        p.pop_clip();
    }
    p
}

fn chart_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    let pad = (w * 0.06).min(64.0);
    let over_time = [
        12.0, 18.0, 15.0, 27.0, 31.0, 26.0, 38.0, 44.0, 41.0, 52.0, 49.0, 60.0,
    ];
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let totals = [120.0, 85.0, 64.0, 32.0, 18.0];
    let rooms = ["Kitchen", "Hall", "Garage", "Study", "Attic"];
    let line_values = {
        let mut ring = glasswork::core::samples::SampleRing::new(over_time.len());
        for v in over_time {
            ring.push(v);
        }
        ring.ordered()
    };
    let line = ChartData::new(&line_values, &months);
    let bars = ChartData::new(&totals, &rooms);
    let halves = flex(
        Rect::new(pad, pad, w - pad * 2.0, h - pad * 2.0),
        &FlexStyle::column().gap(pad),
        &[
            Item::auto(0.0, 0.0).grow(1.0),
            Item::auto(0.0, 0.0).grow(1.0),
        ],
    );
    let l = chart_layout(&th, ChartKind::Line, &line, halves[0]);
    line_chart(&mut p, skin, &l, &line, Some(7), 1.0);
    let l = chart_layout(&th, ChartKind::Bar, &bars, halves[1]);
    bar_chart(&mut p, skin, &l, &bars, Some(1), 1.0);
    let mut clock = glasswork::core::frame_clock::FrameClock::new();
    for _ in 0..30 {
        clock.frame(1.0 / 58.0);
    }
    fps_overlay(&mut p, skin, Rect::new(0.0, 0.0, w, h), clock.stats());
    p
}

fn meter_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let pad = (w * 0.06).min(64.0);
    let area = Rect::new(pad, pad, w - pad * 2.0, h - pad * 2.0);
    let l = MeterLayout::new(skin, area, w * 0.012);
    let levels: Vec<f32> = (0..l.count)
        .map(|i| 0.5 + 0.45 * (i as f32 * 0.35).sin() * (1.0 - i as f32 / l.count as f32))
        .collect();
    spectrum_bars(&mut p, skin, &l, &levels);
    p
}

fn chart_dense_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let pad = (w * 0.06).min(64.0);
    let values: Vec<f32> = (0..120)
        .map(|i| 40.0 + 25.0 * (i as f32 * 0.21).sin() + (i % 7) as f32 * 2.0)
        .collect();
    let names: Vec<String> = (0..120).map(|i| format!("Day {}", i + 1)).collect();
    let labels: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    let data = ChartData::new(&values, &labels);
    let a = Rect::new(pad, pad, w - pad * 2.0, h - pad * 2.0);
    let l = chart_layout(&th, ChartKind::Line, &data, a);
    line_chart(&mut p, skin, &l, &data, Some(60), 1.0);
    p
}

fn input_scene(skin: &Skin, r: &mut Renderer, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    let pad = (w * 0.06).min(64.0);
    let mut selected = TextField::new(80).with_text("Living room lights");
    selected.apply(Edit::SelectWord);
    let mut composing = TextField::new(80).with_text("Notes: ");
    composing.apply(Edit::Preedit {
        text: "こんにちは".into(),
        cursor: None,
    });
    let long =
        TextField::new(200).with_text("A very long note that scrolls to keep the caret in view");
    let secret = TextField::new(40).secret().with_text("hunter2");
    let empty = TextField::new(40);
    let typed = TextField::new(40).with_text("a ");
    let fields = [
        (&typed, 1.0, "Typed"),
        (&selected, 1.0, "Name"),
        (&composing, 1.0, "Notes"),
        (&long, 1.0, "Long"),
        (&secret, 0.0, "Password"),
        (&empty, 0.0, "Search"),
    ];
    let rows = flex(
        Rect::new(pad, pad, w - pad * 2.0, h),
        &FlexStyle::column().gap(24.0),
        &[Item::auto(0.0, 56.0).shrink(0.0); 8],
    );
    for ((field, focus, placeholder), row) in fields.into_iter().zip(&rows) {
        let l = text_input_layout(&th, *row);
        let mut st = TextInputState::new(&th);
        st.fit(
            r,
            &th.text_input,
            &l,
            &field.display(),
            th.type_scale.medium,
        );
        text_input(&mut p, skin, r, &l, field, &st, focus, placeholder);
    }
    let cjk = TextField::new(400).with_text(&"検索語".repeat(40));
    let l = text_input_layout(&th, rows[6]);
    let mut st = TextInputState::new(&th);
    st.fit(r, &th.text_input, &l, &cjk.display(), th.type_scale.medium);
    text_input_with(
        &mut p,
        skin,
        r,
        &l,
        &cjk,
        &st,
        1.0,
        "Search",
        TextInputOptions { fill: false },
    );
    let mut light_caret = *skin;
    light_caret.theme.text_input.caret = CaretColour::Paper;
    let light = TextField::new(40).with_text("Light caret");
    let l = text_input_layout(&th, rows[7]);
    let mut st = TextInputState::new(&th);
    st.fit(
        r,
        &th.text_input,
        &l,
        &light.display(),
        th.type_scale.medium,
    );
    text_input_with(
        &mut p,
        &light_caret,
        r,
        &l,
        &light,
        &st,
        1.0,
        "",
        TextInputOptions { fill: false },
    );
    p
}

fn segmented_scene(skin: &Skin, r: &mut Renderer, w: f32, h: f32, overflow: Overflow) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    let pad = (w * 0.04).min(48.0);
    let all = [
        Segment::new("All").count(120),
        Segment::new("Controls").count(34),
        Segment::new("Sensors").count(8),
        Segment::new("Down").count(2),
        Segment::new("Offline").count(0),
        Segment::new("Archived").count(1100),
    ];
    let few = [
        Segment::new("List").icon("="),
        Segment::new("Grid").icon("#"),
        Segment::new("Map").icon("o"),
    ];
    let cfg = SegmentedConfig {
        overflow,
        ..Default::default()
    };
    let equal = SegmentedConfig {
        width: SegmentWidth::Equal,
        ..cfg
    };
    let mut y = pad;
    for (segs, cfg, sel, focus) in [
        (&all[..], cfg, 0, None),
        (&all[..], cfg, 3, Some(2)),
        (&few[..], equal, 1, None),
    ] {
        let m = measure_segments(r, skin, segs, &cfg);
        let area = Rect::new(pad, y, w - pad * 2.0, 0.0);
        let l = layout_segments(&th.segmented, &m, area, &cfg);
        let mut st = SegmentedState::new(&th, segs.len(), sel);
        st.sync_focus(focus);
        st.fit(&l);
        for _ in 0..120 {
            st.step(1.0 / 60.0);
        }
        st.fit(&l);
        segmented_control(&mut p, skin, segs, &l, &st);
        y += l.track.h + pad * 0.6;
    }
    let chips = SegmentedConfig {
        track: false,
        gap: Some(12.0),
        row_gap: Some(12.0),
        ..cfg
    };
    let m = measure_segments(r, skin, &all, &chips);
    let area = Rect::new(pad, y, w - pad * 2.0, 0.0);
    let l = layout_segments(&th.segmented, &m, area, &chips);
    let mut st = SegmentedState::new(&th, all.len(), 1);
    st.sync_focus(None);
    st.fit(&l);
    for _ in 0..120 {
        st.step(1.0 / 60.0);
    }
    st.fit(&l);
    segmented_control(&mut p, skin, &all, &l, &st);
    p
}

fn toast_scene(skin: &Skin, r: &mut Renderer, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    p.snapshot_backdrop();
    let cfg = ToastConfig {
        max_lines: 3,
        ..ToastConfig::default()
    };
    let mut st = ToastStack::new(&th, cfg);
    st.push(ToastSpec::new(
        "Playback failed because the server could not start the stream, try again in a moment",
    ));
    st.push(ToastSpec::new("Saved to library"));
    st.push(ToastSpec::new("Upload failed").action("Retry"));
    st.push(ToastSpec::new("Item removed").action("Undo"));
    st.push(ToastSpec::new("Queued, shows when one expires"));
    for _ in 0..120 {
        st.step(1.0 / 60.0);
    }
    let views = st.views();
    let m = measure_toasts(r, skin, &views);
    let l = layout_toasts_broken(r, skin, &cfg, &views, &m, Rect::new(0.0, 0.0, w, h));
    toast_stack(&mut p, skin, &views, &l);
    p
}

fn feed_scene(skin: &Skin, r: &mut Renderer, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    p.snapshot_backdrop();
    let margin = th.spacing.message_gap * 2.0;
    let area = Rect::new(
        margin,
        h * 0.35,
        if w < 700.0 { w - margin * 2.0 } else { w * 0.6 },
        h * 0.65 - margin,
    );
    let layout = FeedLayout::new(&th, area, 2, (w / 1280.0).clamp(0.5, 1.0));
    let mut st = FeedStack::new(&th, layout);
    let rows = [
        ("Ada", "Short line", false),
        (
            "Grace",
            "A much longer line that wraps onto a second row and then keeps going until it has to be cut with an ellipsis at the width",
            false,
        ),
        ("Linus", "Emphasised row", true),
        ("Margaret", "Another one", false),
        ("Alan", "Newest row sits at the bottom", false),
    ];
    for (title, body, emphasis) in rows {
        st.push(
            FeedRowSpec::new(title, body, 30.0)
                .image(FeedImage::Initial)
                .emphasis(emphasis),
        );
    }
    for _ in 0..120 {
        st.step(1.0 / 60.0);
    }
    feed_stack(&mut p, skin, r, &st.views(), &layout);
    p
}

struct Window {
    skin: Skin,
}

impl common::Demo for Window {
    fn key(&mut self, key: Key) {
        if key == Key::Select {
            self.skin = Skin::new(if self.skin.theme.name == "cinema" {
                Theme::daylight()
            } else {
                Theme::cinema()
            });
        }
    }

    fn frame(&mut self, r: &mut Renderer, _dt: f32, w: f32, h: f32) -> Painter {
        gallery(r, &self.skin, w, h)
    }
}

const WALL_Z: f32 = 2.5;

fn wall_cast(from: Vec3, to: Vec3, radius: f32) -> Option<f32> {
    let stop = WALL_Z - radius;
    (to.z > stop && from.z < stop).then(|| from.distance(to) * (stop - from.z) / (to.z - from.z))
}

fn box_edges(centre: Vec3, half: Vec3, turn: Quat) -> Vec<(Vec3, Vec3)> {
    let corner = |i: usize| {
        let side = |bit: usize| if i >> bit & 1 == 0 { -1.0 } else { 1.0 };
        centre + turn * (half * Vec3::new(side(0), side(1), side(2)))
    };
    (0..8)
        .flat_map(|i| (0..3).map(move |axis| (i, i | 1 << axis)))
        .filter(|(a, b)| a != b)
        .map(|(a, b)| (corner(a), corner(b)))
        .collect()
}

fn wire(p: &mut Painter, area: Rect, shot: Shot, edges: &[(Vec3, Vec3, Color)]) {
    let forward = (shot.target - shot.eye).normalize();
    let right = forward.cross(shot.up).normalize();
    let up = right.cross(forward);
    let focal = area.h * 0.5 / (shot.fov_y * 0.5).tan();
    let seen = |v: Vec3| {
        let d = v - shot.eye;
        Vec3::new(d.dot(right), d.dot(up), d.dot(forward))
    };
    let screen = |v: Vec3| {
        (
            area.x + area.w * 0.5 + v.x / v.z * focal,
            area.y + area.h * 0.5 - v.y / v.z * focal,
        )
    };
    let near = 0.1;
    for &(a, b, color) in edges {
        let (mut a, mut b) = (seen(a), seen(b));
        if a.z < near && b.z < near {
            continue;
        }
        if a.z < near {
            a = a.lerp(b, (near - a.z) / (b.z - a.z));
        } else if b.z < near {
            b = b.lerp(a, (near - b.z) / (a.z - b.z));
        }
        p.line(screen(a), screen(b), 1.5, color);
    }
}

fn floor_grid(skin: &Skin) -> Vec<(Vec3, Vec3, Color)> {
    let mut edges = Vec::new();
    for i in -10..=10 {
        let at = i as f32;
        edges.push((
            Vec3::new(at, 0.0, -10.0),
            Vec3::new(at, 0.0, 10.0),
            skin.paper(0.18),
        ));
        edges.push((
            Vec3::new(-10.0, 0.0, at),
            Vec3::new(10.0, 0.0, at),
            skin.paper(0.18),
        ));
    }
    edges
}

fn camera_view(p: &mut Painter, skin: &Skin, area: Rect, shot: Shot, subject: Option<Subject>) {
    let th = skin.theme;
    let mut edges = floor_grid(skin);
    for (a, b) in box_edges(
        Vec3::new(-3.0, 1.0, -4.0),
        Vec3::new(0.5, 1.0, 0.5),
        Quat::IDENTITY,
    ) {
        edges.push((a, b, skin.paper(0.5)));
    }
    if let Some(s) = subject {
        let body = s.position + Vec3::Y * 0.9;
        for (a, b) in box_edges(body, Vec3::new(0.35, 0.9, 0.35), s.rotation) {
            edges.push((a, b, th.accent));
        }
        edges.push((body, body + s.rotation * Vec3::NEG_Z, th.accent));
    }
    wire(p, area, shot, &edges);
}

fn physics_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let moments = [("Stacked", 0), ("Struck", 24), ("At rest", 180)];
    let gap = (w.min(h) * 0.025).round();
    let wide = w > h;
    let (cols, rows) = if wide { (3, 1) } else { (1, 3) };
    let cw = (w - gap * (cols + 1) as f32) / cols as f32;
    let ch = (h - gap * (rows + 1) as f32) / rows as f32;
    for (i, (name, frames)) in moments.into_iter().enumerate() {
        let area = Rect::new(
            gap + (i % cols) as f32 * (cw + gap),
            gap + (i / cols) as f32 * (ch + gap),
            cw,
            ch,
        );
        let mut world = Physics::default();
        world.add_static(
            Vec3::new(0.0, -0.5, 0.0),
            Quat::IDENTITY,
            Vec3::new(10.0, 0.5, 10.0),
        );
        let half = Vec3::splat(0.5);
        let mut boxes = Vec::new();
        for row in 0..3 {
            for column in 0..3 - row {
                let x = column as f32 * 1.05 + row as f32 * 0.525 - 1.05;
                let at = Vec3::new(x, 0.5 + row as f32, 0.0);
                boxes.push((world.add_box(at, Quat::IDENTITY, half), half));
            }
        }
        let small = half * 0.6;
        let shot_box = world.add_box(Vec3::new(-5.0, 1.6, 0.2), Quat::IDENTITY, small);
        world.set_velocity(shot_box, Vec3::new(14.0, 2.0, 0.0));
        boxes.push((shot_box, small));
        for _ in 0..frames {
            world.advance(world.step());
        }
        let rig = Orbit {
            yaw: 0.3,
            pitch: 0.35,
            distance: 9.0,
            ..Orbit::default()
        };
        let shot = Camera::default().step(&rig, &Subject::at(Vec3::Y), 0.0, no_collision);
        let mut edges = floor_grid(skin);
        for (body, half) in boxes {
            if let Some(pose) = world.pose(body) {
                for (a, b) in box_edges(pose.translation, half, pose.rotation) {
                    edges.push((a, b, th.accent));
                }
            }
        }
        p.fill(area, 8.0, skin.paper(0.05));
        p.push_clip(area);
        wire(&mut p, area, shot, &edges);
        p.text(
            area.x + 10.0,
            area.y + 8.0,
            name,
            TextStyle::new(th.type_scale.title, th.type_scale.bold, skin.paper(0.9)),
        );
        p.pop_clip();
    }
    p
}

fn camera_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let rigs: [(&str, &dyn Rig); 6] = [
        ("Orbit", &Orbit::default()),
        ("Follow (wall)", &Follow::default()),
        ("First person", &FirstPerson::default()),
        ("Third person (wall)", &ThirdPerson::default()),
        ("Side", &Side::default()),
        ("Top down", &TopDown::default()),
    ];
    let cols = if w > h { 3 } else { 1 };
    let rows = rigs.len().div_ceil(cols);
    let gap = (w.min(h) * 0.025).round();
    let cw = (w - gap * (cols + 1) as f32) / cols as f32;
    let ch = (h - gap * (rows + 1) as f32) / rows as f32;
    for (i, (name, rig)) in rigs.into_iter().enumerate() {
        let area = Rect::new(
            gap + (i % cols) as f32 * (cw + gap),
            gap + (i / cols) as f32 * (ch + gap),
            cw,
            ch,
        );
        let cast = if name.ends_with("(wall)") {
            wall_cast
        } else {
            no_collision
        };
        let mut camera = Camera::default();
        let mut subject = Subject::default();
        let mut shot = camera.step(rig, &subject, 0.0, cast);
        for frame in 1..=90 {
            let t = frame as f32 / 60.0;
            subject.position = Vec3::new(0.6 * t, 0.0, -0.4 * t);
            subject.rotation = Quat::from_rotation_y(-0.3 * t);
            shot = camera.step(rig, &subject, 1.0 / 60.0, cast);
        }
        let body = (camera.radius < shot.eye.distance(subject.position + Vec3::Y * 1.6))
            .then_some(subject);
        p.fill(area, 8.0, skin.paper(0.05));
        p.push_clip(area);
        camera_view(&mut p, skin, area, shot, body);
        p.text(
            area.x + 10.0,
            area.y + 8.0,
            name,
            TextStyle::new(th.type_scale.title, th.type_scale.bold, skin.paper(0.9)),
        );
        p.pop_clip();
    }
    p
}

fn stick_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let radius = w.min(h) * 0.14;
    let mut stick = TouchStick::new(GamePoint::new(radius * 1.5, h - radius * 1.5), radius);
    let push = stick.center + GamePoint::new(radius * 0.5, -radius * 0.7);
    stick.touch(1, TouchPhase::Started, stick.center);
    stick.touch(1, TouchPhase::Moved, push);
    let value = stick.value();
    let center = (stick.center.x, stick.center.y);
    glasswork::ui::components::touch_stick(&mut p, skin, center, radius, (value.x, value.y));
    let style = TextStyle::new(th.type_scale.title, th.type_scale.bold, skin.paper(0.9));
    p.text(radius * 0.5, radius * 0.3, "Touch stick", style);
    let read = format!("{:.2} {:.2}", value.x, value.y);
    p.text(radius * 0.5, radius * 1.0, &read, style);
    p
}

fn level_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    const TEXT: &str = "cell = 1.0\nrows = [\"#####\", \"#.o.#\", \"#s..#\", \"#####\"]\n\
        [tiles.\"#\"]\nheight = 1.0\n[tiles.o]\nheight = 2.0\n[tiles.s]\nmark = \"start\"\n[tiles.\".\"]";
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let style = TextStyle::new(th.type_scale.title, th.type_scale.bold, skin.paper(0.9));
    let level = match Level::parse(TEXT) {
        Ok(level) => level,
        Err(e) => {
            p.text(10.0, 10.0, &e.to_string(), style);
            return p;
        }
    };
    let (wide, deep) = level.size();
    let unit = (w / wide).min(h / deep) * 0.85;
    let place = |x: f32, z: f32| (w * 0.5 + x * unit, h * 0.5 + z * unit);
    for block in level.blocks() {
        let (x, y) = place(block.center.x - block.half.x, block.center.z - block.half.z);
        let side = block.half.x * 2.0 * unit;
        let area = Rect::new(x + 1.0, y + 1.0, side - 2.0, side - 2.0);
        p.fill(area, 4.0, skin.paper(0.2 * block.half.y * 2.0));
    }
    for mark in level.marks("start") {
        let (x, y) = place(mark.x, mark.z);
        let r = unit * 0.25;
        p.fill(Rect::new(x - r, y - r, r * 2.0, r * 2.0), r, th.accent);
    }
    p.text(10.0, 10.0, "Level", style);
    p
}

fn assets_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    use glasswork_game::assets::{
        TextureAsset,
        assets_manager::{
            self, AssetCache,
            source::{Embedded, embed},
        },
    };
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let title = TextStyle::new(th.type_scale.title, th.type_scale.bold, skin.paper(0.9));
    let label = TextStyle::new(th.type_scale.hint, th.type_scale.bold, skin.paper(0.7));
    p.text(10.0, 10.0, "Assets", title);
    let cache = AssetCache::with_source(Embedded::from(embed!("crates/game/tests/assets")));
    let lines = match cache.load::<TextureAsset>("coin_gold") {
        Ok(handle) => {
            let texture = handle.read();
            [
                "coin_gold, embedded".to_string(),
                format!("{}x{}", texture.width, texture.height),
            ]
        }
        Err(e) => ["coin_gold".to_string(), e.to_string()],
    };
    for (i, line) in lines.iter().enumerate() {
        p.text(10.0, 52.0 + 34.0 * i as f32, line, label);
    }
    p
}

fn audio_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let title = TextStyle::new(th.type_scale.title, th.type_scale.bold, skin.paper(0.9));
    let label = TextStyle::new(th.type_scale.hint, th.type_scale.bold, skin.paper(0.7));
    let mut audio = glasswork_game::audio::Audio::new();
    audio.live = false;
    audio.play(glasswork_game::audio::Sound::Jump);
    audio.play(glasswork_game::audio::Sound::Pickup);
    audio.start_music();
    p.text(10.0, 10.0, "Sound effects and music", title);
    let mut y = 44.0;
    for trigger in &audio.triggered {
        p.text(10.0, y, &format!("effect {:?}", trigger.sound), label);
        y += 22.0;
    }
    for trigger in &audio.tracks_started {
        p.text(10.0, y, &format!("track {:?}", trigger.track), label);
        y += 22.0;
    }
    p.text(
        10.0,
        y,
        &format!(
            "live {} effect volume {} music volume {}",
            audio.live, audio.effect_volume, audio.music_volume
        ),
        label,
    );
    p
}

fn store_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let title = TextStyle::new(th.type_scale.title, th.type_scale.bold, skin.paper(0.9));
    let label = TextStyle::new(th.type_scale.hint, th.type_scale.bold, skin.paper(0.7));
    let mut store = Store::open_in_sandbox().unwrap();
    let _ = store.set("unlocked", &3u32);
    let _ = store.set("best:First Steps", &"42.5".to_string());
    p.text(10.0, 10.0, "Saved progress", title);
    for (i, key) in store.list().iter().enumerate() {
        let y = 44.0 + i as f32 * 22.0;
        let value = store
            .get::<serde_json::Value>(key)
            .ok()
            .flatten()
            .map(|v| v.to_string())
            .unwrap_or_default();
        p.text(10.0, y, &format!("{key} = {value}"), label);
    }
    p.text(
        10.0,
        44.0 + store.list().len() as f32 * 22.0,
        &format!("schema {SCHEMA_VERSION}"),
        label,
    );
    p
}

fn anim_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let title = TextStyle::new(th.type_scale.title, th.type_scale.bold, skin.paper(0.9));
    let label = TextStyle::new(th.type_scale.hint, th.type_scale.bold, skin.paper(0.7));
    p.text(16.0, 10.0, "Animation", title);
    let cued = |clip: &str, seconds: f32| {
        Motion::new(clip, seconds)
            .cue("left", 0.0)
            .cue("right", seconds * 0.5)
    };
    let blend = Play::Blend {
        by: "speed".into(),
        points: vec![(1.0, cued("walk", 0.8)), (5.0, cued("run", 0.5))],
    };
    let graph = Graph::new(vec![State::new("move", blend)], Vec::new());
    let speeds = [1.0, 2.0, 3.0, 4.0, 5.0];
    let row = (h - 60.0) / speeds.len() as f32;
    let width = w - 32.0;
    for (i, speed) in speeds.into_iter().enumerate() {
        let Ok(graph) = graph.clone() else {
            break;
        };
        let mut animator = Animator::new(graph);
        animator.set("speed", speed);
        let cues = animator.update(1.0);
        let top = 60.0 + row * i as f32;
        let head = format!("speed {speed:.0}, {} steps a second", cues.len());
        p.text(16.0, top, &head, label);
        for (j, sample) in animator.samples().iter().enumerate() {
            let y = top + 30.0 + j as f32 * 34.0;
            let text = format!("{} {:.2} s", sample.clip, sample.seconds);
            p.text(16.0, y, &text, label);
            let track = Rect::new(200.0, y + 12.0, width - 184.0, 10.0);
            p.fill(track, 5.0, skin.paper(0.15));
            let filled = Rect::new(track.x, track.y, track.w * sample.weight, track.h);
            p.fill(filled, 5.0, th.accent);
        }
    }
    p
}

fn particles_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, th.ink);
    let title = TextStyle::new(th.type_scale.title, th.type_scale.bold, skin.paper(0.9));
    let label = TextStyle::new(th.type_scale.hint, th.type_scale.bold, skin.paper(0.7));
    p.text(16.0, 10.0, "Particles", title);
    let mut emitter = Emitter::new(42);
    let burst = Burst {
        count: 24,
        direction: Vec3::Y,
        gravity: Vec3::new(0.0, -180.0, 0.0),
        spread: std::f32::consts::FRAC_PI_3,
        speed_min: 40.0,
        speed_max: 120.0,
        life_min: 0.4,
        life_max: 0.7,
        size_start: 14.0,
        size_end: 3.0,
        colour_start: [1.0, 0.72, 0.12],
        colour_end: [1.0, 0.95, 0.8],
        ..Burst::default()
    };
    emitter.burst(Vec3::new(0.0, 0.0, 0.0), burst);
    for _ in 0..20 {
        emitter.step(1.0 / 60.0);
    }
    let row = (h - 60.0) / 6.0;
    for (i, particle) in emitter.particles().iter().take(24).enumerate() {
        let x = 16.0 + (i % 6) as f32 * ((w - 32.0) / 6.0);
        let y = 60.0 + (i / 6) as f32 * row;
        let c = particle.colour();
        let colour = Color::from_rgba8(
            (c[0].clamp(0.0, 1.0) * 255.0) as u8,
            (c[1].clamp(0.0, 1.0) * 255.0) as u8,
            (c[2].clamp(0.0, 1.0) * 255.0) as u8,
            255,
        );
        p.fill(
            Rect::new(x, y, particle.size(), particle.size()),
            particle.size() * 0.5,
            colour,
        );
        if i % 6 == 0 {
            p.text(
                x,
                y + particle.size() + 6.0,
                &format!("t {:.2}", particle.fraction()),
                label,
            );
        }
    }
    p
}

fn time_passes(frames: usize) {
    request_gpu_timestamps(true);
    let mut r = Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap();
    r.set_pass_profiling(true);
    let skin = Skin::new(Theme::cinema());
    for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
        let scenes = [
            ("gallery", gallery(&mut r, &skin, w, h)),
            ("controls", controls_scene(&skin, w, h)),
            ("list", list_scene(&skin, w, h, 34.0, None)),
            ("input", input_scene(&skin, &mut r, w, h)),
            ("toasts", toast_scene(&skin, &mut r, w, h)),
            ("feed", feed_scene(&skin, &mut r, w, h)),
            ("chart", chart_scene(&skin, w, h)),
            ("physics", physics_scene(&skin, w, h)),
        ];
        for (name, scene) in scenes {
            let (mut cpu, mut gpu) = (Vec::new(), Vec::new());
            for frame in 0..frames * 2 {
                let began = std::time::Instant::now();
                r.render(&scene).unwrap();
                let took = began.elapsed().as_secs_f32() * 1.0e3;
                if frame >= frames {
                    cpu.push(took);
                    gpu.push(r.pass_times.iter().map(|p| p.ms).sum::<f32>());
                }
            }
            let [cpu, gpu] = [cpu, gpu].map(|mut times| {
                times.sort_by(f32::total_cmp);
                times[times.len() / 2]
            });
            println!("{w}x{h} {name}: gpu {gpu:.3} ms, render with readback {cpu:.3} ms");
            for pass in merge(&r.pass_times) {
                println!("  {:20} {:.3} ms", pass.label, pass.ms);
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(at) = args.iter().position(|a| a == "--passes") {
        let frames = args.get(at + 1).and_then(|n| n.parse().ok());
        let Some(frames) = frames.filter(|frames| *frames > 0) else {
            eprintln!("--passes needs a frame count");
            std::process::exit(2);
        };
        return time_passes(frames);
    }
    if args.iter().any(|a| a == "--window") {
        common::run_window(Window {
            skin: Skin::new(Theme::cinema()),
        });
        return;
    }
    let out = PathBuf::from(args.first().cloned().unwrap_or("out/gallery".into()));
    let mut r = Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap();
    for theme in [Theme::cinema(), Theme::daylight(), fixtures::scaled()] {
        let p = gallery(&mut r, &Skin::new(theme), 960.0, 540.0);
        r.render(&p).unwrap();
        let (w, h, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{}.png", theme.name));
        write_png(&path, w, h, &rgba).unwrap();
        println!("{}", path.display());
    }
    for (name, theme, w, h) in [
        ("controls-cinema", Theme::cinema(), 1280.0, 800.0),
        ("controls-daylight", Theme::daylight(), 1280.0, 800.0),
        ("controls-phone", Theme::cinema(), 390.0, 844.0),
    ] {
        let p = controls_scene(&Skin::new(theme), w, h);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{name}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
    let stills = [
        ("list-cinema", Theme::cinema(), 960.0, 540.0, 34.0, None),
        ("list-daylight", Theme::daylight(), 960.0, 540.0, 34.0, None),
        (
            "list-loading",
            Theme::cinema(),
            960.0,
            540.0,
            34.0,
            Some(0.4),
        ),
        ("list-phone", Theme::cinema(), 390.0, 844.0, 54.0, None),
    ];
    for (name, theme, w, h, row_h, loading) in stills {
        let p = list_scene(&Skin::new(theme), w, h, row_h, loading);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{name}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
    for (name, theme, w, h) in [
        ("input-cinema", Theme::cinema(), 1280.0, 800.0),
        ("input-daylight", Theme::daylight(), 1280.0, 800.0),
        ("input-phone", Theme::cinema(), 390.0, 844.0),
        ("input-phone-412", Theme::cinema(), 412.0, 900.0),
        ("input-1080p", Theme::cinema(), 1920.0, 1080.0),
    ] {
        let p = input_scene(&Skin::new(theme), &mut r, w, h);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{name}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
    let segmented = [
        (
            "segmented-cinema",
            Theme::cinema(),
            1280.0,
            800.0,
            Overflow::Wrap,
        ),
        (
            "segmented-daylight",
            Theme::daylight(),
            1280.0,
            800.0,
            Overflow::Wrap,
        ),
        (
            "segmented-phone-wrap",
            Theme::cinema(),
            390.0,
            844.0,
            Overflow::Wrap,
        ),
        (
            "segmented-phone-412",
            Theme::cinema(),
            412.0,
            900.0,
            Overflow::Wrap,
        ),
        (
            "segmented-1080p",
            Theme::cinema(),
            1920.0,
            1080.0,
            Overflow::Wrap,
        ),
        (
            "segmented-phone-scroll",
            Theme::cinema(),
            390.0,
            844.0,
            Overflow::Scroll,
        ),
    ];
    for (name, theme, w, h, overflow) in segmented {
        let p = segmented_scene(&Skin::new(theme), &mut r, w, h, overflow);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{name}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
    for (name, theme, w, h) in [
        ("crawl-cinema", Theme::cinema(), 1280.0, 720.0),
        ("crawl-phone", Theme::daylight(), 390.0, 844.0),
    ] {
        let p = crawl_scene(&Skin::new(theme), &mut r, w, h);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{name}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
    for (name, theme, w, h) in [
        ("chart-cinema", Theme::cinema(), 1280.0, 800.0),
        ("chart-daylight", Theme::daylight(), 1280.0, 800.0),
        ("chart-phone", Theme::cinema(), 390.0, 844.0),
    ] {
        let p = chart_scene(&Skin::new(theme), w, h);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{name}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
    for (name, theme, w, h) in [
        ("meter-cinema", Theme::cinema(), 1280.0, 800.0),
        ("meter-phone", Theme::daylight(), 390.0, 844.0),
    ] {
        let p = meter_scene(&Skin::new(theme), w, h);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{name}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
    for (name, theme, w, h) in [
        ("chart-dense-cinema", Theme::cinema(), 1280.0, 800.0),
        ("chart-dense-phone", Theme::daylight(), 390.0, 844.0),
    ] {
        let p = chart_dense_scene(&Skin::new(theme), w, h);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{name}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
    for (size, w, h) in [
        ("800x480", 800.0, 480.0),
        ("1280x800", 1280.0, 800.0),
        ("390x844", 390.0, 844.0),
    ] {
        for theme in [Theme::cinema(), Theme::daylight()] {
            let skin = Skin::new(theme);
            let p = parts::plan_scene(&skin, w, h);
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("parts-plan-{}-{size}.png", theme.name));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
        }
    }
    for (size, w, h) in [("390x844", 390.0, 844.0), ("1280x800", 1280.0, 800.0)] {
        for theme in [Theme::cinema(), Theme::daylight()] {
            let p = parts::icon_tabs_scene(&mut r, &Skin::new(theme), w, h);
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("parts-icon-tabs-{}-{size}.png", theme.name));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
            let p = parts::header_bar_scene(&mut r, &Skin::new(theme), w, h);
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("parts-header-bar-{}-{size}.png", theme.name));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
            let p = parts::avatar_scene(&Skin::new(theme), w, h);
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("parts-avatar-{}-{size}.png", theme.name));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
        }
    }
    for (size, w, h) in [("390x844", 390.0, 844.0), ("1280x800", 1280.0, 800.0)] {
        for theme in [Theme::cinema(), Theme::daylight()] {
            let p = parts::badge_scene(&mut r, &Skin::new(theme), w, h);
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("parts-badge-{}-{size}.png", theme.name));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
        }
    }
    for (size, w, h) in parts::SIZES {
        for theme in [Theme::cinema(), Theme::daylight()] {
            let skin = Skin::new(theme);
            let scenes = [
                ("scroll", parts::scroll_scene(&mut r, &skin, w, h)),
                ("key-hints", parts::key_hints_scene(&mut r, &skin, w, h)),
                ("levels", parts::levels_scene(&mut r, &skin, w, h)),
                ("glass", parts::glass_scene(&mut r, &skin, w, h)),
                (
                    "end-row-before",
                    parts::end_row_scene(&mut r, &skin, w, h, false),
                ),
                (
                    "end-row-after",
                    parts::end_row_scene(&mut r, &skin, w, h, true),
                ),
                ("settings", parts::settings_scene(&skin, w, h)),
                ("keyboard", parts::keyboard_scene(&mut r, &skin, w, h)),
                ("transport", parts::transport_scene(&skin, w, h)),
                ("hearts", parts::heart_scene(&skin, w, h)),
                ("epg", parts::epg_scene(&mut r, &skin, w, h)),
                ("dialog", parts::dialog_scene(&mut r, &skin, w, h)),
                ("image-card", parts::image_card_scene(&mut r, &skin, w, h)),
            ];
            for (name, p) in scenes {
                r.render(&p).unwrap();
                let (pw, ph, rgba) = r.read_rgba().unwrap();
                let path = out.join(format!("parts-{name}-{}-{size}.png", theme.name));
                write_png(&path, pw, ph, &rgba).unwrap();
                println!("{}", path.display());
            }
            let mut svg_cache =
                glasswork_svg::SvgCache::new(r.gpu.device.limits().max_buffer_size as usize);
            let mut svg_demo = parts::SvgDemo::new();
            let _warm = parts::svg_scene(&mut r, &skin, w, h, &mut svg_cache, &mut svg_demo);
            let lookups = svg_cache.stats().lookups;
            let p = parts::svg_scene(&mut r, &skin, w, h, &mut svg_cache, &mut svg_demo);
            assert_eq!(
                svg_cache.stats().lookups,
                lookups,
                "slot hits do no lookups"
            );
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("parts-svg-{}-{size}.png", theme.name));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
            svg_cache.release(&mut r);
            let (p, holes) = parts::holes_scene(&skin, w, h);
            r.set_holes(&holes);
            r.render(&p).unwrap();
            r.set_holes(&[]);
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("parts-holes-{}-{size}.png", theme.name));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
        }
    }
    for (name, mut theme) in [
        ("flat", fixtures::flat(Theme::cinema())),
        ("rounded", fixtures::rounded(Theme::cinema())),
        ("cinema", Theme::cinema()),
    ] {
        theme.name = name;
        let skin = Skin::new(theme);
        for (size, w, h) in [("1280x720", 1280.0, 720.0), ("412x900", 412.0, 900.0)] {
            let scenes = [
                ("frames", parts::frames_scene(&mut r, &skin, w, h)),
                ("dialog", parts::dialog_scene(&mut r, &skin, w, h)),
                ("settings", parts::settings_scene(&skin, w, h)),
            ];
            for (scene, p) in scenes {
                r.render(&p).unwrap();
                let (pw, ph, rgba) = r.read_rgba().unwrap();
                let path = out.join(format!("theme-{name}-{scene}-{size}.png"));
                write_png(&path, pw, ph, &rgba).unwrap();
                println!("{}", path.display());
            }
        }
    }
    for (size, w, h) in widgets_scene::WIDGET_SIZES {
        for theme in [Theme::cinema(), Theme::daylight()] {
            for q in glasswork::Quality::ALL {
                for (by, pointer) in [("keys", false), ("pointer", true)] {
                    let skin = Skin::new(theme).with_pointer(pointer);
                    let (p, _) = parts::card_focus_scene(&mut r, &skin, w, h);
                    r.quality = q;
                    r.render(&p).unwrap();
                    let (pw, ph, rgba) = r.read_rgba().unwrap();
                    let at = format!("{}-{by}-{q:?}-{size}", theme.name).to_lowercase();
                    write_png(&out.join(format!("card-focus-{at}.png")), pw, ph, &rgba).unwrap();
                }
            }
        }
    }
    r.quality = glasswork::Quality::High;
    let day = glasswork::ui::Look::from_theme(Theme::daylight());
    for (size, w, h) in widgets_scene::WIDGET_SIZES {
        for view in rich_scene::VIEWS {
            let (p, _) = rich_scene::scene(&mut r, day, w, h, view);
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("settings-{}-daylight-{size}.png", view.name()));
            write_png(&path, pw, ph, &rgba).unwrap();
        }
    }
    for (size, w, h) in widgets_scene::WIDGET_SIZES {
        let (p, _) = menu_scene::scene(&mut r, w, h);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("menu-{size}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
    for (size, w, h) in widgets_scene::WIDGET_SIZES {
        for (name, look) in widgets_scene::looks() {
            for dialog in [false, true] {
                let p = widgets_scene::widgets_scene(&mut r, look, w, h, dialog);
                r.render(&p).unwrap();
                let (pw, ph, rgba) = r.read_rgba().unwrap();
                let tag = if dialog { "dialog" } else { "settings" };
                let path = out.join(format!("widgets-{tag}-{name}-{size}.png"));
                write_png(&path, pw, ph, &rgba).unwrap();
                println!("{}", path.display());
            }
            let p = widgets_scene::components_scene(&mut r, look, w, h);
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("widgets-components-{name}-{size}.png"));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
            let p = widgets_scene::paged_scene(&mut r, look, w, h);
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("widgets-paged-{name}-{size}.png"));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
            let p = widgets_scene::browse_scene(&mut r, look, w, h);
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("widgets-browse-{name}-{size}.png"));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
            let p = widgets_scene::drawer_scene(&mut r, look, w, h);
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("widgets-drawer-{name}-{size}.png"));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
            if name == "neon" {
                continue;
            }
            for view in rich_scene::VIEWS {
                let (p, _) = rich_scene::scene(&mut r, look, w, h, view);
                r.render(&p).unwrap();
                let (pw, ph, rgba) = r.read_rgba().unwrap();
                let path = out.join(format!("settings-{}-{name}-{size}.png", view.name()));
                write_png(&path, pw, ph, &rgba).unwrap();
                println!("{}", path.display());
            }
        }
    }
    for (name, w, h) in [
        ("feed-desktop", 1280.0, 720.0),
        ("feed-phone", 390.0, 844.0),
        ("feed-phone-412", 412.0, 900.0),
        ("feed-1080p", 1920.0, 1080.0),
    ] {
        let p = feed_scene(&Skin::new(Theme::cinema()), &mut r, w, h);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{name}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
    for (name, w, h) in [
        ("game-720p", 1280.0, 720.0),
        ("game-1080p", 1920.0, 1080.0),
        ("game-phone", 390.0, 844.0),
        ("game-phone-412", 412.0, 900.0),
    ] {
        let skin = Skin::new(Theme::cinema());
        for (part, p) in [
            ("controls", stick_scene(&skin, w, h)),
            ("level", level_scene(&skin, w, h)),
            ("assets", assets_scene(&skin, w, h)),
            ("anim", anim_scene(&skin, w, h)),
            ("particles", particles_scene(&skin, w, h)),
            ("store", store_scene(&skin, w, h)),
            ("audio", audio_scene(&skin, w, h)),
        ] {
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("{name}-{part}.png"));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
        }
    }
    for (name, w, h) in [
        ("camera-720p", 1280.0, 720.0),
        ("camera-1080p", 1920.0, 1080.0),
        ("camera-phone", 390.0, 844.0),
        ("camera-phone-412", 412.0, 900.0),
    ] {
        let skin = Skin::new(Theme::cinema());
        for (name, p) in [
            (name.to_string(), camera_scene(&skin, w, h)),
            (
                name.replace("camera", "physics"),
                physics_scene(&skin, w, h),
            ),
        ] {
            r.render(&p).unwrap();
            let (pw, ph, rgba) = r.read_rgba().unwrap();
            let path = out.join(format!("{name}.png"));
            write_png(&path, pw, ph, &rgba).unwrap();
            println!("{}", path.display());
        }
    }
    let toasts = [
        ("toast-cinema", Theme::cinema(), 1280.0, 800.0),
        ("toast-daylight", Theme::daylight(), 1280.0, 800.0),
        ("toast-phone", Theme::cinema(), 390.0, 844.0),
        ("toast-phone-412", Theme::cinema(), 412.0, 900.0),
        ("toast-1080p", Theme::cinema(), 1920.0, 1080.0),
    ];
    for (name, theme, w, h) in toasts {
        let p = toast_scene(&Skin::new(theme), &mut r, w, h);
        r.render(&p).unwrap();
        let (pw, ph, rgba) = r.read_rgba().unwrap();
        let path = out.join(format!("{name}.png"));
        write_png(&path, pw, ph, &rgba).unwrap();
        println!("{}", path.display());
    }
}
