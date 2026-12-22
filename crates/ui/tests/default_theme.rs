use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use glass_bench_ui::theme::{
    FrameStyle, Insets, Theme, default_theme, set_default_frame, with_default_theme,
};

fn flat() -> FrameStyle {
    FrameStyle {
        radius: 0.0,
        pad: Insets::all(6.0),
        gap: 2.0,
        border: 1.0,
        min_height: 44.0,
    }
}

#[test]
#[cfg(feature = "toml")]
fn shipped_themes_already_match_their_resolved_frames() {
    let scaled = Theme::from_toml(Theme::cinema(), include_str!("themes/scaled.toml")).unwrap();
    for t in [Theme::cinema(), Theme::daylight(), scaled] {
        assert_eq!(t.resolve(), t, "{}", t.name);
    }
}

#[test]
#[cfg(feature = "toml")]
fn the_scaled_fixture_is_cinema_with_sizes_times_1_25_and_radii_doubled() {
    let base = Theme::cinema();
    let t = Theme::from_toml(base, include_str!("themes/scaled.toml")).unwrap();
    let sizes = |t: &Theme| {
        [
            t.type_scale.tab,
            t.type_scale.button,
            t.type_scale.title,
            t.type_scale.hint,
            t.type_scale.caption,
            t.type_scale.display,
            t.spacing.tab_height,
            t.spacing.tab_pad,
            t.spacing.tab_gap,
            t.spacing.button_height,
            t.spacing.button_pad,
            t.spacing.pill_gap,
        ]
    };
    for (a, b) in sizes(&base).iter().zip(sizes(&t)) {
        assert_eq!(a * 1.25, b);
    }
    assert_eq!(t.radii.panel, base.radii.panel * 2.0);
    assert_eq!(t.radii.card, base.radii.card * 2.0);
    assert_eq!(t.radii.skeleton, base.radii.skeleton * 2.0);
}

#[test]
fn the_default_theme_starts_as_cinema() {
    with_default_theme(Theme::cinema(), || {
        assert_eq!(Theme::default(), Theme::cinema());
        assert_eq!(default_theme().frame, Theme::cinema().frame);
    });
}

#[test]
fn the_helper_restores_the_previous_global() {
    with_default_theme(Theme::cinema(), || {
        with_default_theme(Theme::daylight(), || {
            assert_eq!(Theme::default().name, "daylight");
        });
        assert_eq!(default_theme(), Theme::cinema());
    });
}

#[test]
fn set_default_frame_reaches_every_framed_component() {
    with_default_theme(Theme::cinema(), || {
        set_default_frame(flat());
        let t = Theme::default();
        assert_eq!(t.frame, flat());
        assert_eq!(t.list.row_radius, 0.0);
        assert_eq!(t.radii.card, 0.0);
    });
}

#[test]
fn a_panic_inside_the_helper_restores_and_does_not_poison() {
    let r = std::panic::catch_unwind(|| {
        with_default_theme(Theme::daylight(), || panic!("inside"));
    });
    assert!(r.is_err());
    with_default_theme(Theme::cinema(), || {
        let r = std::panic::catch_unwind(|| {
            with_default_theme(Theme::daylight(), || panic!("nested"));
        });
        assert!(r.is_err());
        assert_eq!(default_theme(), Theme::cinema());
    });
    with_default_theme(Theme::daylight(), || {
        assert_eq!(Theme::default().name, "daylight");
    });
}

fn hold(theme: Theme, seen: &AtomicUsize) {
    with_default_theme(theme, || {
        for _ in 0..2000 {
            assert_eq!(Theme::default().name, theme.name);
            seen.fetch_add(1, Ordering::Relaxed);
            std::thread::yield_now();
        }
    });
}

#[test]
fn two_globals_on_parallel_threads_do_not_interfere() {
    let seen = Arc::new(AtomicUsize::new(0));
    let a = {
        let seen = seen.clone();
        std::thread::spawn(move || hold(Theme::cinema(), &seen))
    };
    let b = {
        let seen = seen.clone();
        std::thread::spawn(move || hold(Theme::daylight(), &seen))
    };
    a.join().unwrap();
    b.join().unwrap();
    assert_eq!(seen.load(Ordering::Relaxed), 4000);
}

#[test]
fn a_cinema_test_beside_a_daylight_test_sees_cinema() {
    hold(Theme::cinema(), &AtomicUsize::new(0));
}

#[test]
fn a_daylight_test_beside_a_cinema_test_sees_daylight() {
    hold(Theme::daylight(), &AtomicUsize::new(0));
}

#[test]
fn explicit_themes_win_over_the_global() {
    with_default_theme(Theme::daylight(), || {
        assert_eq!(Theme::cinema().radii.panel, 44.0);
        assert_eq!(
            glass_bench_ui::Skin::new(Theme::cinema()).theme.name,
            "cinema"
        );
        assert_eq!(glass_bench_ui::Skin::default().theme.name, "daylight");
        assert_eq!(glass_bench_ui::Look::default().theme.name, "daylight");
    });
}
