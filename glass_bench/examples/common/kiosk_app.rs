use glass_bench::core::input::Event;
use glass_bench::core::nav::NavStack;
use glass_bench::widgets::{
    Align, FrameInfo, Id, Look, Measurer, Query, Responses, Role, Space, Tree, Ui,
};
use glass_bench::{Painter, Rect, Renderer, Scale};

pub const HOME: u32 = 0;
pub const LIST: u32 = 1;
pub const ROWS: usize = 120;
pub const ROW_DP: f32 = 56.0;
pub const ROW_GAP_DP: f32 = 8.0;
pub const PITCH_DP: f32 = ROW_DP + ROW_GAP_DP;

pub fn open_id() -> Id {
    Id::new("open-list")
}

pub fn sync_id() -> Id {
    Id::new("sync")
}

pub fn list_id() -> Id {
    Id::new("channels")
}

pub fn row_id(i: usize) -> Id {
    list_id().index(i as u32)
}

#[derive(Default)]
pub struct Kiosk {
    pub seconds: f32,
    pub last_sync: f32,
    pub picked: Option<usize>,
    pub open_requested: bool,
}

impl Kiosk {
    pub fn clock_text(&self) -> String {
        let s = self.seconds as u32;
        format!("{:02}:{:02}", s / 60 % 60, s % 60)
    }

    pub fn build(&mut self, screen: u32, t: &mut Tree, r: &Responses, q: &Query) {
        if r.acted(open_id()) {
            self.open_requested = true;
        }
        if r.acted(sync_id()) {
            self.last_sync = self.seconds;
        }
        t.col().gap(Space::Md).pad(Space::Lg).align(Align::Stretch);
        if screen == HOME {
            let clock = self.clock_text();
            t.label(&clock)
                .role(Role::Title)
                .align_self(Align::Center, Align::Center);
            let synced = format!("Synced at {:.0}s", self.last_sync);
            t.label(&synced).role(Role::Hint).dim();
            t.row().gap(Space::Md);
            t.button(open_id(), "Open list");
            t.button(sync_id(), "Sync");
            t.end();
        } else {
            let (lo, hi) = q.window(list_id(), ROWS, PITCH_DP);
            for i in lo..hi {
                if r.acted(row_id(i)) {
                    self.picked = Some(i);
                }
            }
            t.label("Channels").role(Role::Title);
            let status = match self.picked {
                Some(i) => format!("Picked item {i}"),
                None => "Nothing picked".to_string(),
            };
            t.label(&status).role(Role::Hint).dim();
            t.vlist(list_id(), ROWS, PITCH_DP, (lo, hi))
                .row_gap(ROW_GAP_DP)
                .flex(1.0);
            for i in lo..hi {
                t.list_row(row_id(i)).h(ROW_DP);
                let name = format!("Item {i}");
                t.label(&name).flex(1.0);
                if self.picked == Some(i) {
                    t.label("Selected").role(Role::Hint).dim();
                }
                t.end();
            }
            t.end();
        }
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
        self.seconds += dt;
        let screen = *nav.current();
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| self.build(screen, t, r, q);
        let info = ui.frame(nav, events, dt, meas, &mut build);
        if self.open_requested {
            self.open_requested = false;
            nav.push(LIST);
        }
        info
    }
}

pub fn still(r: &mut Renderer, w: f32, h: f32, screen: u32) -> (u32, u32, Vec<u8>) {
    let scale = Scale::fit(w, h, 1080.0, 1500.0);
    let mut ui = Ui::new(Look::cinema(), scale);
    let mut nav = NavStack::new(HOME);
    if screen == LIST {
        nav.push(LIST);
    }
    let mut app = Kiosk {
        seconds: 754.0,
        ..Kiosk::default()
    };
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
