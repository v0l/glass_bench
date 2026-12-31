use glasswork_3d::{FORMAT, Material, Renderer3d, Viewer};
use std::sync::{Arc, Mutex};

const MOST_MARKS: u32 = 64;

pub struct Passes {
    queries: wgpu::QuerySet,
    labels: Arc<Mutex<Vec<&'static str>>>,
    period: f64,
}

impl Passes {
    pub fn features() -> wgpu::Features {
        wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
    }

    pub fn watch(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: &mut Renderer3d,
    ) -> Option<Passes> {
        if !device.features().contains(Passes::features()) {
            return None;
        }
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("passes"),
            ty: wgpu::QueryType::Timestamp,
            count: MOST_MARKS,
        });
        let labels = Arc::new(Mutex::new(Vec::new()));
        let (set, seen) = (queries.clone(), labels.clone());
        renderer.mark_passes(Some(Arc::new(move |encoder, label| {
            let mut seen = seen.lock().expect("labels");
            if seen.len() < MOST_MARKS as usize {
                encoder.write_timestamp(&set, seen.len() as u32);
                seen.push(label);
            }
        })));
        Some(Passes {
            queries,
            labels,
            period: queue.get_timestamp_period() as f64,
        })
    }

    pub fn frame(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Vec<(&'static str, f64)>, Box<dyn std::error::Error>> {
        let labels = std::mem::take(&mut *self.labels.lock().expect("labels"));
        let bytes = labels.len() as u64 * wgpu::QUERY_SIZE as u64;
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("passes"),
                size: bytes,
                usage,
                mapped_at_creation: false,
            })
        };
        let resolved = buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC);
        let read = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.resolve_query_set(&self.queries, 0..labels.len() as u32, &resolved, 0);
        encoder.copy_buffer_to_buffer(&resolved, 0, &read, 0, bytes);
        queue.submit([encoder.finish()]);
        let ticks = ticks(device, &read)?;
        let mut spent: Vec<(&'static str, f64)> = Vec::new();
        for (label, pair) in labels.iter().skip(1).zip(ticks.windows(2)) {
            let took = pair[1].saturating_sub(pair[0]) as f64 * self.period / 1.0e6;
            match spent.iter_mut().find(|(known, _)| known == label) {
                Some((_, sum)) => *sum += took,
                None => spent.push((label, took)),
            }
        }
        Ok(spent)
    }
}

pub fn print_passes<M: Material>(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    renderer: &mut Renderer3d,
    size @ [width, height]: [u32; 2],
    name: &str,
    frames: usize,
    mut viewer: impl FnMut(usize) -> Viewer<M>,
) -> Result<(), Box<dyn std::error::Error>> {
    let target = timed_target(device, size);
    renderer.render_rgba(&viewer(0), size[0], size[1])?;
    let passes = Passes::watch(device, queue, renderer).ok_or("this GPU has no timestamps")?;
    let (mut whole, mut cpu) = (Vec::new(), Vec::new());
    let mut spent: Vec<(&'static str, Vec<f64>)> = Vec::new();
    for frame in 0..frames * 2 {
        let viewer = viewer(frame);
        let began = std::time::Instant::now();
        renderer.render(&viewer, &target, size)?;
        let took = began.elapsed().as_secs_f64() * 1.0e3;
        let each = passes.frame(device, queue)?;
        if frame < frames {
            continue;
        }
        cpu.push(took);
        whole.push(each.iter().map(|(_, took)| took).sum());
        for (label, took) in each {
            match spent.iter_mut().find(|(known, _)| *known == label) {
                Some((_, times)) => times.push(took),
                None => spent.push((label, vec![took])),
            }
        }
    }
    renderer.mark_passes(None);
    whole.sort_by(f64::total_cmp);
    println!(
        "{width}x{height} {name}: gpu {:.3} ms, p95 {:.3} ms, cpu {:.3} ms, {} frames",
        whole[whole.len() / 2],
        whole[whole.len() * 95 / 100],
        median(cpu),
        whole.len()
    );
    for (label, times) in spent {
        println!("  {label:30} {:.3} ms", median(times));
    }
    Ok(())
}

pub fn timed_target(device: &wgpu::Device, [width, height]: [u32; 2]) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("timed"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

fn ticks(
    device: &wgpu::Device,
    read: &wgpu::Buffer,
) -> Result<Vec<u64>, Box<dyn std::error::Error>> {
    read.slice(..).map_async(wgpu::MapMode::Read, |_| ());
    device.poll(wgpu::PollType::wait_indefinitely())?;
    let view = read.slice(..).get_mapped_range()?;
    let words = view.as_chunks::<8>().0.iter();
    Ok(words.map(|b| u64::from_le_bytes(*b)).collect())
}

pub fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}
