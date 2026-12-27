#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod common {
    pub mod layer_args;
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn main() -> anyhow::Result<()> {
    use common::layer_args::{Args, USAGE};
    use glass_bench::layer_run::{self, Report};
    use serde_json::json;

    env_logger::init();
    let Some(args) = Args::parse(std::env::args().skip(1)) else {
        eprintln!("layer_probe {USAGE} [--json]");
        std::process::exit(2);
    };
    let json = args.json;
    let report: Report = layer_run::probe(args.layer(), args.options("glass_bench probe"))?;
    if json {
        let value = json!({
            "globals": report.globals.iter().map(|g| json!({
                "interface": g.interface, "version": g.version,
            })).collect::<Vec<_>>(),
            "outputs": report.outputs.iter().map(|o| json!({
                "name": o.name, "description": o.description, "logical": o.logical,
                "mode": o.mode, "refresh_mhz": o.refresh_mhz, "scale": o.scale,
            })).collect::<Vec<_>>(),
            "surfaces": report.surfaces.iter().map(|s| json!({
                "output": s.output, "logical": s.logical, "scale": s.scale,
                "buffer": s.buffer, "format": format!("{:?}", s.format),
                "present_mode": format!("{:?}", s.present_mode),
                "alpha_mode": format!("{:?}", s.alpha_mode), "adapter": s.adapter,
                "translucent": s.translucent,
                "keyboard": format!("{:?}", s.keyboard),
                "exclusive_zone": s.exclusive_zone, "frames": s.frames,
                "rejected": s.rejected,
            })).collect::<Vec<_>>(),
        });
        println!("{value}");
    } else {
        for g in &report.globals {
            println!("global {} v{}", g.interface, g.version);
        }
        for o in &report.outputs {
            println!("output {o:?}");
        }
        for s in &report.surfaces {
            println!("surface {s:#?}");
        }
    }
    if report.surfaces.iter().all(|s| s.frames == 0) {
        anyhow::bail!("no surface drew a frame");
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
fn main() {}
