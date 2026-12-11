use std::sync::Arc;

use glass_bench_render::{Color, Gpu, Painter, Quality, Rect, Renderer};

fn scene() -> Painter {
    let mut p = Painter::new(320.0, 180.0);
    p.fill(
        Rect::new(0.0, 0.0, 320.0, 180.0),
        0.0,
        Color::new(0.2, 0.3, 0.6, 1.0),
    );
    p.snapshot_backdrop();
    p.blurred_backdrop(Rect::new(20.0, 20.0, 120.0, 80.0), 12.0, 1.0);
    p.shadow(
        Rect::new(160.0, 20.0, 100.0, 60.0),
        8.0,
        20.0,
        Color::BLACK,
        0.0,
        6.0,
    );
    p.glow(
        Rect::new(160.0, 100.0, 100.0, 60.0),
        8.0,
        20.0,
        Color::WHITE,
    );
    p
}

fn stats(quality: Quality, tweak: impl Fn(&mut Renderer)) -> (usize, usize) {
    let gpu = Arc::new(Gpu::headless().unwrap());
    let mut r = Renderer::new(gpu).unwrap();
    r.quality = quality;
    tweak(&mut r);
    r.render(&scene()).unwrap();
    (r.stats.blur_passes, r.stats.quads)
}

#[test]
fn blur_is_reused_while_the_backdrop_is_unchanged_and_redone_when_it_moves() {
    let gpu = Arc::new(Gpu::headless().unwrap());
    let mut r = Renderer::new(gpu).unwrap();
    r.quality = Quality::High;
    let backdrop = |x: f32| {
        let mut p = Painter::new(320.0, 180.0);
        p.fill(
            Rect::new(0.0, 0.0, 320.0, 180.0),
            0.0,
            Color::new(0.2, 0.3, 0.6, 1.0),
        );
        p.fill(Rect::new(x, 40.0, 60.0, 60.0), 0.0, Color::WHITE);
        p.snapshot_backdrop();
        p.blurred_backdrop(Rect::new(20.0, 20.0, 120.0, 80.0), 12.0, 1.0);
        p
    };
    r.render(&backdrop(30.0)).unwrap();
    let first = r.stats.blur_passes;
    assert_eq!(first, 3 + 2 * 2 + 1);
    r.render(&backdrop(30.0)).unwrap();
    assert_eq!(r.stats.blur_passes, 0);
    let (_, still_a) = r.read_rgba().map(|(_, _, v)| ((), v)).unwrap();
    r.render(&backdrop(34.0)).unwrap();
    assert_eq!(r.stats.blur_passes, first);
    r.render(&backdrop(30.0)).unwrap();
    let (_, back) = r.read_rgba().map(|(_, _, v)| ((), v)).unwrap();
    assert_eq!(r.stats.blur_passes, first);
    assert_eq!(still_a, back);
}

#[test]
fn blur_on_runs_the_blur_passes_per_level() {
    let (high, _) = stats(Quality::High, |_| {});
    let (medium, _) = stats(Quality::Medium, |_| {});
    let (low, _) = stats(Quality::Low, |_| {});
    assert_eq!(high, 3 + 2 * 2 + 1);
    assert_eq!(medium, 3 + 2 + 1);
    assert_eq!(low, 0);
}

#[test]
fn low_drops_blur_shadow_and_glow_quads() {
    let (_, high) = stats(Quality::High, |_| {});
    let (_, low) = stats(Quality::Low, |_| {});
    assert_eq!(low, high - 3);
}

#[test]
fn blur_off_skips_every_blur_pass() {
    let (passes, quads) = stats(Quality::Medium, |r| {
        let mut p = r.quality.profile();
        p.blur = false;
        r.profile_override = Some(p);
    });
    assert_eq!(passes, 0);
    let (_, all) = stats(Quality::Medium, |_| {});
    assert_eq!(quads, all - 1);
}

#[test]
fn shadow_and_glow_flags_drop_their_quads() {
    let (_, all) = stats(Quality::High, |_| {});
    let (_, no_shadow) = stats(Quality::High, |r| {
        let mut p = r.quality.profile();
        p.shadow = false;
        r.profile_override = Some(p);
    });
    let (_, no_glow) = stats(Quality::High, |r| {
        let mut p = r.quality.profile();
        p.glow = false;
        r.profile_override = Some(p);
    });
    let (_, neither) = stats(Quality::High, |r| {
        let mut p = r.quality.profile();
        p.shadow = false;
        p.glow = false;
        r.profile_override = Some(p);
    });
    assert_eq!(no_shadow, all - 1);
    assert_eq!(no_glow, all - 1);
    assert_eq!(neither, all - 2);
}
