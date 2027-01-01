use super::pass::{
    COMMON, HDR, PassTiming, Shape, attachment, bind, fullscreen, module, run, smooth_sampler,
    uniform_buffer,
};
use super::shade::{cascade_constants, local_constants};
use super::{V3, add, scale};
use wgpu::BindingResource::{Sampler, TextureView};

pub(super) const MOST_TAPS: usize = 25;
const FEWEST_TAPS: usize = 5;
const STRENGTH: V3 = [0.48, 0.41, 0.28];
const FALLOFF: V3 = [1.0, 0.37, 0.3];
const LAYERS: [(f32, V3); 5] = [
    (0.0484, [0.100, 0.336, 0.344]),
    (0.187, [0.118, 0.198, 0.0]),
    (0.567, [0.113, 0.007, 0.007]),
    (1.99, [0.358, 0.004, 0.0]),
    (7.41, [0.078, 0.0, 0.0]),
];

pub(super) fn taps(asked: u32) -> usize {
    match asked {
        0 => 0,
        n => (n as usize).clamp(FEWEST_TAPS, MOST_TAPS) | 1,
    }
}

fn profile(r: f32) -> V3 {
    LAYERS.iter().fold([0.0; 3], |sum, (variance, weight)| {
        let bell: V3 = std::array::from_fn(|k| {
            let r = r / (0.001 + FALLOFF[k]);
            (-r * r / (2.0 * variance)).exp() / (std::f32::consts::TAU * variance)
        });
        add(sum, [0, 1, 2].map(|k| bell[k] * weight[k]))
    })
}

pub(super) fn kernel(count: usize) -> Vec<[f32; 4]> {
    let range = if count > 20 { 3.0f32 } else { 2.0 };
    let offsets: Vec<f32> = (0..count)
        .map(|i| {
            let o = -range + 2.0 * range * i as f32 / (count - 1) as f32;
            range * o.signum() * (o / range).powi(2)
        })
        .collect();
    let weights: Vec<V3> = (0..count)
        .map(|i| {
            let left = if i > 0 {
                (offsets[i] - offsets[i - 1]).abs()
            } else {
                0.0
            };
            let right = if i + 1 < count {
                (offsets[i] - offsets[i + 1]).abs()
            } else {
                0.0
            };
            scale(profile(offsets[i]), 0.5 * (left + right))
        })
        .collect();
    let total = weights.iter().fold([0.0; 3], |sum, w| add(sum, *w));
    let middle = count / 2;
    std::iter::once(middle)
        .chain((0..count).filter(|i| *i != middle))
        .map(|i| {
            let own = |k: usize| {
                let share = weights[i][k] / total[k] * STRENGTH[k];
                share + if i == middle { 1.0 - STRENGTH[k] } else { 0.0 }
            };
            [own(0), own(1), own(2), offsets[i] / 3.0]
        })
        .collect()
}

pub(super) struct Scatter {
    across: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    kernel: wgpu::Buffer,
}

pub(super) struct ScatterTargets {
    pub light: wgpu::TextureView,
    halfway: wgpu::TextureView,
    pub spread: wgpu::TextureView,
    across: [wgpu::BindGroup; 2],
    down: [wgpu::BindGroup; 2],
}

impl Scatter {
    pub(super) fn new(device: &wgpu::Device) -> Scatter {
        let parts = [
            COMMON,
            &cascade_constants(),
            &local_constants(device),
            &format!("const MOST_TAPS: u32 = {MOST_TAPS}u;"),
            include_str!("frame.wgsl"),
            include_str!("depth.wgsl"),
            include_str!("scatter.wgsl"),
        ];
        let shader = module(device, "scene3d scatter", &parts);
        let make = |entry| fullscreen(device, &shader, ("fullscreen_vertex", entry), HDR, None);
        Scatter {
            across: make("across_fragment"),
            down: make("down_fragment"),
            sampler: smooth_sampler(device),
            kernel: uniform_buffer(device, (MOST_TAPS * std::mem::size_of::<[f32; 4]>()) as u64),
        }
    }

    pub(super) fn targets(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        depth: &wgpu::TextureView,
        frame: &wgpu::Buffer,
    ) -> ScatterTargets {
        let view = |label| {
            attachment(device, label, Shape::flat(size, HDR)).create_view(&Default::default())
        };
        let light = view("scene3d skin light");
        let halfway = view("scene3d skin light halfway");
        let groups = |pipeline: &wgpu::RenderPipeline, input| {
            [
                bind(
                    device,
                    &pipeline.get_bind_group_layout(0),
                    &[(0, frame.as_entire_binding())],
                ),
                bind(
                    device,
                    &pipeline.get_bind_group_layout(1),
                    &[
                        (0, TextureView(depth)),
                        (1, TextureView(input)),
                        (2, Sampler(&self.sampler)),
                        (3, self.kernel.as_entire_binding()),
                    ],
                ),
            ]
        };
        ScatterTargets {
            across: groups(&self.across, &light),
            down: groups(&self.down, &halfway),
            spread: view("scene3d spread skin light"),
            light,
            halfway,
        }
    }

    pub(super) fn spread(
        &self,
        queue: &wgpu::Queue,
        (encoder, timing): (&mut wgpu::CommandEncoder, PassTiming),
        targets: &ScatterTargets,
        taps: usize,
    ) {
        queue.write_buffer(&self.kernel, 0, bytemuck::cast_slice(&kernel(taps)));
        let (across, down) = (targets.across.each_ref(), targets.down.each_ref());
        run(
            (&mut *encoder, timing),
            &self.across,
            &across,
            &targets.halfway,
            false,
        );
        run((encoder, timing), &self.down, &down, &targets.spread, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kernel_keeps_the_light_it_spreads_and_reddens_far_away() {
        for asked in [1, 5, 11, 17, 25, 400] {
            let count = taps(asked);
            assert!(count % 2 == 1 && count <= MOST_TAPS, "{asked} gave {count}");
            let kernel = kernel(count);
            for k in 0..3 {
                let sum: f32 = kernel.iter().map(|t| t[k]).sum();
                assert!((sum - 1.0).abs() < 1.0e-4, "{count} taps sum to {sum}");
            }
            assert_eq!(kernel[0][3], 0.0);
            let far = kernel.iter().max_by(|a, b| a[3].total_cmp(&b[3])).unwrap();
            assert!(far[0] > far[1] && far[0] > far[2], "{far:?}");
        }
        assert_eq!(taps(0), 0);
    }
}
