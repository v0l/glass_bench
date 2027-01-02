use super::shade::{Sight, clip, each_visible};
use super::{Up, V3, add, cross, dot, norm, rgb, scale, sub, to_linear};
use glasswork_core::Color;
use std::f32::consts::PI;

pub(super) const SHARED: &str = include_str!("area_light.wgsl");
pub(super) const TEXELS: u32 = 7;
pub(super) const LANES: u32 = 4;
const STEEPEST: f32 = 3.0;
const NEAREST_SHARE: f32 = 1.0e-3;
const MARGIN: f32 = 0.02;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AreaLight {
    pub position: V3,
    pub target: V3,
    pub size: [f32; 2],
    pub power: f32,
    pub colour: Color,
}

impl AreaLight {
    pub fn radiance(&self) -> V3 {
        let area = self.size[0] * self.size[1];
        let level = if area > 0.0 {
            self.power.max(0.0) / (PI * area)
        } else {
            0.0
        };
        rgb(self.colour).map(|c| to_linear(c) * level)
    }

    pub fn axes(&self) -> [V3; 3] {
        self.axes_in(Up::default())
    }

    pub fn axes_in(&self, up: Up) -> [V3; 3] {
        let toward = norm(sub(self.target, self.position));
        let helper = if dot(toward, up.axis()).abs() < 0.999 {
            up.axis()
        } else {
            up.turned_from_z_up([0.0, 1.0, 0.0])
        };
        let across = norm(cross(toward, helper));
        [across, cross(across, toward), toward]
    }

    pub(super) fn shines(&self) -> bool {
        let radiance = self.radiance();
        let aimed = sub(self.target, self.position);
        radiance.iter().all(|v| v.is_finite())
            && radiance.iter().any(|v| *v > 0.0)
            && dot(aimed, aimed) > 0.0
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Cone {
    pub matrix: [[f32; 4]; 4],
    low: [f32; 2],
    span: [f32; 2],
    pub near: f32,
    pub far: f32,
}

impl Cone {
    pub(super) fn around(
        light: &AreaLight,
        corners: &[[V3; 8]],
        sight: &Sight,
        texels: u32,
    ) -> Option<Cone> {
        let axes = light.axes_in(sight.up);
        let from = |p: V3| axes.map(|axis| dot(axis, sub(p, light.position)));
        let away = corners.iter().flatten().map(|p| from(*p)[2]);
        let (nearest, furthest) =
            away.fold((f32::MAX, 0.0f32), |(lo, hi), d| (lo.min(d), hi.max(d)));
        if furthest <= 0.0 {
            return None;
        }
        let near = (nearest * (1.0 - MARGIN)).max(furthest * NEAREST_SHARE);
        let far = furthest * (1.0 + MARGIN);
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        each_visible(corners, sight, |polygon| {
            for p in clip(polygon, |p| from(p)[2] - near) {
                let p = from(p);
                for k in 0..2 {
                    let slope = (p[k] / p[2]).clamp(-STEEPEST, STEEPEST);
                    low[k] = low[k].min(slope);
                    high[k] = high[k].max(slope);
                }
            }
        });
        if low[0] > high[0] {
            return None;
        }
        let edge = 4.0 / texels.max(8) as f32;
        for k in 0..2 {
            let room = (high[k] - low[k]).max(1.0e-3) * edge;
            low[k] -= room;
            high[k] += room;
        }
        let span = [high[0] - low[0], high[1] - low[1]];
        let row = |axis: V3, w: f32| [axis[0], axis[1], axis[2], w - dot(axis, light.position)];
        let side = |k: usize| {
            let tilt = -(2.0 * low[k] / span[k] + 1.0);
            row(
                add(scale(axes[k], 2.0 / span[k]), scale(axes[2], tilt)),
                0.0,
            )
        };
        let deep = far / (far - near);
        let rows = [
            side(0),
            side(1),
            row(scale(axes[2], deep), -near * deep),
            row(axes[2], 0.0),
        ];
        Some(Cone {
            matrix: std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c])),
            low,
            span,
            near,
            far,
        })
    }

    pub(super) fn window(&self) -> [f32; 4] {
        [self.low[0], self.low[1], self.span[0], self.span[1]]
    }

    pub(super) fn texels_per_unit(&self, light: &AreaLight, corners: &[V3; 8], texels: f32) -> f32 {
        let toward = light.axes()[2];
        let away = corners
            .iter()
            .map(|p| dot(toward, sub(*p, light.position)))
            .fold(f32::MAX, f32::min)
            .max(self.near);
        texels / (self.span[0].min(self.span[1]) * away)
    }
}

pub(super) fn packed(
    light: &AreaLight,
    world_up: Up,
    shade: Option<(u32, &Cone)>,
) -> [[f32; 4]; TEXELS as usize] {
    let [across, up, _] = light.axes_in(world_up);
    let four = |v: V3, w: f32| [v[0], v[1], v[2], w];
    let (layer, near, far, window) = shade.map_or((0.0, 0.0, 0.0, [0.0; 4]), |(layer, c)| {
        (layer as f32 + 1.0, c.near, c.far, c.window())
    });
    [
        four(light.position, near),
        four(scale(across, light.size[0] * 0.5), far),
        four(scale(up, light.size[1] * 0.5), layer),
        four(light.radiance(), 0.0),
        window,
        [0.0; 4],
        [0.0; 4],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, Scene, Viewer, point};
    use std::sync::Arc;

    const PANEL: AreaLight = AreaLight {
        position: [-0.8, -1.9, 0.6],
        target: [0.0; 3],
        size: [1.1, 0.7],
        power: 20.0,
        colour: Color::WHITE,
    };

    #[test]
    fn the_panel_axes_are_square_and_face_the_target() {
        for position in [[0.0, 0.0, 3.0], [1.0, -2.0, 0.5], [0.0, 0.0, -2.0]] {
            let [x, y, z] = AreaLight { position, ..PANEL }.axes();
            for (a, b) in [(x, y), (y, z), (x, z)] {
                assert!(dot(a, b).abs() < 1.0e-5);
            }
            assert!(dot(cross(y, x), z) > 0.999);
            assert!(dot(z, position) < 0.0);
        }
    }

    #[test]
    fn a_wider_panel_of_the_same_power_is_dimmer_to_look_at() {
        let wide = AreaLight {
            size: [2.2, 1.4],
            ..PANEL
        };
        assert!((PANEL.radiance()[0] / wide.radiance()[0] - 4.0).abs() < 1.0e-4);
    }

    #[test]
    fn a_panel_with_no_area_or_no_power_or_no_aim_does_not_shine() {
        assert!(PANEL.shines());
        for dark in [
            AreaLight {
                size: [0.0, 1.0],
                ..PANEL
            },
            AreaLight {
                power: 0.0,
                ..PANEL
            },
            AreaLight {
                target: PANEL.position,
                ..PANEL
            },
        ] {
            assert!(!dark.shines(), "{dark:?}");
        }
    }

    #[test]
    fn the_shadow_cone_holds_what_the_camera_sees_in_front_of_the_panel() {
        let scene = Arc::new(Scene::<()> {
            radius: 1.0,
            ..Default::default()
        });
        let view = Viewer::new(scene, Camera::default()).view(point(64.0, 64.0));
        let sight = Sight {
            view: &view,
            ortho: false,
            size: [64, 64],
            near: 0.01,
            far: 100.0,
            up: Up::Z,
        };
        let ball: [V3; 8] = std::array::from_fn(|i| {
            std::array::from_fn(|k| if i >> k & 1 == 0 { -0.3 } else { 0.3 })
        });
        let cone = Cone::around(&PANEL, &[ball], &sight, 1024).unwrap();
        for p in ball {
            let clip: [f32; 4] = std::array::from_fn(|r| {
                (0..3).map(|c| cone.matrix[c][r] * p[c]).sum::<f32>() + cone.matrix[3][r]
            });
            for v in [clip[0] / clip[3], clip[1] / clip[3]] {
                assert!(v.abs() <= 1.0, "{clip:?}");
            }
            assert!((0.0..=1.0).contains(&(clip[2] / clip[3])), "{clip:?}");
        }
        let behind = AreaLight {
            target: scale(PANEL.position, 2.0),
            ..PANEL
        };
        assert!(Cone::around(&behind, &[ball], &sight, 1024).is_none());
    }
}
