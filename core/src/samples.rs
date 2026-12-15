use crate::prelude::*;

#[derive(Clone, Debug)]
pub struct SampleRing {
    buf: Vec<f32>,
    cap: usize,
    head: usize,
}

impl SampleRing {
    pub fn new(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap.max(1)),
            cap: cap.max(1),
            head: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn push(&mut self, v: f32) {
        if self.buf.len() < self.cap {
            self.buf.push(v);
        } else {
            self.buf[self.head] = v;
            self.head = (self.head + 1) % self.cap;
        }
    }

    pub fn clear(&mut self) {
        self.buf.clear();
        self.head = 0;
    }

    pub fn latest(&self) -> Option<f32> {
        if self.buf.is_empty() {
            None
        } else {
            let i = (self.head + self.buf.len() - 1) % self.buf.len();
            Some(self.buf[i])
        }
    }

    pub fn ordered(&self) -> Vec<f32> {
        let (a, b) = self.buf.split_at(self.head);
        b.iter().chain(a).copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_then_overwrites_the_oldest_and_keeps_order() {
        let mut r = SampleRing::new(4);
        assert!(r.is_empty());
        assert_eq!(r.latest(), None);
        for i in 1..=3 {
            r.push(i as f32);
        }
        assert_eq!(r.ordered(), vec![1.0, 2.0, 3.0]);
        for i in 4..=9 {
            r.push(i as f32);
        }
        assert_eq!(r.len(), 4);
        assert_eq!(r.ordered(), vec![6.0, 7.0, 8.0, 9.0]);
        assert_eq!(r.latest(), Some(9.0));
        r.clear();
        assert!(r.is_empty());
        assert_eq!(r.ordered(), Vec::<f32>::new());
    }

    #[test]
    fn a_zero_capacity_still_holds_one_sample() {
        let mut r = SampleRing::new(0);
        r.push(1.0);
        r.push(2.0);
        assert_eq!(r.ordered(), vec![2.0]);
    }
}
