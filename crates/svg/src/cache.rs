use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use glass_bench_paint::{TextureId, TextureUpload};

use crate::image::{SvgError, SvgImage};
use crate::paint::{SvgFit, SvgPlan};
use glass_bench_paint::Rect;

#[derive(Default)]
struct KeyHasher(u64);

impl Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0.rotate_left(5) ^ *b as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }

    fn write_u32(&mut self, v: u32) {
        self.0 = (self.0.rotate_left(5) ^ v as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

type KeyMap = HashMap<Key, Entry, BuildHasherDefault<KeyHasher>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    hash: u64,
    w: u32,
    h: u32,
}

#[derive(Debug)]
struct Entry {
    tex: TextureId,
    bytes: usize,
    used: Arc<AtomicU64>,
    alive: Arc<AtomicBool>,
}

#[derive(Debug, Default)]
struct Shared {
    frame: AtomicU64,
}

#[derive(Clone, Copy, Debug)]
struct LastPlan {
    rect: Rect,
    fit: SvgFit,
    scale: f32,
    plan: SvgPlan,
}

#[derive(Clone, Debug)]
pub struct SvgSlot {
    last: Option<LastPlan>,
    image: SvgImage,
    tex: TextureId,
    px: (u32, u32),
    shared: Arc<Shared>,
    used: Arc<AtomicU64>,
    alive: Arc<AtomicBool>,
}

impl SvgSlot {
    pub fn image(&self) -> &SvgImage {
        &self.image
    }

    pub fn texture(&self) -> TextureId {
        self.tex
    }

    pub fn px(&self) -> (u32, u32) {
        self.px
    }

    pub fn is_fresh(&self) -> bool {
        self.alive.load(Ordering::Relaxed)
    }

    pub fn is_fresh_for(&self, px: (u32, u32)) -> bool {
        self.px == px && self.is_fresh()
    }

    pub(crate) fn cached_plan(&self, rect: Rect, fit: SvgFit, scale: f32) -> Option<&SvgPlan> {
        match &self.last {
            Some(c) if c.rect == rect && c.fit == fit && c.scale == scale => Some(&c.plan),
            _ => None,
        }
    }

    pub(crate) fn remember_plan(&mut self, rect: Rect, fit: SvgFit, scale: f32, plan: SvgPlan) {
        self.last = Some(LastPlan {
            rect,
            fit,
            scale,
            plan,
        });
    }

    pub fn touch(&self) {
        self.used
            .store(self.shared.frame.load(Ordering::Relaxed), Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SvgCacheStats {
    pub hits: u64,
    pub misses: u64,
    pub evicted: u64,
    pub lookups: u64,
    pub entries: usize,
    pub bytes: usize,
    pub budget: usize,
}

#[derive(Debug)]
pub struct SvgCache {
    budget: usize,
    shared: Arc<Shared>,
    entries: KeyMap,
    bytes: usize,
    hits: u64,
    misses: u64,
    evicted: u64,
    lookups: u64,
}

impl SvgCache {
    pub fn new(budget_bytes: usize) -> SvgCache {
        SvgCache {
            budget: budget_bytes,
            shared: Arc::new(Shared::default()),
            entries: KeyMap::default(),
            bytes: 0,
            hits: 0,
            misses: 0,
            evicted: 0,
            lookups: 0,
        }
    }

    fn frame(&self) -> u64 {
        self.shared.frame.load(Ordering::Relaxed)
    }

    pub fn budget(&self) -> usize {
        self.budget
    }

    pub fn set_budget(&mut self, budget_bytes: usize) {
        self.budget = budget_bytes;
    }

    pub fn stats(&self) -> SvgCacheStats {
        SvgCacheStats {
            hits: self.hits,
            misses: self.misses,
            evicted: self.evicted,
            lookups: self.lookups,
            entries: self.entries.len(),
            bytes: self.bytes,
            budget: self.budget,
        }
    }

    pub fn begin_frame(&mut self) {
        self.shared.frame.fetch_add(1, Ordering::Relaxed);
    }

    pub fn contains(&self, svg: &SvgImage, w: u32, h: u32) -> bool {
        self.entries.contains_key(&Key {
            hash: svg.content_hash(),
            w,
            h,
        })
    }

    pub fn texture(
        &mut self,
        up: &mut dyn TextureUpload,
        svg: &SvgImage,
        w: u32,
        h: u32,
    ) -> Result<TextureId, SvgError> {
        let key = Key {
            hash: svg.content_hash(),
            w,
            h,
        };
        self.lookups += 1;
        let frame = self.frame();
        if let Some(e) = self.entries.get(&key) {
            e.used.store(frame, Ordering::Relaxed);
            self.hits += 1;
            return Ok(e.tex);
        }
        if w == 0 || h == 0 {
            return Err(SvgError::EmptySize { w, h });
        }
        let max_side = up.max_texture_side();
        if w > max_side || h > max_side {
            return Err(SvgError::TooLarge { w, h, max_side });
        }
        let need = up.texture_bytes(w, h);
        self.drop_other_sizes(up, key);
        self.make_room(up, need)?;
        let rgba = svg.rasterise(w, h)?;
        let tex = up.create_texture(w, h, &rgba);
        self.misses += 1;
        self.bytes += need;
        self.entries.insert(
            key,
            Entry {
                tex,
                bytes: need,
                used: Arc::new(AtomicU64::new(frame)),
                alive: Arc::new(AtomicBool::new(true)),
            },
        );
        Ok(tex)
    }

    pub fn slot(
        &mut self,
        up: &mut dyn TextureUpload,
        svg: &SvgImage,
        w: u32,
        h: u32,
    ) -> Result<SvgSlot, SvgError> {
        let tex = self.texture(up, svg, w, h)?;
        let key = Key {
            hash: svg.content_hash(),
            w,
            h,
        };
        self.lookups += 1;
        let (used, alive) = self
            .entries
            .get(&key)
            .map(|e| (e.used.clone(), e.alive.clone()))
            .expect("entry just created");
        Ok(SvgSlot {
            last: None,
            image: svg.clone(),
            tex,
            px: (w, h),
            shared: self.shared.clone(),
            used,
            alive,
        })
    }

    fn remove(&mut self, up: &mut dyn TextureUpload, key: Key) {
        if let Some(e) = self.entries.remove(&key) {
            up.remove_texture(e.tex);
            self.bytes -= e.bytes;
            self.evicted += 1;
            e.alive.store(false, Ordering::Relaxed);
        }
    }

    fn drop_other_sizes(&mut self, up: &mut dyn TextureUpload, key: Key) {
        let frame = self.frame();
        let stale: Vec<Key> = self
            .entries
            .iter()
            .filter(|(k, e)| {
                k.hash == key.hash && **k != key && e.used.load(Ordering::Relaxed) != frame
            })
            .map(|(k, _)| *k)
            .collect();
        for k in stale {
            self.remove(up, k);
        }
    }

    fn make_room(&mut self, up: &mut dyn TextureUpload, need: usize) -> Result<(), SvgError> {
        let frame = self.frame();
        while self.bytes + need > self.budget {
            let oldest = self
                .entries
                .iter()
                .filter(|(_, e)| e.used.load(Ordering::Relaxed) != frame)
                .min_by_key(|(k, e)| (e.used.load(Ordering::Relaxed), k.hash, k.w, k.h))
                .map(|(k, _)| *k);
            match oldest {
                Some(k) => self.remove(up, k),
                None => {
                    return Err(SvgError::OverBudget {
                        need,
                        budget: self.budget,
                        used: self.bytes,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn evict_unused(&mut self, up: &mut dyn TextureUpload) -> usize {
        let frame = self.frame();
        let unused: Vec<Key> = self
            .entries
            .iter()
            .filter(|(_, e)| e.used.load(Ordering::Relaxed) != frame)
            .map(|(k, _)| *k)
            .collect();
        let n = unused.len();
        for k in unused {
            self.remove(up, k);
        }
        n
    }

    pub fn clear(&mut self, up: &mut dyn TextureUpload) {
        let all: Vec<Key> = self.entries.keys().copied().collect();
        for k in all {
            self.remove(up, k);
        }
    }

    pub fn release(mut self, up: &mut dyn TextureUpload) {
        self.clear(up);
    }
}

impl Drop for SvgCache {
    fn drop(&mut self) {
        if !self.entries.is_empty() {
            log::warn!(
                "SvgCache dropped holding {} textures ({} bytes): call release with the uploader to free them",
                self.entries.len(),
                self.bytes
            );
        }
    }
}
