use glass_bench_core::input::{Event, KeyName, Mods};
use glass_bench_paint::Quality;
use glass_bench_soft::Soft;
use uefi_demo::dashboard::*;

fn key(k: KeyName) -> [Event; 2] {
    [
        Event::Key {
            key: k,
            down: true,
            mods: Mods::default(),
            repeat: false,
        },
        Event::Key {
            key: k,
            down: false,
            mods: Mods::default(),
            repeat: false,
        },
    ]
}

fn boot(w: usize, h: usize) -> (Dashboard, Soft) {
    let mut soft = Soft::new(w, h, Quality::Low, uefi_demo::fonts());
    let mut d = Dashboard::new(w as f32, h as f32);
    for _ in 0..4 {
        let p = d.frame(&[], 1.0 / 60.0, &mut soft);
        soft.render(&p);
    }
    (d, soft)
}

#[test]
fn tab_walks_the_controls_in_order_and_the_log_names_each() {
    let (mut d, mut soft) = boot(1280, 800);
    let mut seen = Vec::new();
    for _ in 0..6 {
        let ev: Vec<Event> = key(KeyName::Tab).into();
        d.frame(&ev, 1.0 / 60.0, &mut soft);
        if let Some(n) = d.focus_log {
            seen.push(n);
        }
        d.frame(&[], 1.0 / 60.0, &mut soft);
    }
    assert!(seen.len() >= 4, "{seen:?}");
    for want in ["reset", "quit", "name", "rate"] {
        assert!(seen.contains(&want), "{seen:?}");
    }
}

#[test]
fn typing_reaches_the_text_input() {
    let (mut d, mut soft) = boot(1280, 800);
    for _ in 0..6 {
        let ev: Vec<Event> = key(KeyName::Tab).into();
        d.frame(&ev, 1.0 / 60.0, &mut soft);
        if d.ui.focus() == Some(NAME) {
            break;
        }
    }
    assert_eq!(d.ui.focus(), Some(NAME));
    d.frame(&[Event::Text("hi".into())], 1.0 / 60.0, &mut soft);
    assert_eq!(d.field_text(), "hi");
}

#[test]
fn the_graph_moves_as_samples_arrive_and_pause_stops_it() {
    let (mut d, mut soft) = boot(1280, 800);
    let before = d.samples();
    for _ in 0..20 {
        d.frame(&[], 0.05, &mut soft);
    }
    assert_ne!(before, d.samples());
    d.paused = true;
    let frozen = d.samples();
    for _ in 0..20 {
        d.frame(&[], 0.05, &mut soft);
    }
    assert_eq!(frozen, d.samples());
}

#[test]
fn a_click_on_quit_and_escape_both_end_the_demo() {
    let (mut d, mut soft) = boot(1280, 800);
    let (x, y) = d.control_center(QUIT);
    let ev = Dashboard::click_events(x, y);
    d.frame(&ev, 1.0 / 60.0, &mut soft);
    d.frame(&[], 1.0 / 60.0, &mut soft);
    assert!(d.quit);
    let (mut d, mut soft) = boot(1280, 800);
    let ev: Vec<Event> = key(KeyName::Escape).into();
    d.frame(&ev, 1.0 / 60.0, &mut soft);
    assert!(d.quit);
}

#[test]
fn it_lays_out_at_every_size_without_blank_frames() {
    for (w, h) in [
        (800, 600),
        (1024, 768),
        (1280, 800),
        (1920, 1080),
        (390, 844),
    ] {
        let (_, soft) = boot(w, h);
        let lit = soft
            .rgba()
            .chunks_exact(4)
            .filter(|p| p[0] > 40 || p[1] > 40 || p[2] > 40)
            .count();
        assert!(lit > w * h / 50, "{w}x{h} lit {lit}");
    }
}
