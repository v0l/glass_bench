use glass_bench_paint::{Color, Painter, Rect, TextureId, TextureUpload};
use glass_bench_svg::{SvgCache, SvgColor, SvgFit, SvgImage, SvgPaint};

#[derive(Default)]
struct Fake {
    next: u32,
    live: Vec<TextureId>,
}

impl TextureUpload for Fake {
    fn create_texture(&mut self, _: u32, _: u32, _: &[u8]) -> TextureId {
        self.next += 1;
        self.live.push(TextureId(self.next));
        TextureId(self.next)
    }

    fn remove_texture(&mut self, id: TextureId) {
        self.live.retain(|t| *t != id);
    }

    fn max_texture_side(&self) -> u32 {
        4096
    }
}

fn icon(r: u32) -> SvgImage {
    let src = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="{r}"/></svg>"#
    );
    SvgImage::parse(src.as_bytes(), SvgColor::Mono).unwrap()
}

const CELL: Rect = Rect::new(0.0, 0.0, 24.0, 24.0);

#[test]
fn a_hit_after_slot_creation_does_no_cache_lookup() {
    let mut up = Fake::default();
    let mut cache = SvgCache::new(usize::MAX);
    let mut p = Painter::new(100.0, 100.0);
    let mut slot = cache.slot(&mut up, &icon(8), 24, 24).unwrap();
    let before = cache.stats().lookups;
    for _ in 0..20 {
        p.svg_slot(
            &mut slot,
            &mut up,
            &mut cache,
            CELL,
            SvgFit::Contain,
            Color::WHITE,
        )
        .unwrap();
    }
    assert_eq!(cache.stats().lookups, before);
    assert_eq!(p.image_draws().len(), 20);
    assert!(p.image_draws().iter().all(|d| d.0 == slot.texture()));
    cache.release(&mut up);
}

#[test]
fn a_resize_makes_the_slot_stale_and_the_next_call_refreshes_it() {
    let mut up = Fake::default();
    let mut cache = SvgCache::new(usize::MAX);
    let mut p = Painter::new(100.0, 100.0);
    let mut slot = cache.slot(&mut up, &icon(8), 24, 24).unwrap();
    let old = slot.texture();
    p.svg_slot(
        &mut slot,
        &mut up,
        &mut cache,
        CELL,
        SvgFit::Contain,
        Color::WHITE,
    )
    .unwrap();
    cache.begin_frame();
    let bigger = Rect::new(0.0, 0.0, 48.0, 48.0);
    let before = cache.stats().lookups;
    p.svg_slot(
        &mut slot,
        &mut up,
        &mut cache,
        bigger,
        SvgFit::Contain,
        Color::WHITE,
    )
    .unwrap();
    assert!(cache.stats().lookups > before);
    assert_eq!(slot.px(), (48, 48));
    assert_ne!(slot.texture(), old);
    assert!(!up.live.contains(&old));
    let settled = cache.stats().lookups;
    p.svg_slot(
        &mut slot,
        &mut up,
        &mut cache,
        bigger,
        SvgFit::Contain,
        Color::WHITE,
    )
    .unwrap();
    assert_eq!(cache.stats().lookups, settled);
    cache.release(&mut up);
}

#[test]
fn an_eviction_makes_the_slot_stale_and_the_next_call_recreates_the_texture() {
    let mut up = Fake::default();
    let mut cache = SvgCache::new(usize::MAX);
    let mut p = Painter::new(100.0, 100.0);
    let mut slot = cache.slot(&mut up, &icon(8), 24, 24).unwrap();
    let old = slot.texture();
    cache.begin_frame();
    assert_eq!(cache.evict_unused(&mut up), 1);
    assert!(!slot.is_fresh());
    p.svg_slot(
        &mut slot,
        &mut up,
        &mut cache,
        CELL,
        SvgFit::Contain,
        Color::WHITE,
    )
    .unwrap();
    assert!(slot.is_fresh());
    assert_ne!(slot.texture(), old);
    assert_eq!(up.live, vec![slot.texture()]);
    cache.release(&mut up);
}

#[test]
fn a_slot_in_use_this_frame_is_not_evicted_by_the_budget() {
    let mut up = Fake::default();
    let one = up.texture_bytes(24, 24);
    let mut cache = SvgCache::new(one * 2);
    let mut p = Painter::new(100.0, 100.0);
    let (a, b, c) = (icon(5), icon(6), icon(7));
    let mut sa = cache.slot(&mut up, &a, 24, 24).unwrap();
    cache.slot(&mut up, &b, 24, 24).unwrap();
    cache.begin_frame();
    p.svg_slot(
        &mut sa,
        &mut up,
        &mut cache,
        CELL,
        SvgFit::Contain,
        Color::WHITE,
    )
    .unwrap();
    cache.slot(&mut up, &c, 24, 24).unwrap();
    assert!(sa.is_fresh());
    assert!(cache.contains(&a, 24, 24));
    assert!(!cache.contains(&b, 24, 24));
    cache.release(&mut up);
}

#[test]
fn the_slot_and_the_plain_path_draw_the_same_quad() {
    let mut up = Fake::default();
    let mut cache = SvgCache::new(usize::MAX);
    let svg = icon(8);
    let rect = Rect::new(3.0, 5.0, 40.0, 30.0);
    let mut plain = Painter::new(100.0, 100.0);
    plain
        .svg(
            &mut up,
            &mut cache,
            &svg,
            rect,
            SvgFit::Contain,
            Color::WHITE,
        )
        .unwrap();
    let mut slot = cache.slot(&mut up, &svg, 30, 30).unwrap();
    let mut slotted = Painter::new(100.0, 100.0);
    slotted
        .svg_slot(
            &mut slot,
            &mut up,
            &mut cache,
            rect,
            SvgFit::Contain,
            Color::WHITE,
        )
        .unwrap();
    assert_eq!(plain.image_draws(), slotted.image_draws());
    cache.release(&mut up);
}
