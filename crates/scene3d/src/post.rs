use super::pass::{
    ADD, COMMON, HDR, PassTiming, Shape, attachment, bind, fullscreen, module, run, smooth_sampler,
    uniform_buffer,
};
use super::stage::{Stage, StageContext, StageView, Stages, SurfaceBuffers};
use super::{Effects, FORMAT, Tone, V3, to_linear};
use glasswork_gpu::GpuTimer;
use wgpu::BindingResource::{Sampler, TextureView};

const SMALLEST_GLOW: u32 = 8;
const WIDEST_GLOW: usize = 7;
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
    let lift = if low < 0.04 {
        (low / 6.25).sqrt() - low
    } else {
        0.04
    };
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

pub(super) fn shader(device: &wgpu::Device) -> wgpu::ShaderModule {
    module(device, "scene3d post", &[COMMON, include_str!("post.wgsl")])
}

fn settings_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    uniform_buffer(device, 32)
}

fn write_settings(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    [r, g, b]: V3,
    untouched: bool,
    [glow, filmic, each]: [f32; 3],
) {
    let values = [
        r,
        g,
        b,
        if untouched { 1.0 } else { 0.0 },
        glow,
        filmic,
        each,
        0.0,
    ];
    queue.write_buffer(buffer, 0, bytemuck::cast_slice(&values));
}

fn pair(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> [wgpu::TextureView; 2] {
    [0, 1].map(|_| {
        attachment(device, label, Shape::flat(size, format)).create_view(&Default::default())
    })
}

type Marker<'a> = dyn Fn(&mut wgpu::CommandEncoder, &'static str) + 'a;

pub(super) struct Post {
    resolved: bool,
    resolve: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    average: wgpu::RenderPipeline,
    shares: wgpu::Buffer,
}

pub(super) struct Targets {
    size: [u32; 2],
    settings: wgpu::Buffer,
    hdr: [wgpu::TextureView; 2],
    display: Option<[wgpu::TextureView; 2]>,
    resolve: wgpu::BindGroup,
    copy: wgpu::BindGroup,
}

pub(super) struct Composite<'a> {
    pub background: V3,
    pub unlit: V3,
    pub untouched: bool,
    pub effects: Effects,
    pub view: &'a StageView,
    pub depth: Option<&'a wgpu::TextureView>,
    pub surface: Option<&'a SurfaceBuffers>,
}

impl Post {
    pub(super) fn new(device: &wgpu::Device, resolved: bool) -> Post {
        let shader = shader(device);
        Post {
            resolved,
            shares: settings_buffer(device),
            resolve: fullscreen(
                device,
                &shader,
                (
                    "fullscreen_vertex",
                    if resolved {
                        "resolved_fragment"
                    } else {
                        "resolve_fragment"
                    },
                ),
                HDR,
                None,
            ),
            average: fullscreen(
                device,
                &shader,
                ("fullscreen_vertex", "average_fragment"),
                FORMAT,
                None,
            ),
            copy: fullscreen(
                device,
                &shader,
                ("fullscreen_vertex", "copy_fragment"),
                FORMAT,
                None,
            ),
        }
    }

    pub(super) fn average(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: (&mut wgpu::CommandEncoder, PassTiming),
        large: &wgpu::TextureView,
        output: &wgpu::TextureView,
        each: u32,
    ) {
        write_settings(
            queue,
            &self.shares,
            [0.0; 3],
            false,
            [0.0, 0.0, each as f32],
        );
        let group = bind(
            device,
            &self.average.get_bind_group_layout(0),
            &[
                (0, self.shares.as_entire_binding()),
                (2, TextureView(large)),
            ],
        );
        run(encoder, &self.average, &[&group], output, false);
    }

    pub(super) fn targets(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        samples: &wgpu::TextureView,
    ) -> Targets {
        let settings = settings_buffer(device);
        let hdr = pair(device, "scene3d hdr", size, HDR);
        let resolve = bind(
            device,
            &self.resolve.get_bind_group_layout(0),
            &[
                (0, settings.as_entire_binding()),
                (if self.resolved { 2 } else { 1 }, TextureView(samples)),
            ],
        );
        let copy = bind(
            device,
            &self.copy.get_bind_group_layout(0),
            &[(2, TextureView(&hdr[0]))],
        );
        Targets {
            size,
            settings,
            hdr,
            display: None,
            resolve,
            copy,
        }
    }

    pub(super) fn finish(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        targets: &mut Targets,
        stages: &mut Stages,
        finish: &Composite,
        (output, mark, timer): (&wgpu::TextureView, &Marker, Option<&GpuTimer>),
    ) {
        let timed = |label| PassTiming { timer, label };
        write_settings(
            queue,
            &targets.settings,
            finish.background,
            finish.untouched,
            [0.0; 3],
        );
        run(
            (&mut *encoder, timed("resolve")),
            &self.resolve,
            &[&targets.resolve],
            &targets.hdr[0],
            false,
        );
        mark(encoder, "resolve");
        if finish.untouched {
            run(
                (&mut *encoder, timed("copy")),
                &self.copy,
                &[&targets.copy],
                output,
                false,
            );
            mark(encoder, "copy");
            return;
        }
        let mut step = |stage: &mut Box<dyn Stage>,
                        input: &wgpu::TextureView,
                        output: &wgpu::TextureView,
                        format| {
            let mut context = StageContext {
                device,
                queue,
                encoder: &mut *encoder,
                input,
                output,
                output_format: format,
                depth: finish.depth,
                surface: finish.surface,
                view: finish.view,
                background: finish.background,
                unlit: finish.unlit,
                effects: finish.effects,
            };
            stage.render_timed(&mut context, timed(stage.label()));
            mark(encoder, stage.label());
        };
        let mut at = 0;
        for stage in stages.hdr.iter_mut().filter(|s| s.active(&finish.effects)) {
            step(stage, &targets.hdr[at], &targets.hdr[1 - at], HDR);
            at = 1 - at;
        }
        let shown = &targets.hdr[at];
        let mut display: Vec<_> = stages
            .display
            .iter_mut()
            .filter(|s| s.active(&finish.effects))
            .collect();
        let Some(last) = display.pop() else {
            step(&mut stages.tone, shown, output, FORMAT);
            return;
        };
        let size = targets.size;
        let between = targets
            .display
            .get_or_insert_with(|| pair(device, "scene3d display", size, FORMAT));
        step(&mut stages.tone, shown, &between[0], FORMAT);
        let mut at = 0;
        for stage in display {
            step(stage, &between[at], &between[1 - at], FORMAT);
            at = 1 - at;
        }
        step(last, &between[at], output, FORMAT);
    }
}

pub struct NeutralToneMap {
    pipeline: wgpu::RenderPipeline,
    settings: wgpu::Buffer,
}

impl NeutralToneMap {
    pub fn new(device: &wgpu::Device) -> NeutralToneMap {
        let entries = ("fullscreen_vertex", "tone_fragment");
        NeutralToneMap {
            pipeline: fullscreen(device, &shader(device), entries, FORMAT, None),
            settings: settings_buffer(device),
        }
    }
}

impl Stage for NeutralToneMap {
    fn label(&self) -> &'static str {
        "tone"
    }

    fn render(&mut self, context: &mut StageContext) {
        self.render_timed(context, PassTiming::OFF);
    }

    fn render_timed(&mut self, context: &mut StageContext, timing: PassTiming) {
        let filmic = (context.effects.tone == Tone::Filmic) as u32 as f32;
        write_settings(
            context.queue,
            &self.settings,
            context.background,
            false,
            [0.0, filmic, 0.0],
        );
        let group = bind(
            context.device,
            &self.pipeline.get_bind_group_layout(0),
            &[
                (0, self.settings.as_entire_binding()),
                (2, TextureView(context.input)),
            ],
        );
        context.draw_fullscreen_timed(timing, &self.pipeline, &[&group]);
    }
}

struct Level {
    target: wgpu::TextureView,
    down: wgpu::BindGroup,
    up: Option<wgpu::BindGroup>,
}

struct Glow {
    size: [u32; 2],
    input: wgpu::TextureView,
    levels: Vec<Level>,
    combine: wgpu::BindGroup,
}

pub struct Bloom {
    extract: wgpu::RenderPipeline,
    shrink: wgpu::RenderPipeline,
    spread: wgpu::RenderPipeline,
    combine: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    settings: wgpu::Buffer,
    glow: Option<Glow>,
}

impl Bloom {
    pub fn new(device: &wgpu::Device) -> Bloom {
        let shader = shader(device);
        let make = |entries, blend| fullscreen(device, &shader, entries, HDR, blend);
        Bloom {
            extract: make(("fullscreen_vertex", "extract_fragment"), None),
            shrink: make(("fullscreen_vertex", "shrink_fragment"), None),
            spread: make(("wide_vertex", "spread_fragment"), Some(ADD)),
            combine: make(("wide_vertex", "combine_fragment"), None),
            sampler: smooth_sampler(device),
            settings: settings_buffer(device),
            glow: None,
        }
    }

    fn glow(&self, device: &wgpu::Device, size: [u32; 2], input: &wgpu::TextureView) -> Glow {
        let targets: Vec<wgpu::TextureView> = glow_sizes(size)
            .into_iter()
            .map(|size| {
                attachment(device, "scene3d glow", Shape::flat(size, HDR))
                    .create_view(&Default::default())
            })
            .collect();
        let settings = || (0, self.settings.as_entire_binding());
        let image =
            |pipeline: &wgpu::RenderPipeline, source, extra: Vec<(u32, wgpu::BindingResource)>| {
                let mut bound = vec![(2, TextureView(source)), (3, Sampler(&self.sampler))];
                bound.extend(extra);
                bind(device, &pipeline.get_bind_group_layout(0), &bound)
            };
        let levels = (0..targets.len())
            .map(|i| Level {
                target: targets[i].clone(),
                down: match i {
                    0 => image(&self.extract, input, vec![settings()]),
                    _ => image(&self.shrink, &targets[i - 1], vec![]),
                },
                up: targets
                    .get(i + 1)
                    .map(|below| image(&self.spread, below, vec![])),
            })
            .collect();
        let combine = image(
            &self.combine,
            input,
            vec![settings(), (4, TextureView(&targets[0]))],
        );
        Glow {
            size,
            input: input.clone(),
            levels,
            combine,
        }
    }
}

impl Stage for Bloom {
    fn label(&self) -> &'static str {
        "bloom"
    }

    fn active(&self, effects: &Effects) -> bool {
        effects.bloom > 0.0
    }

    fn release(&mut self) {
        self.glow = None;
    }

    fn render(&mut self, context: &mut StageContext) {
        self.render_timed(context, PassTiming::OFF);
    }

    fn render_timed(&mut self, context: &mut StageContext, timing: PassTiming) {
        let size = context.size();
        if self
            .glow
            .as_ref()
            .is_none_or(|g| g.size != size || g.input != *context.input)
        {
            self.glow = Some(self.glow(context.device, size, context.input));
        }
        let glow = self.glow.as_ref().expect("made above");
        let strength = context.effects.bloom / glow.levels.len() as f32;
        write_settings(
            context.queue,
            &self.settings,
            context.unlit,
            false,
            [strength, 0.0, 0.0],
        );
        for (i, level) in glow.levels.iter().enumerate() {
            let pipeline = if i == 0 { &self.extract } else { &self.shrink };
            run(
                (&mut *context.encoder, timing),
                pipeline,
                &[&level.down],
                &level.target,
                false,
            );
        }
        for level in glow.levels.iter().rev() {
            if let Some(up) = &level.up {
                let encoder = &mut *context.encoder;
                run((encoder, timing), &self.spread, &[up], &level.target, true);
            }
        }
        context.draw_fullscreen_timed(timing, &self.combine, &[&glow.combine]);
    }
}
