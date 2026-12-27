#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod common {
    pub mod layer_args;
    pub mod wayland_report;
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn main() -> anyhow::Result<()> {
    use common::layer_args::{Args, USAGE};
    use glass_bench::layer_run::{self, Report};

    env_logger::init();
    let Some(args) = Args::parse(std::env::args().skip(1)) else {
        eprintln!("layer_probe {USAGE} [--json]");
        std::process::exit(2);
    };
    let json = args.json;
    let report: Report = layer_run::probe(args.layer(), args.options("glass_bench probe"))?;
    common::wayland_report::print(&report, json);
    if report.surfaces.iter().all(|s| s.frames == 0) {
        anyhow::bail!("no surface drew a frame");
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
fn main() {}
