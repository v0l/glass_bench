mod common;
#[allow(dead_code)]
#[path = "../examples/showcase_3d/showcase/mod.rs"]
mod showcase;

use common::{FullAbove, renderer};
use glasswork::core::input::{Button, Event, Point, TouchPhase};
use glasswork::{Rect, Renderer};
use glasswork_3d::{V3, dot, norm, sub};
use showcase::reacher::{BALL_RADIUS, Reacher, ball_at};
use showcase::{Showcase, Switch, scale_for};

const W: u32 = 1280;
const H: u32 = 800;

fn demo(w: u32, h: u32) -> Showcase {
    let mut demo = Showcase::new(scale_for(w as f32, h as f32, 1.0));
    demo.set(Switch::Motion, false);
    demo.time = 2.1;
    demo
}

fn send(demo: &mut Showcase, r: &mut Renderer, events: &[Event]) {
    demo.frame(r, events, 1.0 / 60.0, W as f32, H as f32);
}

fn click(demo: &mut Showcase, r: &mut Renderer, rect: Rect) {
    let (x, y) = rect.center();
    send(demo, r, &[Event::PointerMoved(Point { x, y })]);
    for down in [true, false] {
        send(
            demo,
            r,
            &[Event::PointerButton {
                button: Button::Left,
                down,
            }],
        );
    }
    send(demo, r, &[]);
}

fn rects(demo: &Showcase, kind: &str) -> Vec<(String, Rect)> {
    demo.controls()
        .into_iter()
        .filter(|c| c.label.starts_with(kind) && !c.label.ends_with("thumb"))
        .map(|c| (c.label, c.rect))
        .collect()
}

fn changed(a: &[u8], b: &[u8]) -> usize {
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    let differs = |(a, b): &(&[u8; 4], &[u8; 4])| (0..3).any(|k| a[k].abs_diff(b[k]) > 6);
    a.iter().zip(b).filter(differs).count()
}

#[test]
fn every_scene_draws_and_no_two_look_alike() {
    let mut r = renderer();
    let mut demo = demo(320, 200);
    demo.panel = false;
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for i in 0..demo.exhibits.len() {
        demo.open(i);
        let image = demo.still(&mut r, 320, 200).unwrap();
        assert_eq!(demo.refusal, None, "{}", demo.exhibit().name);
        for other in &seen {
            assert!(
                changed(&image, other) > 6400,
                "{} looks like another scene",
                demo.exhibit().name
            );
        }
        seen.push(image);
    }
}

#[test]
fn the_figure_follows_the_ball_with_its_feet_planted() {
    let (figure, _) = Reacher::new();
    let rig = &figure.rig;
    let apart = |a: V3, b: V3| dot(sub(a, b), sub(a, b)).sqrt();
    let mut led = [0; 2];
    for step in 0..600 {
        let time = step as f32 / 20.0;
        let (pose, ball) = (figure.pose(time), ball_at(time));
        assert!(pose.nodes.iter().all(|n| {
            let numbers = n.translation.iter().chain(&n.rotation);
            numbers.chain(&n.scale).all(|v| v.is_finite())
        }));
        for leg in &figure.legs {
            let off = apart(pose.place(rig, leg.foot), leg.stands);
            assert!(off < 1.0e-3, "a foot slid {off} at {time}");
        }
        for (arm, led) in figure.arms.iter().zip(&mut led) {
            if ball[0] * arm.side > 0.16 {
                let gap = apart(pose.place(rig, arm.tip), ball) - BALL_RADIUS;
                assert!((0.0..0.02).contains(&gap), "{gap} from the ball at {time}");
                *led += 1;
            }
        }
        let head = figure.rig.solve(&pose).node(figure.head).unwrap();
        let nose = [-head[4], -head[5], -head[6]];
        let toward = norm(sub(ball, pose.place(rig, figure.head)));
        assert!(dot(nose, toward) > 0.999, "looks away at {time}");
    }
    assert!(led.iter().all(|led| *led > 100), "{led:?}");
}

#[test]
fn every_switch_and_the_dial_change_the_picture_in_some_scene() {
    let mut r = renderer();
    let mut demo = demo(320, 200);
    demo.panel = false;
    let mut most = [0; Switch::ALL.len()];
    for i in 0..demo.exhibits.len() {
        demo.open(i);
        let before = demo.still(&mut r, 320, 200).unwrap();
        for switch in Switch::ALL {
            if matches!(switch, Switch::Motion | Switch::PathTracing) {
                continue;
            }
            let was = demo.is_on(switch);
            demo.set(switch, !was);
            let after = demo.still(&mut r, 320, 200).unwrap();
            demo.set(switch, was);
            most[switch as usize] = most[switch as usize].max(changed(&before, &after));
        }
        demo.dial = 0.2;
        let after = demo.still(&mut r, 320, 200).unwrap();
        assert!(
            changed(&before, &after) > 300,
            "the dial does nothing in {}",
            demo.exhibit().name
        );
    }
    for switch in Switch::ALL {
        if !matches!(switch, Switch::Motion | Switch::PathTracing) {
            assert!(
                most[switch as usize] > 300,
                "{} changes {} pixels",
                switch.name(),
                most[switch as usize]
            );
        }
    }
}

#[test]
fn clicking_the_panel_opens_scenes_and_flips_switches() {
    let mut r = renderer();
    let mut demo = demo(W, H);
    demo.set(Switch::Motion, true);
    send(&mut demo, &mut r, &[]);
    for i in (0..demo.exhibits.len()).rev() {
        let name = demo.exhibits[i].name;
        let buttons = rects(&demo, "Button");
        let (_, rect) = buttons
            .iter()
            .find(|(label, _)| label.contains(name))
            .unwrap();
        click(&mut demo, &mut r, *rect);
        assert_eq!(demo.current, i, "{name}");
    }
    let toggles = rects(&demo, "Toggle");
    assert_eq!(toggles.len(), Switch::ALL.len(), "{toggles:?}");
    for (switch, (_, rect)) in Switch::ALL.into_iter().zip(toggles) {
        let was = demo.is_on(switch);
        click(&mut demo, &mut r, rect);
        assert_ne!(demo.is_on(switch), was, "{}", switch.name());
    }
}

#[test]
fn dragging_the_scene_turns_it_and_dragging_the_panel_does_not() {
    let mut r = renderer();
    let mut demo = demo(W, H);
    let drag = |demo: &mut Showcase, r: &mut Renderer, x: f32| {
        let before = demo.camera;
        send(demo, r, &[Event::PointerMoved(Point { x, y: 700.0 })]);
        send(
            demo,
            r,
            &[Event::PointerButton {
                button: Button::Left,
                down: true,
            }],
        );
        send(
            demo,
            r,
            &[Event::PointerMoved(Point {
                x: x + 80.0,
                y: 720.0,
            })],
        );
        send(
            demo,
            r,
            &[Event::PointerButton {
                button: Button::Left,
                down: false,
            }],
        );
        demo.camera != before
    };
    send(&mut demo, &mut r, &[]);
    assert!(drag(&mut demo, &mut r, 300.0));
    assert!(!drag(&mut demo, &mut r, 1100.0));
    let zoom = demo.camera.zoom;
    let touch = |id, phase, x| Event::Touch {
        id,
        phase,
        at: Point { x, y: 300.0 },
    };
    send(
        &mut demo,
        &mut r,
        &[
            touch(1, TouchPhase::Started, 300.0),
            touch(2, TouchPhase::Started, 400.0),
        ],
    );
    send(&mut demo, &mut r, &[touch(2, TouchPhase::Moved, 500.0)]);
    assert!(
        (demo.camera.zoom / zoom - 2.0).abs() < 0.01,
        "a pinch to twice the gap doubles the zoom"
    );
}

#[test]
fn the_panel_fits_and_cuts_no_text_at_desktop_and_phone_size() {
    let mut r = renderer();
    for (w, h) in [(1280, 800), (1920, 1080), (390, 844), (412, 900)] {
        let mut demo = demo(w, h);
        for i in 0..demo.exhibits.len() {
            demo.open(i);
            let mut p = demo.frame(&mut r, &[], 1.0 / 60.0, w as f32, h as f32);
            for _ in 0..2 {
                p = demo.frame(&mut r, &[], 1.0 / 60.0, w as f32, h as f32);
            }
            let name = demo.exhibit().name;
            let cut = r.truncated_texts(&p);
            assert!(cut.is_empty(), "{name} at {w}x{h} cuts {cut:?}");
            let panel = demo.panel_rect();
            assert!(panel.right() <= w as f32 + 0.5 && panel.bottom() <= h as f32 + 0.5);
            let buttons = rects(&demo, "Button");
            assert!(buttons.len() >= 7, "{name} at {w}x{h}: {buttons:?}");
            for (label, rect) in &buttons {
                let inside = rect.x >= panel.x - 1.0 && rect.right() <= panel.right() + 1.0;
                assert!(inside, "{name} at {w}x{h}: {label} leaves the panel");
                assert!(rect.h >= 36.0, "{label} is {} tall at {w}x{h}", rect.h);
            }
            for (a, (label, first)) in buttons.iter().enumerate() {
                for (other, second) in &buttons[a + 1..] {
                    let apart = first.right() <= second.x + 1.0
                        || second.right() <= first.x + 1.0
                        || first.bottom() <= second.y + 1.0
                        || second.bottom() <= first.y + 1.0;
                    assert!(apart, "{name} at {w}x{h}: {label} covers {other}");
                }
            }
        }
    }
}

#[test]
fn the_camera_stays_above_the_floor_at_every_size_and_angle() {
    for (w, h) in [(1280, 800), (390, 844), (844, 390)] {
        let mut r = renderer();
        let mut demo = demo(w, h);
        for i in 0..demo.exhibits.len() {
            demo.open(i);
            if demo.exhibit().dial == showcase::Dial::CutDepth {
                continue;
            }
            for pitch in [demo.camera.pitch, 0.04, 1.5] {
                demo.camera.pitch = pitch;
                demo.frame(&mut r, &[], 1.0 / 60.0, w as f32, h as f32);
                let eye = demo
                    .viewer()
                    .view(glasswork_3d::point(w as f32, h as f32))
                    .eye;
                let name = demo.exhibit().name;
                assert!(
                    eye[2] > 0.1,
                    "{name} at {w}x{h}, pitch {pitch}: the eye is at {eye:?}"
                );
            }
        }
    }
}

#[test]
fn a_window_too_big_for_the_gpu_draws_a_smaller_scene_and_recovers() {
    let mut r = renderer();
    let mut demo = demo(640, 400);
    let mut show = |demo: &mut Showcase, w: f32, h: f32| {
        let p = demo.frame(&mut r, &[], 1.0 / 60.0, w, h);
        r.render(&p).unwrap();
    };
    show(&mut demo, 640.0, 400.0);
    demo.add_stage(Box::new(FullAbove(800)));
    show(&mut demo, 1280.0, 800.0);
    let detail = demo.detail();
    assert!(detail < 1.0 && detail > 0.5, "{detail}");
    assert_eq!(demo.refusal, None);
    assert!(demo.status().contains("GPU memory is short"));
    show(&mut demo, 640.0, 400.0);
    assert_eq!(demo.detail(), 1.0);
}

#[test]
fn path_tracing_runs_where_it_can_and_says_why_where_it_cannot() {
    let mut r = renderer();
    let mut demo = demo(W, H);
    let mut refused = Vec::new();
    for i in 0..demo.exhibits.len() {
        demo.open(i);
        demo.set(Switch::PathTracing, true);
        send(&mut demo, &mut r, &[]);
        match demo.refusal {
            Some(why) => {
                assert!(demo.status().contains(why));
                refused.push(demo.exhibit().name);
            }
            None => assert!(demo.painted.target > 0, "{}", demo.exhibit().name),
        }
    }
    assert_eq!(refused, ["Textures", "City", "Shaders", "Reach"]);
}
