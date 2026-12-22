use std::path::{Path, PathBuf};
use std::sync::Arc;

use glass_bench_render::{Color, FontSet, Gpu, Painter, Rect, Renderer, TextStyle};
use glyphon::cosmic_text::fontdb::Database;

const NOTO: &str = "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf";
const SAMPLES: [&str; 5] = [
    "\u{1F389}",
    "\u{2764}\u{FE0F}",
    "\u{1F1EE}\u{1F1EA}",
    "\u{1F44D}\u{1F3FD}",
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
];

fn candidate_files() -> Vec<PathBuf> {
    let mut files = vec![PathBuf::from(NOTO)];
    if let Ok(extra) = std::env::var("EMOJI_FONT_FILES") {
        files.extend(
            extra
                .split(':')
                .filter(|p| !p.is_empty())
                .map(PathBuf::from),
        );
    }
    files.into_iter().filter(|p| p.exists()).collect()
}

fn database_with(files: &[&Path]) -> Database {
    let mut db = Database::new();
    for f in files {
        db.load_font_file(f).unwrap();
    }
    db
}

fn fonts_with(db: Database) -> FontSet {
    FontSet::bundled().with_emoji_candidates(db)
}

fn render(fonts: &FontSet, text: &str, size: f32, scale: f32) -> Vec<[u8; 4]> {
    let mut r = Renderer::with_fonts(Arc::new(Gpu::software().unwrap()), fonts).unwrap();
    let mut p = Painter::new(240.0, 80.0);
    p.fill(Rect::new(0.0, 0.0, 240.0, 80.0), 0.0, Color::BLACK);
    p.text(
        10.0,
        10.0,
        text,
        TextStyle::new(size * scale, 400, Color::WHITE),
    );
    r.render(&p).unwrap();
    let (_, _, rgba) = r.read_rgba().unwrap();
    rgba.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()
}

fn coloured(px: &[[u8; 4]]) -> usize {
    px.iter()
        .filter(|c| {
            let hi = c[0].max(c[1]).max(c[2]) as i32;
            let lo = c[0].min(c[1]).min(c[2]) as i32;
            hi - lo > 40
        })
        .count()
}

#[cfg(feature = "color-emoji")]
fn lit(px: &[[u8; 4]]) -> usize {
    px.iter().filter(|c| c[0] > 20 || c[1] > 20).count()
}

#[cfg(feature = "color-emoji")]
fn distinct_levels(px: &[[u8; 4]]) -> usize {
    let mut seen: Vec<u8> = px.iter().map(|c| c[0]).collect();
    seen.sort_unstable();
    seen.dedup();
    seen.len()
}

#[cfg(not(feature = "color-emoji"))]
fn right_edge(px: &[[u8; 4]]) -> usize {
    px.chunks(240)
        .flat_map(|row| {
            row.iter()
                .enumerate()
                .filter(|(_, c)| c[0] > 20)
                .map(|(x, _)| x)
        })
        .max()
        .unwrap_or(0)
}

#[cfg(feature = "color-emoji")]
#[test]
fn a_system_style_database_with_a_colour_font_draws_colour_and_one_without_does_not() {
    let files = candidate_files();
    if files.is_empty() {
        return;
    }
    let refs: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    let with = fonts_with(database_with(&refs));
    let without = fonts_with(Database::new());
    for s in SAMPLES {
        let px = render(&with, s, 48.0, 1.0);
        assert!(lit(&px) > 500, "{s:?} is empty");
        if s == SAMPLES[4] {
            assert!(distinct_levels(&px) > 4, "{s:?} is flat");
        } else {
            assert!(coloured(&px) > 500, "{s:?} is not coloured");
        }
        assert_eq!(
            coloured(&render(&without, s, 48.0, 1.0)),
            0,
            "{s:?} coloured without a colour font"
        );
    }
}

#[cfg(feature = "color-emoji")]
#[test]
fn colour_glyphs_hold_at_one_and_two_times_scale() {
    let files = candidate_files();
    if files.is_empty() {
        return;
    }
    let refs: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    let fonts = fonts_with(database_with(&refs));
    let still_dir = std::env::var("EMOJI_STILL_DIR").ok();
    for (i, s) in SAMPLES.iter().enumerate() {
        for scale in [1.0f32, 2.0] {
            let px = render(&fonts, s, 28.0, scale);
            assert!(lit(&px) > 300, "{s:?} at {scale}x is empty");
            if let Some(dir) = &still_dir {
                let rgba: Vec<u8> = px.iter().flatten().copied().collect();
                let path = Path::new(dir).join(format!("emoji{i}_{scale}x.png"));
                glass_bench_render::image_out::write_png(&path, 240, 80, &rgba).unwrap();
            }
        }
    }
}

#[cfg(feature = "color-emoji")]
#[test]
fn every_candidate_file_in_the_environment_is_drawn_in_colour() {
    let Ok(list) = std::env::var("EMOJI_FONT_FILES") else {
        return;
    };
    for file in list.split(':').filter(|p| !p.is_empty()) {
        let fonts = fonts_with(database_with(&[Path::new(file)]));
        let px = render(&fonts, SAMPLES[0], 48.0, 1.0);
        assert!(coloured(&px) > 500, "{file} drew no colour");
    }
}

#[cfg(not(feature = "color-emoji"))]
#[test]
fn without_the_feature_the_text_colour_is_used_never_a_shortcode() {
    let files = candidate_files();
    let refs: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    let fonts = fonts_with(database_with(&refs));
    let shortcodes = [
        ":tada:",
        ":heart:",
        ":flag_ie:",
        ":thumbsup_tone4:",
        ":family:",
    ];
    for (s, shortcode) in SAMPLES.iter().zip(shortcodes) {
        let px = render(&fonts, s, 48.0, 1.0);
        assert_eq!(coloured(&px), 0, "{s:?} picked up colour");
        let named = render(&fonts, shortcode, 48.0, 1.0);
        assert!(
            right_edge(&px) < right_edge(&named),
            "{s:?} is as wide as {shortcode}"
        );
    }
}

#[cfg(feature = "color-emoji")]
#[test]
fn with_no_colour_font_anywhere_the_text_colour_is_used() {
    let fonts = fonts_with(Database::new());
    let shortcode_free = render(&fonts, SAMPLES[0], 48.0, 1.0);
    assert_eq!(coloured(&shortcode_free), 0);
}
