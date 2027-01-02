#![cfg(feature = "level")]

use glasswork_game::glam::Vec3;
use glasswork_game::level::{
    EmbeddedModel, Level, ModelLoaderError, ModelLoaders, PlacedModel, describe,
};

const YARD: &str = r####"
cell = 2.0
rows = ["###", "#s.", "###"]
[tiles."#"]
height = 3.0
[tiles.s]
mark = "start"
[tiles."."]
"####;

#[test]
fn walls_become_blocks_and_marks_become_places_round_the_middle() {
    let level = Level::parse(YARD).unwrap();
    assert_eq!(level.size(), (6.0, 6.0));
    let blocks = level.blocks();
    assert_eq!(blocks.len(), 7);
    assert_eq!(blocks[0].center, Vec3::new(-2.0, 1.5, -2.0));
    assert_eq!(blocks[0].half, Vec3::new(1.0, 1.5, 1.0));
    assert_eq!(level.marks("start"), [Vec3::ZERO]);
    assert!(level.marks("goal").is_empty());
}

const EMBEDDED: &str = r####"
cell = 2.0
rows = ["###", "#s.", "###"]
[tiles."#"]
height = 3.0
[tiles.s]
mark = "start"
[tiles."."]

[[models]]
name = "star"
format = "test"
source = "hello"

[[placements]]
model = "star"
at = [1.0, 2.0, 3.0]
yaw = 0.5
scale = 2.0

[[placements]]
model = "star"
at = [-1.0, 0.0, -1.0]
"####;

#[test]
fn embedded_models_parse_with_defaults_and_placements() {
    let level = Level::parse(EMBEDDED).unwrap();
    assert_eq!(level.models.len(), 1);
    let model = &level.models["star"];
    assert_eq!(model.format, "test");
    assert_eq!(model.payload().as_deref(), Some("hello".as_bytes()));
    assert_eq!(model.source.as_deref(), Some("hello"));
    assert_eq!(model.bytes, None);
    assert_eq!(level.placements.len(), 2);
    assert_eq!(
        level.placements[0],
        PlacedModel {
            model: "star".into(),
            at: [1.0, 2.0, 3.0],
            yaw: 0.5,
            scale: 2.0,
        }
    );
    assert_eq!(level.placements[1].yaw, 0.0);
    assert_eq!(level.placements[1].scale, 1.0);
}

#[test]
fn embedded_model_bytes_decode_base64() {
    let level = Level::parse(
        &EMBEDDED.replace(r#"source = "hello""#, r#"bytes = "aGVsbG8=""#),
    )
    .unwrap();
    assert_eq!(level.models["star"].payload().as_deref(), Some(b"hello".as_slice()));
    assert_eq!(level.models["star"].bytes.as_deref(), Some("aGVsbG8="));
}

#[test]
fn describe_lists_models_formats_and_placements() {
    let level = Level::parse(EMBEDDED).unwrap();
    let text = describe(&level);
    assert!(text.contains("star"), "{text}");
    assert!(text.contains("test"), "{text}");
    assert!(text.contains("placement"), "{text}");
    assert!(text.contains("star"), "{text}");
}

#[test]
fn placement_of_unknown_model_is_refused() {
    let level = Level::parse(&EMBEDDED.replace("model = \"star\"", "model = \"ghost\""));
    let error = level.unwrap_err().to_string();
    assert!(error.contains("ghost"), "{error}");
}

#[test]
fn embedded_model_needs_a_format() {
    let level = Level::parse(&EMBEDDED.replace("format = \"test\"", "format = \"\""));
    let error = level.unwrap_err().to_string();
    assert!(error.contains("star"), "{error}");
}

#[test]
fn embedded_model_needs_exactly_one_source() {
    for text in [
        EMBEDDED.replace("source = \"hello\"", ""),
        EMBEDDED.replace("source = \"hello\"", "source = \"a\"\nbytes = \"Yg==\""),
    ] {
        let error = Level::parse(&text).unwrap_err().to_string();
        assert!(error.contains("star"), "{error}");
    }
}

#[test]
fn bad_base64_and_oversized_sources_are_refused() {
    let error = Level::parse(&EMBEDDED.replace(r#"source = "hello""#, r#"bytes = "%%%""#))
        .unwrap_err()
        .to_string();
    assert!(error.contains("star"), "{error}");
    let error = Level::parse(&EMBEDDED.replace(
        r#"source = "hello""#,
        &format!("source = \"{}\"", "x".repeat(1024 * 1024 + 1)),
    ))
    .unwrap_err()
    .to_string();
    assert!(error.contains("star"), "{error}");
}

#[test]
fn bad_placement_numbers_are_refused() {
    for text in [
        EMBEDDED.replace("scale = 2.0", "scale = 0.0"),
        EMBEDDED.replace("yaw = 0.5", "yaw = nan"),
    ] {
        let error = Level::parse(&text).unwrap_err().to_string();
        assert!(!error.is_empty());
    }
}

#[test]
fn each_model_loads_once_however_often_it_is_placed() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let calls = Arc::new(AtomicUsize::new(0));
    let mut loaders = ModelLoaders::new();
    let counted = calls.clone();
    loaders.register("test", move |_bytes| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(String::from("loaded"))
    });
    let level = Level::parse(EMBEDDED).unwrap();
    let loaded = level
        .load_models(&loaders)
        .expect("known format loads");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded["star"], "loaded");
}

#[test]
fn unknown_format_and_failed_load_name_the_model() {
    let mut loaders: ModelLoaders<String> = ModelLoaders::new();
    let level = Level::parse(EMBEDDED).unwrap();
    let error = level.load_models(&loaders).unwrap_err();
    assert!(matches!(error, ModelLoaderError::UnknownFormat { .. }));
    assert!(error.to_string().contains("star"), "{error}");

    loaders.register("test", |_bytes| {
        Err("boom".to_string())
    });
    let error = level.load_models(&loaders).unwrap_err();
    assert!(matches!(error, ModelLoaderError::Failed { .. }));
    assert!(error.to_string().contains("star"), "{error}");
    assert!(error.to_string().contains("boom"), "{error}");
}

#[test]
fn loader_receives_decoded_bytes() {
    let mut loaders = ModelLoaders::new();
    loaders.register("test", |bytes| Ok(bytes.to_vec()));
    let level = Level::parse(&EMBEDDED.replace(r#"source = "hello""#, r#"bytes = "aGVsbG8=""#))
        .unwrap();
    let loaded = level.load_models(&loaders).unwrap();
    assert_eq!(loaded["star"], b"hello".to_vec());
}

#[test]
fn embedded_model_type_is_public_and_cloneable() {
    let model = EmbeddedModel {
        name: "star".into(),
        format: "test".into(),
        source: Some("x".into()),
        bytes: None,
    };
    assert_eq!(model.clone().source.as_deref(), Some("x"));
}

#[test]
fn a_bad_level_is_refused_with_the_reason() {
    for (text, why) in [
        (YARD.replace("cell = 2.0", "cell = 0.0"), "cell 0"),
        (YARD.replace("#s.", "#x."), "'x'"),
        (YARD.replace("height = 3.0", "height = -1.0"), "height -1"),
        (YARD.replace("mark =", "marker ="), "marker"),
    ] {
        let error = Level::parse(&text).unwrap_err().to_string();
        assert!(error.contains(why), "{error}");
    }
}
