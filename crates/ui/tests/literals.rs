use std::collections::BTreeMap;
use std::path::Path;

const MATHS: [(&str, &str); 4] = [
    ("0.0", "zero origin or empty extent"),
    ("0.5", "half, centring"),
    ("1.0", "unit, full alpha or whole"),
    ("2.0", "two, doubling or halving"),
];

const BASELINE: &[(&str, usize)] = &[
    ("back_pill.rs", 10),
    ("card.rs", 18),
    ("chart.rs", 11),
    ("components.rs", 49),
    ("dialog.rs", 16),
    ("effects.rs", 1),
    ("epg.rs", 32),
    ("feed_stack.rs", 8),
    ("fps_overlay.rs", 8),
    ("glyphs.rs", 69),
    ("icons.rs", 77),
    ("image_card.rs", 1),
    ("input.rs", 8),
    ("key_hints.rs", 15),
    ("keyboard.rs", 7),
    ("levels.rs", 3),
    ("list.rs", 4),
    ("lit_glow.rs", 1),
    ("look.rs", 17),
    ("room_tile.rs", 3),
    ("scene_parts.rs", 2),
    ("scroll_view.rs", 6),
    ("segmented.rs", 11),
    ("settings_list.rs", 12),
    ("slider.rs", 3),
    ("toast.rs", 18),
    ("transport.rs", 21),
];

fn float_literals(line: &str) -> Vec<String> {
    let code = line.split("//").next().unwrap_or("");
    let bytes: Vec<char> = code.chars().collect();
    let mut out = Vec::new();
    let mut in_str = false;
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        if ch == '"' {
            in_str = !in_str;
            i += 1;
            continue;
        }
        let prev_ident = i > 0 && (bytes[i - 1].is_alphanumeric() || bytes[i - 1] == '_');
        if !in_str && ch.is_ascii_digit() && !prev_ident {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == '_') {
                i += 1;
            }
            if i + 1 < bytes.len() && bytes[i] == '.' && bytes[i + 1].is_ascii_digit() {
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == '_') {
                    i += 1;
                }
                out.push(bytes[start..i].iter().collect());
            }
            continue;
        }
        i += 1;
    }
    out
}

fn offenders() -> BTreeMap<String, Vec<usize>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        let src = std::fs::read_to_string(&path).unwrap();
        if name == "theme.rs" || !src.contains("&mut Painter") {
            continue;
        }
        let body = src.split("#[cfg(test)]").next().unwrap();
        let lines: Vec<usize> = body
            .lines()
            .enumerate()
            .filter(|(_, l)| {
                float_literals(l)
                    .iter()
                    .any(|v| !MATHS.iter().any(|(m, _)| m == v))
            })
            .map(|(n, _)| n + 1)
            .collect();
        if !lines.is_empty() {
            found.insert(name, lines);
        }
    }
    found
}

#[test]
fn painter_files_hold_no_new_float_literals() {
    let baseline: BTreeMap<&str, usize> = BASELINE.iter().copied().collect();
    let mut report = Vec::new();
    for (file, lines) in offenders() {
        let allowed = baseline.get(file.as_str()).copied().unwrap_or(0);
        if lines.len() > allowed {
            let at: Vec<String> = lines.iter().map(|n| format!("{file}:{n}")).collect();
            report.push(format!(
                "{file} has {} literal lines, baseline {allowed}: {}",
                lines.len(),
                at.join(" ")
            ));
        }
    }
    assert!(
        report.is_empty(),
        "new float literals:\n{}",
        report.join("\n")
    );
}

#[test]
fn the_literal_baseline_only_shrinks() {
    let found = offenders();
    let mut stale = Vec::new();
    for (file, allowed) in BASELINE {
        let now = found.get(*file).map_or(0, |l| l.len());
        if now < *allowed {
            stale.push(format!("{file}: baseline {allowed}, now {now}"));
        }
    }
    assert!(
        stale.is_empty(),
        "lower the baseline:\n{}",
        stale.join("\n")
    );
}
