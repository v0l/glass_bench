use glass_bench::core::input::Event;
use glass_bench::core::nav::NavStack;
use glass_bench::core::settings::{Category, Row, SettingsModel};
use glass_bench::widgets::settings::PITCH_DP;
use glass_bench::widgets::{
    Align, FrameInfo, Id, Look, Measurer, Query, Responses, SettingsChange, SettingsScreen, Space,
    Tree, Ui,
};
use glass_bench::{Painter, Rect, Renderer, Scale};

pub const CATEGORIES: u32 = 0;
pub const PAGE: u32 = 1;

pub fn name_id() -> Id {
    Id::new("device-name")
}

pub fn model() -> SettingsModel {
    let long: Vec<Row> = (0..24)
        .map(|i| {
            let id = format!("opt{i}");
            let label = format!("Option {i}");
            if i % 2 == 0 {
                Row::toggle(&id, &label, i % 4 == 0)
            } else {
                Row::number(&id, &label, 3.0, 0.0, 10.0, 1.0)
            }
        })
        .collect();
    SettingsModel::new(vec![
        Category::new(
            "display",
            "Display",
            vec![
                Row::toggle("hdr", "HDR", true),
                Row::choice("mode", "Mode", &["Auto", "4K", "1080p"], 0),
                Row::number("bright", "Brightness", 60.0, 0.0, 100.0, 10.0),
            ],
        ),
        Category::new("advanced", "Advanced", long),
    ])
}

pub struct Phone {
    pub settings: SettingsScreen,
    pub changes: Vec<SettingsChange>,
    pub open_requested: bool,
}

impl Default for Phone {
    fn default() -> Self {
        Phone::new()
    }
}

impl Phone {
    pub fn new() -> Phone {
        let mut settings = SettingsScreen::new(model());
        settings.fill = true;
        Phone {
            settings,
            changes: Vec::new(),
            open_requested: false,
        }
    }

    pub fn build(&mut self, screen: u32, t: &mut Tree, r: &Responses, q: &Query) {
        if screen == CATEGORIES {
            self.settings.page = glass_bench::widgets::settings::Page::Categories;
        }
        self.settings.apply(r);
        for e in self.settings.events.drain(..) {
            if matches!(e, SettingsChange::Opened(_)) {
                self.open_requested = true;
            }
            self.changes.push(e);
        }
        t.col().gap(Space::Sm).pad(Space::Sm).align(Align::Stretch);
        t.field(name_id(), "Device name");
        let rows = self.settings.row_count();
        let window = q.window(self.settings.list, rows, PITCH_DP);
        self.settings.build(t, window);
        t.end();
    }

    pub fn frame(
        &mut self,
        ui: &mut Ui,
        nav: &mut NavStack<u32>,
        events: &[Event],
        dt: f32,
        meas: &mut dyn Measurer,
    ) -> FrameInfo {
        let screen = *nav.current();
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| self.build(screen, t, r, q);
        let info = ui.frame(nav, events, dt, meas, &mut build);
        if self.open_requested {
            self.open_requested = false;
            nav.push(PAGE);
        }
        info
    }
}

pub fn still(r: &mut Renderer, w: f32, h: f32, page: Option<&str>) -> (u32, u32, Vec<u8>) {
    let scale = Scale::fit(w, h, h, w);
    let mut ui = Ui::new(Look::flat(), scale);
    let mut nav = NavStack::new(CATEGORIES);
    let mut app = Phone::new();
    if let Some(p) = page {
        app.settings.open(p);
        nav.push(PAGE);
    }
    for _ in 0..4 {
        app.frame(&mut ui, &mut nav, &[], 1.0 / 60.0, r);
    }
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, ui.look.theme.ink);
    p.snapshot_backdrop();
    ui.paint(&mut p);
    r.render(&p).unwrap();
    r.read_rgba().unwrap()
}
