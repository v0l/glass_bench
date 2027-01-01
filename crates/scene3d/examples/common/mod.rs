use glasswork_3d::gpu_timer::merge;
use glasswork_3d::{Effects, FORMAT, Material, PassTime, Renderer3d, Viewer};
use serde_json::{Value, json};
use std::fmt::Write;

const CANNOT_TIME: i32 = 3;

struct Run {
    size: [u32; 2],
    quality: String,
    frames: usize,
    gpu: f64,
    slow: f64,
    cpu: f64,
    wall: f64,
    passes: Vec<(&'static str, f64)>,
}

pub struct Report {
    adapter: String,
    scene: String,
    timestamps: bool,
    runs: Vec<Run>,
}

impl Report {
    pub fn new(adapter: &str, scene: &str, renderer: &mut Renderer3d) -> Report {
        renderer.set_pass_profiling(true);
        Report {
            adapter: adapter.into(),
            scene: scene.into(),
            timestamps: renderer.pass_profiling(),
            runs: Vec::new(),
        }
    }

    pub fn time<M: Material>(
        &mut self,
        device: &wgpu::Device,
        renderer: &mut Renderer3d,
        size: [u32; 2],
        quality: &str,
        frames: usize,
        mut viewer: impl FnMut(usize) -> Viewer<M>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if !self.timestamps {
            return Ok(());
        }
        let target = timed_target(device, size);
        let (mut whole, mut cpu, mut wall) = (Vec::new(), Vec::new(), Vec::new());
        let mut spent: Vec<(&'static str, Vec<f64>)> = Vec::new();
        for frame in 0..frames * 2 {
            let viewer = viewer(frame);
            let began = std::time::Instant::now();
            renderer.render(&viewer, &target, size)?;
            let took = began.elapsed().as_secs_f64() * 1.0e3;
            let times = renderer.pass_times();
            let finished = began.elapsed().as_secs_f64() * 1.0e3;
            if frame < frames {
                continue;
            }
            cpu.push(took);
            wall.push(finished);
            whole.push(total(&times));
            for PassTime { label, ms } in merge(&times) {
                match spent.iter_mut().find(|(known, _)| *known == label) {
                    Some((_, times)) => times.push(ms as f64),
                    None => spent.push((label, vec![ms as f64])),
                }
            }
        }
        whole.sort_by(f64::total_cmp);
        self.runs.push(Run {
            size,
            quality: quality.into(),
            frames,
            gpu: whole[whole.len() / 2],
            slow: whole[whole.len() * 95 / 100],
            cpu: median(cpu),
            wall: median(wall),
            passes: spent.into_iter().map(|(l, t)| (l, median(t))).collect(),
        });
        Ok(())
    }

    pub fn text(&self) -> String {
        let mut out = format!("adapter: {}\nscene: {}\n", self.adapter, self.scene);
        if !self.timestamps {
            out += "this adapter cannot time passes: it has no timestamp queries\n";
        }
        for run in &self.runs {
            let [width, height] = run.size;
            let _ = writeln!(
                out,
                "{width}x{height} {}: gpu {:.3} ms, p95 {:.3} ms, cpu {:.3} ms, wall {:.3} ms, {} frames",
                run.quality, run.gpu, run.slow, run.cpu, run.wall, run.frames
            );
            for (label, ms) in &run.passes {
                let _ = writeln!(out, "  {label:30} {ms:.3} ms");
            }
        }
        out
    }

    pub fn json(&self) -> Value {
        let runs = self.runs.iter().map(|run| {
            let passes = run.passes.iter();
            let passes = passes.map(|(label, ms)| json!({ "label": label, "ms": ms }));
            json!({
                "width": run.size[0],
                "height": run.size[1],
                "quality": run.quality,
                "frames": run.frames,
                "gpu_ms": run.gpu,
                "gpu_p95_ms": run.slow,
                "cpu_ms": run.cpu,
                "wall_ms": run.wall,
                "passes": passes.collect::<Vec<_>>(),
            })
        });
        json!({
            "adapter": self.adapter,
            "scene": self.scene,
            "timestamps": self.timestamps,
            "runs": runs.collect::<Vec<_>>(),
        })
    }

    pub fn shown(&self, as_json: bool) -> String {
        if as_json {
            format!("{:#}\n", self.json())
        } else {
            self.text()
        }
    }

    pub fn exit_code(&self) -> i32 {
        if self.timestamps { 0 } else { CANNOT_TIME }
    }
}

pub fn total(times: &[PassTime]) -> f64 {
    times.iter().map(|t| t.ms as f64).sum()
}

pub fn quality(name: &str) -> Result<Effects, String> {
    if name == "none" {
        return Ok(Effects::NONE);
    }
    let level = Effects::LEVELS.iter().find(|(level, _)| *level == name);
    Ok(level.ok_or(format!("no quality {name:?}"))?.1)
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

pub fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}
