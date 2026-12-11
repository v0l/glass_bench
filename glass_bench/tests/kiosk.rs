#[path = "../examples/common/kiosk_app.rs"]
mod kiosk_app;

use std::sync::Arc;

use glass_bench::core::input::KeyName;
use glass_bench::widgets::Harness;
use glass_bench::widgets::Look;
use glass_bench::{Gpu, Renderer};
use kiosk_app::*;

struct Rig {
    h: Harness,
    app: Kiosk,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            h: Harness::new(Look::cinema(), 1280.0, 720.0),
            app: Kiosk::default(),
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
fn remote_journey_moves_focus_opens_the_list_scrolls_picks_and_goes_back() {
    let mut r = Rig::new();
    r.settle();
    assert_eq!(r.h.focus(), Some(open_id()));
    r.key(KeyName::Right);
    assert_eq!(r.h.focus(), Some(sync_id()));
    r.key(KeyName::Enter);
    assert!(r.app.last_sync > 0.0);
    r.key(KeyName::Left);
    assert_eq!(r.h.focus(), Some(open_id()));
    r.key(KeyName::Enter);
    r.settle();
    assert_eq!(*r.h.nav.current(), LIST);
    assert_eq!(r.h.nav.depth(), 2);
    assert!(r.h.focus().is_some());
    let before = r.h.ui.offset(list_id());
    for _ in 0..14 {
        r.key(KeyName::Down);
    }
    assert_eq!(r.h.focus(), Some(row_id(14)));
    assert!(r.h.ui.offset(list_id()) > before);
    assert!(r.h.ui.tree.nodes.len() < 60);
    let rect = r.h.rect(row_id(14));
    assert!(rect.y >= 0.0 && rect.y + rect.h <= 720.0);
    r.key(KeyName::Enter);
    assert_eq!(r.app.picked, Some(14));
    r.h.back();
    r.step();
    r.settle();
    assert_eq!(*r.h.nav.current(), HOME);
    assert_eq!(r.h.nav.depth(), 1);
}

#[test]
fn touch_taps_activate_without_hover_and_wheel_scrolls_without_moving_focus() {
    let mut r = Rig::new();
    r.settle();
    let open = r.h.rect(open_id());
    r.h.touch_tap(open.x + 4.0, open.y + 4.0);
    r.step();
    r.settle();
    assert_eq!(*r.h.nav.current(), LIST);
    let focus = r.h.focus();
    let row = r.h.rect(row_id(2));
    r.h.move_to(row.x + 10.0, row.y + 10.0);
    r.step();
    assert_eq!(r.h.focus(), focus);
    r.h.wheel(6.0);
    r.settle();
    assert!(r.h.ui.offset(list_id()) > 100.0);
    assert_eq!(r.h.focus(), focus);
    let rect = r.h.rect(row_id(8));
    r.h.touch_tap(rect.x + 10.0, rect.y + 10.0);
    r.step();
    assert_eq!(r.app.picked, Some(8));
}

#[test]
fn the_clock_text_follows_the_frame_clock() {
    let mut r = Rig::new();
    r.app.seconds = 59.0;
    assert_eq!(r.app.clock_text(), "00:59");
    for _ in 0..70 {
        r.step();
    }
    assert_eq!(r.app.clock_text(), "01:00");
}

#[test]
fn stills_render_at_the_app_sizes() {
    let mut rd = Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap();
    for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
        for screen in [HOME, LIST] {
            let (pw, ph, rgba) = still(&mut rd, w, h, screen);
            assert_eq!((pw, ph), (w as u32, h as u32));
            let first = &rgba[..4];
            assert!(rgba.chunks(4).any(|p| p != first), "blank {w}x{h} {screen}");
        }
    }
}
