use std::cell::{Cell, RefCell};

mod gl;

pub use gl::{MisboundGl, check_adapter};

pub const MAX_PASSES: u32 = wgpu::QUERY_SET_MAX_QUERIES / 2;

pub fn block_textures(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features()
        & (wgpu::Features::TEXTURE_COMPRESSION_BC
            | wgpu::Features::TEXTURE_COMPRESSION_ASTC
            | wgpu::Features::TEXTURE_COMPRESSION_ETC2)
}

#[derive(Clone, Debug, PartialEq)]
pub struct PassTime {
    pub label: &'static str,
    pub ms: f32,
}

pub struct GpuTimer {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    period_ns: f32,
    used: Cell<u32>,
    untimed: Cell<u32>,
    labels: RefCell<Vec<&'static str>>,
}

impl GpuTimer {
    pub fn when_supported(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<GpuTimer> {
        device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY)
            .then(|| GpuTimer::new(device, queue))
    }

    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> GpuTimer {
        let count = MAX_PASSES * 2;
        let size = count as u64 * 8;
        GpuTimer {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("pass timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count,
            }),
            resolve: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pass timestamps resolve"),
                size,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            read: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pass timestamps read"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            period_ns: queue.get_timestamp_period(),
            used: Cell::new(0),
            untimed: Cell::new(0),
            labels: RefCell::new(Vec::new()),
        }
    }

    pub fn begin_frame(&self) {
        self.used.set(0);
        self.untimed.set(0);
        self.labels.borrow_mut().clear();
    }

    fn claim(&self, label: &'static str) -> Option<[u32; 2]> {
        let n = self.used.get();
        if n >= MAX_PASSES {
            self.untimed.set(self.untimed.get() + 1);
            return None;
        }
        self.used.set(n + 1);
        self.labels.borrow_mut().push(label);
        Some([n * 2, n * 2 + 1])
    }

    pub fn writes(&self, label: &'static str) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let [begin, end] = self.claim(label)?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(begin),
            end_of_pass_write_index: Some(end),
        })
    }

    pub fn compute_writes(
        &self,
        label: &'static str,
    ) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        let [begin, end] = self.claim(label)?;
        Some(wgpu::ComputePassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(begin),
            end_of_pass_write_index: Some(end),
        })
    }

    pub fn span(&self, label: &'static str) -> Option<[wgpu::RenderPassTimestampWrites<'_>; 2]> {
        let ends = self.claim(label)?;
        Some(ends.map(|end| wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: None,
            end_of_pass_write_index: Some(end),
        }))
    }

    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        let n = self.used.get();
        if n == 0 {
            return;
        }
        encoder.resolve_query_set(&self.queries, 0..n * 2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, n as u64 * 16);
    }

    pub fn read(&self, device: &wgpu::Device) -> Vec<PassTime> {
        let n = self.used.get();
        if n == 0 {
            return Vec::new();
        }
        if self.untimed.get() > 0 {
            log::warn!(
                "{} passes were not timed: a query set holds {MAX_PASSES}",
                self.untimed.get()
            );
        }
        let slice = self.read.slice(..n as u64 * 16);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        if !matches!(rx.recv(), Ok(Ok(()))) {
            return Vec::new();
        }
        let out = {
            let data = slice.get_mapped_range().unwrap();
            let spans: &[[u64; 2]] = bytemuck::cast_slice(&data);
            let labels = self.labels.borrow();
            labels
                .iter()
                .zip(unshared(spans))
                .map(|(label, ticks)| PassTime {
                    label,
                    ms: ticks as f32 * self.period_ns / 1.0e6,
                })
                .collect()
        };
        self.read.unmap();
        out
    }
}

fn unshared(spans: &[[u64; 2]]) -> Vec<u64> {
    const UNWRITTEN: [u64; 2] = [0, u64::MAX];
    let mut own = vec![0; spans.len()];
    let mut order: Vec<usize> = (0..spans.len())
        .filter(|&i| spans[i][0] < spans[i][1] && !spans[i].iter().any(|t| UNWRITTEN.contains(t)))
        .collect();
    order.sort_by_key(|&i| spans[i][1]);
    let mut counted: Vec<[u64; 2]> = Vec::new();
    for i in order {
        let [begin, end] = spans[i];
        let mut from = begin;
        own[i] = end - begin;
        while let Some([start, stop]) = counted.pop_if(|[_, stop]| *stop >= begin) {
            own[i] -= stop - start.max(begin);
            from = from.min(start);
        }
        counted.push([from, end]);
    }
    own
}

pub fn merge(times: &[PassTime]) -> Vec<PassTime> {
    let mut out: Vec<PassTime> = Vec::new();
    for t in times {
        match out.iter_mut().find(|o| o.label == t.label) {
            Some(o) => o.ms += t.ms,
            None => out.push(t.clone()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(features: impl Fn(wgpu::Features) -> wgpu::Features) -> (wgpu::Device, wgpu::Queue) {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: features(adapter.features()),
            ..Default::default()
        }))
        .unwrap()
    }

    #[test]
    fn a_device_without_timestamps_has_no_timer() {
        let (device, queue) = device(|_| wgpu::Features::empty());
        assert!(GpuTimer::when_supported(&device, &queue).is_none());
    }

    #[test]
    fn compute_passes_are_timed_up_to_the_query_limit() {
        let (device, queue) = device(|offered| offered & wgpu::Features::TIMESTAMP_QUERY);
        let Some(timer) = GpuTimer::when_supported(&device, &queue) else {
            eprintln!("no timestamps on this adapter");
            return;
        };
        for passes in [MAX_PASSES + 1, 3] {
            timer.begin_frame();
            let mut encoder = device.create_command_encoder(&Default::default());
            for pass in 1..=passes {
                encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: None,
                    timestamp_writes: timer.compute_writes("work"),
                });
                if pass % (MAX_PASSES / 8) == 0 {
                    let next = device.create_command_encoder(&Default::default());
                    queue.submit([std::mem::replace(&mut encoder, next).finish()]);
                }
            }
            timer.resolve(&mut encoder);
            queue.submit([encoder.finish()]);
            let times = timer.read(&device);
            assert_eq!(times.len() as u32, passes.min(MAX_PASSES));
            assert_eq!(timer.untimed.get(), passes - times.len() as u32);
            assert!(times.iter().all(|t| t.label == "work" && t.ms >= 0.0));
        }
    }

    #[test]
    fn time_shared_by_overlapping_passes_is_counted_once() {
        let apart = [[10, 20], [25, 40]];
        assert_eq!(unshared(&apart), [10, 15]);
        let nested = [[10, 50], [20, 30]];
        assert_eq!(unshared(&nested), [30, 10]);
        let same = [[10, 20], [10, 20]];
        assert_eq!(unshared(&same), [10, 0]);
        let bridged = [[10, 20], [30, 40], [15, 60]];
        assert_eq!(unshared(&bridged), [10, 10, 30]);
    }

    #[test]
    fn passes_recorded_on_an_m1_pro_add_up_to_the_time_they_cover() {
        let recorded = [
            [1197132391104000, 1197132410238125],
            [1197132391155875, 1197132411100083],
            [1197132391157666, 1197132411375750],
            [1197132391689666, 1197132412045541],
            [1197132392922916, 1197132412716125],
            [1197132393193041, 1197132412981625],
            [1197132393437208, 1197132418212291],
            [1197132393978083, 1197132418493000],
        ];
        let covered = recorded[7][1] - recorded[0][0];
        assert_eq!(unshared(&recorded).iter().sum::<u64>(), covered);
    }

    #[test]
    fn a_stamp_the_device_never_wrote_gives_no_time() {
        let spans = [[0, 0], [0, 50], [10, u64::MAX], [30, 20], [10, 30]];
        assert_eq!(unshared(&spans), [0, 0, 0, 0, 20]);
    }

    #[test]
    fn merge_sums_equal_labels_in_first_seen_order() {
        let times = [
            PassTime {
                label: "scene",
                ms: 1.0,
            },
            PassTime {
                label: "blur",
                ms: 0.5,
            },
            PassTime {
                label: "scene",
                ms: 2.0,
            },
        ];
        let m = merge(&times);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].label, "scene");
        assert_eq!(m[0].ms, 3.0);
        assert_eq!(m[1].label, "blur");
    }
}
