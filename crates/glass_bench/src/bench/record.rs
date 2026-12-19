use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use super::json::Json;
use super::stats::Dist;
use super::sys::{Sample, SysReader};

pub const CSV_HEADER: &str = "index,t,build_ms,encode_ms,present_ms,total_ms,quads,glyphs,draws,blur_passes,quality,phase,step,upload_bytes,tex_bytes,tex_count,scene";

#[derive(Clone, Copy, Debug)]
pub struct FrameRecord {
    pub index: u64,
    pub t: f32,
    pub build_ms: f32,
    pub encode_ms: f32,
    pub present_ms: f32,
    pub total_ms: f32,
    pub quads: usize,
    pub glyphs: usize,
    pub draws: usize,
    pub blur_passes: usize,
    pub quality: &'static str,
    pub phase: &'static str,
    pub scene: &'static str,
    pub step: usize,
    pub upload_bytes: u64,
    pub tex_bytes: u64,
    pub tex_count: usize,
}

impl FrameRecord {
    fn csv(&self) -> String {
        format!(
            "{},{:.4},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{},{},{},{},{},{},{}",
            self.index,
            self.t,
            self.build_ms,
            self.encode_ms,
            self.present_ms,
            self.total_ms,
            self.quads,
            self.glyphs,
            self.draws,
            self.blur_passes,
            self.quality,
            self.phase,
            self.step,
            self.upload_bytes,
            self.tex_bytes,
            self.tex_count,
            self.scene
        )
    }
}

#[derive(Default)]
struct Second {
    frames: Vec<f32>,
    quads: f64,
    glyphs: f64,
    blur: f64,
    upload: u64,
    tex_bytes: u64,
    tex_count: usize,
    quality: &'static str,
    phase: &'static str,
    step: usize,
}

pub struct Recorder {
    json_path: PathBuf,
    csv_path: PathBuf,
    csv: BufWriter<File>,
    meta: Json,
    interval_ms: f32,
    sys: SysReader,
    seen: [bool; 4],
    totals: Vec<f32>,
    by_level: Vec<(&'static str, Vec<f32>)>,
    by_scene: Vec<(&'static str, Vec<f32>)>,
    seconds: Vec<Json>,
    current: Second,
    current_second: u64,
    checkpoint_every: f32,
    last_checkpoint: f32,
}

impl Recorder {
    pub fn new(dir: &Path, stem: &str, meta: Json, interval_ms: f32, sys: SysReader) -> Recorder {
        let _ = fs::create_dir_all(dir);
        let csv_path = dir.join(format!("{stem}.csv"));
        let file = File::create(&csv_path).expect("create csv");
        let mut csv = BufWriter::new(file);
        let _ = writeln!(csv, "{CSV_HEADER}");
        Recorder {
            json_path: dir.join(format!("{stem}.json")),
            csv_path,
            csv,
            meta,
            interval_ms,
            sys,
            seen: [false; 4],
            totals: Vec::new(),
            by_level: Vec::new(),
            by_scene: Vec::new(),
            seconds: Vec::new(),
            current: Second::default(),
            current_second: 0,
            checkpoint_every: 10.0,
            last_checkpoint: 0.0,
        }
    }

    pub fn set_checkpoint_every(&mut self, seconds: f32) {
        self.checkpoint_every = seconds;
    }

    pub fn frame_count(&self) -> usize {
        self.totals.len()
    }

    pub fn push(&mut self, f: FrameRecord) -> io::Result<()> {
        let second = f.t.max(0.0) as u64;
        if second != self.current_second {
            self.close_second();
            self.current_second = second;
        }
        writeln!(self.csv, "{}", f.csv())?;
        self.totals.push(f.total_ms);
        match self.by_level.iter_mut().find(|(q, _)| *q == f.quality) {
            Some((_, v)) => v.push(f.total_ms),
            None => self.by_level.push((f.quality, vec![f.total_ms])),
        }
        if !f.scene.is_empty() {
            match self.by_scene.iter_mut().find(|(n, _)| *n == f.scene) {
                Some((_, v)) => v.push(f.total_ms),
                None => self.by_scene.push((f.scene, vec![f.total_ms])),
            }
        }
        let s = &mut self.current;
        s.frames.push(f.total_ms);
        s.quads += f.quads as f64;
        s.glyphs += f.glyphs as f64;
        s.blur += f.blur_passes as f64;
        s.upload += f.upload_bytes;
        s.tex_bytes = f.tex_bytes;
        s.tex_count = f.tex_count;
        s.quality = f.quality;
        s.phase = f.phase;
        s.step = f.step;
        if f.t - self.last_checkpoint >= self.checkpoint_every {
            self.last_checkpoint = f.t;
            self.checkpoint(false, vec![])?;
        }
        Ok(())
    }

    fn close_second(&mut self) {
        let s = std::mem::take(&mut self.current);
        if s.frames.is_empty() {
            return;
        }
        let n = s.frames.len() as f64;
        let d = Dist::of(&s.frames, self.interval_ms);
        let sample: Sample = self.sys.read();
        for (i, present) in [
            sample.cpu_pct.is_some(),
            sample.temp_c.is_some(),
            sample.clock_mhz.is_some(),
            sample.gpu_busy.is_some(),
        ]
        .into_iter()
        .enumerate()
        {
            self.seen[i] |= present;
        }
        self.seconds.push(Json::obj(vec![
            ("second", Json::num(self.current_second as f64)),
            ("fps", Json::num(n)),
            ("frame_ms", d.to_json()),
            ("quads", Json::num(s.quads / n)),
            ("glyphs", Json::num(s.glyphs / n)),
            ("blur_passes", Json::num(s.blur / n)),
            ("upload_bytes", Json::num(s.upload as f64)),
            ("tex_bytes", Json::num(s.tex_bytes as f64)),
            ("tex_count", Json::num(s.tex_count as f64)),
            ("quality", Json::Str(s.quality.to_string())),
            ("phase", Json::Str(s.phase.to_string())),
            ("step", Json::num(s.step as f64)),
            ("sys", sample.to_json()),
        ]));
    }

    fn document(&self, complete: bool, extra: Vec<(&str, Json)>) -> Json {
        let mut doc = self.meta.clone();
        doc.set("complete", Json::Bool(complete));
        doc.set("frames", Json::num(self.totals.len() as f64));
        doc.set(
            "overall",
            Dist::of(&self.totals, self.interval_ms).to_json(),
        );
        doc.set(
            "levels",
            Json::Arr(
                self.by_level
                    .iter()
                    .map(|(q, v)| {
                        let mut j = Dist::of(v, self.interval_ms).to_json();
                        j.set("quality", Json::Str(q.to_string()));
                        j
                    })
                    .collect(),
            ),
        );
        doc.set(
            "scenes",
            Json::Arr(
                self.by_scene
                    .iter()
                    .map(|(n, v)| {
                        let mut j = Dist::of(v, self.interval_ms).to_json();
                        j.set("scene", Json::Str(n.to_string()));
                        j
                    })
                    .collect(),
            ),
        );
        doc.set("seconds", Json::Arr(self.seconds.clone()));
        let names = ["cpu", "temp", "clock", "gpu_busy"];
        let missing: Vec<Json> = names
            .iter()
            .zip(self.seen)
            .filter(|(_, seen)| !seen)
            .map(|(n, _)| Json::Str(n.to_string()))
            .collect();
        doc.set(
            "system",
            Json::obj(vec![
                ("not_read", Json::Arr(missing)),
                (
                    "note",
                    Json::Str(
                        "counters listed in not_read were not readable, they are not zero".into(),
                    ),
                ),
            ]),
        );
        for (k, v) in extra {
            doc.set(k, v);
        }
        doc
    }

    fn checkpoint(&mut self, complete: bool, extra: Vec<(&str, Json)>) -> io::Result<()> {
        self.csv.flush()?;
        let doc = self.document(complete, extra);
        let tmp = self.json_path.with_extension("json.tmp");
        fs::write(&tmp, doc.to_string())?;
        fs::rename(&tmp, &self.json_path)
    }

    pub fn finish(mut self, extra: Vec<(&str, Json)>) -> io::Result<(PathBuf, PathBuf)> {
        self.close_second();
        self.checkpoint(true, extra)?;
        Ok((self.json_path.clone(), self.csv_path.clone()))
    }
}
