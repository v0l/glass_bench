mod common;

use std::fs;
use std::sync::Arc;
use std::time::Instant;

use glass_bench::bench::cli::{Action, Config, USAGE, parse};
use glass_bench::bench::json::Json;
use glass_bench::bench::report::{compare, html, text_report};
use glass_bench::bench::run::{Session, run_headless};
use glass_bench::{Gpu, Key, Painter, Renderer};

fn load(path: &str) -> Result<Json, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Json::parse(&text).map_err(|e| format!("{path}: {e}"))
}

struct Windowed {
    cfg: Config,
    session: Option<Session>,
    done: bool,
}

impl common::Demo for Windowed {
    fn key(&mut self, _key: Key) {}

    fn frame(&mut self, r: &mut Renderer, _dt: f32, w: f32, h: f32) -> Painter {
        let s = self.session.get_or_insert_with(|| {
            let adapter = r.gpu.adapter_name();
            Session::new(self.cfg.clone(), &adapter, w as u32, h as u32)
        });
        if s.is_finished() && !self.done {
            self.done = true;
            if let Some(s) = self.session.take() {
                match s.finish() {
                    Ok((json, csv)) => println!("{}\n{}", json.display(), csv.display()),
                    Err(e) => eprintln!("write failed: {e}"),
                }
            }
            std::process::exit(0);
        }
        s.begin(r)
    }

    fn after(&mut self, r: &mut Renderer, encode_ms: f32, present_ms: f32, total_ms: f32) {
        if let Some(s) = self.session.as_mut() {
            let _ = s.end(r, encode_ms, present_ms, total_ms);
        }
    }
}

fn run(cfg: Config) -> Result<(), String> {
    if cfg.headless {
        let mut r = Renderer::new(Arc::new(Gpu::headless().map_err(|e| e.to_string())?))
            .map_err(|e| e.to_string())?;
        let started = Instant::now();
        let (json, csv) = run_headless(cfg, &mut r).map_err(|e| e.to_string())?;
        println!("{}\n{}", json.display(), csv.display());
        println!("took {:.1} s", started.elapsed().as_secs_f32());
        let doc = load(&json.to_string_lossy())?;
        print!("{}", text_report(&doc));
        return Ok(());
    }
    common::run_window(Windowed {
        cfg,
        session: None,
        done: false,
    });
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = parse(&args).and_then(|a| match a {
        Action::Help => {
            println!("{USAGE}");
            Ok(())
        }
        Action::Run(cfg) => run(cfg),
        Action::Report(files) => {
            let a = load(&files[0])?;
            if files.len() == 2 {
                print!("{}", compare(&a, &load(&files[1])?));
            } else {
                print!("{}", text_report(&a));
            }
            Ok(())
        }
        Action::Html(file, out) => {
            let doc = load(&file)?;
            let out = out.unwrap_or_else(|| file.replace(".json", ".html"));
            fs::write(&out, html(&doc)).map_err(|e| e.to_string())?;
            println!("{out}");
            Ok(())
        }
    });
    if let Err(e) = result {
        eprintln!("{e}\n{USAGE}");
        std::process::exit(2);
    }
}
