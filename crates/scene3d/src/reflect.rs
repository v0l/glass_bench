use super::Effects;
use super::pass::{
    COMMON, HDR, Shape, attachment, bind, fullscreen, module, run, smooth_sampler, uniform_buffer,
};
use super::stage::{Stage, StageContext, StageView};
use wgpu::BindingResource::{Sampler, TextureView};

const MOST_LEVELS: u32 = 7;

struct Blurred {
    size: [u32; 2],
    whole: wgpu::TextureView,
    levels: Vec<wgpu::TextureView>,
}

pub struct Reflections {
    shrink: wgpu::RenderPipeline,
    reflect: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    view: wgpu::Buffer,
    blurred: Option<Blurred>,
}

impl Reflections {
    pub fn new(device: &wgpu::Device) -> Reflections {
        let post = super::post::shader(device);
        let parts = [
            COMMON,
            "const PARAM_COUNT: u32 = 1u;",
            include_str!("stage.wgsl"),
            include_str!("reflect.wgsl"),
        ];
        let shader = module(device, "scene3d reflections", &parts);
        Reflections {
            shrink: fullscreen(
                device,
                &post,
                ("fullscreen_vertex", "shrink_fragment"),
                HDR,
                None,
            ),
            reflect: fullscreen(
                device,
                &shader,
                ("fullscreen_vertex", "reflect_fragment"),
                HDR,
                None,
            ),
            sampler: smooth_sampler(device),
            view: uniform_buffer(device, std::mem::size_of::<StageView>() as u64),
            blurred: None,
        }
    }
}

fn blurred(device: &wgpu::Device, size: [u32; 2]) -> Blurred {
    let half = size.map(|v| (v / 2).max(1));
    let levels = (half[0].max(half[1]).ilog2() + 1).min(MOST_LEVELS);
    let texture = attachment(
        device,
        "scene3d blurred scene",
        Shape {
            levels,
            ..Shape::flat(half, HDR)
        },
    );
    let level = |level| {
        texture.create_view(&wgpu::TextureViewDescriptor {
            base_mip_level: level,
            mip_level_count: Some(1),
            ..Default::default()
        })
    };
    Blurred {
        size,
        whole: texture.create_view(&Default::default()),
        levels: (0..levels).map(level).collect(),
    }
}

impl Stage for Reflections {
    fn label(&self) -> &'static str {
        "reflections"
    }

    fn active(&self, effects: &Effects) -> bool {
        effects.reflections
    }

    fn release(&mut self) {
        self.blurred = None;
    }

    fn needs_surface(&self) -> bool {
        true
    }

    fn render(&mut self, context: &mut StageContext) {
        let size = context.size();
        if self.blurred.as_ref().is_none_or(|b| b.size != size) {
            self.blurred = Some(blurred(context.device, size));
        }
        let blurred = self.blurred.as_ref().expect("made above");
        let mut source = context.input;
        for level in &blurred.levels {
            let bound = [(2, TextureView(source)), (3, Sampler(&self.sampler))];
            let group = bind(
                context.device,
                &self.shrink.get_bind_group_layout(0),
                &bound,
            );
            run(context.encoder, &self.shrink, &[&group], level, false);
            source = level;
        }
        let (depth, surface) = (
            context.depth.expect("asked for"),
            context.surface.expect("asked for"),
        );
        context
            .queue
            .write_buffer(&self.view, 0, context.view.as_bytes());
        let scene = bind(
            context.device,
            &self.reflect.get_bind_group_layout(0),
            &[
                (0, self.view.as_entire_binding()),
                (1, TextureView(context.input)),
                (2, Sampler(&self.sampler)),
                (3, TextureView(depth)),
            ],
        );
        let surfaces = bind(
            context.device,
            &self.reflect.get_bind_group_layout(1),
            &[
                (0, TextureView(&surface.normal_roughness)),
                (1, TextureView(&surface.specular)),
                (2, TextureView(&surface.mirrored)),
                (3, TextureView(&blurred.whole)),
            ],
        );
        context.draw_fullscreen(&self.reflect, &[&scene, &surfaces]);
    }
}
