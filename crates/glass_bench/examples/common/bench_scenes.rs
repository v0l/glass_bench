use glass_bench::core::dialog::Dialog;
use glass_bench::core::settings::{Category, Row, SettingsModel};
use glass_bench::render::showcase::checker_texture;
use glass_bench::render::{Painter, Renderer, TextAlign, TextStyle, TextureId};
use glass_bench::ui::{
    CardArt, CardImage, CardLook, ColumnWidth, ListMetrics, ListView, ScrollState, SettingsView,
    ToastConfig, ToastSpec, ToastStack, backdrop_gradient, card, column_rects, dialog,
    dialog_layout, glass, layout_toasts_broken, list_view, measure_toasts, tab_bar, toast_stack,
};
use glass_bench::{Color, FocusAnim, Rect, Scale, Skin};

pub const SCENES: [&str; 7] = [
    "card_grid",
    "settings",
    "long_list",
    "dialog",
    "text_heavy",
    "toasts",
    "anim_cards",
];

pub struct Assets {
    pub tex: TextureId,
}

impl Assets {
    pub fn new(r: &mut Renderer) -> Assets {
        Assets {
            tex: r.create_texture(64, 64, &checker_texture(64, 64)),
        }
    }
}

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

pub fn build(
    name: &str,
    r: &mut Renderer,
    a: &Assets,
    skin: &Skin,
    w: f32,
    h: f32,
    frame: u32,
) -> Painter {
    match name {
        "card_grid" => cards(r, a, skin, w, h, 0.0, false),
        "anim_cards" => cards(r, a, skin, w, h, frame as f32 / 60.0, true),
        "settings" => settings(skin, w, h),
        "long_list" => long_list(skin, w, h),
        "dialog" => dialog_over_blur(r, skin, w, h),
        "text_heavy" => text_heavy(skin, w, h),
        "toasts" => toasts(r, skin, w, h),
        other => panic!("unknown scene {other}"),
    }
}

fn cards(
    r: &mut Renderer,
    a: &Assets,
    skin: &Skin,
    w: f32,
    h: f32,
    clock: f32,
    moving: bool,
) -> Painter {
    let th = skin.theme;
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let (dw, dh) = (sc.dp(w), sc.dp(h));
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.push_scale_about(0.0, 0.0, sc.factor);
    p.snapshot_backdrop();
    glass(
        &mut p,
        skin,
        Rect::new(40.0, 24.0, dw - 80.0, 80.0),
        th.radii.panel,
        0.15,
    );
    let mut anim = FocusAnim::new();
    anim.step(0.0, true);
    tab_bar(
        r,
        &mut p,
        skin,
        &["Search", "Home", "Movies", "Shows", "Settings"],
        &anim,
        None,
        60.0,
        28.0,
        1,
    );
    let (cols, rows) = if moving { (8usize, 4usize) } else { (6, 3) };
    let gap = 24.0;
    let cw = (dw - 80.0 - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = cw * 1.5;
    let titles = [
        "Harbour Lights",
        "Night Train",
        "Paper Moons",
        "Slow Orbit",
        "Glass Garden",
        "Low Tide",
        "Static",
        "Afterglow",
    ];
    for row in 0..rows {
        for col in 0..cols {
            let i = row * cols + col;
            let bob = if moving {
                (clock * 2.0 + i as f32 * 0.5).sin() * 10.0
            } else {
                0.0
            };
            let focus = if moving {
                ((clock * 1.5 + i as f32 * 0.37).sin() * 0.5 + 0.5).clamp(0.0, 1.0)
            } else if i == 8 {
                1.0
            } else {
                0.0
            };
            let rect = Rect::new(
                40.0 + col as f32 * (cw + gap),
                140.0 + row as f32 * (ch + gap) + bob,
                cw,
                ch,
            );
            let art = CardArt {
                title: titles[i % titles.len()],
                from: Color::hex(0x2c3a52),
                to: Color::hex(0x4a3a62),
                image: (i % 2 == 0).then_some(CardImage {
                    tex: a.tex,
                    size: (64, 64),
                    fade: 1.0,
                    accent: th.accent,
                }),
                progress: (i % 5 == 0).then_some(0.4),
                tag: (i % 3 == 0).then_some("4K"),
                tag_fill: None,
                note: None,
            };
            let mut look = CardLook::new(skin, focus);
            look.shine = (moving && i % 4 == 0).then_some((clock * 0.7).fract());
            card(r, &mut p, skin, rect, &art, &look, clock, &mut |_, _| {});
        }
    }
    p.pop_transform();
    let _ = dh;
    p
}

fn settings(skin: &Skin, w: f32, h: f32) -> Painter {
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let model = SettingsModel::new(vec![
        Category::new(
            "display",
            "Display",
            vec![
                Row::toggle("night", "Night mode", true),
                Row::choice("scale", "Text size", &["Small", "Medium", "Large"], 1),
                Row::number("bright", "Brightness", 70.0, 0.0, 100.0, 10.0),
                Row::toggle("hdr", "HDR output", false),
                Row::choice("out", "Output", &["Speakers", "HDMI"], 0),
                Row::action("test", "Play test tone"),
                Row::text("name", "Device name", "Living room"),
            ],
        ),
        Category::new("audio", "Audio", vec![Row::toggle("mute", "Mute", false)]),
        Category::new(
            "network",
            "Network",
            vec![Row::toggle("wifi", "Wifi", true)],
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

fn long_list(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let (dw, dh) = (sc.dp(w), sc.dp(h));
    let row_h = 44.0;
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.push_scale_about(0.0, 0.0, sc.factor);
    let m = ListMetrics::new(1100, row_h, 2.0, 2);
    let area = Rect::new(48.0, 48.0, dw - 96.0, dh - 96.0);
    let cols = vec![
        ColumnWidth::Fixed(70.0),
        ColumnWidth::Flex(2.0),
        ColumnWidth::Flex(1.0),
        ColumnWidth::Fixed(90.0),
    ];
    let mut scroll = ScrollState::new(&th);
    scroll.set_extent(m.content_height(), area.h);
    scroll.scroll_by(m.pitch() * 40.0);
    let view = ListView {
        area,
        metrics: m,
        columns: &cols,
        focus: Some((44, 1.0)),
        selected: Some(42),
        loading: None,
    };
    let rooms = ["Kitchen", "Hall", "Garage", "Study", "Attic"];
    let states = ["On", "Off", "Idle"];
    let size = (row_h * 0.38).round();
    list_view(&mut p, skin, &view, &scroll, |p, row| {
        let strings = [
            format!("{:04}", row.index + 1),
            format!("Sensor {}", row.index + 1),
            rooms[row.index % rooms.len()].to_string(),
            states[row.index % states.len()].to_string(),
        ];
        for (c, text) in row.cells.iter().zip(strings.iter()) {
            p.text(
                c.x,
                c.y + (row_h - size * th.type_scale.line_height) * 0.5,
                text,
                TextStyle::new(size, th.type_scale.medium, skin.txt(0.8))
                    .width(c.w)
                    .lines(1),
            );
        }
    });
    let _ = column_rects;
    p.pop_transform();
    p
}

fn dialog_over_blur(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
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

fn text_heavy(skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let (dw, dh) = (sc.dp(w), sc.dp(h));
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
    p.push_scale_about(0.0, 0.0, sc.factor);
    let body = "The quick brown fox jumps over the lazy dog while a slow orbit of glass panels drifts behind it, and every line wraps at the column edge.";
    let cols = 2usize;
    let colw = (dw - 120.0) / cols as f32;
    let size = 18.0;
    let lh = size * th.type_scale.line_height * 3.0 + 10.0;
    let rows = ((dh - 80.0) / lh) as usize;
    for c in 0..cols {
        for i in 0..rows {
            p.text(
                48.0 + c as f32 * (colw + 24.0),
                40.0 + i as f32 * lh,
                body,
                TextStyle::new(size, th.type_scale.medium, skin.txt(0.85))
                    .width(colw)
                    .lines(3)
                    .align(TextAlign::Left),
            );
        }
    }
    p.pop_transform();
    p
}

fn toasts(r: &mut Renderer, skin: &Skin, w: f32, h: f32) -> Painter {
    let th = skin.theme;
    let mut p = Painter::new(w, h);
    backdrop(&mut p, skin, w, h);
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
    for _ in 0..120 {
        st.step(1.0 / 60.0);
    }
    let views = st.views();
    let m = measure_toasts(r, skin, &views);
    let l = layout_toasts_broken(r, skin, &cfg, &views, &m, Rect::new(0.0, 0.0, w, h));
    toast_stack(&mut p, skin, &views, &l);
    p
}
