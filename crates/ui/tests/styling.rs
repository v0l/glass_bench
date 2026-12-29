use glass_bench_ui::styling::{Aspect, COMPONENTS};
use glass_bench_ui::theme::{Framed, Theme};
use std::collections::BTreeSet;
use std::path::Path;

fn painter_fns() -> BTreeSet<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let module = path.file_stem().unwrap().to_str().unwrap().to_string();
        let src = std::fs::read_to_string(&path).unwrap();
        let body = src.split("#[cfg(test)]").next().unwrap();
        let lines: Vec<&str> = body.lines().collect();
        for i in 0..lines.len() {
            let t = lines[i].trim_start();
            let Some(rest) = t.strip_prefix("pub fn ") else {
                continue;
            };
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let mut sig = String::from(t);
            let mut j = i;
            while !sig.contains('{') && !sig.trim_end().ends_with(';') && j + 1 < lines.len() {
                j += 1;
                sig.push_str(lines[j]);
            }
            if sig.contains("&mut Painter") && module != "theme" {
                found.insert(format!("{module}::{name}"));
            }
        }
    }
    found
}

#[test]
fn every_painting_function_is_in_the_registry() {
    let registered: BTreeSet<String> = COMPONENTS.iter().map(|c| c.key()).collect();
    let painters = painter_fns();
    let missing: Vec<_> = painters.difference(&registered).cloned().collect();
    assert!(
        missing.is_empty(),
        "not in styling::COMPONENTS: {missing:?}"
    );
    let stale: Vec<_> = registered.difference(&painters).cloned().collect();
    assert!(
        stale.is_empty(),
        "registered but not a painter fn: {stale:?}"
    );
}

#[test]
fn every_control_names_a_real_token() {
    let theme = Theme::cinema();
    let mut bad = Vec::new();
    for comp in COMPONENTS {
        for (aspect, control) in comp.controls {
            let parts: Vec<&str> = control.split('.').collect();
            let ok = match parts.as_slice() {
                ["accent"] => true,
                ["frame", part, field] => {
                    Framed::ALL.iter().any(|f| f.name() == *part)
                        && ["radius", "pad", "gap", "border", "min_height"].contains(field)
                }
                [section, key] => theme
                    .section(section)
                    .is_some_and(|s| s.keys().contains(key)),
                _ => false,
            };
            if !ok {
                bad.push(format!("{} {}: {control}", comp.key(), aspect.name()));
            }
        }
    }
    assert!(bad.is_empty(), "unknown tokens: {bad:?}");
}

#[test]
fn registry_rows_are_unique() {
    let mut seen = BTreeSet::new();
    for comp in COMPONENTS {
        assert!(seen.insert(comp.key()), "duplicate {}", comp.key());
    }
}

#[test]
fn every_framed_part_is_reachable_from_a_component() {
    for part in Framed::ALL {
        let prefix = format!("frame.{}.", part.name());
        assert!(
            COMPONENTS
                .iter()
                .flat_map(|c| c.controls.iter())
                .any(|(_, v)| v.starts_with(&prefix)),
            "{} not used by any component",
            part.name()
        );
    }
    assert!(Aspect::ALL.len() == 14);
}
