use super::cull::{Span, joined};
use super::hidden::Asked;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Paging {
    pub draws: u64,
    pub bytes: u64,
}

impl Paging {
    pub fn alone(limits: &wgpu::Limits, bytes: u64) -> Paging {
        let align = limits.min_uniform_buffer_offset_alignment as u64;
        Paging {
            draws: 1,
            bytes: bytes.next_multiple_of(align),
        }
    }

    pub fn merged(limits: &wgpu::Limits, bytes: u64) -> Paging {
        let draws = draws_a_page(limits, bytes);
        Paging {
            draws,
            bytes: draws * bytes,
        }
    }
}

pub(super) struct DrawTable {
    pub buffer: wgpu::Buffer,
    pub group: wgpu::BindGroup,
    pub pages: u64,
    pub paging: Paging,
}

fn draws_a_page(limits: &wgpu::Limits, bytes: u64) -> u64 {
    let widest = limits
        .max_uniform_buffer_binding_size
        .min(wgpu::Limits::default().max_uniform_buffer_binding_size);
    let align = limits.min_uniform_buffer_offset_alignment as u64;
    let step = (1..=align)
        .find(|n| (n * bytes).is_multiple_of(align))
        .unwrap_or(align);
    (widest / bytes / step * step).max(step)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Bound<'a> {
    pub pipeline: &'a wgpu::RenderPipeline,
    pub page: u32,
    pub material: Option<&'a wgpu::BindGroup>,
    pub vertices: &'a wgpu::Buffer,
    pub indices: Option<&'a wgpu::Buffer>,
}

pub(super) struct Recorder<'a, 'p, 'e> {
    pass: &'p mut wgpu::RenderPass<'e>,
    table: (&'a wgpu::BindGroup, u32),
    calls: &'a Cell<u32>,
    bound: Option<Bound<'a>>,
    material: Option<&'a wgpu::BindGroup>,
    waiting: Vec<Span>,
    instance: u32,
}

impl<'a, 'p, 'e> Recorder<'a, 'p, 'e> {
    pub fn new(
        pass: &'p mut wgpu::RenderPass<'e>,
        table: (&'a wgpu::BindGroup, u32),
        calls: &'a Cell<u32>,
    ) -> Self {
        Recorder {
            pass,
            table,
            calls,
            bound: None,
            material: None,
            waiting: Vec::new(),
            instance: 0,
        }
    }

    pub fn bind(&mut self, next: Bound<'a>) {
        if self.bound == Some(next) {
            return;
        }
        self.flush();
        let last = self.bound.replace(next);
        if last.map(|b| b.pipeline) != Some(next.pipeline) {
            self.pass.set_pipeline(next.pipeline);
        }
        if last.map(|b| b.page) != Some(next.page) {
            let (group, page_bytes) = self.table;
            self.pass
                .set_bind_group(1, group, &[next.page * page_bytes]);
        }
        if next.material.is_some() && self.material != next.material {
            self.material = next.material;
            self.pass.set_bind_group(2, next.material, &[]);
        }
        if last.map(|b| b.vertices) != Some(next.vertices) {
            self.pass.set_vertex_buffer(0, next.vertices.slice(..));
        }
        if let Some(indices) = next.indices
            && last.and_then(|b| b.indices) != Some(indices)
        {
            self.pass
                .set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        }
    }

    pub fn draw(&mut self, spans: &[Span], instance: u32) {
        if self.instance != instance {
            self.flush();
            self.instance = instance;
        }
        for span in spans {
            joined(&mut self.waiting, span.clone());
            if self.waiting.len() > 1 {
                let done = self.waiting.remove(0);
                self.record(&done);
            }
        }
    }

    pub fn draw_strokes(&mut self, count: u32) {
        self.flush();
        self.pass.draw(0..6, 0..count);
        self.calls.set(self.calls.get() + 1);
    }

    pub fn draw_asked(&mut self, asked: &Asked, question: usize, spans: &[Span]) {
        self.flush();
        asked.draw(self.pass, question, spans);
        self.calls.set(self.calls.get() + spans.len() as u32);
    }

    fn record(&mut self, span: &Span) {
        span.draw(self.pass, self.instance);
        self.calls.set(self.calls.get() + 1);
    }

    fn flush(&mut self) {
        if let Some(span) = self.waiting.pop() {
            self.record(&span);
        }
    }
}

impl Drop for Recorder<'_, '_, '_> {
    fn drop(&mut self) {
        self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_of_draws_fits_the_binding_and_starts_where_an_offset_may() {
        for binding in [16 << 10, 64 << 10, 128 << 20] {
            for align in [16, 32, 64, 256] {
                for bytes in [256, 320, 336] {
                    let limits = wgpu::Limits {
                        max_uniform_buffer_binding_size: binding,
                        min_uniform_buffer_offset_alignment: align,
                        ..Default::default()
                    };
                    let merged = Paging::merged(&limits, bytes);
                    assert_eq!(merged.bytes, merged.draws * bytes);
                    let alone = Paging::alone(&limits, bytes);
                    assert_eq!(alone.draws, 1);
                    for page in [merged.bytes, alone.bytes] {
                        assert!(page >= bytes && page <= binding.min(64 << 10));
                        assert!(page.is_multiple_of(align as u64));
                    }
                }
            }
        }
    }
}
