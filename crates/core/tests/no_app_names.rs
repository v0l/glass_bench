use std::path::{Path, PathBuf};

const APP_NAMES: [&str; 30] = [
    "tvbench",
    "tv_core",
    "tv-core",
    "mediaitem",
    "jellyfin",
    "zap_stream",
    "zap-stream",
    "zap-glass",
    "zap.stream",
    "radiobench",
    "homebench",
    "tunebench",
    "mailbench",
    "bankbench",
    "diagbench",
    "langbench",
    "blossom-bench",
    "inference-bench",
    "calcbench",
    "cambench",
    "waveshark",
    "printfarm",
    "thermview",
    "agentee",
    "agentbench",
    "lnvps",
    "nostr",
    "kids-free-games",
    "scruple",
    "snort",
];

const APP_WORDS: [&str; 1] = ["zap"];

struct Allowed {
    file: &'static str,
    needle: &'static str,
    reason: &'static str,
}

const ALLOWED: [Allowed; 1] = [Allowed {
    file: "crates/ui/src/icons.rs",
    needle: "zap",
    reason: "Icon::Zap is a generic lightning bolt glyph, a shape and not a brand",
}];

const SKIPPED_DIRS: [&str; 3] = ["target", ".git", "node_modules"];
const SCANNED_EXTENSIONS: [&str; 8] = ["rs", "toml", "wgsl", "md", "sh", "json", "yml", "txt"];

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !SKIPPED_DIRS.contains(&name) {
                walk(&p, out);
            }
        } else {
            out.push(p);
        }
    }
}

fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = line.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        let boundary = !c.is_ascii_alphanumeric()
            || (c.is_ascii_uppercase() && i > 0 && chars[i - 1].is_ascii_lowercase());
        if boundary && !cur.is_empty() {
            out.push(std::mem::take(&mut cur).to_lowercase());
        }
        if c.is_ascii_alphanumeric() {
            cur.push(*c);
        }
    }
    if !cur.is_empty() {
        out.push(cur.to_lowercase());
    }
    out
}

fn allowed(file: &str, needle: &str) -> bool {
    ALLOWED
        .iter()
        .any(|a| file.ends_with(a.file) && a.needle == needle && !a.reason.is_empty())
}

fn hits_in(label: &str, text: &str, out: &mut Vec<String>) {
    for (n, line) in text.lines().enumerate() {
        let lower = line.to_lowercase();
        for b in APP_NAMES {
            if lower.contains(b) && !allowed(label, b) {
                out.push(format!("{label}:{}: {b}", n + 1));
            }
        }
        let tokens = words(line);
        for w in APP_WORDS {
            if tokens.iter().any(|t| t == w) && !allowed(label, w) {
                out.push(format!("{label}:{}: {w}", n + 1));
            }
        }
    }
}

fn scan(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    walk(&root.join("crates"), &mut files);
    walk(&root.join("docs"), &mut files);
    let mut out = Vec::new();
    for p in files {
        let label = p
            .strip_prefix(root)
            .unwrap_or(&p)
            .to_string_lossy()
            .to_string();
        if label.ends_with("no_app_names.rs") {
            continue;
        }
        hits_in(&format!("{label} (file name)"), &label, &mut out);
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !SCANNED_EXTENSIONS.contains(&ext) {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&p) {
            hits_in(&label, &text, &mut out);
        }
    }
    out
}

#[test]
fn nothing_in_crates_or_docs_names_an_app() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let hits = scan(&root);
    assert!(hits.is_empty(), "{}", hits.join("\n"));
}

#[test]
fn every_allowance_has_a_reason() {
    for a in &ALLOWED {
        assert!(!a.reason.is_empty(), "{} {}", a.file, a.needle);
    }
}

const REMOVED_APP_THEME_HEX: [&str; 3] = ["f2eee8", "0d0c0f", "ffb000"];

const REMOVED_APP_THEME_NUMBERS: [&str; 10] = [
    "0.949", "0.933", "0.910", "0.051", "0.047", "0.059", "0.690", "= 16.0", "= 600", "= 18.0",
];

#[test]
fn no_theme_fixture_copies_the_removed_app_theme_values() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/tests/themes");
    let mut hits = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        let text = std::fs::read_to_string(&p).unwrap().to_lowercase();
        for n in REMOVED_APP_THEME_HEX
            .iter()
            .chain(&REMOVED_APP_THEME_NUMBERS)
        {
            if text.contains(n) {
                hits.push(format!("{}: {n}", p.display()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "removed app theme values: {}",
        hits.join(", ")
    );
}

#[test]
fn the_scan_finds_a_planted_name() {
    let mut out = Vec::new();
    hits_in(
        "x.rs",
        "pub fn zap_stream() {}\nlet a = Icon::Zap;\n",
        &mut out,
    );
    assert_eq!(out.len(), 3, "{out:?}");
}
