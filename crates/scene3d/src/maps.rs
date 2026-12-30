use super::{Image, Surface, V3, cross, dot, norm, scale, sub};
use bevy_mikktspace::{Geometry, TangentSpace, generate_tangents};

impl Image {
    pub fn normal_from_height(&self, strength: f32) -> Image {
        let (w, h) = (self.width.max(1), self.height.max(1));
        let height = |x: i64, y: i64| {
            let (x, y) = (
                x.rem_euclid(w as i64) as usize,
                y.rem_euclid(h as i64) as usize,
            );
            let at = (y * w + x) * 4;
            self.rgba.get(at).map_or(0.0, |v| *v as f32 / 255.0)
        };
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let dx = (height(x + 1, y) - height(x - 1, y)) * 0.5 * strength;
                let dy = (height(x, y + 1) - height(x, y - 1)) * 0.5 * strength;
                let n = norm([-dx, -dy, 1.0]);
                rgba.extend(n.map(|c| ((c * 0.5 + 0.5) * 255.0).round() as u8));
                rgba.push(255);
            }
        }
        Image {
            width: w,
            height: h,
            rgba,
        }
    }
}

struct Corners<'a, M> {
    surface: &'a Surface<M>,
    found: Vec<Option<[f32; 4]>>,
}

fn normal_of<M>(s: &Surface<M>, i: usize) -> V3 {
    norm(s.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]))
}

impl<M> Geometry for Corners<'_, M> {
    fn num_faces(&self) -> usize {
        self.found.len() / 3
    }

    fn num_vertices_of_face(&self, _face: usize) -> usize {
        3
    }

    fn position(&self, face: usize, corner: usize) -> V3 {
        self.surface.positions[face * 3 + corner]
    }

    fn normal(&self, face: usize, corner: usize) -> V3 {
        normal_of(self.surface, face * 3 + corner)
    }

    fn tex_coord(&self, face: usize, corner: usize) -> [f32; 2] {
        self.surface.uvs[face * 3 + corner]
    }

    fn set_tangent(&mut self, space: Option<TangentSpace>, face: usize, corner: usize) {
        self.found[face * 3 + corner] = space.map(|s| s.tangent_encoded());
    }
}

pub(super) fn uv_density(corners: impl Iterator<Item = [(V3, [f32; 2]); 3]>) -> f32 {
    let (mut across, mut mapped) = (0.0f64, 0.0f64);
    for [(a, ua), (b, ub), (c, uc)] in corners {
        let wide = cross(sub(b, a), sub(c, a));
        across += dot(wide, wide).sqrt() as f64;
        let edge = |to: [f32; 2]| [to[0] - ua[0], to[1] - ua[1]];
        let (e, f) = (edge(ub), edge(uc));
        mapped += (e[0] * f[1] - e[1] * f[0]).abs() as f64;
    }
    if mapped > 0.0 {
        (across / mapped).sqrt() as f32
    } else {
        0.0
    }
}

pub(super) fn tangents<M>(s: &Surface<M>) -> Vec<[f32; 4]> {
    let count = s.positions.len() / 3 * 3;
    if count > 0 && s.tangents.len() >= count {
        return s.tangents[..count].to_vec();
    }
    if s.uvs.len() < count {
        return vec![[0.0; 4]; count];
    }
    let mut corners = Corners {
        surface: s,
        found: vec![None; count],
    };
    if generate_tangents(&mut corners).is_err() {
        corners.found.fill(None);
    }
    corners
        .found
        .iter()
        .enumerate()
        .map(|(i, found)| {
            let n = normal_of(s, i);
            let [x, y, z, w] = found.unwrap_or_default();
            let mut t = sub([x, y, z], scale(n, dot(n, [x, y, z])));
            if dot(t, t) < 1.0e-12 {
                let other = if n[0].abs() < 0.9 {
                    [1.0, 0.0, 0.0]
                } else {
                    [0.0, 1.0, 0.0]
                };
                t = cross(other, n);
            }
            let t = norm(t);
            [t[0], t[1], t[2], if w < 0.0 { -1.0 } else { 1.0 }]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flat_quad_gets_tangents_along_u_and_bitangents_along_v() {
        let s: Surface = Surface {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 6],
            uvs: vec![
                [0.0, 0.0],
                [1.0, 0.0],
                [1.0, 1.0],
                [0.0, 0.0],
                [1.0, 1.0],
                [0.0, 1.0],
            ],
            ..Default::default()
        };
        for t in tangents(&s) {
            assert!((t[0] - 1.0).abs() < 1.0e-5 && t[1].abs() < 1.0e-5, "{t:?}");
            assert_eq!(t[3], 1.0);
        }
        let flipped: Surface = Surface {
            uvs: s.uvs.iter().map(|uv| [uv[0], 1.0 - uv[1]]).collect(),
            ..s
        };
        assert!(tangents(&flipped).iter().all(|t| t[3] == -1.0));
    }

    #[test]
    fn a_ramp_tilts_the_normal_against_the_slope() {
        let rgba = (0..8 * 8)
            .flat_map(|i| [(i % 8) as u8 * 30, 0, 0, 255])
            .collect();
        let normals = Image {
            width: 8,
            height: 8,
            rgba,
        }
        .normal_from_height(4.0);
        let at = (3 * 8 + 3) * 4;
        assert!(
            normals.rgba[at] < 100 && normals.rgba[at + 2] > 128,
            "{:?}",
            &normals.rgba[at..at + 3]
        );
    }
}
