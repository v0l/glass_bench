use std::fmt::Write;

use super::json::Json;

fn ms(j: &Json, path: &[&str], key: &str) -> Option<f64> {
    let mut cur = j;
    for p in path {
        cur = cur.get(p)?;
    }
    cur.f(key)
}

fn line(label: &str, j: &Json) -> String {
    let g = |k| ms(j, &[], k).unwrap_or(0.0);
    format!(
        "{label:<10} n {:>7}  mean {:>7.2}  p50 {:>7.2}  p95 {:>7.2}  p99 {:>7.2}  max {:>8.2}  over {:>5.1}%",
        g("n") as u64,
        g("mean"),
        g("p50"),
        g("p95"),
        g("p99"),
        g("max"),
        g("over") * 100.0
    )
}

fn fps(ms: f64) -> f64 {
    if ms > 0.0 { 1000.0 / ms } else { 0.0 }
}

fn scene_line(s: &Json) -> String {
    let g = |k| s.f(k).unwrap_or(0.0);
    format!(
        "{:<10} frames {:>6}  avg {:>7.1} fps  1% low {:>7.1} fps  p50 {:>7.2} ms  p99 {:>7.2} ms",
        s.s("scene").unwrap_or("?"),
        g("n") as u64,
        fps(g("mean")),
        fps(g("p99")),
        g("p50"),
        g("p99")
    )
}

fn head(doc: &Json) -> String {
    format!(
        "{} on {} at {}x{}, {} Hz (interval {:.2} ms), quality {}",
        doc.s("scenario").unwrap_or("?"),
        doc.s("adapter").unwrap_or("?"),
        doc.f("width").unwrap_or(0.0),
        doc.f("height").unwrap_or(0.0),
        doc.f("hz").unwrap_or(0.0),
        doc.f("interval_ms").unwrap_or(0.0),
        doc.s("quality").unwrap_or("?"),
    )
}

fn step_text(label: &str, step: Option<&Json>) -> String {
    match step {
        Some(s) if !matches!(s, Json::Null) => format!(
            "{label}: step {} with {} quads, {} glyphs, {} panels, {} textures, p95 {:.2} ms",
            s.f("index").unwrap_or(0.0),
            s.f("quads").unwrap_or(0.0),
            s.f("glyphs").unwrap_or(0.0),
            s.f("panels").unwrap_or(0.0),
            s.f("textures").unwrap_or(0.0),
            s.f("p95").unwrap_or(0.0)
        ),
        _ => format!("{label}: none"),
    }
}

pub fn text_report(doc: &Json) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}", head(doc));
    let complete = doc.get("complete") == Some(&Json::Bool(true));
    let _ = writeln!(
        out,
        "{} frames, run {}",
        doc.f("frames").unwrap_or(0.0),
        if complete { "complete" } else { "cut short" }
    );
    if let Some(o) = doc.get("overall") {
        let _ = writeln!(out, "{}", line("overall", o));
    }
    for l in doc.get("levels").and_then(Json::as_arr).unwrap_or(&[]) {
        let _ = writeln!(out, "{}", line(l.s("quality").unwrap_or("?"), l));
    }
    for s in doc.get("scenes").and_then(Json::as_arr).unwrap_or(&[]) {
        let _ = writeln!(out, "{}", scene_line(s));
    }
    if let Some(r) = doc.get("ramp") {
        let _ = writeln!(out, "{}", step_text("sustained load", r.get("sustained")));
        let _ = writeln!(out, "{}", step_text("first miss", r.get("first_miss")));
    }
    if let Some(n) = doc.get("system").and_then(|s| s.get("not_read")) {
        let names: Vec<&str> = n
            .as_arr()
            .unwrap_or(&[])
            .iter()
            .filter_map(Json::as_str)
            .collect();
        if !names.is_empty() {
            let _ = writeln!(out, "not read: {}", names.join(", "));
        }
    }
    out
}

fn delta(a: f64, b: f64) -> String {
    if a.abs() < 1e-9 {
        "n/a".into()
    } else {
        format!("{:+.1}%", (b - a) / a * 100.0)
    }
}

pub fn compare(a: &Json, b: &Json) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "A {}", head(a));
    let _ = writeln!(out, "B {}", head(b));
    let _ = writeln!(out, "{:<8}{:>10}{:>10}{:>10}", "metric", "A", "B", "spread");
    for key in ["mean", "p50", "p95", "p99", "max", "over"] {
        let x = ms(a, &["overall"], key).unwrap_or(0.0);
        let y = ms(b, &["overall"], key).unwrap_or(0.0);
        let _ = writeln!(out, "{key:<8}{x:>10.2}{y:>10.2}{:>10}", delta(x, y));
    }
    let sa = a
        .get("ramp")
        .and_then(|r| r.get("sustained"))
        .and_then(|s| s.f("index"));
    let sb = b
        .get("ramp")
        .and_then(|r| r.get("sustained"))
        .and_then(|s| s.f("index"));
    if sa.is_some() || sb.is_some() {
        let show = |v: Option<f64>| v.map(|v| format!("{v}")).unwrap_or("none".into());
        let _ = writeln!(out, "{:<8}{:>10}{:>10}", "sustained", show(sa), show(sb));
    }
    out
}

const W: f64 = 960.0;
const H: f64 = 220.0;
const PAD: f64 = 36.0;

fn chart_open(id: &str, title: &str, out: &mut String) {
    let _ = write!(
        out,
        "<section><h2>{title}</h2><svg id=\"{id}\" viewBox=\"0 0 {W} {H}\" role=\"img\" aria-label=\"{title}\">"
    );
}

fn guide(out: &mut String, top: f64, interval: f64) {
    let y = H - PAD - interval / top * (H - PAD * 2.0);
    if y > 0.0 {
        let _ = write!(
            out,
            "<line x1=\"{PAD}\" y1=\"{y:.1}\" x2=\"{}\" y2=\"{y:.1}\" stroke=\"#e0a030\" stroke-dasharray=\"6 4\"/><text x=\"{}\" y=\"{:.1}\" fill=\"#e0a030\" font-size=\"11\" text-anchor=\"end\">{interval:.1} ms refresh interval</text>",
            W - PAD,
            W - PAD,
            y - 4.0
        );
    }
}

fn bars(out: &mut String, values: &[(f64, &str, bool)], top: f64) {
    let n = values.len().max(1) as f64;
    let slot = (W - PAD * 2.0) / n;
    for (i, (v, label, ok)) in values.iter().enumerate() {
        let h = (v / top).clamp(0.0, 1.0) * (H - PAD * 2.0);
        let x = PAD + i as f64 * slot;
        let fill = if *ok { "#4aa3df" } else { "#d9534f" };
        let _ = write!(
            out,
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{h:.1}\" fill=\"{fill}\"/><text x=\"{:.1}\" y=\"{}\" fill=\"#aab\" font-size=\"10\" text-anchor=\"middle\">{label}</text>",
            x + slot * 0.1,
            H - PAD - h,
            slot * 0.8,
            x + slot * 0.5,
            H - PAD + 14.0
        );
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn html(doc: &Json) -> String {
    let interval = doc.f("interval_ms").unwrap_or(16.67).max(0.1);
    let mut out = String::new();
    let _ = write!(
        out,
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>glass_bench run</title><style>body{{margin:0;padding:16px;background:#0e1118;color:#dde;font:15px/1.5 sans-serif;max-width:1000px;margin:auto}}h1{{font-size:20px}}h2{{font-size:16px;margin:20px 0 6px}}svg{{width:100%;height:auto;background:#151a24;border-radius:8px}}pre{{white-space:pre-wrap;word-break:break-word;background:#151a24;padding:10px;border-radius:8px;font-size:12px}}</style></head><body><h1>{}</h1>",
        escape(&head(doc))
    );
    let _ = write!(out, "<pre>{}</pre>", escape(&text_report(doc)));

    let seconds = doc.get("seconds").and_then(Json::as_arr).unwrap_or(&[]);
    chart_open("frame-strip", "Frame time p95 per second", &mut out);
    let p95s: Vec<f64> = seconds
        .iter()
        .map(|s| ms(s, &["frame_ms"], "p95").unwrap_or(0.0))
        .collect();
    let top = p95s.iter().copied().fold(interval * 1.5, f64::max);
    let step = (p95s.len() / 24).max(1);
    let labels: Vec<String> = (0..p95s.len())
        .map(|i| {
            if i % step == 0 {
                format!("{}", seconds[i].f("second").unwrap_or(0.0))
            } else {
                String::new()
            }
        })
        .collect();
    let items: Vec<(f64, &str, bool)> = p95s
        .iter()
        .zip(&labels)
        .map(|(v, l)| (*v, l.as_str(), *v <= interval))
        .collect();
    bars(&mut out, &items, top);
    guide(&mut out, top, interval);
    out.push_str("</svg></section>");

    chart_open(
        "load-ramp",
        "Load ramp, p95 per step: sustained load and first miss",
        &mut out,
    );
    let steps: Vec<&Json> = doc
        .get("ramp")
        .and_then(|r| r.get("steps"))
        .and_then(Json::as_arr)
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let labels: Vec<String> = steps
        .iter()
        .map(|s| format!("{}", s.f("index").unwrap_or(0.0)))
        .collect();
    let items: Vec<(f64, &str, bool)> = steps
        .iter()
        .zip(&labels)
        .map(|(s, l)| {
            (
                s.f("p95").unwrap_or(0.0),
                l.as_str(),
                s.get("met") == Some(&Json::Bool(true)),
            )
        })
        .collect();
    let top = items.iter().map(|i| i.0).fold(interval * 1.5, f64::max);
    bars(&mut out, &items, top);
    guide(&mut out, top, interval);
    if steps.is_empty() {
        let _ = write!(
            out,
            "<text x=\"{PAD}\" y=\"40\" fill=\"#aab\" font-size=\"12\">no ramp in this run</text>"
        );
    }
    out.push_str("</svg>");
    if let Some(r) = doc.get("ramp") {
        let _ = write!(
            out,
            "<p>{}<br>{}</p>",
            escape(&step_text("sustained load", r.get("sustained"))),
            escape(&step_text("first miss", r.get("first_miss")))
        );
    }
    out.push_str("</section>");

    chart_open("levels", "Frame time p95 per quality level", &mut out);
    let levels: Vec<&Json> = doc
        .get("levels")
        .and_then(Json::as_arr)
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let items: Vec<(f64, &str, bool)> = levels
        .iter()
        .map(|l| {
            (
                l.f("p95").unwrap_or(0.0),
                l.s("quality").unwrap_or("?"),
                l.f("p95").unwrap_or(0.0) <= interval,
            )
        })
        .collect();
    let top = items.iter().map(|i| i.0).fold(interval * 1.5, f64::max);
    bars(&mut out, &items, top);
    guide(&mut out, top, interval);
    out.push_str("</svg></section></body></html>");
    out
}
