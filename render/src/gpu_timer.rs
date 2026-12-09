use std::cell::{Cell, RefCell};

pub const MAX_PASSES: u32 = 64;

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
    labels: RefCell<Vec<&'static str>>,
}

impl GpuTimer {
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
            labels: RefCell::new(Vec::new()),
        }
    }

    pub fn begin_frame(&self) {
        self.used.set(0);
        self.labels.borrow_mut().clear();
    }

    pub fn writes(&self, label: &'static str) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let n = self.used.get();
        if n >= MAX_PASSES {
            return None;
        }
        self.used.set(n + 1);
        self.labels.borrow_mut().push(label);
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(n * 2),
            end_of_pass_write_index: Some(n * 2 + 1),
        })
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
            let ticks: &[u64] = bytemuck::cast_slice(&data);
            let labels = self.labels.borrow();
            (0..n as usize)
                .map(|i| PassTime {
                    label: labels[i],
                    ms: ticks[i * 2 + 1].saturating_sub(ticks[i * 2]) as f32 * self.period_ns
                        / 1.0e6,
                })
                .collect()
        };
        self.read.unmap();
        out
    }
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
