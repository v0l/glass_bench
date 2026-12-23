#[path = "../examples/common/phone_app.rs"]
mod phone_app;

use std::sync::Arc;

use glass_bench::core::input::KeyName;
use glass_bench::core::settings::Value;
use glass_bench::widgets::settings::{Page, row_id};
use glass_bench::widgets::{Harness, Look, SettingsChange};
use glass_bench::{Gpu, Renderer};
use phone_app::*;

struct Rig {
    h: Harness,
    app: Phone,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            h: Harness::new(Look::flat(), 390.0, 844.0),
            app: Phone::new(),
        }
    }

    fn step(&mut self) {
        let events = std::mem::take(&mut self.h.queue);
        self.app.frame(
            &mut self.h.ui,
            &mut self.h.nav,
            &events,
            1.0 / 60.0,
            &mut self.h.meas,
        );
    }

    fn settle(&mut self) {
        for _ in 0..6 {
            self.step();
        }
    }

    fn key(&mut self, k: KeyName) {
        self.h.key(k);
        self.step();
        self.step();
    }
}

#[test]
fn settings_journey_focus_activate_type_scroll_and_back() {
    let mut r = Rig::new();
    r.settle();
    assert_eq!(r.h.focus(), Some(name_id()));
    r.key(KeyName::Enter);
    r.h.type_text("Hall");
    r.step();
    assert_eq!(r.h.ui.field_text(name_id()), "Hall");
    r.h.back();
    r.step();
    r.step();
    assert_eq!(r.h.nav.depth(), 1);
    r.key(KeyName::Down);
    assert_eq!(
        r.h.focus(),
        Some(glass_bench::widgets::settings::category_id(0))
    );
    r.key(KeyName::Down);
    r.key(KeyName::Up);
    r.key(KeyName::Enter);
    r.settle();
    assert_eq!(*r.h.nav.current(), PAGE);
    assert_eq!(r.app.settings.page, Page::Path("display".into()));
    r.settle();
    r.key(KeyName::Down);
    assert_eq!(r.h.focus(), Some(row_id("display/mode")));
    r.key(KeyName::Up);
    assert_eq!(r.h.focus(), Some(row_id("display/hdr")));
    r.key(KeyName::Enter);
    assert!(r.app.changes.iter().any(|c| matches!(
        c,
        SettingsChange::Changed { path, value: Value::Bool(false) } if path == "display/hdr"
    )));
    r.h.back();
    r.step();
    r.settle();
    assert_eq!(*r.h.nav.current(), CATEGORIES);
}

#[test]
fn touch_scrolls_a_long_page_and_taps_a_toggle() {
    let mut r = Rig::new();
    r.app.settings.open("advanced");
    r.h.nav.push(PAGE);
    r.settle();
    r.h.move_to(200.0, 400.0);
    r.step();
    r.h.wheel(10.0);
    r.settle();
    assert!(r.h.ui.offset(r.app.settings.list) > 100.0);
    let nodes = r.h.ui.tree.nodes.len();
    assert!(nodes < 80, "built {nodes}");
    let (n, rect) = (0..24)
        .step_by(2)
        .map(|n| (n, r.h.rect(row_id(&format!("advanced/opt{n}")))))
        .find(|(_, rect)| rect.w > 0.0 && rect.y > 60.0 && rect.bottom() < 844.0)
        .expect("a visible toggle row");
    assert!(n > 0);
    r.h.touch_tap(rect.x + 20.0, rect.y + rect.h * 0.5);
    r.step();
    r.settle();
    assert!(r.app.changes.iter().any(
        |c| matches!(c, SettingsChange::Changed { path, .. } if *path == format!("advanced/opt{n}"))
    ));
}

#[test]
fn nothing_is_narrower_than_a_touch_target_at_390() {
    let mut r = Rig::new();
    r.settle();
    for id in r.h.focus_order() {
        let rect = r.h.rect(id);
        assert!(
            rect.h >= glass_bench::core::scale::MIN_TOUCH_DP - 0.01,
            "{rect:?}"
        );
        assert!(rect.x >= 0.0 && rect.x + rect.w <= 390.01, "{rect:?}");
    }
}

#[test]
fn stills_render_at_phone_sizes() {
    let mut rd = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    for (w, h) in [(390.0, 844.0), (412.0, 900.0)] {
        for page in [None, Some("advanced")] {
            let (pw, ph, rgba) = still(&mut rd, w, h, page);
            assert_eq!((pw, ph), (w as u32, h as u32));
            let first = &rgba[..4];
            assert!(rgba.chunks(4).any(|p| p != first));
        }
    }
}
