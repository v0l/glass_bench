use glass_bench::layer_run::Report;
use serde_json::json;

pub fn print(report: &Report, as_json: bool) {
    if !as_json {
        for g in &report.globals {
            println!("global {} v{}", g.interface, g.version);
        }
        for o in &report.outputs {
            println!("output {o:?}");
        }
        for s in &report.surfaces {
            println!("surface {s:#?}");
        }
        return;
    }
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
}
