use crate::shade::LOCAL_LIGHTS;

pub(super) const SHARED: &str = include_str!("local_light.wgsl");

pub(super) const ROWS: usize = 4;

pub(super) fn packed(lights: &[crate::PointLight], _up: crate::Up) -> Vec<[[f32; 4]; ROWS]> {
    lights
        .iter()
        .filter(|light| light.shines())
        .take(LOCAL_LIGHTS)
        .map(|light| {
            let (spot, axis, inner) = match light.spot {
                Some(spot) => (
                    1.0,
                    crate::norm(crate::sub(spot.target, light.position)),
                    spot.inner.cos(),
                ),
                None => (0.0, [0.0; 3], 1.0),
            };
            let radiance = light.radiance();
            let mut rows = [[0.0; 4]; ROWS];
            rows[0] = [
                light.position[0],
                light.position[1],
                light.position[2],
                light.range.max(0.0),
            ];
            rows[1] = [radiance[0], radiance[1], radiance[2], light.power.max(0.0)];
            rows[2] = [axis[0], axis[1], axis[2], spot];
            rows[3] = [inner, 0.0, light.softness.clamp(0.0, 1.0), 0.0];
            rows
        })
        .collect()
}
