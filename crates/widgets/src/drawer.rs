use glass_bench_core::motion::{Ease, Tween};
use glass_bench_ui::Theme;

use crate::id::Id;
use crate::response::Responses;
use crate::tree::{Align, Role, Space, Tree};
use crate::ui::{Query, Ui};

pub struct DrawerSpec<'a> {
    pub title: &'a str,
    pub sub: Option<&'a str>,
    pub meter: Option<f32>,
    pub scrim: bool,
    pub dismissable: bool,
    pub count: usize,
    pub row_dp: f32,
    pub row_gap: f32,
}

impl<'a> DrawerSpec<'a> {
    pub fn new(title: &'a str, count: usize, row_dp: f32) -> Self {
        Self {
            title,
            sub: None,
            meter: None,
            scrim: true,
            dismissable: true,
            count,
            row_dp,
            row_gap: 0.0,
        }
    }

    pub fn sub_line(mut self, s: &'a str) -> Self {
        self.sub = Some(s);
        self
    }

    pub fn meter(mut self, level: f32) -> Self {
        self.meter = Some(level);
        self
    }

    pub fn no_scrim(mut self) -> Self {
        self.scrim = false;
        self
    }

    pub fn row_gap(mut self, dp: f32) -> Self {
        self.row_gap = dp;
        self
    }
}

pub struct Drawer {
    pub id: Id,
    open: bool,
    amount: Tween,
    last_clock: f32,
}

pub fn drawer_width(theme: &Theme, area_w: f32) -> f32 {
    let t = &theme.panel;
    (area_w * t.drawer_share)
        .clamp(t.drawer_min_w, t.drawer_max_w)
        .min(area_w)
}

impl Drawer {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            open: false,
            amount: Tween::new(0.0),
            last_clock: f32::NAN,
        }
    }

    pub fn list_id(&self) -> Id {
        self.id.child("list")
    }

    pub fn panel_id(&self) -> Id {
        self.id.child("panel")
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn visible(&self) -> bool {
        self.open || self.amount.value() > 0.0
    }

    pub fn amount(&self) -> f32 {
        self.amount.value()
    }

    pub fn open(&mut self, theme: &Theme) {
        self.glide(true, theme);
    }

    pub fn close(&mut self, theme: &Theme) {
        self.glide(false, theme);
    }

    fn glide(&mut self, open: bool, theme: &Theme) {
        if self.open == open {
            return;
        }
        self.open = open;
        let secs = if theme.reduced_motion {
            0.0
        } else {
            theme.panel.drawer_glide
        };
        let ease = if open {
            Ease::OutCubic
        } else {
            Ease::InOutCubic
        };
        self.amount
            .retarget(if open { 1.0 } else { 0.0 }, secs, ease);
    }

    pub fn anchor_end(&self, ui: &mut Ui) {
        ui.set_end_anchor(self.list_id(), true);
    }

    pub fn apply(&mut self, resp: &Responses, theme: &Theme) {
        if self.open && resp.cancelled(self.id) {
            self.close(theme);
        }
    }

    pub fn build(
        &mut self,
        t: &mut Tree,
        q: &Query,
        theme: &Theme,
        spec: &DrawerSpec,
        row: &mut dyn FnMut(&mut Tree, usize),
    ) {
        let now = q.clock();
        if self.last_clock.is_finite() {
            self.amount.step(now - self.last_clock);
        }
        self.last_clock = now;
        if !self.visible() {
            return;
        }
        let a = self.amount.value();
        let w = drawer_width(theme, t.width);
        let list = self.list_id();
        let (lo, hi) = q.window(list, spec.count, spec.row_dp);
        let mut d = t.dialog(self.id).scrim(if spec.scrim { a } else { 0.0 });
        if spec.dismissable {
            d = d.dismissable();
        }
        let _ = d;
        t.panel()
            .id(self.panel_id())
            .w(w)
            .align_self(Align::Start, Align::Stretch)
            .shift_x(-(1.0 - a) * w)
            .pad(Space::Lg)
            .gap(Space::Sm);
        t.label(spec.title).role(Role::Title);
        if let Some(s) = spec.sub {
            t.label(s).role(Role::Hint).dim();
        }
        if let Some(level) = spec.meter {
            t.progress(level.clamp(0.0, 1.0));
        }
        t.stack().flex(1.0);
        t.vlist(list, spec.count, spec.row_dp, (lo, hi))
            .row_gap(spec.row_gap);
        for i in lo..hi {
            row(t, i);
        }
        t.end();
        t.scroll_indicator(self.id.child("bar"), list, false);
        t.end();
        t.end();
        t.end();
    }
}
