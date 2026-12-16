use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use glass_bench_paint::{TextureId, TextureUpload};

use crate::image::{SvgError, SvgImage};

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

#[derive(Clone, Copy, Debug)]
struct Entry {
    tex: TextureId,
    bytes: usize,
    used: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SvgCacheStats {
    pub hits: u64,
    pub misses: u64,
    pub evicted: u64,
    pub entries: usize,
    pub bytes: usize,
    pub budget: usize,
}

#[derive(Debug)]
pub struct SvgCache {
    budget: usize,
    frame: u64,
    entries: KeyMap,
    bytes: usize,
    hits: u64,
    misses: u64,
    evicted: u64,
}

impl SvgCache {
    pub fn new(budget_bytes: usize) -> SvgCache {
        SvgCache {
            budget: budget_bytes,
            frame: 0,
            entries: KeyMap::default(),
            bytes: 0,
            hits: 0,
            misses: 0,
            evicted: 0,
        }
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
            entries: self.entries.len(),
            bytes: self.bytes,
            budget: self.budget,
        }
    }

    pub fn begin_frame(&mut self) {
        self.frame += 1;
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
        if let Some(e) = self.entries.get_mut(&key) {
            e.used = self.frame;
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
                used: self.frame,
            },
        );
        Ok(tex)
    }

    fn remove(&mut self, up: &mut dyn TextureUpload, key: Key) {
        if let Some(e) = self.entries.remove(&key) {
            up.remove_texture(e.tex);
            self.bytes -= e.bytes;
            self.evicted += 1;
        }
    }

    fn drop_other_sizes(&mut self, up: &mut dyn TextureUpload, key: Key) {
        let stale: Vec<Key> = self
            .entries
            .iter()
            .filter(|(k, e)| k.hash == key.hash && **k != key && e.used != self.frame)
            .map(|(k, _)| *k)
            .collect();
        for k in stale {
            self.remove(up, k);
        }
    }

    fn make_room(&mut self, up: &mut dyn TextureUpload, need: usize) -> Result<(), SvgError> {
        while self.bytes + need > self.budget {
            let oldest = self
                .entries
                .iter()
                .filter(|(_, e)| e.used != self.frame)
                .min_by_key(|(k, e)| (e.used, k.hash, k.w, k.h))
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
        let unused: Vec<Key> = self
            .entries
            .iter()
            .filter(|(_, e)| e.used != self.frame)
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
