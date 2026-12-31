use super::pass::{
    COMMON, HDR, PassTiming, Shape, attachment, bind, fullscreen, module, run, smooth_sampler,
    uniform_buffer,
};

const LEVELS: u32 = 7;
const SMALLEST_CUBE: u32 = 1 << (LEVELS - 1);
const LARGEST_CUBE: u32 = 512;
const TABLE: u32 = 64;

pub(super) const SMOOTHEST_LEVEL: f32 = (LEVELS - 1) as f32;

pub(super) struct Ibl {
    project: wgpu::RenderPipeline,
    reduce: wgpu::RenderPipeline,
    filter: wgpu::RenderPipeline,
    pub table: wgpu::TextureView,
    pub blank: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

fn cube(device: &wgpu::Device, label: &str, size: u32, levels: u32) -> wgpu::Texture {
    attachment(
        device,
        label,
        Shape {
            size: [size, size],
            layers: 6,
            levels,
            samples: 1,
            format: HDR,
        },
    )
}

fn cube_view(texture: &wgpu::Texture, level: Option<u32>) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        base_mip_level: level.unwrap_or(0),
        mip_level_count: level.map(|_| 1),
        ..Default::default()
    })
}

fn face_view(texture: &wgpu::Texture, face: u32, level: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: level,
        mip_level_count: Some(1),
        base_array_layer: face,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

impl Ibl {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Ibl {
        let size = format!("const TABLE_SIZE: f32 = {TABLE}.0;");
        let shader = module(
            device,
            "scene3d environment",
            &[COMMON, &size, include_str!("ibl.wgsl")],
        );
        let make =
            |fragment| fullscreen(device, &shader, ("fullscreen_vertex", fragment), HDR, None);
        let table = attachment(
            device,
            "scene3d brdf table",
            Shape::flat([TABLE, TABLE], HDR),
        )
        .create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        run(
            (&mut encoder, PassTiming::OFF),
            &make("table_fragment"),
            &[],
            &table,
            false,
        );
        queue.submit([encoder.finish()]);
        Ibl {
            project: make("project_fragment"),
            reduce: make("reduce_fragment"),
            filter: make("filter_fragment"),
            table,
            blank: cube_view(&cube(device, "scene3d no environment", 1, 1), None),
            sampler: smooth_sampler(device),
        }
    }

    pub(super) fn prefilter(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sky: &wgpu::TextureView,
        width: u32,
        timing: PassTiming,
    ) -> wgpu::TextureView {
        let size = (width / 4)
            .next_power_of_two()
            .clamp(SMALLEST_CUBE, LARGEST_CUBE);
        let sharp_levels = size.ilog2() + 1;
        let sharp = cube(device, "scene3d environment", size, sharp_levels);
        let rough = cube(device, "scene3d prefiltered environment", size, LEVELS);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut draw = |pipeline: &wgpu::RenderPipeline,
                        source: &[(u32, wgpu::BindingResource)],
                        target: &wgpu::Texture,
                        level: u32,
                        roughness: f32| {
            for face in 0..6 {
                let settings = uniform_buffer(device, 16);
                let values = [face as f32, roughness, (size >> level) as f32, size as f32];
                queue.write_buffer(&settings, 0, bytemuck::cast_slice(&values));
                let mut bound = vec![(0, settings.as_entire_binding())];
                bound.extend(source.iter().cloned());
                let group = bind(device, &pipeline.get_bind_group_layout(0), &bound);
                run(
                    (&mut encoder, timing),
                    pipeline,
                    &[&group],
                    &face_view(target, face, level),
                    false,
                );
            }
        };
        let sampler = wgpu::BindingResource::Sampler(&self.sampler);
        draw(
            &self.project,
            &[(1, wgpu::BindingResource::TextureView(sky))],
            &sharp,
            0,
            0.0,
        );
        for level in 1..sharp_levels {
            let above = cube_view(&sharp, Some(level - 1));
            let source = [
                (2, wgpu::BindingResource::TextureView(&above)),
                (3, sampler.clone()),
            ];
            draw(&self.reduce, &source, &sharp, level, 0.0);
        }
        let whole = cube_view(&sharp, None);
        let source = [
            (2, wgpu::BindingResource::TextureView(&whole)),
            (3, sampler),
        ];
        for level in 0..LEVELS {
            draw(
                &self.filter,
                &source,
                &rough,
                level,
                level as f32 / SMOOTHEST_LEVEL,
            );
        }
        queue.submit([encoder.finish()]);
        cube_view(&rough, None)
    }
}
