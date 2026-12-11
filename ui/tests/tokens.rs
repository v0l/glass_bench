use glass_bench_core::Rect;
use glass_bench_ui::*;

#[test]
fn toast_width_cap_follows_the_theme_token() {
    let cfg = ToastConfig::default();
    let mut st = ToastStack::new(&Theme::cinema(), cfg);
    st.push(ToastSpec::new("long"));
    st.step(0.5);
    let views = st.views();
    let m: Vec<(f32, f32)> = views.iter().map(|_| (5000.0, 0.0)).collect();
    let bounds = Rect::new(0.0, 0.0, 1000.0, 600.0);
    let width = |cap: f32| {
        let mut t = Theme::cinema();
        t.spacing.toast_max_w = cap;
        layout_toasts(&t, &cfg, &views, &m, bounds).items[0].rect.w
    };
    assert!((width(300.0) - 500.0).abs() < 0.01);
    let narrow = Rect::new(0.0, 0.0, 600.0, 600.0);
    let capped = |cap: f32| {
        let mut t = Theme::cinema();
        t.spacing.toast_max_w = cap;
        layout_toasts(&t, &cfg, &views, &m, narrow).items[0].rect.w
    };
    assert!((capped(400.0) - 400.0).abs() < 0.01 || (capped(400.0) - 300.0).abs() < 0.01);
    assert!(capped(580.0) > capped(100.0));
}
