use std::fs;
use std::path::{Path, PathBuf};

use super::json::Json;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    pub cpu_pct: Option<Vec<f32>>,
    pub temp_c: Option<f32>,
    pub clock_mhz: Option<Vec<f32>>,
    pub gpu_busy: Option<f32>,
}

impl Sample {
    pub fn not_read(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.cpu_pct.is_none() {
            out.push("cpu");
        }
        if self.temp_c.is_none() {
            out.push("temp");
        }
        if self.clock_mhz.is_none() {
            out.push("clock");
        }
        if self.gpu_busy.is_none() {
            out.push("gpu_busy");
        }
        out
    }

    pub fn to_json(&self) -> Json {
        let list = |v: &Option<Vec<f32>>| match v {
            Some(v) => Json::Arr(v.iter().map(|x| Json::num(*x)).collect()),
            None => Json::Null,
        };
        Json::obj(vec![
            ("cpu_pct", list(&self.cpu_pct)),
            ("temp_c", Json::opt(self.temp_c.map(f64::from))),
            ("clock_mhz", list(&self.clock_mhz)),
            ("gpu_busy", Json::opt(self.gpu_busy.map(f64::from))),
        ])
    }
}

pub struct SysReader {
    root: PathBuf,
    previous: Option<Vec<(u64, u64)>>,
}

impl SysReader {
    pub fn new(root: &Path) -> SysReader {
        SysReader {
            root: root.to_path_buf(),
            previous: None,
        }
    }

    pub fn host() -> SysReader {
        SysReader::new(Path::new("/"))
    }

    fn text(&self, rel: &str) -> Option<String> {
        fs::read_to_string(self.root.join(rel)).ok()
    }

    fn cores(&self) -> Option<Vec<(u64, u64)>> {
        let stat = self.text("proc/stat")?;
        let mut out = Vec::new();
        for line in stat.lines() {
            let mut it = line.split_whitespace();
            let Some(name) = it.next() else { continue };
            if !name.starts_with("cpu") || name == "cpu" {
                continue;
            }
            let v: Vec<u64> = it.filter_map(|x| x.parse().ok()).collect();
            if v.len() < 4 {
                continue;
            }
            let idle = v[3] + v.get(4).copied().unwrap_or(0);
            let total: u64 = v.iter().take(8).sum();
            out.push((total - idle.min(total), total));
        }
        (!out.is_empty()).then_some(out)
    }

    fn temperature(&self) -> Option<f32> {
        let dir = fs::read_dir(self.root.join("sys/class/thermal")).ok()?;
        dir.filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("thermal_zone"))
            .filter_map(|e| fs::read_to_string(e.path().join("temp")).ok())
            .filter_map(|t| t.trim().parse::<f32>().ok())
            .map(|m| m / 1000.0)
            .reduce(f32::max)
    }

    fn clocks(&self) -> Option<Vec<f32>> {
        let dir = fs::read_dir(self.root.join("sys/devices/system/cpu")).ok()?;
        let mut cores: Vec<(usize, f32)> = dir
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let n: usize = name.strip_prefix("cpu")?.parse().ok()?;
                let khz = fs::read_to_string(e.path().join("cpufreq/scaling_cur_freq")).ok()?;
                Some((n, khz.trim().parse::<f32>().ok()? / 1000.0))
            })
            .collect();
        cores.sort_by_key(|c| c.0);
        (!cores.is_empty()).then(|| cores.into_iter().map(|c| c.1).collect())
    }

    fn gpu(&self) -> Option<f32> {
        let dir = fs::read_dir(self.root.join("sys/class/drm")).ok()?;
        dir.filter_map(|e| e.ok())
            .filter_map(|e| fs::read_to_string(e.path().join("device/gpu_busy_percent")).ok())
            .find_map(|t| t.trim().parse().ok())
    }

    pub fn read(&mut self) -> Sample {
        let now = self.cores();
        let cpu_pct = match (&self.previous, &now) {
            (Some(prev), Some(now)) if prev.len() == now.len() => Some(
                prev.iter()
                    .zip(now)
                    .map(|(a, b)| {
                        let total = b.1.saturating_sub(a.1);
                        if total == 0 {
                            0.0
                        } else {
                            100.0 * b.0.saturating_sub(a.0) as f32 / total as f32
                        }
                    })
                    .collect(),
            ),
            _ => None,
        };
        self.previous = now;
        Sample {
            cpu_pct,
            temp_c: self.temperature(),
            clock_mhz: self.clocks(),
            gpu_busy: self.gpu(),
        }
    }
}
