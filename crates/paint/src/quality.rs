#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QualityProfile {
    pub blur: bool,
    pub blur_divisor: u32,
    pub blur_passes: u32,
    pub shadow: bool,
    pub glow: bool,
    pub msaa_samples: u32,
    pub anisotropy: u16,
    pub mips: bool,
    pub ambient_motion: bool,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::High, Quality::Medium, Quality::Low];

    pub fn profile(self) -> QualityProfile {
        let high = QualityProfile {
            blur: true,
            blur_divisor: 4,
            blur_passes: 2,
            shadow: true,
            glow: true,
            msaa_samples: 1,
            anisotropy: 4,
            mips: true,
            ambient_motion: true,
        };
        match self {
            Quality::High => high,
            Quality::Medium => QualityProfile {
                blur_divisor: 8,
                blur_passes: 1,
                ..high
            },
            Quality::Low => QualityProfile {
                blur: false,
                shadow: false,
                glow: false,
                blur_divisor: 16,
                blur_passes: 1,
                ambient_motion: false,
                ..high
            },
        }
    }

    #[cfg(feature = "std")]
    pub fn from_env_var(name: &str) -> Option<Quality> {
        match std::env::var(name).ok()?.to_lowercase().as_str() {
            "low" => Some(Quality::Low),
            "medium" => Some(Quality::Medium),
            "high" => Some(Quality::High),
            _ => None,
        }
    }

    pub fn blur_divisor(self) -> u32 {
        self.profile().blur_divisor
    }

    pub fn blur_passes(self) -> u32 {
        self.profile().blur_passes
    }

    pub fn step_down(self) -> Option<Quality> {
        match self {
            Quality::High => Some(Quality::Medium),
            Quality::Medium => Some(Quality::Low),
            Quality::Low => None,
        }
    }

    pub fn msaa_samples(self) -> u32 {
        self.profile().msaa_samples
    }

    pub fn step_up(self) -> Option<Quality> {
        match self {
            Quality::Low => Some(Quality::Medium),
            Quality::Medium => Some(Quality::High),
            Quality::High => None,
        }
    }
}
