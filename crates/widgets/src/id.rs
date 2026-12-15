#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct Id(pub u32);

const BASIS: u32 = 0x811c_9dc5;
const PRIME: u32 = 0x0100_0193;

const fn mix(mut h: u32, bytes: &[u8]) -> u32 {
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u32;
        h = h.wrapping_mul(PRIME);
        i += 1;
    }
    h
}

const fn nonzero(h: u32) -> u32 {
    if h == 0 { 1 } else { h }
}

impl Id {
    pub const NONE: Id = Id(0);

    pub const fn new(name: &str) -> Id {
        Id(nonzero(mix(BASIS, name.as_bytes())))
    }

    pub const fn child(self, name: &str) -> Id {
        Id(nonzero(mix(self.0, name.as_bytes())))
    }

    pub const fn index(self, i: u32) -> Id {
        Id(nonzero(mix(self.0, &i.to_le_bytes())))
    }

    pub const fn is_none(self) -> bool {
        self.0 == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_stable_and_distinct() {
        assert_eq!(Id::new("a"), Id::new("a"));
        assert_ne!(Id::new("a"), Id::new("b"));
        assert_ne!(Id::new("a").index(1), Id::new("a").index(2));
        assert_ne!(Id::new("a").child("x"), Id::new("b").child("x"));
        assert!(Id::NONE.is_none());
        assert!(!Id::new("a").is_none());
    }
}
