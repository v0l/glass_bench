use std::path::PathBuf;

use glass_bench_render::Quality;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenarioKind {
    Widgets,
    Scroll,
    Tabs,
    Fx,
    Images,
    Ramp,
    Demo,
}

impl ScenarioKind {
    pub const ALL: [ScenarioKind; 7] = [
        ScenarioKind::Widgets,
        ScenarioKind::Scroll,
        ScenarioKind::Tabs,
        ScenarioKind::Fx,
        ScenarioKind::Images,
        ScenarioKind::Ramp,
        ScenarioKind::Demo,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ScenarioKind::Widgets => "widgets",
            ScenarioKind::Scroll => "scroll",
            ScenarioKind::Tabs => "tabs",
            ScenarioKind::Fx => "fx",
            ScenarioKind::Images => "images",
            ScenarioKind::Ramp => "ramp",
            ScenarioKind::Demo => "demo",
        }
    }

    pub fn parse(s: &str) -> Option<ScenarioKind> {
        Self::ALL.into_iter().find(|k| k.name() == s)
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub scenario: ScenarioKind,
    pub headless: bool,
    pub width: u32,
    pub height: u32,
    pub hz: f32,
    pub quality: Option<Quality>,
    pub cycle_quality: bool,
    pub seconds: f32,
    pub soak_minutes: f32,
    pub out: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            scenario: ScenarioKind::Widgets,
            headless: false,
            width: 1920,
            height: 1080,
            hz: 60.0,
            quality: None,
            cycle_quality: false,
            seconds: 10.0,
            soak_minutes: 0.0,
            out: PathBuf::from("out/bench"),
        }
    }
}

#[derive(Debug)]
pub enum Action {
    Run(Config),
    Report(Vec<String>),
    Html(String, Option<String>),
    Help,
}

pub const USAGE: &str = "usage:
  bench [--scenario widgets|scroll|tabs|fx|images|ramp|demo] [--headless] [--size WxH]
        [--hz N] [--quality auto|high|medium|low] [--seconds N] [--soak MINUTES] [--out DIR]
  bench report FILE [FILE2]
  bench html FILE [OUT.html]";

fn size(v: &str) -> Result<(u32, u32), String> {
    let (w, h) = v.split_once('x').ok_or("size is WxH")?;
    let w: u32 = w.parse().map_err(|_| "bad width")?;
    let h: u32 = h.parse().map_err(|_| "bad height")?;
    if w == 0 || h == 0 {
        return Err("size must be above zero".into());
    }
    Ok((w, h))
}

pub fn parse(args: &[String]) -> Result<Action, String> {
    match args.first().map(String::as_str) {
        Some("report") => {
            return match args.len() {
                2 | 3 => Ok(Action::Report(args[1..].to_vec())),
                _ => Err("report takes one or two files".into()),
            };
        }
        Some("html") => {
            return match args.len() {
                2 => Ok(Action::Html(args[1].clone(), None)),
                3 => Ok(Action::Html(args[1].clone(), Some(args[2].clone()))),
                _ => Err("html takes a file and an optional output".into()),
            };
        }
        Some("--help" | "-h") => return Ok(Action::Help),
        _ => {}
    }
    let mut c = Config::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "--headless" => c.headless = true,
            "--window" => c.headless = false,
            "--scenario" => {
                let v = value("--scenario")?;
                c.scenario = ScenarioKind::parse(&v).ok_or(format!("unknown scenario {v}"))?;
            }
            "--size" => (c.width, c.height) = size(&value("--size")?)?,
            "--hz" => {
                c.hz = value("--hz")?.parse().map_err(|_| "bad hz")?;
                if c.hz < 1.0 {
                    return Err("hz must be at least 1".into());
                }
            }
            "--quality" => {
                c.cycle_quality = false;
                c.quality = match value("--quality")?.as_str() {
                    "auto" => None,
                    "all" => {
                        c.cycle_quality = true;
                        None
                    }
                    "high" => Some(Quality::High),
                    "medium" => Some(Quality::Medium),
                    "low" => Some(Quality::Low),
                    v => return Err(format!("unknown quality {v}")),
                }
            }
            "--seconds" => c.seconds = value("--seconds")?.parse().map_err(|_| "bad seconds")?,
            "--soak" => c.soak_minutes = value("--soak")?.parse().map_err(|_| "bad soak")?,
            "--out" => c.out = PathBuf::from(value("--out")?),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(Action::Run(c))
}
