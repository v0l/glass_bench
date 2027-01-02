use crate::area::{Cone, TEXELS};
use crate::{PointLight, Up, V3, dot, norm, sub};

pub(super) const SHARED: &str = include_str!("local_light.wgsl");

pub(super) fn most(device: &wgpu::Device, panels: usize) -> usize {
    (device.limits().max_texture_dimension_2d as usize).saturating_sub(panels)
}

pub(super) fn reaching(lights: &[PointLight], corners: &[V3; 8]) -> [u32; 4] {
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for corner in corners {
        for k in 0..3 {
            low[k] = low[k].min(corner[k]);
            high[k] = high[k].max(corner[k]);
        }
    }
    let mut mask = [0u32; 4];
    for (index, light) in lights.iter().enumerate() {
        let at = light.position;
        let near: V3 = std::array::from_fn(|k| at[k].clamp(low[k], high[k].max(low[k])));
        let away = sub(near, at);
        if dot(away, away) < light.range * light.range {
            mask[index / 32 % 4] |= 1 << (index % 32);
        }
    }
    mask
}

pub(super) fn packed(
    light: &PointLight,
    up: Up,
    shade: Option<(u32, &Cone)>,
) -> [[f32; 4]; TEXELS as usize] {
    let (axis, outer, inner, spot) = light.spot.map_or(([0.0; 3], 0.0, 0.0, 0.0), |s| {
        let axis = norm(sub(s.target, light.position));
        (axis, s.outer.cos(), s.inner.cos(), 1.0)
    });
    let [x, y, z] = light.position;
    let [r, g, b] = light.radiance();
    let [across, over, _] = light.caster(up).axes_in(up);
    let (layer, near, far, window) = shade.map_or((0.0, 0.0, 0.0, [0.0; 4]), |(layer, c)| {
        (layer as f32 + 1.0, c.near, c.far, c.window())
    });
    [
        [x, y, z, light.range.max(0.0)],
        [r, g, b, light.softness.clamp(0.0, 1.0)],
        [axis[0], axis[1], axis[2], spot],
        [outer, inner, layer, near],
        window,
        [across[0], across[1], across[2], far],
        [over[0], over[1], over[2], 0.0],
    ]
}
