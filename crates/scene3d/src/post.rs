use super::pass::{ADD, COMMON, HDR, Shape, attachment, bind, fullscreen, module, run, smooth_sampler, uniform_buffer};
use super::{V3, to_linear};
use wgpu::BindingResource::{Sampler, TextureView};

const SMALLEST_GLOW: u32 = 8;
const WIDEST_GLOW: usize = 7;

pub(super) struct Post {
    resolve: wgpu::RenderPipeline,
    extract: wgpu::RenderPipeline,
    shrink: wgpu::RenderPipeline,
    spread: wgpu::RenderPipeline,
    tone: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

struct Step {
    target: wgpu::TextureView,
    down: wgpu::BindGroup,
    up: Option<wgpu::BindGroup>,
}

pub(super) struct Chain {
    settings: wgpu::Buffer,
    resolved: wgpu::TextureView,
    resolve: wgpu::BindGroup,
    steps: Vec<Step>,
    tone: wgpu::BindGroup,
}

pub(super) struct Finish {
    pub background: V3,
    pub untouched: bool,
    pub bloom: f32,
}

const NEUTRAL_START: f32 = 0.76;
const NEUTRAL_DESATURATION: f32 = 0.15;
const NEUTRAL_PEAK: f32 = 0.9995;

pub(super) fn scene_colour(display: V3) -> V3 {
    let mut c = display.map(|v| to_linear(v).clamp(0.0, NEUTRAL_PEAK));
    let peak = c.into_iter().fold(0.0, f32::max);
    if peak > NEUTRAL_START {
        let d = 1.0 - NEUTRAL_START;
        let before = d * d / (1.0 - peak) - d + NEUTRAL_START;
        let k = NEUTRAL_DESATURATION * (before - peak) + 1.0;
        c = c.map(|v| ((v + (1.0 / k - 1.0) * peak) * k).max(0.0) * before / peak);
    }
    let low = c.into_iter().fold(f32::MAX, f32::min);
    let lift = if low < 0.04 { (low / 6.25).sqrt() - low } else { 0.04 };
    c.map(|v| v + lift)
}

pub(super) fn glow_sizes(size: [u32; 2]) -> Vec<[u32; 2]> {
    let mut sizes = vec![size.map(|v| (v / 2).max(1))];
    while sizes.len() < WIDEST_GLOW {
        let next = sizes[sizes.len() - 1].map(|v| v / 2);
        if next[0].min(next[1]) < SMALLEST_GLOW {
            break;
        }
        sizes.push(next);
    }
    sizes
}

impl Post {
    pub(super) fn new(device: &wgpu::Device, output: wgpu::TextureFormat) -> Post {
        let shader = module(device, "scene3d post", &[COMMON, include_str!("post.wgsl")]);
        let make = |entries, format, blend| fullscreen(device, &shader, entries, format, blend);
        Post {
            resolve: make(("fullscreen_vertex", "resolve_fragment"), HDR, None),
            extract: make(("fullscreen_vertex", "extract_fragment"), HDR, None),
            shrink: make(("fullscreen_vertex", "shrink_fragment"), HDR, None),
            spread: make(("wide_vertex", "spread_fragment"), HDR, Some(ADD)),
            tone: make(("wide_vertex", "tone_fragment"), output, None),
            sampler: smooth_sampler(device),
        }
    }

    pub(super) fn chain(&self, device: &wgpu::Device, size: [u32; 2], samples: &wgpu::TextureView) -> Chain {
        let settings = uniform_buffer(device, 32);
        let view = |label, size| attachment(device, label, Shape::flat(size, HDR)).create_view(&Default::default());
        let resolved = view("scene3d resolved", size);
        let targets: Vec<wgpu::TextureView> =
            glow_sizes(size).into_iter().map(|size| view("scene3d glow", size)).collect();
        let image = |pipeline: &wgpu::RenderPipeline, source: &wgpu::TextureView, with_settings: bool| {
            let mut bound = vec![(2, TextureView(source)), (3, Sampler(&self.sampler))];
            if with_settings {
                bound.push((0, settings.as_entire_binding()));
            }
            bind(device, &pipeline.get_bind_group_layout(0), &bound)
        };
        let steps = (0..targets.len())
            .map(|i| Step {
                target: targets[i].clone(),
                down: match i {
                    0 => image(&self.extract, &resolved, true),
                    _ => image(&self.shrink, &targets[i - 1], false),
                },
                up: targets.get(i + 1).map(|below| image(&self.spread, below, false)),
            })
            .collect();
        let resolve = bind(
            device,
            &self.resolve.get_bind_group_layout(0),
            &[(0, settings.as_entire_binding()), (1, TextureView(samples))],
        );
        let tone = bind(
            device,
            &self.tone.get_bind_group_layout(0),
            &[
                (0, settings.as_entire_binding()),
                (2, TextureView(&resolved)),
                (3, Sampler(&self.sampler)),
                (4, TextureView(&targets[0])),
            ],
        );
        Chain { settings, resolved, resolve, steps, tone }
    }

    pub(super) fn finish(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        chain: &Chain,
        finish: &Finish,
        output: &wgpu::TextureView,
    ) {
        let glows = finish.bloom > 0.0 && !finish.untouched;
        let [r, g, b] = finish.background;
        let strength = if glows { finish.bloom / chain.steps.len() as f32 } else { 0.0 };
        let values = [r, g, b, if finish.untouched { 1.0 } else { 0.0 }, strength, 0.0, 0.0, 0.0];
        queue.write_buffer(&chain.settings, 0, bytemuck::cast_slice(&values));
        run(encoder, &self.resolve, &[&chain.resolve], &chain.resolved, false);
        if glows {
            for (i, step) in chain.steps.iter().enumerate() {
                let pipeline = if i == 0 { &self.extract } else { &self.shrink };
                run(encoder, pipeline, &[&step.down], &step.target, false);
            }
            for step in chain.steps.iter().rev() {
                if let Some(up) = &step.up {
                    run(encoder, &self.spread, &[up], &step.target, true);
                }
            }
        }
        run(encoder, &self.tone, &[&chain.tone], output, false);
    }
}
