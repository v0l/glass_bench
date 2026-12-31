use super::gpu::Vertex;
use super::pass::{PassTiming, module};
use super::rig::{Posed, SourceVertex};
use super::trace::buffer_with;
use glam::Mat4;
use std::borrow::Cow;
use std::mem::{offset_of, size_of};

const BINDINGS: u32 = 7;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeformRoute {
    Compute,
    Cpu(&'static str),
}

struct Need {
    corners: u64,
    largest_binding: u64,
}

fn workgroup(limits: &wgpu::Limits) -> u32 {
    limits
        .max_compute_workgroup_size_x
        .min(limits.max_compute_invocations_per_workgroup)
}

fn route(compute: bool, limits: &wgpu::Limits, need: &Need) -> DeformRoute {
    let reach = workgroup(limits) as u64 * limits.max_compute_workgroups_per_dimension as u64;
    if !compute {
        DeformRoute::Cpu("the device has no compute shaders")
    } else if limits.max_storage_buffers_per_shader_stage < BINDINGS {
        DeformRoute::Cpu("the device binds too few storage buffers")
    } else if need.largest_binding > limits.max_storage_buffer_binding_size {
        DeformRoute::Cpu("the vertices do not fit one storage binding")
    } else if need.corners > reach {
        DeformRoute::Cpu("the vertices do not fit one dispatch")
    } else {
        DeformRoute::Compute
    }
}

pub(super) struct Deformer {
    supported: bool,
    allowed: bool,
    pipeline: Option<wgpu::ComputePipeline>,
}

struct Buffers {
    joints: wgpu::Buffer,
    weights: wgpu::Buffer,
    every: Corners,
    shared: Option<Corners>,
    rest: [wgpu::Buffer; 3],
}

struct Corners {
    group: wgpu::BindGroup,
    groups: u32,
    count: u32,
}

enum Slot {
    Compute(Buffers),
    Cpu(Vec<Vertex>),
}

pub(super) struct Deformed {
    pub vertices: wgpu::Buffer,
    pub route: DeformRoute,
    rigs: Vec<(u64, usize)>,
    slots: Vec<Slot>,
}

fn or_one<T: bytemuck::Pod>(items: &[T]) -> Cow<'_, [T]> {
    if items.is_empty() {
        Cow::Owned(vec![T::zeroed()])
    } else {
        Cow::Borrowed(items)
    }
}

fn keys(rigs: &[Posed]) -> Vec<(u64, usize)> {
    rigs.iter().map(|p| (p.rig.id, p.first)).collect()
}

fn joint_bytes(posed: &Posed) -> Vec<Mat4> {
    std::iter::once(posed.root())
        .chain(posed.joints.iter().copied())
        .collect()
}

fn first_corner(posed: &Posed, part: usize, firsts: &[Option<u32>]) -> Option<u32> {
    firsts.get(posed.first + part).copied().flatten()
}

fn corners(posed: &Posed, firsts: &[Option<u32>], reached: Option<&[bool]>) -> Vec<[u32; 2]> {
    let parts = posed.rig.parts.iter().enumerate();
    parts
        .filter_map(|(i, part)| Some((part, first_corner(posed, i, firsts)?)))
        .flat_map(|(part, first)| part.corners.iter().copied().zip(first..))
        .filter(|(_, target)| reached.is_none_or(|r| r[*target as usize]))
        .map(|(source, target)| [source, target])
        .collect()
}

impl Deformer {
    pub fn new(adapter: &wgpu::Adapter) -> Deformer {
        Deformer {
            allowed: true,
            supported: adapter
                .get_downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::COMPUTE_SHADERS),
            pipeline: None,
        }
    }

    pub fn allow(&mut self, allowed: bool) {
        self.allowed = allowed;
    }

    fn pipeline(&mut self, device: &wgpu::Device) -> &wgpu::ComputePipeline {
        self.pipeline.get_or_insert_with(|| {
            let floats = |bytes: usize| bytes / size_of::<f32>();
            let source = format!(
                "const WORKGROUP: u32 = {}u;\nconst STRIDE: u32 = {}u;\nconst NORMAL: u32 = {}u;\nconst TANGENT: u32 = {}u;\n{}",
                workgroup(&device.limits()),
                floats(size_of::<Vertex>()),
                floats(offset_of!(Vertex, normal)),
                floats(offset_of!(Vertex, tangent)),
                include_str!("deform.wgsl"),
            );
            let module = module(device, "scene3d deform", &[&source]);
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("scene3d deform"),
                layout: None,
                module: &module,
                entry_point: Some("deform"),
                compilation_options: Default::default(),
                cache: None,
            })
        })
    }

    fn buffers(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        posed: &Posed,
        firsts: &[Option<u32>],
        vertices: &wgpu::Buffer,
    ) -> Buffers {
        let rig = &posed.rig;
        let storage = |label, bytes: &[u8]| {
            buffer_with(device, queue, label, bytes, wgpu::BufferUsages::STORAGE)
        };
        let joints = storage("scene3d joints", bytemuck::cast_slice(&joint_bytes(posed)));
        let weights = storage("scene3d morphs", bytemuck::cast_slice(&posed.weights));
        let rest = [
            storage(
                "scene3d rig vertices",
                bytemuck::cast_slice(&or_one(&rig.vertices)),
            ),
            storage(
                "scene3d rig influences",
                bytemuck::cast_slice(&or_one(&rig.influences)),
            ),
            storage(
                "scene3d rig deltas",
                bytemuck::cast_slice(&or_one(&rig.deltas)),
            ),
        ];
        let [sources, influences, deltas] = &rest;
        let shared = [sources, influences, deltas, &joints, &weights, vertices];
        let every = self.corners((device, queue), &corners(posed, firsts, None), shared);
        Buffers {
            joints,
            weights,
            every,
            shared: None,
            rest,
        }
    }

    fn corners(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        corners: &[[u32; 2]],
        shared: [&wgpu::Buffer; 6],
    ) -> Corners {
        let bytes = bytemuck::cast_slice(corners);
        let usage = wgpu::BufferUsages::STORAGE;
        let own = buffer_with(device, queue, "scene3d rig corners", bytes, usage);
        let bound = std::num::NonZeroU64::new(bytes.len() as u64);
        let layout = self.pipeline(device).get_bind_group_layout(0);
        let entries: Vec<wgpu::BindGroupEntry> = std::iter::once(&own)
            .chain(shared)
            .enumerate()
            .map(|(i, buffer)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer,
                    offset: 0,
                    size: bound.filter(|_| i == 0),
                }),
            })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene3d deform"),
            layout: &layout,
            entries: &entries,
        });
        Corners {
            group,
            groups: (corners.len() as u32).div_ceil(workgroup(&device.limits())),
            count: corners.len() as u32,
        }
    }

    pub fn prepare(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        rigs: &[Posed],
        rest: (&wgpu::Buffer, &[Option<u32>]),
        kept: &mut Option<Deformed>,
        gathered: impl FnOnce() -> Vec<Vertex>,
    ) {
        if kept.as_ref().is_some_and(|k| k.rigs == keys(rigs)) {
            return;
        }
        let (still, firsts) = rest;
        let bytes = |count: usize, each: usize| (count * each) as u64;
        let need = Need {
            corners: rigs
                .iter()
                .map(|p| p.rig.corners() as u64)
                .max()
                .unwrap_or(0),
            largest_binding: rigs
                .iter()
                .flat_map(|p| {
                    [
                        bytes(p.rig.vertices.len(), size_of::<SourceVertex>()),
                        std::mem::size_of_val(&p.rig.influences[..]) as u64,
                        std::mem::size_of_val(&p.rig.deltas[..]) as u64,
                        bytes(p.joints.len() + 1, size_of::<Mat4>()),
                    ]
                })
                .fold(still.size(), u64::max),
        };
        let route = if self.allowed {
            route(self.supported, &device.limits(), &need)
        } else {
            DeformRoute::Cpu("compute is switched off")
        };
        let extra = match route {
            DeformRoute::Compute => wgpu::BufferUsages::STORAGE,
            DeformRoute::Cpu(_) => wgpu::BufferUsages::empty(),
        };
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene3d deformed surfaces"),
            size: still.size(),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST | extra,
            mapped_at_creation: false,
        });
        let slots = match route {
            DeformRoute::Compute => {
                encoder.copy_buffer_to_buffer(still, 0, &vertices, 0, still.size());
                rigs.iter()
                    .map(|p| Slot::Compute(self.buffers((device, queue), p, firsts, &vertices)))
                    .collect()
            }
            DeformRoute::Cpu(_) => {
                let all = gathered();
                let fits = still.size() as usize / size_of::<Vertex>();
                let written = &all[..all.len().min(fits)];
                queue.write_buffer(&vertices, 0, bytemuck::cast_slice(written));
                rigs.iter()
                    .map(|p| {
                        let parts = 0..p.rig.parts.len();
                        let corners = parts.flat_map(|i| {
                            let count = p.rig.parts[i].corners.len();
                            let first = first_corner(p, i, firsts).map_or(0, |f| f as usize);
                            let count = first_corner(p, i, firsts).map_or(0, |_| count);
                            all[first..first + count].iter().copied()
                        });
                        Slot::Cpu(corners.collect())
                    })
                    .collect()
            }
        };
        log::info!(
            "scene3d: deforming {} rigs, {} corners, by {route:?}",
            rigs.len(),
            rigs.iter().map(|p| p.rig.corners()).sum::<usize>()
        );
        *kept = Some(Deformed {
            vertices,
            route,
            rigs: keys(rigs),
            slots,
        });
    }

    pub fn run(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (encoder, timing): (&mut wgpu::CommandEncoder, PassTiming),
        (rigs, needed): (&[Posed], &[bool]),
        (firsts, reached): (&[Option<u32>], Option<&[bool]>),
        deformed: &mut Deformed,
    ) -> u32 {
        let mut count = 0;
        let wanted = rigs.iter().zip(&mut deformed.slots).zip(needed);
        for ((posed, slot), _) in wanted.filter(|(_, needed)| **needed) {
            match slot {
                Slot::Compute(buffers) => {
                    if buffers.shared.is_none() && reached.is_some() {
                        let [sources, influences, deltas] = &buffers.rest;
                        let (joints, weights) = (&buffers.joints, &buffers.weights);
                        let vertices = &deformed.vertices;
                        let shared = [sources, influences, deltas, joints, weights, vertices];
                        let corners = corners(posed, firsts, reached);
                        buffers.shared = Some(self.corners((device, queue), &corners, shared));
                    }
                    queue.write_buffer(
                        &buffers.joints,
                        0,
                        bytemuck::cast_slice(&joint_bytes(posed)),
                    );
                    queue.write_buffer(&buffers.weights, 0, bytemuck::cast_slice(&posed.weights));
                }
                Slot::Cpu(vertices) => {
                    let mut done = 0;
                    for part in 0..posed.rig.parts.len() {
                        let Some(first) = first_corner(posed, part, firsts) else {
                            continue;
                        };
                        let from = done;
                        for bent in posed.bent(part) {
                            let vertex = &mut vertices[done];
                            vertex.position = bent.position;
                            vertex.normal = bent.normal;
                            vertex.tangent = bent.tangent;
                            done += 1;
                        }
                        queue.write_buffer(
                            &deformed.vertices,
                            first as u64 * size_of::<Vertex>() as u64,
                            bytemuck::cast_slice(&vertices[from..done]),
                        );
                    }
                    count += done as u32;
                }
            }
        }
        if deformed.route != DeformRoute::Compute || !needed.contains(&true) {
            return count;
        }
        let pipeline = self.pipeline(device);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("scene3d deform"),
            timestamp_writes: timing.compute(),
        });
        pass.set_pipeline(pipeline);
        for (slot, needed) in deformed.slots.iter().zip(needed) {
            let Slot::Compute(buffers) = slot else {
                continue;
            };
            let shared = buffers.shared.as_ref().filter(|_| reached.is_some());
            let corners = shared.unwrap_or(&buffers.every);
            if *needed && corners.groups > 0 {
                pass.set_bind_group(0, &corners.group, &[]);
                pass.dispatch_workgroups(corners.groups, 1, 1);
                count += corners.count;
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_device_gets_a_route_and_compute_only_when_everything_fits() {
        let mut compute = 0;
        for has_compute in [false, true] {
            for buffers in [0, 4, 7, 16] {
                for binding in [0, 1 << 20, 1 << 27] {
                    for groups in [0, 100, 65535] {
                        for size in [0, 1, 128, 1024] {
                            let limits = wgpu::Limits {
                                max_storage_buffers_per_shader_stage: buffers,
                                max_storage_buffer_binding_size: binding,
                                max_compute_workgroups_per_dimension: groups,
                                max_compute_workgroup_size_x: size,
                                max_compute_invocations_per_workgroup: 256,
                                ..wgpu::Limits::downlevel_webgl2_defaults()
                            };
                            let need = Need {
                                corners: 20_000,
                                largest_binding: 2 << 20,
                            };
                            let fits = has_compute
                                && buffers >= BINDINGS
                                && binding >= need.largest_binding
                                && size.min(256) as u64 * groups as u64 >= need.corners;
                            let chosen = route(has_compute, &limits, &need);
                            assert_eq!(chosen == DeformRoute::Compute, fits, "{limits:?}");
                            compute += fits as usize;
                        }
                    }
                }
            }
        }
        assert!(compute > 0);
    }
}
