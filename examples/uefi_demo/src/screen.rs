use alloc::format;
use alloc::string::String;

use glass_bench_core::input::Event;
use glass_bench_paint::Painter;
use glass_bench_soft::Soft;
use glass_bench_uefi::run::Screen;
use glass_bench_uefi::seam::LogSink;

use crate::dashboard::{Dashboard, control_name};

pub struct DashboardScreen {
    pub dash: Dashboard,
}

impl DashboardScreen {
    pub fn new(w: usize, h: usize, info: String, strip: bool) -> DashboardScreen {
        let mut dash = Dashboard::new(w as f32, h as f32);
        dash.strip = strip;
        dash.info = info;
        DashboardScreen { dash }
    }
}

impl Screen for DashboardScreen {
    fn frame(&mut self, events: &[Event], dt: f32, soft: &mut Soft) -> Painter {
        self.dash.frame(events, dt, soft)
    }

    fn in_field(&self) -> bool {
        self.dash.in_field()
    }

    fn set_cursor(&mut self, cursor: Option<(f32, f32)>) {
        self.dash.cursor = cursor;
    }

    fn finished(&self) -> bool {
        self.dash.quit
    }

    fn request_finish(&mut self) {
        self.dash.quit = true;
    }

    fn notes(&mut self, log: &mut dyn LogSink) {
        if let Some(n) = self.dash.focus_log {
            log.line(&format!("focus: {n}"));
        }
        if let Some(n) = self.dash.activated_log {
            log.line(&format!("activated: {n}"));
        }
    }

    fn heartbeat(&self) -> String {
        format!(
            "frames {} focus {} graph {:.1} text '{}'",
            self.dash.frames,
            self.dash.ui.focus().map(control_name).unwrap_or("none"),
            self.dash.latest(),
            self.dash.field_text()
        )
    }
}
