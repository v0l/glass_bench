use crate::prelude::*;
use crate::samples::SampleRing;

pub const FRAME_WINDOW: usize = 60;

#[derive(Clone, Debug)]
pub struct FrameClock {
    times: SampleRing,
    total: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameTimes {
    pub fps: f32,
    pub average_ms: f32,
    pub worst_ms: f32,
    pub frames: u64,
}

impl Default for FrameClock {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameClock {
    pub fn new() -> Self {
        Self {
            times: SampleRing::new(FRAME_WINDOW),
            total: 0,
        }
    }

    pub fn frame(&mut self, seconds: f32) {
        if seconds.is_finite() && seconds > 0.0 {
            self.times.push(seconds * 1000.0);
            self.total += 1;
        }
    }

    pub fn recent_ms(&self) -> Vec<f32> {
        self.times.ordered()
    }

    pub fn stats(&self) -> Option<FrameTimes> {
        let recent = self.times.ordered();
        if recent.is_empty() {
            return None;
        }
        let sum: f32 = recent.iter().sum();
        let average_ms = sum / recent.len() as f32;
        let worst_ms = recent.iter().copied().fold(0.0, f32::max);
        Some(FrameTimes {
            fps: 1000.0 / average_ms,
            average_ms,
            worst_ms,
            frames: self.total,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_sixty_hertz_reads_sixty_fps() {
        let mut c = FrameClock::new();
        assert!(c.stats().is_none());
        for _ in 0..10 {
            c.frame(1.0 / 60.0);
        }
        let s = c.stats().unwrap();
        assert!((s.fps - 60.0).abs() < 0.01);
        assert!((s.worst_ms - 16.667).abs() < 0.01);
        assert_eq!(s.frames, 10);
    }

    #[test]
    fn the_window_forgets_old_frames_and_tracks_the_worst() {
        let mut c = FrameClock::new();
        c.frame(0.5);
        for _ in 0..FRAME_WINDOW {
            c.frame(0.02);
        }
        let s = c.stats().unwrap();
        assert!((s.fps - 50.0).abs() < 0.01);
        assert!((s.worst_ms - 20.0).abs() < 0.01);
        assert_eq!(s.frames, FRAME_WINDOW as u64 + 1);
    }

    #[test]
    fn bad_intervals_are_ignored() {
        let mut c = FrameClock::new();
        c.frame(0.0);
        c.frame(-1.0);
        c.frame(f32::NAN);
        assert!(c.stats().is_none());
    }
}
