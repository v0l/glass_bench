use super::pass::{COMMON, Shape, attachment, bind, fullscreen, module, run};
use super::{V3, add, cross, dot, norm, scale, sub};
use wgpu::BindingResource::TextureView;

const COVERAGE: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

pub(super) struct Occlusion {
    gather: wgpu::RenderPipeline,
    smooth: wgpu::RenderPipeline,
}

pub(super) struct OcclusionTargets {
    pub depth: wgpu::TextureView,
    pub smoothed: wgpu::TextureView,
    raw: wgpu::TextureView,
    gather: [wgpu::BindGroup; 2],
    smooth: [wgpu::BindGroup; 2],
}

impl Occlusion {
    pub(super) fn new(device: &wgpu::Device) -> Occlusion {
        let parts = [COMMON, include_str!("frame.wgsl"), include_str!("occlusion.wgsl")];
        let shader = module(device, "scene3d occlusion", &parts);
        let make = |fragment| fullscreen(device, &shader, ("fullscreen_vertex", fragment), COVERAGE, None);
        Occlusion { gather: make("occlusion_fragment"), smooth: make("smooth_fragment") }
    }

    pub(super) fn targets(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        depth: wgpu::TextureFormat,
        frame: &wgpu::Buffer,
    ) -> OcclusionTargets {
        let view = |label, format| attachment(device, label, Shape::flat(size, format)).create_view(&Default::default());
        let depth = view("scene3d surface depth", depth);
        let raw = view("scene3d raw occlusion", COVERAGE);
        let groups = |pipeline: &wgpu::RenderPipeline, textures: &[(u32, wgpu::BindingResource)]| {
            [
                bind(device, &pipeline.get_bind_group_layout(0), &[(0, frame.as_entire_binding())]),
                bind(device, &pipeline.get_bind_group_layout(1), textures),
            ]
        };
        OcclusionTargets {
            gather: groups(&self.gather, &[(0, TextureView(&depth))]),
            smooth: groups(&self.smooth, &[(0, TextureView(&depth)), (1, TextureView(&raw))]),
            smoothed: view("scene3d occlusion", COVERAGE),
            depth,
            raw,
        }
    }

    pub(super) fn gather(&self, encoder: &mut wgpu::CommandEncoder, targets: &OcclusionTargets) {
        run(encoder, &self.gather, &targets.gather.each_ref(), &targets.raw, false);
        run(encoder, &self.smooth, &targets.smooth.each_ref(), &targets.smoothed, false);
    }
}

pub(super) struct LightView {
    pub matrix: [[f32; 4]; 4],
    pub radius: f32,
}

pub(super) fn light_view(corners: &[[V3; 8]], toward: V3, texels: u32) -> LightView {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in corners.iter().flatten() {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    if corners.is_empty() {
        (lo, hi) = ([-1.0; 3], [1.0; 3]);
    }
    let half = scale(sub(hi, lo), 0.5);
    let texels = texels.max(8) as f32;
    let radius = dot(half, half).sqrt().max(1.0e-6) * (1.0 + 4.0 / texels);
    let helper = if toward[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let right = norm(cross(helper, toward));
    let up = cross(toward, right);
    let step = 2.0 * radius / texels;
    let snapped = |axis: V3, v: V3| (dot(axis, v) / step).floor() * step;
    let centre = add(lo, half);
    let row = |axis: V3, k: f32, w: f32| [axis[0] * k, axis[1] * k, axis[2] * k, w];
    let rows = [
        row(right, 1.0 / radius, -snapped(right, centre) / radius),
        row(up, 1.0 / radius, -snapped(up, centre) / radius),
        row(toward, -0.5 / radius, dot(toward, centre) * 0.5 / radius + 0.5),
        [0.0, 0.0, 0.0, 1.0],
    ];
    LightView { matrix: std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c])), radius }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(view: &LightView, p: V3) -> V3 {
        [0, 1, 2].map(|r| (0..3).map(|c| view.matrix[c][r] * p[c]).sum::<f32>() + view.matrix[3][r])
    }

    #[test]
    fn the_light_sees_every_corner_and_orders_depth_away_from_itself() {
        let box_ = [[-3.0, -2.0, 0.0], [5.0, -2.0, 0.0], [5.0, 4.0, 0.0], [-3.0, 4.0, 0.0],
            [-3.0, -2.0, 6.0], [5.0, -2.0, 6.0], [5.0, 4.0, 6.0], [-3.0, 4.0, 6.0]];
        for toward in [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.3, -0.5, 0.8], [-0.6, 0.2, 0.1]] {
            let toward = norm(toward);
            let view = light_view(&[box_], toward, 1024);
            for p in box_ {
                let [x, y, z] = seen(&view, p);
                assert!(x.abs() <= 1.0 && y.abs() <= 1.0 && (0.0..=1.0).contains(&z), "{toward:?} {p:?}: {x} {y} {z}");
                assert!(seen(&view, add(p, scale(toward, 0.5)))[2] < z, "closer to the light is nearer");
            }
        }
    }

    #[test]
    fn an_empty_scene_still_gives_a_finite_light_view() {
        let view = light_view(&[], [0.0, 0.0, 1.0], 0);
        assert!(view.matrix.iter().flatten().all(|v| v.is_finite()) && view.radius > 0.0);
    }
}
