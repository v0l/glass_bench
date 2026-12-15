use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use glass_bench_core::Rect;
use glass_bench_core::Scale;
use glass_bench_core::input::{Button, Event, Point};
use glass_bench_core::nav::NavStack;
use glass_bench_core::samples::SampleRing;
use glass_bench_paint::{Painter, TextMeasurer};
use glass_bench_ui::{
    ChartData, ChartKind, Skin, backdrop_gradient, bar_chart, chart_layout, line_chart,
};
use glass_bench_widgets::{Align, BackKind, Id, Look, Query, Responses, Role, Space, Tree, Ui};

pub const SAMPLES: usize = 96;
pub const SAMPLE_SECS: f32 = 0.1;
const BARS: usize = 5;
const BAR_NAMES: [&str; BARS] = ["CPU", "Mem", "Disk", "Net", "Temp"];

pub const LINE: Id = Id::new("line");
pub const BARS_ID: Id = Id::new("bars");
pub const PAUSE: Id = Id::new("pause");
pub const RESET: Id = Id::new("reset");
pub const QUIT: Id = Id::new("quit");
pub const NAME: Id = Id::new("name");
pub const RATE: Id = Id::new("rate");

pub fn control_name(id: Id) -> &'static str {
    if id == PAUSE {
        "pause"
    } else if id == RESET {
        "reset"
    } else if id == QUIT {
        "quit"
    } else if id == NAME {
        "name"
    } else if id == RATE {
        "rate"
    } else {
        "none"
    }
}

pub struct Dashboard {
    pub ui: Ui,
    nav: NavStack<u32>,
    samples: SampleRing,
    clock: f32,
    since_sample: f32,
    pub paused: bool,
    pub rate: f32,
    pub quit: bool,
    pub cursor: Option<(f32, f32)>,
    pub size: (f32, f32),
    last_focus: Option<Id>,
    pub focus_log: Option<&'static str>,
    pub activated_log: Option<&'static str>,
    pub frames: u64,
    pub info: String,
    pub strip: bool,
}

pub fn signal(t: f32, rate: f32) -> f32 {
    let f = 0.4 + rate * 0.02;
    50.0 + 28.0 * libm::sinf(t * f * 6.283) + 12.0 * libm::sinf(t * f * 2.3 * 6.283)
}

impl Dashboard {
    pub fn new(w: f32, h: f32) -> Dashboard {
        let look = Look::cinema().with_quality(glass_bench_paint::Quality::Low);
        let scale = Scale::fit(w, h, 800.0, 1100.0);
        let mut d = Dashboard {
            ui: Ui::new(look, scale),
            nav: NavStack::new(0),
            samples: SampleRing::new(SAMPLES),
            clock: 0.0,
            since_sample: 0.0,
            paused: false,
            rate: 25.0,
            quit: false,
            cursor: None,
            size: (w, h),
            last_focus: None,
            focus_log: None,
            activated_log: None,
            frames: 0,
            info: String::new(),
            strip: false,
        };
        d.fill_history();
        d
    }

    fn fill_history(&mut self) {
        self.samples.clear();
        for i in 0..SAMPLES {
            let t = (i as f32 - SAMPLES as f32) * SAMPLE_SECS;
            self.samples.push(signal(t, self.rate));
        }
    }

    pub fn resize(&mut self, w: f32, h: f32) {
        self.size = (w, h);
        self.ui.scale = Scale::fit(w, h, 800.0, 1100.0);
    }

    pub fn samples(&self) -> Vec<f32> {
        self.samples.ordered()
    }

    pub fn latest(&self) -> f32 {
        self.samples.latest().unwrap_or(0.0)
    }

    pub fn pointer_at(&mut self, x: f32, y: f32) -> Event {
        self.cursor = Some((x, y));
        Event::PointerMoved(Point { x, y })
    }

    pub fn click_events(x: f32, y: f32) -> [Event; 3] {
        [
            Event::PointerMoved(Point { x, y }),
            Event::PointerButton {
                button: Button::Left,
                down: true,
            },
            Event::PointerButton {
                button: Button::Left,
                down: false,
            },
        ]
    }

    pub fn control_center(&self, id: Id) -> (f32, f32) {
        let r = self.ui.responses.get(id).rect;
        let k = self.ui.scale.factor;
        ((r.x + r.w * 0.5) * k, (r.y + r.h * 0.5) * k)
    }

    fn advance_signal(&mut self, dt: f32) {
        self.clock += dt;
        if self.paused {
            return;
        }
        self.since_sample += dt;
        while self.since_sample >= SAMPLE_SECS {
            self.since_sample -= SAMPLE_SECS;
            self.samples.push(signal(self.clock, self.rate));
        }
    }

    fn bar_values(&self) -> [f32; BARS] {
        let t = self.clock;
        let mut out = [0.0; BARS];
        for (i, v) in out.iter_mut().enumerate() {
            let k = i as f32;
            *v = 55.0 + 35.0 * libm::sinf(t * (0.3 + k * 0.17) + k);
        }
        out
    }

    pub fn frame<M: TextMeasurer>(&mut self, events: &[Event], dt: f32, meas: &mut M) -> Painter {
        self.advance_signal(dt);
        let paused = self.paused;
        let rate = self.rate;
        let latest = self.latest();
        let info = self.info.clone();
        let mut paused_next = paused;
        let mut rate_next = rate;
        let mut reset = false;
        let mut quit = false;
        let mut activated: Option<&'static str> = None;
        let chart_h = (self.ui.scale.height_dp - 300.0).max(120.0);
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            if r.clicked(PAUSE) {
                paused_next = !paused_next;
                activated = Some("pause");
            }
            if r.clicked(RESET) {
                reset = true;
                activated = Some("reset");
            }
            if r.clicked(QUIT) {
                quit = true;
                activated = Some("quit");
            }
            if r.changed(RATE) {
                rate_next = r.value(RATE);
            }
            let _ = q;
            t.col().gap(Space::Md).pad(Space::Lg).align(Align::Stretch);
            t.row().gap(Space::Md).align(Align::Center);
            t.label("Glass dashboard").role(Role::Title).flex(1.0);
            t.label(&info).role(Role::Hint);
            t.label(&format!("{:.0} %", latest)).role(Role::Display);
            t.end();
            t.row().gap(Space::Md).align(Align::Stretch);
            t.custom(LINE, 0.0, chart_h).flex(2.0);
            t.custom(BARS_ID, 0.0, chart_h).flex(1.0);
            t.end();
            t.row().gap(Space::Sm).align(Align::Center);
            t.button(PAUSE, if paused_next { "Resume" } else { "Pause" });
            t.button(RESET, "Reset");
            t.button(QUIT, "Quit");
            t.end();
            t.row().gap(Space::Md).align(Align::Center);
            t.field(NAME, "Type a note").flex(1.0);
            t.label("Rate").role(Role::Hint);
            t.slider(RATE, rate_next, 0.0, 100.0, 5.0).w(260.0);
            t.end();
            t.end();
        };
        let info = self.ui.frame(&mut self.nav, events, dt, meas, &mut build);
        if reset {
            self.fill_history();
        }
        self.paused = paused_next;
        if rate_next != self.rate {
            self.rate = rate_next;
        }
        if quit || info.back == Some(BackKind::Exit) {
            self.quit = true;
        }
        self.activated_log = activated;
        let focus = self.ui.focus();
        self.focus_log = if focus != self.last_focus {
            focus.map(control_name)
        } else {
            None
        };
        self.last_focus = focus;
        self.frames += 1;
        self.paint()
    }

    fn paint(&mut self) -> Painter {
        let (w, h) = self.size;
        let mut p = Painter::new(w, h);
        let th = self.ui.look.theme;
        backdrop_gradient(
            &mut p,
            Rect::new(0.0, 0.0, w, h),
            th.ink,
            th.accent.alpha(0.35),
            th.ink,
            100.0,
        );
        self.ui.paint(&mut p);
        let skin = Skin::new(th).with_pointer(self.cursor.is_some());
        let k = self.ui.scale.factor;
        p.push_scale_about(0.0, 0.0, k);
        let values = self.samples.ordered();
        let labels: [&str; 0] = [];
        let line = ChartData::new(&values, &labels);
        let area = self.ui.responses.get(LINE).rect;
        if area.w > 8.0 && area.h > 8.0 {
            let l = chart_layout(&th, ChartKind::Line, &line, area);
            line_chart(&mut p, &skin, &l, &line, None, 0.0);
        }
        let bars = self.bar_values();
        let bar_labels: Vec<&str> = BAR_NAMES.to_vec();
        let bar_data = ChartData::new(&bars, &bar_labels);
        let area = self.ui.responses.get(BARS_ID).rect;
        if area.w > 8.0 && area.h > 8.0 {
            let l = chart_layout(&th, ChartKind::Bar, &bar_data, area);
            bar_chart(&mut p, &skin, &l, &bar_data, None, 0.0);
        }
        p.pop_transform();
        if self.strip {
            let colours = [
                0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0x00ffff, 0xff00ff, 0xffffff, 0x808080,
            ];
            let bw = w / colours.len() as f32;
            for (i, c) in colours.iter().enumerate() {
                p.fill(
                    Rect::new(i as f32 * bw, h - 14.0, bw, 14.0),
                    0.0,
                    glass_bench_core::Color::hex(*c),
                );
            }
        }
        if let Some((x, y)) = self.cursor {
            p.fill(Rect::new(x - 1.0, y - 9.0, 2.0, 18.0), 0.0, th.paper);
            p.fill(Rect::new(x - 9.0, y - 1.0, 18.0, 2.0), 0.0, th.paper);
        }
        p
    }

    pub fn in_field(&self) -> bool {
        self.ui.focus() == Some(NAME)
    }

    pub fn field_text(&self) -> String {
        self.ui.field_text(NAME).to_string()
    }
}
