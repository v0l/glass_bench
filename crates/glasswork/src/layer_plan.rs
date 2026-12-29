use anyhow::{Result, bail};
pub use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};

pub use crate::wayland_plan::{
    AlphaPlan, SurfaceScale, choose_present_mode, plan_alpha, plan_opaque,
};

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
    pub bleed: Margins,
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
            bleed: Margins::default(),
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

    pub fn with_bleed(mut self, bleed: Margins) -> LayerOptions {
        let px = |v: i32| v.max(0).unsigned_abs();
        let edges = [
            (Anchor::TOP, Anchor::BOTTOM, bleed.top, bleed.bottom),
            (Anchor::LEFT, Anchor::RIGHT, bleed.left, bleed.right),
        ];
        if matches!(self.zone, Zone::Fixed(_)) {
            let size = self.exclusive_zone(self.size);
            let side = edges
                .iter()
                .find_map(|(a, b, near, far)| {
                    match (self.anchor.contains(*a), self.anchor.contains(*b)) {
                        (true, false) => Some(*near),
                        (false, true) => Some(*far),
                        _ => None,
                    }
                })
                .unwrap_or(0);
            if size > 0 {
                self.zone = Zone::Fixed(size.unsigned_abs() + px(side));
            }
        }
        let grown = |anchor: Anchor, a: Anchor, b: Anchor, size: u32, near: i32, far: i32| {
            if size == 0 {
                0
            } else if anchor.intersects(a | b) {
                size + px(near) + px(far)
            } else {
                size + px(near).max(px(far)) * 2
            }
        };
        let a = self.anchor;
        self.size = (
            grown(
                a,
                Anchor::LEFT,
                Anchor::RIGHT,
                self.size.0,
                bleed.left,
                bleed.right,
            ),
            grown(
                a,
                Anchor::TOP,
                Anchor::BOTTOM,
                self.size.1,
                bleed.top,
                bleed.bottom,
            ),
        );
        let held = |x: Anchor, y: Anchor, near: i32, far: i32| {
            let (near, far) = (near.max(0), far.max(0));
            if a.intersects(x | y) {
                (near, far)
            } else {
                (near.max(far), near.max(far))
            }
        };
        let (left, right) = held(Anchor::LEFT, Anchor::RIGHT, bleed.left, bleed.right);
        let (top, bottom) = held(Anchor::TOP, Anchor::BOTTOM, bleed.top, bleed.bottom);
        self.bleed = Margins {
            top,
            right,
            bottom,
            left,
        };
        let m = &mut self.margins;
        for (edge, margin, by) in [
            (Anchor::TOP, &mut m.top, bleed.top),
            (Anchor::RIGHT, &mut m.right, bleed.right),
            (Anchor::BOTTOM, &mut m.bottom, bleed.bottom),
            (Anchor::LEFT, &mut m.left, bleed.left),
        ] {
            if a.contains(edge) {
                *margin = margin.saturating_sub(by.max(0));
            }
        }
        self
    }

    pub fn input_rect(&self, surface: (u32, u32)) -> Option<(i32, i32, i32, i32)> {
        let b = self.bleed;
        if b == Margins::default() {
            return None;
        }
        let signed = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        Some((
            b.left,
            b.top,
            (signed(surface.0) - b.left - b.right).max(0),
            (signed(surface.1) - b.top - b.bottom).max(0),
        ))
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

    pub fn resized(&self, wanted: (u32, u32), output: Option<(u32, u32)>) -> (u32, u32) {
        let b = self.bleed;
        let grown = |size: u32, near: i32, far: i32| match size {
            0 => 0,
            size => size
                .saturating_add(near.max(0).unsigned_abs())
                .saturating_add(far.max(0).unsigned_abs()),
        };
        let size = (
            grown(wanted.0, b.left, b.right),
            grown(wanted.1, b.top, b.bottom),
        );
        LayerOptions {
            size,
            ..self.clone()
        }
        .request_size(output)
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
                let past = |near: Anchor, before: i32, after: i32| {
                    if a.contains(near) {
                        after.max(0)
                    } else {
                        before.max(0)
                    }
                };
                let b = self.bleed;
                match (vertical, horizontal) {
                    (true, false) => signed(size.1) - past(Anchor::TOP, b.top, b.bottom),
                    (false, true) => signed(size.0) - past(Anchor::LEFT, b.left, b.right),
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
    fn bleed_grows_the_surface_and_keeps_the_panel_where_it_was() {
        let bleed = Margins {
            top: 0,
            right: 12,
            bottom: 20,
            left: 8,
        };
        let o = LayerOptions {
            anchor: Anchor::TOP | Anchor::RIGHT,
            size: (300, 200),
            margins: Margins {
                top: 24,
                right: 4,
                ..Margins::default()
            },
            ..LayerOptions::default()
        }
        .with_bleed(bleed);
        assert_eq!(o.size, (320, 220));
        assert_eq!((o.margins.top, o.margins.right), (24, -8));
        assert_eq!((o.margins.left, o.margins.bottom), (0, 0));
        assert_eq!(o.input_rect(o.size), Some((8, 0, 300, 200)));
        assert_eq!(LayerOptions::default().input_rect((10, 10)), None);
        let centred = LayerOptions {
            size: (100, 100),
            ..LayerOptions::default()
        }
        .with_bleed(bleed);
        assert_eq!(centred.size, (124, 140));
        assert_eq!(centred.input_rect(centred.size), Some((12, 20, 100, 100)));
    }

    #[test]
    fn bleed_leaves_the_reserved_space_as_it_was() {
        let bar = LayerOptions {
            anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            size: (0, 24),
            zone: Zone::Own,
            ..LayerOptions::default()
        }
        .with_bleed(Margins {
            top: 6,
            bottom: 16,
            ..Margins::default()
        });
        assert_eq!(bar.size, (0, 46));
        assert_eq!(bar.margins.top, -6);
        assert_eq!(bar.exclusive_zone(bar.size) + bar.margins.top, 24);
        let fixed = LayerOptions {
            anchor: Anchor::TOP,
            size: (100, 24),
            zone: Zone::Fixed(30),
            ..LayerOptions::default()
        }
        .with_bleed(Margins {
            top: 6,
            ..Margins::default()
        });
        assert_eq!(fixed.exclusive_zone(fixed.size) + fixed.margins.top, 30);
    }

    #[test]
    fn a_resize_keeps_the_bleed_and_stays_on_the_output() {
        let bleed = Margins {
            top: 6,
            right: 4,
            bottom: 16,
            left: 2,
        };
        for anchor in [
            Anchor::empty(),
            Anchor::BOTTOM | Anchor::RIGHT,
            Anchor::TOP | Anchor::LEFT,
            Anchor::TOP,
        ] {
            let layer = |size| LayerOptions {
                anchor,
                size,
                ..LayerOptions::default()
            };
            let open = layer((300, 100)).with_bleed(bleed);
            let want = layer((300, 250)).with_bleed(bleed).size;
            assert_eq!(open.resized((300, 250), None), want, "{anchor:?}");
            assert_eq!(open.resized((300, 100), None), open.size, "{anchor:?}");
            assert!(open.resized((300, 5000), Some((1280, 720))).1 <= 720 + 16);
        }
        let spanning = LayerOptions {
            anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            size: (0, 24),
            zone: Zone::Own,
            ..LayerOptions::default()
        }
        .with_bleed(bleed);
        let taller = spanning.resized((0, 40), None);
        assert_eq!(taller.0, 0);
        assert_eq!(spanning.exclusive_zone(taller) + spanning.margins.top, 40);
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
}
