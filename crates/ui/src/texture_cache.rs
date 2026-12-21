use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use glass_bench_paint::{TextureId, TextureUpload};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CachedTexture {
    pub id: TextureId,
    pub size: (u32, u32),
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    tex: CachedTexture,
    bytes: usize,
    used: u64,
}

#[derive(Debug)]
pub struct TextureCache {
    budget: usize,
    bytes: usize,
    clock: u64,
    entries: BTreeMap<u64, Entry>,
}

impl TextureCache {
    pub fn new(budget_bytes: usize) -> TextureCache {
        TextureCache {
            budget: budget_bytes,
            bytes: 0,
            clock: 0,
            entries: BTreeMap::new(),
        }
    }

    pub fn budget(&self) -> usize {
        self.budget
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&mut self, key: u64) -> Option<CachedTexture> {
        self.clock += 1;
        let clock = self.clock;
        self.entries.get_mut(&key).map(|e| {
            e.used = clock;
            e.tex
        })
    }

    pub fn contains(&self, key: u64) -> bool {
        self.entries.contains_key(&key)
    }

    pub fn insert(
        &mut self,
        up: &mut dyn TextureUpload,
        key: u64,
        w: u32,
        h: u32,
        rgba: &[u8],
    ) -> Option<CachedTexture> {
        let side = up.max_texture_side();
        if w == 0 || h == 0 || w > side || h > side {
            return None;
        }
        let bytes = up.texture_bytes(w, h);
        if bytes > self.budget {
            return None;
        }
        self.remove(up, key);
        self.make_room(up, bytes);
        let id = up.create_texture(w, h, rgba);
        self.clock += 1;
        let tex = CachedTexture { id, size: (w, h) };
        self.entries.insert(
            key,
            Entry {
                tex,
                bytes,
                used: self.clock,
            },
        );
        self.bytes += bytes;
        Some(tex)
    }

    pub fn remove(&mut self, up: &mut dyn TextureUpload, key: u64) {
        if let Some(e) = self.entries.remove(&key) {
            self.bytes -= e.bytes;
            up.remove_texture(e.tex.id);
        }
    }

    pub fn clear(&mut self, up: &mut dyn TextureUpload) {
        let keys: Vec<u64> = self.entries.keys().copied().collect();
        for k in keys {
            self.remove(up, k);
        }
    }

    fn make_room(&mut self, up: &mut dyn TextureUpload, need: usize) {
        while self.bytes + need > self.budget {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| *k);
            match oldest {
                Some(k) => self.remove(up, k),
                None => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    struct Fake {
        next: u32,
        live: Vec<u32>,
        side: u32,
    }

    impl TextureUpload for Fake {
        fn create_texture(&mut self, _: u32, _: u32, _: &[u8]) -> TextureId {
            self.next += 1;
            self.live.push(self.next);
            TextureId(self.next)
        }
        fn remove_texture(&mut self, id: TextureId) {
            self.live.retain(|v| *v != id.0);
        }
        fn max_texture_side(&self) -> u32 {
            self.side
        }
    }

    fn fake() -> Fake {
        Fake {
            next: 0,
            live: vec![],
            side: 64,
        }
    }

    #[test]
    fn evicts_least_recently_used_when_over_budget() {
        let mut up = fake();
        let mut c = TextureCache::new(2 * 16 * 16 * 4);
        let px = [0u8; 16 * 16 * 4];
        c.insert(&mut up, 1, 16, 16, &px).unwrap();
        c.insert(&mut up, 2, 16, 16, &px).unwrap();
        c.get(1).unwrap();
        c.insert(&mut up, 3, 16, 16, &px).unwrap();
        assert!(c.contains(1) && c.contains(3) && !c.contains(2));
        assert_eq!(up.live.len(), 2);
        assert_eq!(c.bytes(), 2 * 16 * 16 * 4);
    }

    #[test]
    fn refuses_what_the_device_or_budget_cannot_hold() {
        let mut up = fake();
        let mut c = TextureCache::new(16 * 16 * 4);
        assert!(c.insert(&mut up, 1, 65, 1, &[0; 65 * 4]).is_none());
        assert!(c.insert(&mut up, 2, 32, 32, &[0; 32 * 32 * 4]).is_none());
        assert!(c.insert(&mut up, 3, 0, 4, &[]).is_none());
        assert!(c.is_empty() && up.live.is_empty());
    }

    #[test]
    fn replacing_a_key_frees_the_old_texture() {
        let mut up = fake();
        let mut c = TextureCache::new(1 << 20);
        let px = [0u8; 8 * 8 * 4];
        c.insert(&mut up, 1, 8, 8, &px).unwrap();
        c.insert(&mut up, 1, 8, 8, &px).unwrap();
        assert_eq!((c.len(), up.live.len(), c.bytes()), (1, 1, 8 * 8 * 4));
        c.clear(&mut up);
        assert!(up.live.is_empty() && c.bytes() == 0);
    }
}
