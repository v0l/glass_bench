const SCALE_UNIT: u32 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceScale {
    Fractional(u32),
    Integer(u32),
}

impl SurfaceScale {
    pub fn factor(self) -> f64 {
        match self {
            SurfaceScale::Fractional(n) => f64::from(n) / f64::from(SCALE_UNIT),
            SurfaceScale::Integer(n) => f64::from(n),
        }
    }

    pub fn buffer_scale(self) -> i32 {
        match self {
            SurfaceScale::Fractional(_) => 1,
            SurfaceScale::Integer(n) => i32::try_from(n.max(1)).unwrap_or(1),
        }
    }

    pub fn buffer_size(self, logical: (u32, u32), max_side: u32) -> (u32, u32) {
        let side = |v: u32| {
            let px = match self {
                SurfaceScale::Fractional(n) => {
                    (u64::from(v) * u64::from(n) + u64::from(SCALE_UNIT / 2))
                        / u64::from(SCALE_UNIT)
                }
                SurfaceScale::Integer(n) => u64::from(v) * u64::from(n),
            };
            u32::try_from(px)
                .unwrap_or(u32::MAX)
                .clamp(1, max_side.max(1))
        };
        (side(logical.0), side(logical.1))
    }
}

pub fn choose_present_mode(offered: &[wgpu::PresentMode]) -> Option<wgpu::PresentMode> {
    [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Fifo]
        .into_iter()
        .find(|m| offered.contains(m))
        .or_else(|| offered.first().copied())
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlphaPlan {
    pub mode: wgpu::CompositeAlphaMode,
    pub format: wgpu::TextureFormat,
    pub translucent: bool,
    pub rejected: Vec<String>,
}

fn holds_smooth_alpha(format: wgpu::TextureFormat) -> bool {
    matches!(
        format,
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
    )
}

fn opaque_mode(modes: &[wgpu::CompositeAlphaMode]) -> Option<wgpu::CompositeAlphaMode> {
    modes
        .iter()
        .copied()
        .find(|m| *m == wgpu::CompositeAlphaMode::Opaque)
        .or_else(|| modes.first().copied())
}

fn unused_modes(
    modes: &[wgpu::CompositeAlphaMode],
    used: wgpu::CompositeAlphaMode,
) -> impl Iterator<Item = String> + '_ {
    modes
        .iter()
        .filter(move |m| **m != used)
        .map(move |m| format!("alpha mode {m:?}: {used:?} is used"))
}

pub fn plan_opaque(
    modes: &[wgpu::CompositeAlphaMode],
    preferred: wgpu::TextureFormat,
) -> Option<AlphaPlan> {
    let mode = opaque_mode(modes)?;
    Some(AlphaPlan {
        mode,
        format: preferred,
        translucent: false,
        rejected: unused_modes(modes, mode).collect(),
    })
}

pub fn plan_alpha(
    modes: &[wgpu::CompositeAlphaMode],
    formats: &[wgpu::TextureFormat],
    preferred: wgpu::TextureFormat,
) -> Option<AlphaPlan> {
    use wgpu::CompositeAlphaMode as Mode;
    let smooth = std::iter::once(preferred)
        .chain(formats.iter().copied())
        .find(|f| holds_smooth_alpha(*f));
    let translucent = modes.contains(&Mode::PreMultiplied) && smooth.is_some();
    let (mode, format) = match smooth {
        Some(format) if translucent => (Mode::PreMultiplied, format),
        _ => (opaque_mode(modes)?, preferred),
    };
    let mut rejected = Vec::new();
    if !modes.contains(&Mode::PreMultiplied) {
        rejected.push(format!(
            "translucency: the surface offers no premultiplied alpha, only {modes:?}"
        ));
    } else if !translucent {
        rejected.push(format!(
            "translucency: no 8 bit alpha format among {formats:?}"
        ));
    }
    if format != preferred {
        rejected.push(format!(
            "format {preferred:?}: too little alpha to blend with the desktop"
        ));
    }
    rejected.extend(unused_modes(modes, mode));
    Some(AlphaPlan {
        mode,
        format,
        translucent,
        rejected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: [wgpu::CompositeAlphaMode; 5] = [
        wgpu::CompositeAlphaMode::Auto,
        wgpu::CompositeAlphaMode::Opaque,
        wgpu::CompositeAlphaMode::PreMultiplied,
        wgpu::CompositeAlphaMode::PostMultiplied,
        wgpu::CompositeAlphaMode::Inherit,
    ];
    const FORMATS: [wgpu::TextureFormat; 4] = [
        wgpu::TextureFormat::Bgra8Unorm,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Rgb10a2Unorm,
        wgpu::TextureFormat::Rgba16Float,
    ];

    #[test]
    fn buffers_follow_the_scale_and_stay_within_the_device_limit() {
        let quarter = SurfaceScale::Fractional(150);
        assert_eq!(quarter.factor(), 1.25);
        assert_eq!(quarter.buffer_scale(), 1);
        assert_eq!(quarter.buffer_size((1536, 66), 8192), (1920, 83));
        let double = SurfaceScale::Integer(2);
        assert_eq!(double.buffer_scale(), 2);
        assert_eq!(double.buffer_size((390, 844), 8192), (780, 1688));
        assert_eq!(double.buffer_size((5000, 0), 2048), (2048, 1));
    }

    #[test]
    fn present_modes_come_from_what_is_offered() {
        use wgpu::PresentMode as P;
        assert_eq!(
            choose_present_mode(&[P::Fifo, P::Mailbox]),
            Some(P::Mailbox)
        );
        assert_eq!(choose_present_mode(&[P::Immediate, P::Fifo]), Some(P::Fifo));
        assert_eq!(choose_present_mode(&[P::Immediate]), Some(P::Immediate));
        assert_eq!(choose_present_mode(&[]), None);
    }

    fn subsets<T: Copy>(all: &[T]) -> impl Iterator<Item = Vec<T>> {
        (0..1u32 << all.len()).map(move |bits| {
            all.iter()
                .enumerate()
                .filter(|(i, _)| bits & (1 << i) != 0)
                .map(|(_, v)| *v)
                .collect()
        })
    }

    #[test]
    fn every_offered_set_gets_translucency_or_an_opaque_frame_with_a_reason() {
        use wgpu::CompositeAlphaMode as A;
        for offered in subsets(&MODES) {
            for listed in subsets(&FORMATS) {
                for &preferred in &listed {
                    let plan = plan_alpha(&offered, &listed, preferred);
                    let case = format!("{offered:?} {listed:?} {preferred:?}: {plan:?}");
                    let Some(plan) = plan else {
                        assert!(offered.is_empty(), "{case}");
                        continue;
                    };
                    let can = offered.contains(&A::PreMultiplied)
                        && listed.iter().any(|f| holds_smooth_alpha(*f));
                    assert_eq!(plan.translucent, can, "{case}");
                    assert!(offered.contains(&plan.mode), "{case}");
                    assert!(listed.contains(&plan.format), "{case}");
                    if can {
                        assert_eq!(plan.mode, A::PreMultiplied, "{case}");
                        assert!(holds_smooth_alpha(plan.format), "{case}");
                        if holds_smooth_alpha(preferred) {
                            assert_eq!(plan.format, preferred, "{case}");
                        }
                    } else {
                        assert_eq!(plan.format, preferred, "{case}");
                        assert_eq!(
                            plan.mode == A::Opaque,
                            offered.contains(&A::Opaque),
                            "{case}"
                        );
                        assert!(plan.rejected[0].starts_with("translucency: "), "{case}");
                    }
                }
            }
        }
    }

    #[test]
    fn an_opaque_plan_never_asks_to_show_what_is_behind() {
        for offered in subsets(&MODES) {
            for format in FORMATS {
                let plan = plan_opaque(&offered, format);
                let case = format!("{offered:?} {format:?}: {plan:?}");
                let Some(plan) = plan else {
                    assert!(offered.is_empty(), "{case}");
                    continue;
                };
                assert!(!plan.translucent, "{case}");
                assert_eq!(plan.format, format, "{case}");
                assert!(offered.contains(&plan.mode), "{case}");
                assert_eq!(
                    plan.mode == wgpu::CompositeAlphaMode::Opaque,
                    offered.contains(&wgpu::CompositeAlphaMode::Opaque),
                    "{case}"
                );
                assert_eq!(plan.rejected.len(), offered.len() - 1, "{case}");
            }
        }
    }
}
