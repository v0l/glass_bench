use glass_bench::core::dialog::Dialog;
use glass_bench::core::flow::{
    Align, Edges, FlexStyle, GridItem, GridStyle, Item, Justify, Placement, Track, flex, grid,
    repeat,
};
use glass_bench::core::keyboard::Keyboard;
use glass_bench::core::scroll::{Axis, FocusVia, ScrollSource};
use glass_bench::core::settings::{Category, Row, SettingsModel};
use glass_bench::core::text_field::TextField;
use glass_bench::render::{Painter, Renderer, TextStyle};
use glass_bench::ui::{
    BarColumns, CardArt, CardLook, ColumnWidth, GLYPHS, Glow, Hint, ListMetrics, ListView, Look,
    ScrollController, ScrollViewStyle, Segment, SegmentedConfig, SegmentedState, SettingsView,
    SliderSpec, SliderState, Surface, TextInputState, ThemedText, ToastConfig, ToastSpec,
    ToastStack, back_pill, back_pill_layout, backdrop_gradient, bar_columns, card, dialog,
    dialog_layout, focus_key, glowing_backdrop, glyph_badge, hint_bar, hint_bar_layout,
    keyboard_layout, layout_segments, layout_toasts, list_view, measure_segments, measure_toasts,
    panel, panel_frame_with, scroll_view, segmented_control, signal_bars, skeleton_row, slider,
    slider_layout, text_input, text_input_layout, themed_text, toast_stack,
};
use glass_bench::{Rect, Scale, Skin};

fn list_rows(content: Rect, row_h: f32, n: usize) -> Vec<Rect> {
    flex(
        Rect::new(content.x, content.y, content.w, row_h * n as f32),
        &FlexStyle::column().gap(6.0),
        &vec![Item::auto(0.0, row_h - 6.0).shrink(0.0); n],
    )
}

pub const SIZES: [(&str, f32, f32); 4] = [
    ("1280x720", 1280.0, 720.0),
    ("1920x1080", 1920.0, 1080.0),
    ("390x844", 390.0, 844.0),
    ("412x900", 412.0, 900.0),
];

fn backdrop(p: &mut Painter, skin: &Skin, w: f32, h: f32) {
    let th = skin.theme;
    backdrop_gradient(
        p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
}

const PLAN_SPACE: glass_bench::ui::PlanSpace = glass_bench::ui::PlanSpace {
    width: 1000.0,
    height: 700.0,
};

pub fn plan_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    use glass_bench::Quality;
    use glass_bench::ui::{PlanPlacement, RoomTileLook, RoomTileSpec, room_tile, room_tile_layout};
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.snapshot_backdrop();
    p.push_scale_about(0.0, 0.0, sc.factor);
    let area = Rect::new(0.0, 0.0, sc.width_dp, sc.height_dp);
    let place = PlanPlacement::fit(area.inflate(-sc.dp(sc.min_touch()) * 0.5), PLAN_SPACE);
    let q = Quality::High.profile();
    let lines = ["Lights on", "Door locked", "Window open", "Motion 2m ago"];
    let rooms = [
        ("Kitchen", "21.5", [20.0, 20.0, 300.0, 240.0], 1.0, 0.0, 0.0),
        (
            "Living room",
            "22.0",
            [340.0, 20.0, 400.0, 300.0],
            0.0,
            1.0,
            1.0,
        ),
        ("Hall", "2", [760.0, 20.0, 200.0, 300.0], 0.0, 0.0, 0.0),
        (
            "Bedroom",
            "19.0",
            [20.0, 280.0, 300.0, 400.0],
            0.6,
            0.0,
            0.0,
        ),
        ("Bath", "23", [340.0, 340.0, 120.0, 60.0], 0.0, 0.0, 0.0),
    ];
    for (name, hero, r, lit, focus, alarm) in rooms {
        let spec = RoomTileSpec {
            name,
            hero,
            lines: &lines,
        };
        let placed = place.place(Rect::new(r[0], r[1], r[2], r[3]));
        let layout = room_tile_layout(skin, &sc, placed, &spec);
        let look = RoomTileLook {
            focus,
            alarm: if name == "Hall" { 1.0 } else { alarm },
            lit,
            clock: 0.0,
        };
        room_tile(&mut p, skin, &q, &layout, &spec, &look);
    }
    p.pop_transform();
    p
}

pub fn scroll_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let (dw, dh) = (sc.dp(w), sc.dp(h));
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.push_scale_about(0.0, 0.0, sc.factor);
    let pill = back_pill_layout(r, skin, &sc, 24.0, 24.0);
    back_pill(&mut p, skin, &pill, 0.0);
    let area = Rect::new(
        24.0,
        pill.hit.bottom() + 24.0,
        dw - 48.0,
        dh - pill.hit.bottom() - 48.0,
    );
    let row_h = 64.0;
    let mut ctl = ScrollController::new(&th, Axis::Vertical);
    ctl.set_extent(row_h * 120.0, area.h);
    ctl.scroller_mut()
        .scroll_by(ScrollSource::Wheel, row_h * 6.5);
    scroll_view(
        &mut p,
        skin,
        area,
        &ctl,
        ScrollViewStyle::default(),
        |p, content| {
            for (i, rect) in list_rows(content, row_h, 120).into_iter().enumerate() {
                p.fill(
                    rect,
                    th.list.row_radius,
                    skin.paper(if i == 8 { th.focus.fill } else { 0.08 }),
                );
                let ink = if i == 8 { th.ink } else { skin.paper(0.9) };
                p.text(
                    rect.x + 20.0,
                    rect.y + (rect.h - 28.0 * th.type_scale.line_height) * 0.5,
                    &format!("Row {}", i + 1),
                    TextStyle::new(28.0, th.type_scale.medium, ink)
                        .width(rect.w)
                        .lines(1),
                );
            }
        },
    );
    p.pop_transform();
    p
}

pub fn end_row_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32, inset: bool) -> Painter {
    let th = skin.theme;
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let (dw, dh) = (sc.dp(w), sc.dp(h));
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.push_scale_about(0.0, 0.0, sc.factor);
    let pill = back_pill_layout(r, skin, &sc, 24.0, 24.0);
    back_pill(&mut p, skin, &pill, 0.0);
    let area = Rect::new(
        24.0,
        pill.hit.bottom() + 24.0,
        dw - 48.0,
        dh - pill.hit.bottom() - 48.0,
    );
    let row_h = 64.0;
    let rows = 80usize;
    let last = rows - 1;
    let mut ctl = ScrollController::new(&th, Axis::Vertical);
    ctl.set_extent(row_h * rows as f32, area.h);
    let anchor = ctl.scroller().config().target;
    if inset {
        let trailing = anchor.trailing_for(row_h - 6.0, area.h);
        ctl.scroller_mut().set_insets(0.0, trailing);
    }
    ctl.scroller_mut()
        .focus_item(last as f32 * row_h, row_h - 6.0, FocusVia::Key);
    for _ in 0..600 {
        ctl.scroller_mut().step(1.0 / 60.0);
    }
    scroll_view(
        &mut p,
        skin,
        area,
        &ctl,
        ScrollViewStyle::default(),
        |p, content| {
            for (i, rect) in list_rows(content, row_h, rows).into_iter().enumerate() {
                let on = i == last;
                p.fill(
                    rect,
                    th.list.row_radius,
                    skin.paper(if on { th.focus.fill } else { 0.08 }),
                );
                let ink = if on { th.ink } else { skin.paper(0.9) };
                p.text(
                    rect.x + 20.0,
                    rect.y + (rect.h - 28.0 * th.type_scale.line_height) * 0.5,
                    &format!("Row {}", i + 1),
                    TextStyle::new(28.0, th.type_scale.medium, ink)
                        .width(rect.w)
                        .lines(1),
                );
            }
        },
    );
    let line_y = area.y + area.h * anchor.anchor();
    p.fill(
        Rect::new(area.x, line_y, area.w, 1.0),
        0.0,
        th.accent.alpha(0.9),
    );
    p.pop_transform();
    p
}

pub fn settings_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let model = SettingsModel::new(vec![
        Category::new(
            "display",
            "Display",
            vec![
                Row::toggle("night", "Night mode", true),
                Row::choice("scale", "Text size", &["Small", "Medium", "Large"], 1),
                Row::number("bright", "Brightness", 70.0, 0.0, 100.0, 10.0),
                Row::link(
                    "advanced",
                    "Advanced",
                    vec![Row::toggle("hdr", "HDR output", false)],
                ),
            ],
        ),
        Category::new(
            "audio",
            "Audio",
            vec![
                Row::choice("out", "Output", &["Speakers", "HDMI"], 0),
                Row::action("test", "Play test tone"),
            ],
        ),
        Category::new(
            "network",
            "Network",
            vec![Row::text("name", "Device name", "Living room")],
        ),
    ]);
    let mut v = SettingsView::new(&skin.theme, model);
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.push_scale_about(0.0, 0.0, sc.factor);
    let area = Rect::new(32.0, 32.0, sc.dp(w) - 64.0, sc.dp(h) - 64.0);
    v.open("display");
    v.paint(&mut p, skin, area);
    p.pop_transform();
    p
}

pub fn keyboard_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    let mut kb = Keyboard::qwerty(false, "Search").with_text("@ % W m W m");
    kb.focus_cell(2, 3);
    let pad = (w * 0.04).min(48.0);
    let area = Rect::new(pad, h * 0.3, w - pad * 2.0, h * 0.6);
    let l = keyboard_layout(&kb, area, 96.0, 28.0);
    glass_bench::ui::keyboard_fitted(&mut p, skin, r, &kb, &l, focus_key(&kb, 1.0));
    p.text(
        pad,
        h * 0.12,
        &kb.shown(),
        TextStyle::new(
            skin.theme.type_scale.title,
            skin.theme.type_scale.medium,
            skin.paper(0.95),
        ),
    );
    p
}

pub fn transport_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    use glass_bench::ui::{
        ChipState, SeekSpec, bubble, bubble_rect, chip, chip_label, seek_bar, seek_times,
    };
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    let pad = (w * 0.04).min(48.0);
    let time_size = if w < 500.0 { 20.0 } else { 26.0 };
    let side = (w * 0.1).clamp(72.0, 104.0);
    let labels = ["Pause", "Subs", "Audio"];
    let icons = glass_bench::ui::ICONS;
    let gap = skin.theme.spacing.pill_gap;
    let avail = w - pad * 2.0;
    let chip_h = glass_bench::core::scale::MIN_TOUCH_DP;
    let chip_min_w = glass_bench::ui::ICON_EXTENT_W.max(chip_h);
    let cols = (((avail + gap) / (chip_min_w + gap)).floor() as usize).clamp(1, icons.len());
    let chip_w = ((avail + gap) / cols as f32 - gap).min(chip_min_w * 1.6);
    let rows = icons.len().div_ceil(cols);
    let pitch = chip_h + gap;
    let top = h - pad - rows as f32 * pitch + gap;
    let state_y = top - pitch - gap;
    let state_w = chip_min_w * 1.6;
    let track_height = 10.0;
    let times_clearance = time_size * skin.theme.type_scale.line_height + gap;
    let track_y = (h * 0.6).min(state_y - track_height - times_clearance);
    let track = Rect::new(
        pad + side + 12.0,
        track_y,
        (w - (pad + side + 12.0) * 2.0).max(40.0),
        track_height,
    );
    let spec = SeekSpec {
        shown: 0.4,
        marks: &[0.2, 0.7],
        accent: skin.theme.accent,
        focus: true,
    };
    let knob = seek_bar(&mut p, skin, track, &spec);
    seek_times(
        &mut p, skin, track, "12:04", "-18:30", time_size, side, 12.0,
    );
    let rect = bubble_rect(track, track.y, knob.x + knob.w * 0.5, 120.0, 56.0, 40.0);
    bubble(&mut p, skin, rect, "12:04", 56.0, 30.0);
    let states = [ChipState::Rest, ChipState::Focus, ChipState::Open];
    let state_rects = flex(
        Rect::new(pad, state_y, avail, chip_h),
        &FlexStyle::row().gap(gap).align_items(Align::Start),
        &[Item::sized(state_w, chip_h); 3],
    );
    for ((state, label), r) in states.into_iter().zip(labels).zip(state_rects) {
        chip(&mut p, skin, r, state, skin.theme.accent);
        chip_label(&mut p, skin, r, label, 22.0, state);
    }
    let icon_rects = grid(
        Rect::new(pad, top, avail, rows as f32 * pitch),
        &GridStyle::new(repeat(cols, Track::Px(chip_w)))
            .auto_row(Track::Px(chip_h))
            .gap(gap, gap),
        &vec![GridItem::new(Item::auto(0.0, 0.0), Placement::auto()); icons.len()],
    );
    for (which, r) in icons.into_iter().zip(icon_rects) {
        chip(&mut p, skin, r, ChipState::Rest, skin.theme.accent);
        glass_bench::ui::icon_with(
            &mut p,
            r,
            which,
            "10",
            skin.theme.type_scale.bold,
            skin.paper(0.95),
            &skin.theme.icons,
        );
    }
    p
}

pub fn heart_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    let boxes = [48.0, 96.0, 192.0];
    let gap = 24.0;
    let rows = flex(
        Rect::new(0.0, h * 0.5 - 200.0, w, 402.0),
        &FlexStyle::column().gap(18.0),
        &[Item::auto(0.0, 192.0), Item::auto(0.0, 192.0)],
    );
    for (row, which) in rows
        .into_iter()
        .zip([glass_bench::ui::Icon::Like, glass_bench::ui::Icon::Liked])
    {
        let cells = flex(
            row,
            &FlexStyle::row()
                .gap(gap)
                .justify(Justify::Center)
                .align_items(Align::Center),
            &boxes.map(|side| Item::sized(side, side).shrink(0.0)),
        );
        for r in cells {
            glass_bench::ui::icon_with(
                &mut p,
                r,
                which,
                "",
                700,
                skin.paper(0.95),
                &skin.theme.icons,
            );
        }
    }
    p
}

pub fn epg_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    use glass_bench::ui::{EpgBlockSpec, epg_block, epg_now_line, epg_time_tick_within};
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    let pad = (w * 0.04).min(48.0);
    let y = h * 0.3;
    let area = Rect::new(pad, y, w - pad * 2.0, 300.0);
    for i in 0..3 {
        epg_time_tick_within(
            &mut p,
            skin,
            r,
            pad + i as f32 * 180.0,
            y - 44.0,
            &format!("{}:00", 20 + i),
            w - pad,
        );
    }
    let rows = [
        ("News", Some(0.4), false, false, false),
        ("Late Film", None, false, true, false),
        ("No guide data", None, true, false, false),
    ];
    let blocks = flex(
        Rect::new(pad, y, w - pad * 2.0, 3.0 * 82.0),
        &FlexStyle::column().gap(6.0).align_items(Align::Start),
        &[Item::sized((w - pad * 2.0).min(420.0), 76.0); 3],
    );
    for ((title, progress, empty, focused, _), r) in rows.into_iter().zip(blocks) {
        epg_block(
            &mut p,
            skin,
            r,
            &EpgBlockSpec {
                title,
                time: "20:00 to 21:00",
                progress,
                empty,
                focused,
                focus: if focused { 1.0 } else { 0.0 },
                clip: area,
            },
        );
    }
    epg_now_line(&mut p, pad + 120.0, y - 44.0, y + 250.0, skin.theme.accent);
    p
}

pub fn key_hints_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.snapshot_backdrop();
    let hints = [
        Hint {
            key: "Arrows",
            label: "move",
        },
        Hint {
            key: "Enter",
            label: "select",
        },
        Hint {
            key: "Esc",
            label: "back",
        },
        Hint {
            key: "Tab",
            label: "next",
        },
        Hint {
            key: "F11",
            label: "fullscreen",
        },
    ];
    let area = Rect::new(0.0, 0.0, w, h);
    let layout = hint_bar_layout(r, skin, &hints, area, h - 92.0);
    hint_bar(&mut p, skin, &hints, &layout, 1.0);
    p
}

pub fn levels_scene(_r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    glowing_backdrop(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.2),
        160.0,
        &[Glow {
            rect: Rect::new(0.0, 0.0, w, h * 0.6),
            color: th.accent.alpha(0.12),
        }],
    );
    let tile = 72.0;
    let cols = ((w - 48.0) / (tile + 16.0)).floor().max(1.0) as usize;
    let tiles = grid(
        Rect::new(24.0, 24.0, w - 48.0, h),
        &GridStyle::new(repeat(cols, Track::Px(tile)))
            .auto_row(Track::Px(tile))
            .gap(16.0, 16.0),
        &vec![GridItem::new(Item::auto(0.0, 0.0), Placement::auto()); GLYPHS.len()],
    );
    for (g, r) in GLYPHS.iter().zip(tiles) {
        glyph_badge(&mut p, r, *g, th.accent, th.ink);
    }
    let rows = GLYPHS.len().div_ceil(cols) as f32;
    let y = 24.0 + rows * (tile + 16.0) + 16.0;
    signal_bars(&mut p, 24.0, y, 3, th.paper);
    let fractions = [0.2, 0.5, 0.9, 0.6, 0.3, 0.7, 0.4, 0.8];
    bar_columns(
        &mut p,
        Rect::new(120.0, y, (w - 144.0).min(300.0), 48.0),
        &fractions,
        BarColumns {
            gap: 6.0,
            radius: 3.0,
            min_width: 2.0,
        },
        &mut |i| if i % 2 == 0 { th.paper } else { th.accent },
    );
    themed_text(
        &mut p,
        skin,
        (24.0, y + 72.0),
        "Levels and glyphs",
        ThemedText {
            size: 28.0,
            weight: 500,
            alpha: 0.8,
            width: w - 48.0,
            lines: 1,
            align: glass_bench::render::TextAlign::Left,
        },
    );
    p
}

pub fn glass_scene(_r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    let mut th = skin.theme;
    th.glass.rim_top_alpha = 0.7;
    th.glass.rim_bottom_alpha = 0.25;
    th.glass.inner_shadow_alpha = 0.35;
    let look = Look::from_theme(th);
    let skin = Skin::new(th);
    let mut p = Painter::new(w, h);
    glowing_backdrop(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.3),
        160.0,
        &[Glow {
            rect: Rect::new(0.0, 0.0, w, h * 0.6),
            color: th.accent.alpha(0.3),
        }],
    );
    let surface = |p: &mut Painter, s: Surface, r: Rect, radius: f32| {
        look.paint_fx(p, r, radius, look.style(s).rest.as_slice());
    };
    let label = |p: &mut Painter, skin: &Skin, at: (f32, f32), width: f32, text: &str| {
        themed_text(
            p,
            skin,
            at,
            text,
            ThemedText {
                size: 16.0,
                weight: 500,
                alpha: 0.9,
                width,
                lines: 1,
                align: glass_bench::render::TextAlign::Left,
            },
        );
    };
    let pw = (w - 32.0).min(560.0);
    let panel = Rect::new((w - pw) * 0.5, 24.0, pw, 440.0);
    surface(&mut p, Surface::Panel, panel, 24.0);
    let inner = Rect::new(panel.x + 16.0, panel.y + 16.0, pw - 32.0, 408.0);
    let search = Rect::new(inner.x, inner.y, inner.w, 44.0);
    surface(&mut p, Surface::Field, search, search.h * 0.5);
    label(
        &mut p,
        &skin,
        (search.x + 20.0, search.y + 12.0),
        200.0,
        "Pill field",
    );
    let halves = |y: f32, height: f32| {
        grid(
            Rect::new(inner.x, y, inner.w, height),
            &GridStyle::new(repeat(2, Track::Fr(1.0)))
                .auto_row(Track::Px(height))
                .gap(12.0, 12.0),
            &[GridItem::new(Item::auto(0.0, 0.0), Placement::auto()); 2],
        )
    };
    for (tile, name) in halves(inner.y + 56.0, 72.0)
        .into_iter()
        .zip(["Tile", "Tile"])
    {
        surface(&mut p, Surface::Field, tile, 16.0);
        label(
            &mut p,
            &skin,
            (tile.x + 14.0, tile.y + 26.0),
            tile.w - 28.0,
            name,
        );
    }
    let capsule_w = 44.0;
    let body_y = inner.y + 140.0;
    let body_h = inner.y + inner.h - body_y;
    let columns_w = inner.w - capsule_w - 12.0;
    let columns = grid(
        Rect::new(inner.x, body_y, columns_w, body_h),
        &GridStyle::new(repeat(2, Track::Fr(1.0)))
            .auto_row(Track::Px(body_h))
            .gap(8.0, 8.0),
        &[GridItem::new(Item::auto(0.0, 0.0), Placement::auto()); 2],
    );
    for (column, name) in columns.into_iter().zip(["Left", "Right"]) {
        surface(&mut p, Surface::Field, column, 12.0);
        for i in 0..4 {
            let at = (column.x + 12.0, column.y + 12.0 + i as f32 * 32.0);
            label(&mut p, &skin, at, column.w - 24.0, name);
        }
    }
    let capsule = Rect::new(inner.x + inner.w - capsule_w, body_y, capsule_w, body_h);
    surface(&mut p, Surface::Field, capsule, capsule_w * 0.5);
    bar_columns(
        &mut p,
        Rect::new(capsule.x + 18.0, capsule.y + 20.0, 8.0, capsule.h - 40.0),
        &[0.45],
        BarColumns {
            gap: 0.0,
            radius: 4.0,
            min_width: 8.0,
        },
        &mut |_| th.accent,
    );
    p
}

pub fn frames_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let (dw, dh) = (sc.dp(w), sc.dp(h));
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.snapshot_backdrop();
    p.push_scale_about(0.0, 0.0, sc.factor);
    let pad = 32.0;
    let col = dw - pad * 2.0;
    let frame = panel_frame_with(&th.panel, Rect::new(0.0, 0.0, dw, dh), dw, dh, 40.0);
    panel(&mut p, skin, &frame, Some(th.name));
    let x = frame.inner.x;
    let col = col.min(frame.inner.w);
    let mut y = frame.inner.y + 8.0;
    let card_w = (col * 0.4).min(240.0);
    let art = CardArt {
        title: "Card",
        from: th.accent,
        to: th.ink,
        image: None,
        progress: Some(0.4),
        tag: Some("New"),
        tag_fill: None,
        note: None,
    };
    let card_rect = Rect::new(x, y, card_w, card_w * 0.6);
    card(
        r,
        &mut p,
        skin,
        card_rect,
        &art,
        &CardLook::new(skin, 0.0),
        0.0,
        &mut |_, _| {},
    );
    skeleton_row(
        &mut p,
        skin,
        card_rect.right() + th.frame.gap * 2.0,
        y,
        card_w * 0.5,
        card_w * 0.6,
        card_w * 0.5 + th.frame.gap,
        2,
        0.0,
    );
    y += card_w * 0.6 + th.card.title_gap + 40.0;
    let cols = [ColumnWidth::Flex(2.0), ColumnWidth::Flex(1.0)];
    let m = ListMetrics::new(3, 56.0, th.frame.gap, 0);
    let view = ListView {
        area: Rect::new(x, y, col, m.content_height()),
        metrics: m,
        columns: &cols,
        focus: Some((1, 1.0)),
        selected: Some(0),
        loading: None,
    };
    list_view(&mut p, skin, &view, &0.0_f32, |p, row| {
        let ink = skin.txt(0.9).mix(th.ink, row.focus);
        for (c, t) in row.cells.iter().zip(["Row", "On"]) {
            p.text(
                c.x,
                c.y + (c.h - 24.0 * th.type_scale.line_height) * 0.5,
                t,
                TextStyle::new(24.0, th.type_scale.medium, ink).width(c.w),
            );
        }
    });
    y += m.content_height() + th.frame.gap * 2.0;
    let field = TextField::new(40).with_text("Text");
    let l = text_input_layout(&th, Rect::new(x, y, col, th.text_input.min_height));
    let st = TextInputState::new(&th);
    text_input(&mut p, skin, r, &l, &field, &st, 1.0, "");
    y += l.bounds.h + th.frame.gap * 2.0;
    let segs = [
        Segment::new("One"),
        Segment::new("Two"),
        Segment::new("Three"),
    ];
    let cfg = SegmentedConfig::default();
    let sm = measure_segments(r, skin, &segs, &cfg);
    let sl = layout_segments(&th.segmented, &sm, Rect::new(x, y, col, 0.0), &cfg);
    let mut ss = SegmentedState::new(&th, segs.len(), 1);
    ss.fit(&sl);
    for _ in 0..120 {
        ss.step(1.0 / 60.0);
    }
    segmented_control(&mut p, skin, &segs, &sl, &ss);
    let sx = sl.track.right() + th.frame.gap * 2.0;
    let side = x + col - sx >= 200.0;
    let area = if side {
        Rect::new(sx, y, x + col - sx, sl.track.h)
    } else {
        Rect::new(x, y + sl.track.h + th.frame.gap, col, th.slider.min_height)
    };
    let l = slider_layout(&th.slider, area);
    let s = SliderState::new(&th, SliderSpec::new(0.0, 100.0, 10.0), 60.0);
    slider(&mut p, skin, &l, &s, 0.0, "60%");
    p.pop_transform();
    let mut st = ToastStack::new(&th, ToastConfig::default());
    st.push(ToastSpec::new("Saved").action("Undo"));
    for _ in 0..120 {
        st.step(1.0 / 60.0);
    }
    let views = st.views();
    let m = measure_toasts(r, skin, &views);
    let tl = layout_toasts(
        &th,
        &ToastConfig::default(),
        &views,
        &m,
        Rect::new(0.0, 0.0, w, h),
    );
    toast_stack(&mut p, skin, &views, &tl);
    p
}

pub fn badge_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    use glass_bench::ui::{Badge, BadgeMark, Corner, Icon, badge_pair, corner_badge};
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    let th = skin.theme;
    let margin = th.spacing.tab_pad;
    let stacked = w < h;
    let tile_w = if stacked {
        w - margin * 2.0
    } else {
        (w - margin * 3.0) * 0.5
    };
    let tile_h = tile_w * 9.0 / 16.0;
    let second = if stacked {
        Rect::new(margin, margin * 2.0 + tile_h, tile_w, tile_h)
    } else {
        Rect::new(margin * 2.0 + tile_w, margin, tile_w, tile_h)
    };
    let tiles = [Rect::new(margin, margin, tile_w, tile_h), second];
    for t in tiles {
        p.fill(t, th.radii.card, th.paper.alpha(0.12));
    }
    let live = Badge {
        text: "31 watching",
        mark: BadgeMark::Dot,
        ink: th.paper,
    };
    let total = Badge {
        text: "4K",
        mark: BadgeMark::Icon(Icon::Signal),
        ink: th.accent,
    };
    badge_pair(r, &mut p, skin, tiles[0], true, Some(&live), Some(&total));
    let names = ["Top left", "Top right", "Bottom left", "Bottom right"];
    for (corner, text) in Corner::ALL.into_iter().zip(names) {
        let b = Badge {
            text,
            mark: BadgeMark::None,
            ink: th.paper,
        };
        corner_badge(r, &mut p, skin, tiles[1], corner, &b);
    }
    p
}

pub fn avatar_scene(skin: &Skin, w: f32, h: f32) -> Painter {
    use glass_bench::ui::{AvatarSpec, avatar, avatar_layout};
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    let th = skin.theme;
    let m = th.avatar_metrics();
    let margin = th.spacing.tab_pad;
    let side = ((w - margin * 4.0) / 3.0)
        .min(h * 0.25)
        .max(m.ring_width * 8.0);
    let ringed = [true, false, true];
    let items = vec![Item::auto(side, side).shrink(0.0); ringed.len()];
    let cells = flex(
        Rect::new(margin, margin, w - margin * 2.0, side),
        &FlexStyle::row().gap(margin),
        &items,
    );
    for (cell, ringed) in cells.into_iter().zip(ringed) {
        let layout = avatar_layout(&m, cell, ringed);
        avatar(
            &mut p,
            skin,
            &layout,
            &AvatarSpec {
                image: None,
                ringed,
            },
        );
    }
    p
}

pub fn icon_tabs_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    use glass_bench::ui::{Icon, floating_bar};
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    let th = skin.theme;
    let tabs = [
        Segment::new("Home").mark(Icon::Grid),
        Segment::new("Live").mark(Icon::Signal),
        Segment::new("Saved").mark(Icon::Like),
    ];
    let cfg = SegmentedConfig {
        stacked: true,
        floating: true,
        overflow: glass_bench::ui::Overflow::Scroll,
        width: glass_bench::ui::SegmentWidth::Equal,
        ..Default::default()
    };
    let m = measure_segments(r, skin, &tabs, &cfg);
    let margin = th.segmented.float_inset;
    let l = layout_segments(
        &th.segmented,
        &m,
        Rect::new(0.0, 0.0, (w - margin * 2.0).min(480.0), 0.0),
        &cfg,
    );
    let at = floating_bar(
        &th.segmented,
        Rect::new(0.0, 0.0, w, h),
        Rect::new(0.0, 0.0, l.track.w, l.track.h),
    );
    p.push_translate(at.x, at.y);
    let st = SegmentedState::new(&th, tabs.len(), 0);
    segmented_control(&mut p, skin, &tabs, &l, &st);
    p.pop_transform();
    p
}

pub fn header_bar_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    use glass_bench::ui::{HeaderBarSlots, header_bar, header_bar_layout};
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    let th = skin.theme;
    let slots = HeaderBarSlots {
        leading_w: th.spacing.button_height,
        trailing_w: th.spacing.button_height,
    };
    let l = header_bar_layout(
        &th.header_bar_metrics(),
        Rect::new(0.0, th.spacing.tab_pad, w, h),
        slots,
    );
    header_bar(r, &mut p, skin, &l, "Header");
    p.fill(l.leading, th.radii.card, th.paper.alpha(0.2));
    p.fill(l.trailing, th.radii.card, th.accent.alpha(0.5));
    p
}

fn picture(r: &mut Renderer, seed: u32) -> glass_bench::ui::CardImage {
    let (w, h) = (96u32, 54u32);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let sky = (y * 255 / h) as u8;
            let sun = (x as i32 - 24 - 20 * seed as i32).pow(2) + (y as i32 - 18).pow(2) < 90;
            let hill = y > h * 2 / 3 + (x * (seed + 1)) % 9;
            let c = match (sun, hill) {
                (_, true) => [30, 70 + 20 * seed as u8, 60],
                (true, _) => [250, 236, 200],
                _ => [90 + sky / 3, 130 + sky / 4, 190],
            };
            px.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    glass_bench::ui::CardImage {
        tex: r.create_texture(w, h, &px),
        size: (w, h),
        fade: 1.0,
        accent: glass_bench::core::Color::new(0.5, 0.62, 0.8, 1.0),
    }
}

pub fn card_focus_scene(
    r: &mut Renderer,
    skin: &Skin,
    w: f32,
    h: f32,
) -> (Painter, Vec<glass_bench::core::Control>) {
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, skin.theme.ink);
    let narrow = w < 700.0;
    let (cw, gap) = if narrow { (220.0, 40.0) } else { (420.0, 90.0) };
    let ch = cw * 9.0 / 16.0;
    let mut out = Vec::new();
    for i in 0..3u32 {
        let step = i as f32;
        let rect = if narrow {
            Rect::new((w - cw) * 0.5, 60.0 + step * (ch + gap * 2.0), cw, ch)
        } else {
            Rect::new(150.0 + step * (cw + gap), h * 0.35, cw, ch)
        };
        let image = picture(r, i);
        let focus = if i == 1 { 1.0 } else { 0.0 };
        let art = glass_bench::ui::CardArt {
            title: ["Harbour Lights", "Tide Tables", "Gannet Rock"][i as usize],
            from: image.accent,
            to: image.accent,
            image: Some(image),
            progress: None,
            tag: None,
            tag_fill: None,
            note: None,
        };
        let look = glass_bench::ui::CardLook::new(skin, focus);
        glass_bench::ui::card(r, &mut p, skin, rect, &art, &look, 0.0, &mut |_, _| {});
        let grown = rect.scale_about_center(skin.card_growth(focus).1);
        out.push(glass_bench::core::Control::new(art.title, grown).focused(i == 1));
    }
    (p, out)
}

pub fn image_card_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    let margin = 16.0;
    let card_w = (w - margin * 2.0).min(648.0);
    let card = Rect::new(margin, margin, card_w, card_w * 0.56);
    let spec = glass_bench::ui::ImageCardSpec {
        title: "Featured stream with a long title that wraps",
        meta: "1.2k watching",
        image: None,
    };
    let layout = glass_bench::ui::image_card_layout(r, skin, card, &spec);
    glass_bench::ui::image_card(&mut p, skin, &layout, &spec);
    let y = card.bottom() + margin;
    let first = glass_bench::ui::accent_button(r, &mut p, skin, "Watch stream", margin, y, 0.0);
    glass_bench::ui::accent_button(
        r,
        &mut p,
        skin,
        "Watch stream",
        margin,
        first.bottom() + margin,
        1.0,
    );
    p
}

pub fn dialog_scene(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.snapshot_backdrop();
    let d = Dialog::confirm(
        "Keep these settings?",
        "The display reverts in 10 seconds unless you keep them.",
        "Keep",
        "Revert",
    );
    let l = dialog_layout(r, skin, &d, Rect::new(0.0, 0.0, w, h));
    dialog(&mut p, skin, &d, &l, 1.0);
    p
}

pub fn holes_scene(skin: &Skin, w: f32, h: f32) -> (Painter, Vec<(u32, Rect)>) {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    let pad = (w.min(h) * 0.08).round();
    let side = ((w - pad * 3.0) / 2.0).min(h - pad * 2.0).max(8.0);
    let top = ((h - side) / 2.0).round();
    let cells = grid(
        Rect::new(0.0, 0.0, w, h),
        &GridStyle::new(vec![
            Track::Px(pad),
            Track::Px(side),
            Track::Px(pad),
            Track::Px(side),
            Track::MinFr(0.0, 1.0),
        ])
        .rows(vec![
            Track::Px(top),
            Track::Px(side),
            Track::MinFr(0.0, 1.0),
        ]),
        &[
            GridItem::new(Item::auto(0.0, 0.0), Placement::at(1, 1)),
            GridItem::new(Item::auto(0.0, 0.0), Placement::at(3, 1)),
            GridItem::new(Item::auto(0.0, 0.0), Placement::at(0, 0).span(5, 1)),
            GridItem::new(Item::auto(0.0, 0.0), Placement::at(0, 2).span(5, 1)),
            GridItem::new(Item::auto(0.0, 0.0), Placement::at(0, 1)),
            GridItem::new(Item::auto(0.0, 0.0), Placement::at(2, 1)),
            GridItem::new(Item::auto(0.0, 0.0), Placement::at(4, 1)),
            GridItem::new(
                Item::sized(side * 0.4, 28.0)
                    .margin(Edges::all(12.0))
                    .align_self(Align::Start)
                    .justify_self(Align::Start),
                Placement::at(1, 1),
            ),
        ],
    );
    let (left, right, badge) = (cells[0], cells[1], cells[7]);
    for s in &cells[2..7] {
        p.fill(*s, 0.0, th.accent.alpha(0.35));
    }
    p.fill(badge, 14.0, th.accent.alpha(0.85));
    (p, vec![(1, left), (2, right)])
}

const SVG_PLAY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M8 5v14l11-7z"/></svg>"##;
fn svg_heart() -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="{}"/></svg>"##,
        glass_bench::ui::HEART_PATH
    )
}
const SVG_RING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" stroke-width="3"/><path d="M7 12l3.5 3.5L17 9" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;
const SVG_BADGE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff8a00"/><stop offset="1" stop-color="#0a84ff"/></linearGradient><clipPath id="c"><circle cx="12" cy="12" r="10"/></clipPath></defs><g clip-path="url(#c)"><rect width="24" height="24" fill="url(#g)"/><path d="M0 16C6 10 12 20 24 12V24H0z" fill="#ffffff" fill-opacity="0.35"/></g></svg>"##;

pub struct SvgDemo {
    mono: [glass_bench_svg::SvgImage; 3],
    own: glass_bench_svg::SvgImage,
    slots: Vec<Option<glass_bench_svg::SvgSlot>>,
    next: usize,
}

impl SvgDemo {
    pub fn new() -> SvgDemo {
        use glass_bench_svg::{SvgColor, SvgImage};
        SvgDemo {
            mono: [SVG_PLAY, &svg_heart(), SVG_RING]
                .map(|s| SvgImage::parse(s.as_bytes(), SvgColor::Mono).unwrap()),
            own: SvgImage::parse(SVG_BADGE.as_bytes(), SvgColor::Own).unwrap(),
            slots: Vec::new(),
            next: 0,
        }
    }

    fn draw(
        &mut self,
        pen: (&mut Painter, &mut Renderer, &mut glass_bench_svg::SvgCache),
        image: Option<usize>,
        cell: Rect,
        fit: glass_bench_svg::SvgFit,
        tint: glass_bench::Color,
    ) {
        use glass_bench_svg::SvgPaint;
        let (p, r, cache) = pen;
        let index = self.next;
        self.next += 1;
        let image = match image {
            Some(i) => &self.mono[i],
            None => &self.own,
        };
        if self.slots.len() <= index {
            self.slots.resize(index + 1, None);
        }
        if self.slots[index].is_none() {
            let px = glass_bench_svg::plan(image, cell, fit, p.current_transform().s).px;
            self.slots[index] = Some(cache.slot(r, image, px.0, px.1).unwrap());
        }
        let slot = self.slots[index].as_mut().unwrap();
        p.svg_slot(slot, r, cache, cell, fit, tint).unwrap();
    }
}

pub fn svg_scene(
    r: &mut Renderer,
    skin: &Skin,
    w: f32,
    h: f32,
    cache: &mut glass_bench_svg::SvgCache,
    demo: &mut SvgDemo,
) -> Painter {
    use glass_bench_svg::SvgFit;
    let th = skin.theme;
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.push_scale_about(0.0, 0.0, sc.factor);
    cache.begin_frame();
    demo.next = 0;
    let tints = [th.ink, th.accent, th.paper];
    let mut y = 32.0;
    for size in [24.0, 48.0, 96.0] {
        let cells = flex(
            Rect::new(32.0, y, sc.width_dp, size),
            &FlexStyle::row().gap(24.0),
            &[Item::sized(size, size).shrink(0.0); 4],
        );
        for (i, cell) in cells.into_iter().enumerate() {
            let (which, tint) = tints.get(i).map_or((None, th.accent), |t| (Some(i), *t));
            demo.draw((&mut p, r, cache), which, cell, SvgFit::Contain, tint);
        }
        y += size + 24.0;
    }
    let strip = Rect::new(32.0, y, (sc.width_dp - 64.0).min(360.0), 56.0);
    p.fill(strip, 12.0, th.ink.alpha(0.12));
    demo.draw((&mut p, r, cache), Some(0), strip, SvgFit::Cover, th.accent);
    p.pop_transform();
    p
}
