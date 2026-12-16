use glass_bench_paint::{TextureId, TextureUpload};
use glass_bench_svg::{SvgCache, SvgColor, SvgError, SvgImage};

#[derive(Default)]
struct Fake {
    next: u32,
    live: Vec<(TextureId, u32, u32)>,
    removed: Vec<TextureId>,
    max_side: u32,
}

impl Fake {
    fn new(max_side: u32) -> Fake {
        Fake {
            max_side,
            ..Default::default()
        }
    }
}

impl TextureUpload for Fake {
    fn create_texture(&mut self, w: u32, h: u32, rgba: &[u8]) -> TextureId {
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        self.next += 1;
        let id = TextureId(self.next);
        self.live.push((id, w, h));
        id
    }

    fn remove_texture(&mut self, id: TextureId) {
        self.live.retain(|t| t.0 != id);
        self.removed.push(id);
    }

    fn max_texture_side(&self) -> u32 {
        self.max_side
    }
}

fn icon(n: u32) -> SvgImage {
    let src = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="{n}"/></svg>"#
    );
    SvgImage::parse(src.as_bytes(), SvgColor::Mono).unwrap()
}

#[test]
fn a_hit_reuses_the_texture_and_uploads_nothing() {
    let mut up = Fake::new(4096);
    let mut cache = SvgCache::new(up.texture_bytes(48, 48));
    let svg = icon(8);
    let a = cache.texture(&mut up, &svg, 48, 48).unwrap();
    for _ in 0..10 {
        cache.begin_frame();
        assert_eq!(cache.texture(&mut up, &svg, 48, 48).unwrap(), a);
    }
    assert_eq!(up.live.len(), 1);
    let s = cache.stats();
    assert_eq!((s.hits, s.misses, s.entries), (10, 1, 1));
    cache.release(&mut up);
}

#[test]
fn the_key_is_content_and_pixel_size_only() {
    let mut up = Fake::new(4096);
    let mut cache = SvgCache::new(usize::MAX);
    let a = icon(8);
    let same = icon(8);
    let other = icon(9);
    let t = cache.texture(&mut up, &a, 24, 24).unwrap();
    assert_eq!(cache.texture(&mut up, &same, 24, 24).unwrap(), t);
    assert_ne!(cache.texture(&mut up, &other, 24, 24).unwrap(), t);
    assert_eq!(cache.stats().misses, 2);
    cache.release(&mut up);
    assert!(up.live.is_empty());
}

#[test]
fn a_size_change_drops_the_old_size_on_the_next_miss() {
    let mut up = Fake::new(4096);
    let mut cache = SvgCache::new(usize::MAX);
    let svg = icon(8);
    let old = cache.texture(&mut up, &svg, 24, 24).unwrap();
    cache.begin_frame();
    let new = cache.texture(&mut up, &svg, 36, 36).unwrap();
    assert_ne!(old, new);
    assert_eq!(up.removed, vec![old]);
    assert_eq!(up.live, vec![(new, 36, 36)]);
    cache.release(&mut up);
}

#[test]
fn two_sizes_drawn_in_the_same_frame_both_stay() {
    let mut up = Fake::new(4096);
    let mut cache = SvgCache::new(usize::MAX);
    let svg = icon(8);
    for _ in 0..3 {
        cache.begin_frame();
        cache.texture(&mut up, &svg, 24, 24).unwrap();
        cache.texture(&mut up, &svg, 48, 48).unwrap();
    }
    assert_eq!(up.live.len(), 2);
    assert!(up.removed.is_empty());
    cache.release(&mut up);
}

#[test]
fn evict_unused_frees_what_this_frame_did_not_draw() {
    let mut up = Fake::new(4096);
    let mut cache = SvgCache::new(usize::MAX);
    let (a, b) = (icon(5), icon(6));
    let ta = cache.texture(&mut up, &a, 24, 24).unwrap();
    cache.texture(&mut up, &b, 24, 24).unwrap();
    cache.begin_frame();
    let tb = cache.texture(&mut up, &b, 24, 24).unwrap();
    assert_eq!(cache.evict_unused(&mut up), 1);
    assert_eq!(up.removed, vec![ta]);
    assert_eq!(up.live, vec![(tb, 24, 24)]);
    cache.release(&mut up);
}

#[test]
fn over_budget_evicts_least_recently_used_first() {
    let mut up = Fake::new(4096);
    let one = up.texture_bytes(24, 24);
    let mut cache = SvgCache::new(one * 3);
    let icons: Vec<SvgImage> = (1..=4).map(icon).collect();
    let mut ids = Vec::new();
    for s in &icons[..3] {
        cache.begin_frame();
        ids.push(cache.texture(&mut up, s, 24, 24).unwrap());
    }
    cache.begin_frame();
    cache.texture(&mut up, &icons[0], 24, 24).unwrap();
    cache.begin_frame();
    cache.texture(&mut up, &icons[3], 24, 24).unwrap();
    assert_eq!(up.removed, vec![ids[1]]);
    cache.begin_frame();
    cache.texture(&mut up, &icons[1], 24, 24).unwrap();
    assert_eq!(up.removed, vec![ids[1], ids[2]]);
    assert!(cache.stats().bytes <= cache.budget());
    cache.release(&mut up);
}

#[test]
fn a_frame_that_needs_more_than_the_budget_is_refused_with_numbers() {
    let mut up = Fake::new(4096);
    let one = up.texture_bytes(24, 24);
    let mut cache = SvgCache::new(one);
    cache.texture(&mut up, &icon(1), 24, 24).unwrap();
    let e = cache.texture(&mut up, &icon(2), 24, 24).unwrap_err();
    assert_eq!(
        e,
        SvgError::OverBudget {
            need: one,
            budget: one,
            used: one
        }
    );
    assert!(e.to_string().contains(&one.to_string()));
    cache.release(&mut up);
}

#[test]
fn a_size_over_the_uploaders_limit_is_refused() {
    let mut up = Fake::new(64);
    let mut cache = SvgCache::new(usize::MAX);
    let e = cache.texture(&mut up, &icon(1), 65, 8).unwrap_err();
    assert_eq!(
        e,
        SvgError::TooLarge {
            w: 65,
            h: 8,
            max_side: 64
        }
    );
    assert!(up.live.is_empty());
}

#[test]
fn clear_removes_every_texture() {
    let mut up = Fake::new(4096);
    let mut cache = SvgCache::new(usize::MAX);
    for n in 1..5 {
        cache.texture(&mut up, &icon(n), 24, 24).unwrap();
    }
    cache.clear(&mut up);
    assert!(up.live.is_empty());
    assert_eq!(cache.stats().bytes, 0);
}
