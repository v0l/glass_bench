use glass_bench_paint::{Color, Painter, Rect, TextureUpload};
use glass_bench_soft::{Fonts, Soft};
use glass_bench_svg::resvg::{self, tiny_skia, usvg};
use glass_bench_svg::{
    SvgCache, SvgColor, SvgError, SvgFit, SvgImage, SvgLimits, SvgPaint, straight_rgba,
};

const DEMULTIPLY_ROUNDTRIP_LSB: u8 = 1;
const SOFT_BLEND_LSB: u8 = 1;

const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#2a6" d="M4 4h16v16H4z"/><circle cx="12" cy="12" r="5" fill="#fff"/></svg>"##;
const CURVES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#c33" d="M2 12C2 4 10 2 12 6S22 4 22 12 14 22 12 18 2 20 2 12z"/></svg>"##;
const GRADIENT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f80"/><stop offset="1" stop-color="#08f" stop-opacity="0.4"/></linearGradient></defs><rect x="2" y="2" width="20" height="20" rx="5" fill="url(#g)"/></svg>"##;
const CLIP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><clipPath id="c"><circle cx="12" cy="12" r="9"/></clipPath></defs><g clip-path="url(#c)"><rect width="12" height="24" fill="#36c"/><rect x="12" width="12" height="24" fill="#fc3"/></g></svg>"##;
const STROKE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><polyline points="3,18 9,6 15,18 21,6" fill="none" stroke="#7a2" stroke-width="3" stroke-linejoin="round" stroke-linecap="round"/></svg>"##;
const MONO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M8 5v14l11-7z"/></svg>"##;

const FIXTURES: [(&str, &str); 5] = [
    ("icon", ICON),
    ("curves", CURVES),
    ("gradient", GRADIENT),
    ("clip", CLIP),
    ("stroke", STROKE),
];

fn reference(src: &str, w: u32, h: u32) -> tiny_skia::Pixmap {
    let tree = usvg::Tree::from_data(
        src.as_bytes(),
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .unwrap();
    let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
    let s = tree.size();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(w as f32 / s.width(), h as f32 / s.height()),
        &mut pm.as_mut(),
    );
    pm
}

fn premultiply(straight: &[u8]) -> Vec<u8> {
    straight
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let c = tiny_skia::ColorU8::from_rgba(p[0], p[1], p[2], p[3]).premultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

fn max_diff(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap()
}

#[test]
fn fixtures_match_resvg_within_the_demultiply_rounding() {
    for (name, src) in FIXTURES {
        let svg = SvgImage::parse(src.as_bytes(), SvgColor::Own).unwrap();
        for px in [24, 48, 96] {
            let ours = premultiply(&svg.rasterise(px, px).unwrap());
            let theirs = reference(src, px, px);
            let d = max_diff(&ours, theirs.data());
            assert!(
                d <= DEMULTIPLY_ROUNDTRIP_LSB,
                "{name} at {px}px differs by {d}"
            );
            assert!(
                theirs.data().as_chunks::<4>().0.iter().any(|p| p[3] != 0),
                "{name} drew nothing"
            );
        }
    }
}

#[test]
fn mono_keeps_coverage_exactly_and_paints_white() {
    let svg = SvgImage::parse(MONO.as_bytes(), SvgColor::Mono).unwrap();
    let ours = svg.rasterise(48, 48).unwrap();
    let theirs = reference(MONO, 48, 48);
    for (o, t) in ours
        .as_chunks::<4>()
        .0
        .iter()
        .zip(theirs.data().as_chunks::<4>().0.iter())
    {
        assert_eq!(o[3], t[3]);
        assert_eq!(&o[..3], &[255, 255, 255]);
    }
}

fn soft_draw(svg: &SvgImage, px: u32, bg: [u8; 4], tint: Color, scale: f32) -> Vec<u8> {
    let side = (px as f32 * scale) as usize;
    let mut soft = Soft::new(side, side, glass_bench_paint::Quality::High, Fonts::new());
    let mut cache = SvgCache::new(usize::MAX);
    let mut p = Painter::new(side as f32, side as f32);
    p.fill(
        Rect::new(0.0, 0.0, side as f32, side as f32),
        0.0,
        Color::from_rgba8(bg[0], bg[1], bg[2], bg[3]),
    );
    p.push_scale_about(0.0, 0.0, scale);
    let plan = p
        .svg(
            &mut soft,
            &mut cache,
            svg,
            Rect::new(0.0, 0.0, px as f32, px as f32),
            SvgFit::Contain,
            tint,
        )
        .unwrap();
    assert_eq!(plan.px, (side as u32, side as u32));
    soft.render(&p);
    let out = soft.rgba().to_vec();
    cache.release(&mut soft);
    out
}

fn over_black(premul: &[u8]) -> Vec<u8> {
    premul
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect()
}

#[test]
fn one_mono_texture_takes_any_tint_and_matches_a_coloured_render() {
    let svg = SvgImage::parse(MONO.as_bytes(), SvgColor::Mono).unwrap();
    for (hex, tint) in [("#ff3366", 0xff3366), ("#20c0a0", 0x20c0a0)] {
        let coloured = MONO.replace("currentColor", hex);
        let theirs = over_black(reference(&coloured, 48, 48).data());
        let ours = soft_draw(&svg, 48, [0, 0, 0, 255], Color::hex(tint), 1.0);
        let d = max_diff(&ours, &theirs);
        assert!(
            d <= DEMULTIPLY_ROUNDTRIP_LSB + SOFT_BLEND_LSB,
            "tint {hex} differs by {d}"
        );
    }
}

#[test]
fn own_colour_svg_draws_with_a_white_tint_whatever_the_theme_colour() {
    let svg = SvgImage::parse(GRADIENT.as_bytes(), SvgColor::Own).unwrap();
    let theirs = over_black(reference(GRADIENT, 48, 48).data());
    let ours = soft_draw(&svg, 48, [0, 0, 0, 255], Color::hex(0x00ff00), 1.0);
    let d = max_diff(&ours, &theirs);
    assert!(
        d <= DEMULTIPLY_ROUNDTRIP_LSB + SOFT_BLEND_LSB,
        "differs by {d}"
    );
}

fn red_dot() -> SvgImage {
    let src = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><circle cx="4" cy="4" r="2.7" fill="#f00"/></svg>"##;
    SvgImage::parse(src.as_bytes(), SvgColor::Own).unwrap()
}

fn darkest_red_over_white(tex: &[u8], w: u32, h: u32) -> u8 {
    let mut soft = Soft::new(64, 64, glass_bench_paint::Quality::High, Fonts::new());
    let id = soft.create_texture(w, h, tex);
    let mut p = Painter::new(64.0, 64.0);
    p.fill(Rect::new(0.0, 0.0, 64.0, 64.0), 0.0, Color::WHITE);
    p.image(
        id,
        Rect::new(0.0, 0.0, 64.0, 64.0),
        0.0,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Color::WHITE,
    );
    soft.render(&p);
    soft.rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[0])
        .min()
        .unwrap()
}

#[test]
fn magnified_edges_do_not_fringe_dark() {
    let svg = red_dot();
    let good = svg.rasterise(8, 8).unwrap();
    let naive = svg.render_premultiplied(8, 8).unwrap().take_demultiplied();
    let lsb = DEMULTIPLY_ROUNDTRIP_LSB + SOFT_BLEND_LSB;
    assert!(darkest_red_over_white(&naive, 8, 8) < 255 - lsb);
    assert!(darkest_red_over_white(&good, 8, 8) >= 255 - lsb);
    assert_eq!(
        straight_rgba(svg.render_premultiplied(8, 8).unwrap(), SvgColor::Own),
        good
    );
}

#[test]
fn contain_keeps_aspect_and_centres() {
    let src = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><rect width="40" height="20"/></svg>"##;
    let svg = SvgImage::parse(src.as_bytes(), SvgColor::Mono).unwrap();
    let p = glass_bench_svg::plan(
        &svg,
        Rect::new(0.0, 0.0, 100.0, 100.0),
        SvgFit::Contain,
        2.0,
    );
    assert_eq!(p.rect, Rect::new(0.0, 25.0, 100.0, 50.0));
    assert_eq!(p.px, (200, 100));
    let c = glass_bench_svg::plan(&svg, Rect::new(0.0, 0.0, 100.0, 100.0), SvgFit::Cover, 1.0);
    assert_eq!(c.rect, Rect::new(0.0, 0.0, 100.0, 100.0));
    assert_eq!(c.px, (200, 100));
    assert_eq!(c.uv, Rect::new(0.25, 0.0, 0.5, 1.0));
}

#[test]
fn text_is_refused_because_no_fonts_are_loaded() {
    let src = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><text x="2" y="12">Hi</text></svg>"##;
    assert_eq!(
        SvgImage::parse(src.as_bytes(), SvgColor::Mono).unwrap_err(),
        SvgError::Text
    );
}

#[test]
fn hostile_huge_declared_size_parses_but_never_rasterises_at_that_size() {
    let src = r##"<svg xmlns="http://www.w3.org/2000/svg" width="65536" height="65536"><rect width="65536" height="65536"/></svg>"##;
    let svg = SvgImage::parse(src.as_bytes(), SvgColor::Mono).unwrap();
    assert_eq!(svg.size(), (65536.0, 65536.0));
    let p = glass_bench_svg::plan(&svg, Rect::new(0.0, 0.0, 24.0, 24.0), SvgFit::Contain, 1.0);
    assert_eq!(p.px, (24, 24));
    struct Limited(u32);
    impl TextureUpload for Limited {
        fn create_texture(&mut self, _: u32, _: u32, _: &[u8]) -> glass_bench_paint::TextureId {
            unreachable!()
        }
        fn remove_texture(&mut self, _: glass_bench_paint::TextureId) {}
        fn max_texture_side(&self) -> u32 {
            self.0
        }
    }
    let mut cache = SvgCache::new(usize::MAX);
    assert!(matches!(
        cache.texture(&mut Limited(16384), &svg, 65536, 65536),
        Err(SvgError::TooLarge {
            max_side: 16384,
            ..
        })
    ));
    let mut tight = SvgCache::new(1024);
    assert!(matches!(
        tight.texture(&mut Limited(65536), &svg, 65536, 65536),
        Err(SvgError::OverBudget { budget: 1024, .. })
    ));
}

fn nested(depth: usize) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{}<rect width="24" height="24"/>{}</svg>"##,
        "<g>".repeat(depth),
        "</g>".repeat(depth)
    )
}

#[test]
fn hostile_deep_nesting_is_refused_past_the_callers_depth() {
    let limits = SvgLimits {
        max_depth: 32,
        ..SvgLimits::default()
    };
    assert!(SvgImage::parse_with(nested(8).as_bytes(), SvgColor::Mono, limits).is_ok());
    assert!(matches!(
        SvgImage::parse_with(nested(64).as_bytes(), SvgColor::Mono, limits),
        Err(SvgError::Parse(_))
    ));
    let deeper = SvgLimits::default().max_depth as usize + 8;
    assert!(SvgImage::parse(nested(deeper).as_bytes(), SvgColor::Mono).is_err());
}

#[test]
fn hostile_node_count_is_refused_past_the_callers_limit() {
    let many = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{}</svg>"##,
        r#"<rect width="1" height="1"/>"#.repeat(100)
    );
    let limits = SvgLimits {
        max_nodes: 50,
        ..SvgLimits::default()
    };
    assert!(SvgImage::parse_with(many.as_bytes(), SvgColor::Mono, limits).is_err());
    assert!(SvgImage::parse(many.as_bytes(), SvgColor::Mono).is_ok());
}

#[test]
fn hostile_external_href_is_refused_and_never_read() {
    for src in [
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 24 24"><image xlink:href="/etc/hostname" width="24" height="24"/></svg>"##,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><image href="data:image/png;base64,iVBORw0KGgo=" width="24" height="24"/></svg>"##,
    ] {
        assert_eq!(
            SvgImage::parse(src.as_bytes(), SvgColor::Own).unwrap_err(),
            SvgError::Image
        );
    }
    let use_external = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><use href="other.svg#a"/></svg>"##;
    let svg = SvgImage::parse(use_external.as_bytes(), SvgColor::Own).unwrap();
    assert!(
        svg.rasterise(24, 24)
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[3] == 0)
    );
}

#[test]
fn hostile_huge_filter_is_bounded_by_the_raster_size() {
    let src = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><filter id="f" x="-1e9" y="-1e9" width="2e9" height="2e9" filterUnits="userSpaceOnUse"><feGaussianBlur stdDeviation="1e9"/></filter></defs><rect width="24" height="24" filter="url(#f)"/></svg>"##;
    let svg = SvgImage::parse(src.as_bytes(), SvgColor::Mono).unwrap();
    let t = std::time::Instant::now();
    let px = svg.rasterise(48, 48).unwrap();
    assert_eq!(px.len(), 48 * 48 * 4);
    let reference_cost = {
        let plain = SvgImage::parse(MONO.as_bytes(), SvgColor::Mono).unwrap();
        let t = std::time::Instant::now();
        for _ in 0..4 {
            plain.rasterise(48, 48).unwrap();
        }
        t.elapsed()
    };
    eprintln!(
        "huge filter {:?}, four plain icons {:?}",
        t.elapsed(),
        reference_cost
    );
}
