use glass_bench::core::nav::NavStack;
use glass_bench::core::settings::{Category, Row, Section, SettingsModel};
use glass_bench::render::{Painter, Renderer};
use glass_bench::ui::backdrop_gradient;
use glass_bench::widgets::{Look, Query, Responses, Role, SettingsScreen, Space, Tree, Ui};
use glass_bench::{Rect, Scale};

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
        .summary("Version, language and updates"),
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
pub enum View {
    Categories,
    Sections,
    Picker,
    Custom,
}

impl View {
    pub fn name(self) -> &'static str {
        match self {
            View::Categories => "categories",
            View::Sections => "sections",
            View::Picker => "picker",
            View::Custom => "custom",
        }
    }
}

pub const VIEWS: [View; 4] = [View::Categories, View::Sections, View::Picker, View::Custom];

pub fn scene(r: &mut Renderer, look: Look, w: f32, h: f32, view: View) -> Painter {
    let sc = if w < 700.0 {
        Scale::fit(w, h, h, w)
    } else {
        Scale::fit(w, h, 1080.0, 1500.0)
    };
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
        screen.build_with(t, win, &mut |t, _, id| {
            t.card(id).h(56.0).pad(Space::Md);
            t.label("Update ready").role(Role::Title);
            t.end();
        });
    };
    for _ in 0..3 {
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, &mut build);
    }
    let mut p = Painter::new(w, h);
    let th = ui.look.theme;
    backdrop_gradient(
        &mut p,
        Rect::new(0.0, 0.0, w, h),
        th.ink,
        th.accent.alpha(0.35),
        th.ink,
        100.0,
    );
    p.snapshot_backdrop();
    ui.paint(&mut p);
    p
}
