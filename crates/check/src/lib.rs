mod contrast;
mod geom;
mod scene;
mod states;
mod wrap;

pub use contrast::{
    BOLD_WEIGHT, ContrastKind, Fill, LARGE_BOLD_TEXT_PX, LARGE_TEXT_PX, WCAG_LARGE_TEXT,
    WCAG_NON_TEXT, WCAG_NORMAL_TEXT, contrast, contrast_ok, effective_background,
    effective_background_over, over,
};
pub use geom::{
    Labelled, OverlapPair, Overshoot, outside, overlap_area, overlapping_pairs, overlaps,
    tap_target_ok, target_dp,
};
pub use glass_bench_core::control::{Control, ControlState};
pub use scene::{
    Finding, FindingKind, Report, SUBPIXEL_TOLERANCE_PX, Scene, Screen, audit, audit_change,
    audit_states,
};
pub use states::WCAG_FOCUS_RING_DP;
pub use wrap::{WrapReport, split_line, words_split_mid_word, wrap_report};
