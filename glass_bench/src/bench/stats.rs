use super::json::Json;

pub fn percentile(values: &[f32], p: f64) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let rank = ((p * v.len() as f64) - 1e-9).ceil().max(1.0) as usize;
    v[rank.min(v.len()) - 1]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dist {
    pub n: usize,
    pub mean: f32,
    pub p50: f32,
    pub p95: f32,
    pub p99: f32,
    pub max: f32,
    pub over: f32,
}

impl Dist {
    pub fn of(values: &[f32], interval_ms: f32) -> Dist {
        let n = values.len();
        if n == 0 {
            return Dist {
                n: 0,
                mean: 0.0,
                p50: 0.0,
                p95: 0.0,
                p99: 0.0,
                max: 0.0,
                over: 0.0,
            };
        }
        let over = values.iter().filter(|v| **v > interval_ms).count();
        Dist {
            n,
            mean: values.iter().sum::<f32>() / n as f32,
            p50: percentile(values, 0.5),
            p95: percentile(values, 0.95),
            p99: percentile(values, 0.99),
            max: values.iter().copied().fold(0.0, f32::max),
            over: over as f32 / n as f32,
        }
    }

    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("n", Json::num(self.n as f64)),
            ("mean", Json::num(self.mean)),
            ("p50", Json::num(self.p50)),
            ("p95", Json::num(self.p95)),
            ("p99", Json::num(self.p99)),
            ("max", Json::num(self.max)),
            ("over", Json::num(self.over)),
        ])
    }

    pub fn from_json(j: &Json) -> Option<Dist> {
        Some(Dist {
            n: j.f("n")? as usize,
            mean: j.f("mean")? as f32,
            p50: j.f("p50")? as f32,
            p95: j.f("p95")? as f32,
            p99: j.f("p99")? as f32,
            max: j.f("max")? as f32,
            over: j.f("over")? as f32,
        })
    }
}
