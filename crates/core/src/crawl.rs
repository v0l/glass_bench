use alloc::collections::VecDeque;

#[derive(Clone, Debug)]
pub struct Crawl<T> {
    queue: VecDeque<(T, f32)>,
    lead: f32,
    started: bool,
}

impl<T> Default for Crawl<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Crawl<T> {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            lead: 0.0,
            started: false,
        }
    }

    pub fn step(&mut self, view: f32, distance: f32, mut next: impl FnMut() -> Option<(T, f32)>) {
        self.lead -= distance.max(0.0);
        while let Some(&(_, width)) = self.queue.front() {
            if self.lead + width > 0.0 {
                break;
            }
            self.lead += width;
            self.queue.pop_front();
        }
        if self.queue.is_empty() {
            self.lead = if self.started { view } else { 0.0 };
        }
        let mut end = self.lead + self.queue.iter().map(|(_, w)| w).sum::<f32>();
        while end < view || self.queue.is_empty() {
            match next() {
                Some((item, width)) if width > 0.0 => {
                    end += width;
                    self.queue.push_back((item, width));
                    self.started = true;
                }
                _ => break,
            }
        }
    }

    pub fn placed(&self) -> impl Iterator<Item = (f32, &T)> {
        self.queue.iter().scan(self.lead, |x, (item, width)| {
            let at = *x;
            *x += width;
            Some((at, item))
        })
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    fn at(c: &Crawl<u32>) -> Vec<(f32, u32)> {
        c.placed().map(|(x, i)| (x, *i)).collect()
    }

    fn counting(from: u32, width: f32) -> impl FnMut() -> Option<(u32, f32)> {
        let mut n = from;
        move || {
            n += 1;
            Some((n, width))
        }
    }

    #[test]
    fn the_first_step_fills_the_view_from_its_left_edge() {
        let mut c = Crawl::new();
        c.step(100.0, 0.0, counting(0, 40.0));
        assert_eq!(at(&c), [(0.0, 1), (40.0, 2), (80.0, 3)]);
    }

    #[test]
    fn items_on_screen_keep_their_place_when_the_feed_changes() {
        let mut c = Crawl::new();
        c.step(100.0, 0.0, counting(0, 40.0));
        c.step(100.0, 30.0, counting(50, 200.0));
        assert_eq!(at(&c), [(-30.0, 1), (10.0, 2), (50.0, 3), (90.0, 51)]);
    }

    #[test]
    fn a_long_step_drops_every_item_that_left() {
        let mut c = Crawl::new();
        c.step(100.0, 0.0, counting(0, 40.0));
        c.step(100.0, 90.0, counting(3, 40.0));
        assert_eq!(at(&c)[0], (-10.0, 3));
    }

    #[test]
    fn a_feed_that_dries_up_restarts_from_the_right_edge() {
        let mut c = Crawl::new();
        c.step(100.0, 0.0, counting(0, 60.0));
        c.step(100.0, 500.0, || None);
        assert!(at(&c).is_empty());
        c.step(100.0, 5.0, counting(8, 60.0));
        assert_eq!(at(&c), [(100.0, 9)]);
    }

    #[test]
    fn an_item_with_no_width_ends_the_fill() {
        let mut c = Crawl::new();
        c.step(100.0, 1.0, counting(0, 0.0));
        assert!(at(&c).is_empty());
    }
}
