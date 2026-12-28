use std::time::Instant;

pub fn timed<T>(stage: &str, work: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let out = work();
    log::info!(
        "start stage {stage}: {:.1} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_timed_stage_hands_back_what_the_work_made() {
        assert_eq!(super::timed("adapter", || 7), 7);
    }
}
