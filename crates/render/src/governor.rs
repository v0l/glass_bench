use crate::Quality;

const LATE_NUM: f64 = 7.0;
const LATE_DEN: f64 = 5.0;
const LATE_BURST: u32 = 20;
const WARM_UP_INTERVALS: f64 = 120.0;
const HOLD_INTERVALS: f64 = 30.0;
const STEP_UP_INTERVALS: f64 = 3600.0;
const MIN_RENDER_SCALE: f32 = 0.5;

pub struct Ladder {
    pub level: Quality,
    pub pinned: bool,
    interval: f64,
    late: u32,
    late_frames: u32,
    quiet_until: f64,
    ok_since: f64,
    pub stepped_down: u32,
    pub stepped_up: u32,
    pub render_scale: f32,
    late_ms_sum: f64,
    last_step: Option<f64>,
    now: f64,
}

impl Ladder {
    pub fn new(start: Quality) -> Ladder {
        Ladder {
            level: start,
            pinned: false,
            interval: 1.0 / 60.0,
            late: 0,
            late_frames: 0,
            quiet_until: WARM_UP_INTERVALS / 60.0,
            ok_since: 0.0,
            stepped_down: 0,
            stepped_up: 0,
            render_scale: 1.0,
            late_ms_sum: 0.0,
            last_step: None,
            now: 0.0,
        }
    }

    pub fn set_refresh_hz(&mut self, hz: f32) {
        if hz >= 1.0 {
            self.interval = 1.0 / hz as f64;
        }
    }

    pub fn interval_ms(&self) -> f32 {
        (self.interval * 1000.0) as f32
    }

    pub fn late_threshold_ms(&self) -> f32 {
        (self.interval * 1000.0 * LATE_NUM / LATE_DEN) as f32
    }

    pub fn warm_up_end(&self) -> f64 {
        WARM_UP_INTERVALS * self.interval
    }

    pub fn hold(&mut self, now: f64) {
        self.quiet_until = self.quiet_until.max(now + HOLD_INTERVALS * self.interval);
        self.clear_late();
        self.ok_since = self.quiet_until;
    }

    fn clear_late(&mut self) {
        self.late = 0;
        self.late_frames = 0;
        self.late_ms_sum = 0.0;
    }

    pub fn frame(&mut self, now: f64, ms: f32) {
        self.now = now;
        if self.pinned || now < self.quiet_until {
            return;
        }
        if ms as f64 > self.interval * 1000.0 * LATE_NUM / LATE_DEN {
            self.late += 1;
            self.late_frames += 1;
            self.late_ms_sum += ms as f64;
            if self.late > 1 {
                self.ok_since = now;
            }
        } else {
            self.late = self.late.saturating_sub(1);
            if self.late == 0 {
                self.clear_late();
            }
        }
        if self.late >= LATE_BURST
            && let Some(q) = self.level.step_down()
        {
            self.level = q;
            self.clear_late();
            self.stepped_down += 1;
            self.last_step = Some(now);
            self.ok_since = now;
        } else if self.late >= LATE_BURST && self.render_scale > MIN_RENDER_SCALE {
            let mean_late = self.late_ms_sum / self.late_frames as f64;
            let fit = (self.interval * 1000.0 / mean_late).sqrt() as f32;
            self.render_scale = (self.render_scale * fit).clamp(MIN_RENDER_SCALE, 1.0);
            self.clear_late();
            self.stepped_down += 1;
            self.last_step = Some(now);
            self.ok_since = now;
        } else if now - self.ok_since >= STEP_UP_INTERVALS * self.interval
            && self.render_scale < 1.0
        {
            self.render_scale = 1.0;
            self.stepped_up += 1;
            self.last_step = Some(now);
            self.ok_since = now;
        } else if now - self.ok_since >= STEP_UP_INTERVALS * self.interval
            && let Some(q) = self.level.step_up()
        {
            self.level = q;
            self.stepped_up += 1;
            self.last_step = Some(now);
            self.ok_since = now;
        }
    }

    pub fn row_value(&self) -> String {
        match (self.stepped_down > self.stepped_up, self.last_step) {
            (true, Some(at)) => format!(
                "Auto: {} (stepped down {})",
                level_name(self.level),
                ago(self.now - at)
            ),
            _ => format!("Auto: {}", level_name(self.level)),
        }
    }

    pub fn diag(&self) -> String {
        format!(
            "quality {}{}, stepped down {}, up {}, frame budget {:.1} ms",
            level_name(self.level),
            if self.pinned { " (set)" } else { "" },
            self.stepped_down,
            self.stepped_up,
            self.interval_ms()
        )
    }
}

pub fn level_name(q: Quality) -> &'static str {
    match q {
        Quality::Low => "Low",
        Quality::Medium => "Medium",
        Quality::High => "High",
    }
}

fn ago(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    match s {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{} min ago", s / 60),
        _ => format!("{} h ago", s / 3600),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(l: &mut Ladder, t: &mut f64, frames: u32, ms: f32) {
        for _ in 0..frames {
            *t += (ms as f64 / 1000.0).max(l.interval);
            l.frame(*t, ms);
        }
    }

    #[test]
    fn every_level_has_a_profile_and_lower_levels_never_cost_more() {
        let mut last: Option<crate::QualityProfile> = None;
        for q in Quality::ALL {
            let p = q.profile();
            assert!(p.mips);
            assert_eq!(p.blur, q != Quality::Low);
            assert_eq!(p.shadow, q != Quality::Low);
            assert_eq!(p.glow, q != Quality::Low);
            assert_eq!(p.ambient_motion, q != Quality::Low);
            assert_eq!(p.msaa_samples, 1);
            assert_eq!(p.anisotropy, 4);
            if let Some(prev) = last {
                assert!(p.blur_divisor >= prev.blur_divisor);
                assert!(p.blur_passes <= prev.blur_passes);
            }
            last = Some(p);
        }
        assert_eq!(Quality::High.profile().blur_divisor, 4);
        assert_eq!(Quality::Medium.profile().blur_divisor, 8);
        assert_eq!(Quality::Low.profile().blur_divisor, 16);
        assert_eq!(Quality::High.profile().blur_passes, 2);
        assert_eq!(Quality::Low.profile().blur_passes, 1);
    }

    #[test]
    fn the_governor_walks_the_profile_table_at_any_refresh_rate() {
        for hz in [24.0, 30.0, 60.0, 120.0] {
            let mut l = Ladder::new(Quality::High);
            l.set_refresh_hz(hz);
            let interval = 1.0 / hz as f64;
            let mut t = l.warm_up_end() + 1.0;
            let late_ms = l.late_threshold_ms() * 1.5;
            let mut seen = vec![l.level.profile()];
            for _ in 0..400 {
                t += interval;
                l.frame(t, late_ms);
                if seen.last() != Some(&l.level.profile()) {
                    seen.push(l.level.profile());
                }
            }
            assert_eq!(seen.len(), 3, "{hz} Hz");
            assert_eq!(l.level, Quality::Low);
        }
    }

    #[test]
    fn late_frames_inside_the_warm_up_do_not_step_down() {
        let mut l = Ladder::new(Quality::High);
        let mut t = 0.0;
        run(&mut l, &mut t, 60, 25.0);
        assert!(t < l.warm_up_end());
        assert_eq!(l.level, Quality::High);
    }

    #[test]
    fn a_late_burst_after_warm_up_steps_down_once() {
        let mut l = Ladder::new(Quality::High);
        let mut t = 3.0;
        run(&mut l, &mut t, 20, 25.0);
        assert_eq!(l.level, Quality::Medium);
        assert_eq!(l.stepped_down, 1);
    }

    #[test]
    fn the_budget_follows_the_refresh_rate() {
        let mut l = Ladder::new(Quality::High);
        l.set_refresh_hz(30.0);
        let mut t = 5.0;
        run(&mut l, &mut t, 200, 40.0);
        assert_eq!(l.level, Quality::High);
        run(&mut l, &mut t, 20, 60.0);
        assert_eq!(l.level, Quality::Medium);
        assert!((l.late_threshold_ms() - 46.6).abs() < 0.2);
    }

    #[test]
    fn a_hold_ignores_the_frames_after_a_screen_change_or_resize() {
        let mut l = Ladder::new(Quality::High);
        let mut t = 10.0;
        l.hold(t);
        run(&mut l, &mut t, 20, 80.0);
        assert_eq!(l.level, Quality::High);
        run(&mut l, &mut t, 20, 80.0);
        assert_eq!(l.level, Quality::Medium);
    }

    #[test]
    fn long_good_frames_step_back_up_and_a_late_run_restarts_the_wait() {
        let mut l = Ladder::new(Quality::High);
        let mut t = 3.0;
        run(&mut l, &mut t, 20, 25.0);
        assert_eq!(l.level, Quality::Medium);
        let stepped_at = t;
        run(&mut l, &mut t, 1500, 8.0);
        assert_eq!(l.level, Quality::Medium);
        run(&mut l, &mut t, 3, 25.0);
        run(&mut l, &mut t, 3000, 8.0);
        assert_eq!(l.level, Quality::Medium);
        run(&mut l, &mut t, 2000, 8.0);
        assert_eq!(l.level, Quality::High);
        assert!(t - stepped_at > 60.0);
        assert_eq!(l.stepped_up, 1);
    }

    #[test]
    fn pi_5_frame_times_keep_1080p_on_high_and_step_1440p_and_4k_down() {
        let cases = [
            (21.5, Quality::High),
            (36.7, Quality::Low),
            (78.7, Quality::Low),
        ];
        for (ms, expect) in cases {
            let mut l = Ladder::new(Quality::High);
            let mut t = 3.0;
            run(&mut l, &mut t, 400, ms);
            assert_eq!(l.level, expect, "{ms} ms");
        }
    }

    #[test]
    fn once_the_levels_are_spent_the_render_scale_follows_the_measured_frame_time() {
        let mut l = Ladder::new(Quality::Low);
        let mut t = 3.0;
        run(&mut l, &mut t, 20, 74.0);
        assert_eq!(l.level, Quality::Low);
        let want = (16.666_f32 / 74.0).sqrt();
        assert!(
            (l.render_scale - want.max(0.5)).abs() < 0.01,
            "{}",
            l.render_scale
        );
        assert!(l.render_scale < 1.0);
        let scaled_ms = 74.0 * l.render_scale * l.render_scale;
        run(&mut l, &mut t, 20, scaled_ms);
        assert!(l.render_scale >= 0.5);
        run(&mut l, &mut t, 3700, 8.0);
        assert_eq!(l.render_scale, 1.0);
    }

    #[test]
    fn the_scale_never_drops_below_half_and_a_fast_frame_keeps_full_scale() {
        let mut l = Ladder::new(Quality::Low);
        let mut t = 3.0;
        run(&mut l, &mut t, 400, 300.0);
        assert_eq!(l.render_scale, 0.5);
        let mut f = Ladder::new(Quality::Low);
        let mut t = 3.0;
        run(&mut f, &mut t, 400, 12.0);
        assert_eq!(f.render_scale, 1.0);
    }

    #[test]
    fn a_hitch_every_second_never_costs_a_quality_level_or_render_scale() {
        for start in Quality::ALL {
            let mut l = Ladder::new(start);
            let mut t = 3.0;
            for _ in 0..600 {
                run(&mut l, &mut t, 59, 6.0);
                run(&mut l, &mut t, 1, 90.0);
            }
            assert_eq!(l.stepped_down, 0, "{start:?}");
            assert_eq!(l.render_scale, 1.0, "{start:?}");
        }
    }

    #[test]
    fn hitches_do_not_hold_a_stepped_down_level_down() {
        let mut l = Ladder::new(Quality::High);
        let mut t = 3.0;
        run(&mut l, &mut t, 20, 25.0);
        assert_eq!(l.level, Quality::Medium);
        for _ in 0..70 {
            run(&mut l, &mut t, 59, 6.0);
            run(&mut l, &mut t, 1, 90.0);
        }
        assert_eq!(l.level, Quality::High);
    }

    #[test]
    fn a_level_that_stays_too_slow_never_steps_back_up() {
        let mut l = Ladder::new(Quality::Low);
        let mut t = 3.0;
        run(&mut l, &mut t, 8000, 300.0);
        assert_eq!(l.level, Quality::Low);
        assert_eq!(l.render_scale, 0.5);
        assert_eq!(l.stepped_up, 0);
    }

    #[test]
    fn pinned_levels_never_move() {
        let mut l = Ladder::new(Quality::High);
        l.pinned = true;
        let mut t = 3.0;
        run(&mut l, &mut t, 400, 80.0);
        assert_eq!(l.level, Quality::High);
    }

    #[test]
    fn the_row_says_auto_and_when_it_stepped_down() {
        let mut l = Ladder::new(Quality::High);
        assert_eq!(l.row_value(), "Auto: High");
        let mut t = 3.0;
        run(&mut l, &mut t, 20, 25.0);
        assert_eq!(l.row_value(), "Auto: Medium (stepped down just now)");
        l.now = t + 180.0;
        assert_eq!(l.row_value(), "Auto: Medium (stepped down 3 min ago)");
        assert!(l.diag().contains("stepped down 1, up 0"));
        assert!(l.diag().contains("16.7 ms"));
    }
}
