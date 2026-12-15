#[derive(Clone, Debug, Default)]
pub struct Repaint {
    now: bool,
    after: Option<f32>,
}

impl Repaint {
    pub fn new() -> Self {
        Self {
            now: true,
            after: None,
        }
    }

    pub fn request(&mut self) {
        self.now = true;
    }

    pub fn request_after(&mut self, seconds: f32) {
        let s = seconds.max(0.0);
        self.after = Some(self.after.map_or(s, |a| a.min(s)));
    }

    pub fn elapse(&mut self, dt: f32) {
        if let Some(a) = self.after {
            let left = a - dt.max(0.0);
            if left <= 0.0 {
                self.after = None;
                self.now = true;
            } else {
                self.after = Some(left);
            }
        }
    }

    pub fn due(&self) -> bool {
        self.now
    }

    pub fn take(&mut self) -> bool {
        core::mem::replace(&mut self.now, false)
    }

    pub fn sleep_for(&self) -> Option<f32> {
        if self.now { Some(0.0) } else { self.after }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_frame_is_due_and_taking_it_clears_the_request() {
        let mut r = Repaint::new();
        assert!(r.due());
        assert!(r.take());
        assert!(!r.take());
        assert_eq!(r.sleep_for(), None);
    }

    #[test]
    fn a_delayed_request_wakes_after_its_time_and_the_earliest_wins() {
        let mut r = Repaint::default();
        r.request_after(0.5);
        r.request_after(0.2);
        assert_eq!(r.sleep_for(), Some(0.2));
        r.elapse(0.1);
        assert!(!r.due());
        assert!((r.sleep_for().unwrap() - 0.1).abs() < 1e-6);
        r.elapse(0.1);
        assert!(r.take());
        assert_eq!(r.sleep_for(), None);
    }

    #[test]
    fn an_immediate_request_means_no_sleep() {
        let mut r = Repaint::default();
        r.request_after(1.0);
        r.request();
        assert_eq!(r.sleep_for(), Some(0.0));
    }
}
