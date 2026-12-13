use glass_bench_ui::theme::{FrameStyle, FrameStyleOverride, Insets};

#[test]
fn an_override_applies_only_the_fields_it_sets() {
    let base = FrameStyle {
        radius: 20.0,
        pad: Insets::all(14.0),
        gap: 10.0,
        border: 1.5,
        min_height: 44.0,
    };
    assert_eq!(base.override_with(FrameStyleOverride::default()), base);
    let o = FrameStyleOverride {
        radius: Some(4.0),
        pad: Some(Insets::symmetric(8.0, 2.0)),
        ..FrameStyleOverride::default()
    };
    let out = base.override_with(o);
    assert_eq!(out.radius, 4.0);
    assert_eq!(
        out.pad,
        Insets {
            top: 2.0,
            right: 8.0,
            bottom: 2.0,
            left: 8.0
        }
    );
    assert_eq!(out.gap, 10.0);
    assert_eq!(out.border, 1.5);
    assert_eq!(out.min_height, 44.0);
}

#[test]
fn overrides_stack_with_the_later_one_winning() {
    let a = FrameStyleOverride {
        radius: Some(4.0),
        gap: Some(2.0),
        ..FrameStyleOverride::default()
    };
    let b = FrameStyleOverride {
        radius: Some(9.0),
        ..FrameStyleOverride::default()
    };
    let m = a.then(b);
    assert_eq!(m.radius, Some(9.0));
    assert_eq!(m.gap, Some(2.0));
    assert_eq!(m.pad, None);
}
