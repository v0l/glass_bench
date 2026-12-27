use anyhow::{Result, bail};
pub use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};

const SCALE_UNIT: u32 = 120;
const ON_DEMAND_SINCE: u32 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Margins {
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub left: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Zone {
    #[default]
    Respect,
    Own,
    Ignore,
    Fixed(u32),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Compositor,
    Each,
    Named(String),
}

#[derive(Clone, Debug)]
pub struct LayerOptions {
    pub layer: Layer,
    pub anchor: Anchor,
    pub size: (u32, u32),
    pub margins: Margins,
    pub zone: Zone,
    pub keyboard: KeyboardInteractivity,
    pub target: Target,
}

impl Default for LayerOptions {
    fn default() -> LayerOptions {
        LayerOptions {
            layer: Layer::Top,
            anchor: Anchor::empty(),
            size: (0, 0),
            margins: Margins::default(),
            zone: Zone::Respect,
            keyboard: KeyboardInteractivity::None,
            target: Target::Compositor,
        }
    }
}

impl LayerOptions {
    pub fn check(&self) -> Result<()> {
        let spans = |a: Anchor, b: Anchor| self.anchor.contains(a | b);
        if self.size.0 == 0 && !spans(Anchor::LEFT, Anchor::RIGHT) {
            bail!("width 0 needs the left and right anchors");
        }
        if self.size.1 == 0 && !spans(Anchor::TOP, Anchor::BOTTOM) {
            bail!("height 0 needs the top and bottom anchors");
        }
        Ok(())
    }

    pub fn request_size(&self, output: Option<(u32, u32)>) -> (u32, u32) {
        let Some((ow, oh)) = output else {
            return self.size;
        };
        let m = self.margins;
        let fit = |want: u32, out: u32, used: i32| {
            let room = (i64::from(out) - i64::from(used)).max(1);
            want.min(u32::try_from(room).unwrap_or(u32::MAX))
        };
        (
            fit(self.size.0, ow, m.left.saturating_add(m.right)),
            fit(self.size.1, oh, m.top.saturating_add(m.bottom)),
        )
    }

    pub fn exclusive_zone(&self, size: (u32, u32)) -> i32 {
        let signed = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        match self.zone {
            Zone::Respect => 0,
            Zone::Ignore => -1,
            Zone::Fixed(v) => signed(v),
            Zone::Own => {
                let a = self.anchor;
                let one_of = |x: Anchor, y: Anchor| a.contains(x) != a.contains(y);
                let vertical = one_of(Anchor::TOP, Anchor::BOTTOM);
                let horizontal = one_of(Anchor::LEFT, Anchor::RIGHT);
                match (vertical, horizontal) {
                    (true, false) => signed(size.1),
                    (false, true) => signed(size.0),
                    _ => 0,
                }
            }
        }
    }
}

pub fn keyboard_for(
    wanted: KeyboardInteractivity,
    shell_version: u32,
) -> (KeyboardInteractivity, Option<String>) {
    if wanted == KeyboardInteractivity::OnDemand && shell_version < ON_DEMAND_SINCE {
        (
            KeyboardInteractivity::Exclusive,
            Some(format!(
                "keyboard OnDemand: layer shell version {shell_version} is older than {ON_DEMAND_SINCE}"
            )),
        )
    } else {
        (wanted, None)
    }
}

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
        _ => (
            modes
                .iter()
                .copied()
                .find(|m| *m == Mode::Opaque)
                .or_else(|| modes.first().copied())?,
            preferred,
        ),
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
    rejected.extend(
        modes
            .iter()
            .filter(|m| **m != mode)
            .map(|m| format!("alpha mode {m:?}: {mode:?} is used")),
    );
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
    use KeyboardInteractivity as Keys;

    fn every_anchor() -> impl Iterator<Item = Anchor> {
        (0..=Anchor::all().bits()).map(Anchor::from_bits_truncate)
    }

    #[test]
    fn a_zero_side_is_refused_unless_both_its_edges_are_anchored() {
        for anchor in every_anchor() {
            for size in [(0, 0), (0, 10), (10, 0), (10, 10)] {
                let o = LayerOptions {
                    anchor,
                    size,
                    ..LayerOptions::default()
                };
                let w = size.0 > 0 || anchor.contains(Anchor::LEFT | Anchor::RIGHT);
                let h = size.1 > 0 || anchor.contains(Anchor::TOP | Anchor::BOTTOM);
                assert_eq!(o.check().is_ok(), w && h, "{anchor:?} {size:?}");
            }
        }
    }

    #[test]
    fn the_own_zone_is_the_depth_from_the_one_anchored_edge() {
        let zone = |anchor| {
            LayerOptions {
                anchor,
                zone: Zone::Own,
                ..LayerOptions::default()
            }
            .exclusive_zone((300, 40))
        };
        let across = Anchor::LEFT | Anchor::RIGHT;
        let down = Anchor::TOP | Anchor::BOTTOM;
        assert_eq!(zone(Anchor::TOP | across), 40);
        assert_eq!(zone(Anchor::BOTTOM), 40);
        assert_eq!(zone(Anchor::LEFT | down), 300);
        assert_eq!(zone(Anchor::RIGHT), 300);
        for none in [Anchor::empty(), Anchor::all(), Anchor::TOP | Anchor::LEFT] {
            assert_eq!(zone(none), 0, "{none:?}");
        }
    }

    #[test]
    fn a_surface_wider_than_its_output_is_cut_to_fit_inside_the_margins() {
        let o = LayerOptions {
            size: (640, 360),
            margins: Margins {
                left: 8,
                right: 8,
                ..Margins::default()
            },
            ..LayerOptions::default()
        };
        assert_eq!(o.request_size(None), (640, 360));
        assert_eq!(o.request_size(Some((1920, 1080))), (640, 360));
        assert_eq!(o.request_size(Some((390, 844))), (374, 360));
        assert_eq!(o.request_size(Some((10, 10))), (1, 10));
        let spanning = LayerOptions { size: (0, 40), ..o };
        assert_eq!(spanning.request_size(Some((390, 844))), (0, 40));
    }

    #[test]
    fn on_demand_keyboard_needs_a_new_enough_shell() {
        assert_eq!(keyboard_for(Keys::OnDemand, 4), (Keys::OnDemand, None));
        let (got, why) = keyboard_for(Keys::OnDemand, 3);
        assert_eq!(got, Keys::Exclusive);
        assert!(why.is_some());
        for k in [Keys::None, Keys::Exclusive] {
            assert_eq!(keyboard_for(k, 1), (k, None));
        }
    }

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
        use wgpu::TextureFormat as F;
        let modes = [
            A::Auto,
            A::Opaque,
            A::PreMultiplied,
            A::PostMultiplied,
            A::Inherit,
        ];
        let formats = [
            F::Bgra8Unorm,
            F::Rgba8Unorm,
            F::Rgb10a2Unorm,
            F::Rgba16Float,
        ];
        for offered in subsets(&modes) {
            for listed in subsets(&formats) {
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
}
