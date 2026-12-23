use glass_bench::Scale;
use glass_bench::core::Control;
use glass_bench::core::nav::NavStack;
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::core::settings::{Category, Row, Section, SettingsModel};
use glass_bench::render::{Painter, Renderer};
use glass_bench::widgets::settings::{ROW_DP, row_id};
use glass_bench::widgets::{Id, Look, Query, Responses, Role, SettingsScreen, Space, Tree, Ui};

pub fn model() -> SettingsModel {
    SettingsModel::new(vec![
        Category::sections(
            "system",
            "System",
            vec![
                Section::new(
                    "About",
                    vec![
                        Row::info("version", "Version", "2.4.1").detail("Build 1180, stable"),
                        Row::info("uptime", "Uptime", "3 days"),
                        Row::picker(
                            "language",
                            "Language",
                            &["English", "Irish", "French", "German"],
                            0,
                        ),
                    ],
                ),
                Section::new(
                    "Controls",
                    vec![
                        Row::choice("size", "Text size", &["S", "M", "L", "XL", "XXL"], 1),
                        Row::number("volume", "Volume", 40.0, 0.0, 100.0, 5.0).unit("%"),
                        Row::toggle("night", "Night mode", true).detail("Dims the whole UI"),
                        Row::link(
                            "updates",
                            "Updates",
                            vec![Row::toggle("auto", "Install automatically", true)],
                        )
                        .value("Up to date"),
                        Row::action("check", "Check for updates").value("Run"),
                    ],
                ),
            ],
        )
        .icon("gear")
        .summary("Version and updates"),
        Category::new(
            "network",
            "Network",
            vec![Row::toggle("wifi", "Wifi", true)],
        )
        .icon("net")
        .summary("Wifi and device name"),
        Category::new("audio", "Audio", vec![Row::toggle("mute", "Mute", false)]).icon("audio"),
    ])
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Held {
    Segmented,
    Toggle,
    Slider,
    Stepper,
    Button,
    Buttons,
}

impl Held {
    fn row(self) -> &'static str {
        match self {
            Held::Segmented => "size",
            Held::Toggle => "night",
            Held::Slider => "volume",
            Held::Stepper => "steps",
            Held::Button => "run",
            Held::Buttons => "pair",
        }
    }
}

fn held_rows() -> Vec<Row> {
    vec![
        Row::choice("size", "Text size", &["S", "M", "L", "XL"], 1),
        Row::toggle("night", "Night mode", true),
        Row::number("volume", "Volume", 40.0, 0.0, 100.0, 5.0).unit("%"),
        Row::custom("steps", "Setup"),
        Row::custom("run", "Check"),
        Row::custom("pair", "Source"),
    ]
}

fn chosen(t: &mut Tree, id: Id, label: &str, on: bool) {
    t.button(id, label)
        .size(96.0, MIN_TOUCH_DP)
        .selected(on)
        .passive();
}

fn held_row(t: &mut Tree, row: &Row, id: Id) {
    t.list_row(id)
        .gap(Space::Sm)
        .pad_xy(Space::Md, Space::None)
        .h(ROW_DP);
    t.label(&row.label).flex(1.0);
    match row.id.as_str() {
        "steps" => {
            t.stepper(id.child("value"), "1\n2\n3", 1, Some(1))
                .size(200.0, MIN_TOUCH_DP);
        }
        "run" => chosen(t, id.child("run"), "Run", true),
        _ => {
            chosen(t, id.child("test"), "Test", true);
            chosen(t, id.child("edit"), "Edit", false);
        }
    }
    t.end();
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Categories,
    Sections,
    Picker,
    Custom,
    Focused(Held),
}

impl View {
    pub fn name(self) -> &'static str {
        match self {
            View::Categories => "categories",
            View::Sections => "sections",
            View::Picker => "picker",
            View::Custom => "custom",
            View::Focused(Held::Segmented) => "focus-segmented",
            View::Focused(Held::Toggle) => "focus-toggle",
            View::Focused(Held::Slider) => "focus-slider",
            View::Focused(Held::Stepper) => "focus-stepper",
            View::Focused(Held::Button) => "focus-button",
            View::Focused(Held::Buttons) => "focus-buttons",
        }
    }
}

pub const VIEWS: [View; 10] = [
    View::Categories,
    View::Sections,
    View::Picker,
    View::Custom,
    View::Focused(Held::Segmented),
    View::Focused(Held::Toggle),
    View::Focused(Held::Slider),
    View::Focused(Held::Stepper),
    View::Focused(Held::Button),
    View::Focused(Held::Buttons),
];

pub fn scale(w: f32, h: f32) -> Scale {
    if w < 700.0 {
        Scale::fit(w, h, h, w)
    } else {
        Scale::fit(w, h, 1080.0, 1500.0)
    }
}

pub fn scene(r: &mut Renderer, look: Look, w: f32, h: f32, view: View) -> (Painter, Vec<Control>) {
    let sc = scale(w, h);
    let mut ui = Ui::new(look, sc);
    let mut nav = NavStack::new(0u32);
    let mut screen = SettingsScreen::new(model());
    match view {
        View::Categories => {}
        View::Sections => screen.open("system"),
        View::Picker => {
            screen.open("system");
            screen.picker = Some("system/language".into());
        }
        View::Focused(_) => {
            screen.model =
                SettingsModel::new(vec![Category::new("system", "Controls", held_rows())]);
            screen.open("system");
        }
        View::Custom => {
            screen.open("system");
            let mut cats = model().categories().to_vec();
            cats[0].rows.insert(0, Row::custom("banner", "Banner"));
            screen.model = SettingsModel::new(cats);
        }
    }
    let mut build = |t: &mut Tree, resp: &Responses, q: &Query| {
        screen.apply(resp);
        let rows = screen.row_count();
        let win = q.window(screen.list_id(), rows, screen.pitch());
        screen.build_with(t, win, &mut |t, row, id| {
            if matches!(view, View::Focused(_)) {
                held_row(t, row, id);
                return;
            }
            t.card(id).h(ROW_DP).pad_xy(Space::Md, Space::Xs);
            t.label("Update ready").role(Role::Title);
            t.end();
        });
    };
    ui.reduced = true;
    for _ in 0..3 {
        if let View::Focused(held) = view {
            ui.set_focus(row_id(&format!("system/{}", held.row())));
        }
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, &mut build);
    }
    let p = crate::widgets_scene::paint_over_backdrop(&mut ui, w, h);
    (p, ui.controls())
}
