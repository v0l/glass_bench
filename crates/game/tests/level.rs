#![cfg(feature = "level")]

use glasswork_game::glam::Vec3;
use glasswork_game::level::{
    EmbeddedModel, EmbeddedModels, Level, ModelLoaderError, ModelLoaders, PlacedModel, describe,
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
    let model = &level.models.model("star").unwrap();
    assert_eq!(model.format, "test");
    assert_eq!(model.payload().as_deref(), Some("hello".as_bytes()));
    assert_eq!(model.source.as_deref(), Some("hello"));
    assert_eq!(model.bytes, None);
    assert_eq!(level.models.placements.len(), 2);
    assert_eq!(
        level.models.placements[0],
        PlacedModel {
            model: "star".into(),
            at: [1.0, 2.0, 3.0],
            yaw: 0.5,
            scale: 2.0,
        }
    );
    assert_eq!(level.models.placements[1].yaw, 0.0);
    assert_eq!(level.models.placements[1].scale, 1.0);
}

#[test]
fn embedded_model_bytes_decode_base64() {
    let level =
        Level::parse(&EMBEDDED.replace(r#"source = "hello""#, r#"bytes = "aGVsbG8=""#)).unwrap();
    assert_eq!(
        level.models.model("star").unwrap().payload().as_deref(),
        Some(b"hello".as_slice())
    );
    assert_eq!(
        level.models.model("star").unwrap().bytes.as_deref(),
        Some("aGVsbG8=")
    );
}

#[test]
fn describe_lists_models_formats_and_placements() {
    let level = Level::parse(EMBEDDED).unwrap();
    let text = describe(&level.models);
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
fn bad_base64_is_refused() {
    let error = Level::parse(&EMBEDDED.replace(r#"source = "hello""#, r#"bytes = "%%%""#))
        .unwrap_err()
        .to_string();
    assert!(error.contains("star"), "{error}");
}

#[test]
fn load_models_returns_error_not_panic_for_unchecked_level() {
    let mut loaders: ModelLoaders<Vec<u8>> = ModelLoaders::new();
    loaders.register("test", |bytes| Ok(bytes.to_vec()));
    for text in [
        EMBEDDED.replace(r#"source = "hello""#, r#"bytes = "%%%""#),
        EMBEDDED.replace(r#"source = "hello""#, ""),
    ] {
        let level: Level = toml::from_str(&text).unwrap();
        let error = level.load_models(&loaders, None).unwrap_err().to_string();
        assert!(error.contains("star"), "{error}");
    }
}

#[test]
fn embedded_models_check_names_the_model_for_bad_entries() {
    let bad = |model: EmbeddedModel| {
        EmbeddedModels::new(vec![model], Vec::new(), None)
            .unwrap_err()
            .to_string()
    };
    assert!(
        bad(EmbeddedModel {
            name: "star".into(),
            format: "".into(),
            source: Some("x".into()),
            bytes: None,
        })
        .contains("star")
    );
    assert!(
        bad(EmbeddedModel {
            name: "star".into(),
            format: "test".into(),
            source: None,
            bytes: None,
        })
        .contains("star")
    );
    assert!(
        bad(EmbeddedModel {
            name: "star".into(),
            format: "test".into(),
            source: Some("x".into()),
            bytes: Some("eA==".into()),
        })
        .contains("star")
    );
    assert!(
        bad(EmbeddedModel {
            name: "star".into(),
            format: "test".into(),
            source: None,
            bytes: Some("%%%".into()),
        })
        .contains("star")
    );
    let error = EmbeddedModels::new(
        vec![
            EmbeddedModel {
                name: "star".into(),
                format: "test".into(),
                source: Some("x".into()),
                bytes: None,
            },
            EmbeddedModel {
                name: "star".into(),
                format: "test".into(),
                source: Some("y".into()),
                bytes: None,
            },
        ],
        Vec::new(),
        None,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("star"), "{error}");
}

#[test]
fn embedded_models_check_rejects_placement_of_unknown_model() {
    let error = EmbeddedModels::new(
        Vec::new(),
        vec![PlacedModel {
            model: "ghost".into(),
            at: [0.0, 0.0, 0.0],
            yaw: 0.0,
            scale: 1.0,
        }],
        None,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("ghost"), "{error}");
}

#[test]
fn caller_sets_the_model_size_limit() {
    let models = vec![EmbeddedModel {
        name: "star".into(),
        format: "test".into(),
        source: Some("hello".into()),
        bytes: None,
    }];
    assert!(EmbeddedModels::new(models.clone(), Vec::new(), Some(4)).is_err());
    assert!(EmbeddedModels::new(models, Vec::new(), Some(5)).is_ok());
    assert!(
        EmbeddedModels::new(
            vec![EmbeddedModel {
                name: "star".into(),
                format: "test".into(),
                source: Some("x".repeat(1024 * 1024 + 1)),
                bytes: None,
            }],
            Vec::new(),
            None,
        )
        .is_ok()
    );
}

#[test]
fn embedded_models_load_once_and_report_the_model() {
    let models = EmbeddedModels::new(
        vec![EmbeddedModel {
            name: "star".into(),
            format: "test".into(),
            source: Some("hello".into()),
            bytes: None,
        }],
        vec![
            PlacedModel {
                model: "star".into(),
                at: [0.0, 0.0, 0.0],
                yaw: 0.0,
                scale: 1.0,
            },
            PlacedModel {
                model: "star".into(),
                at: [1.0, 0.0, 0.0],
                yaw: 0.0,
                scale: 1.0,
            },
        ],
        None,
    )
    .unwrap();
    assert_eq!(models.placements.len(), 2);
    assert_eq!(models.placements_of("star").len(), 2);
    let mut loaders: ModelLoaders<Vec<u8>> = ModelLoaders::new();
    loaders.register("test", |bytes| Ok(bytes.to_vec()));
    let loaded = models.load(&loaders).unwrap();
    assert_eq!(loaded["star"], b"hello".to_vec());
    let empty: ModelLoaders<Vec<u8>> = ModelLoaders::new();
    let error = models.load(&empty).unwrap_err().to_string();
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
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let calls = Arc::new(AtomicUsize::new(0));
    let mut loaders = ModelLoaders::new();
    let counted = calls.clone();
    loaders.register("test", move |_bytes| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(String::from("loaded"))
    });
    let level = Level::parse(EMBEDDED).unwrap();
    let loaded = level
        .load_models(&loaders, None)
        .expect("known format loads");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded["star"], "loaded");
}

#[test]
fn unknown_format_and_failed_load_name_the_model() {
    let mut loaders: ModelLoaders<String> = ModelLoaders::new();
    let level = Level::parse(EMBEDDED).unwrap();
    let error = level.load_models(&loaders, None).unwrap_err();
    assert!(matches!(error, ModelLoaderError::UnknownFormat { .. }));
    assert!(error.to_string().contains("star"), "{error}");

    loaders.register("test", |_bytes| Err("boom".to_string()));
    let error = level.load_models(&loaders, None).unwrap_err();
    assert!(matches!(error, ModelLoaderError::Failed { .. }));
    assert!(error.to_string().contains("star"), "{error}");
    assert!(error.to_string().contains("boom"), "{error}");
}

#[test]
fn loader_receives_decoded_bytes() {
    let mut loaders = ModelLoaders::new();
    loaders.register("test", |bytes| Ok(bytes.to_vec()));
    let level =
        Level::parse(&EMBEDDED.replace(r#"source = "hello""#, r#"bytes = "aGVsbG8=""#)).unwrap();
    let loaded = level.load_models(&loaders, None).unwrap();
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

const SLOPED: &str = r####"
cell = 2.0
rows = ["r#", "#s"]
[metadata]
name = "Ramp"
par = 12.0
target_times = [10.0, 15.0]
[tiles.r]
height = 2.0
[tiles.r.slope]
dir = "east"
rise = 2.0
[tiles."#"]
height = 3.0
[tiles.s]
height = 1.0
mark = "start"
[[objects]]
at = [1, 1]
kind = "platform"
axis = "x"
distance = 4.0
period = 5.0
top = 2.0
[objects.properties]
label = "lift"
"####;

#[test]
fn slope_marks_objects_and_metadata_parse_and_height_rises_along_the_slope() {
    let level = Level::parse(SLOPED).unwrap();
    assert_eq!(level.metadata.name, "Ramp");
    assert_eq!(level.metadata.target_times, [10.0, 15.0]);
    assert_eq!(level.metadata.par, 12.0);
    assert_eq!(level.marks("start"), [Vec3::new(1.0, 1.0, 1.0)]);
    let ramp = level.tiles[&'r'].slope.unwrap();
    assert_eq!(ramp.rise, 2.0);
    assert!((level.surface_height(Vec3::new(-1.9, 0.0, -1.0)) - 0.0).abs() < 0.3);
    assert!((level.surface_height(Vec3::new(-0.1, 0.0, -1.0)) - 2.0).abs() < 0.3);
    assert_eq!(level.surface_height(Vec3::new(1.0, 0.0, 1.0)), 1.0);
    let found = level.objects("platform");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, Vec3::new(1.0, 0.0, 1.0));
    assert_eq!(found[0].1.offset(), Vec3::new(4.0, 0.0, 0.0));
    assert_eq!(found[0].1.period, 5.0);
    assert_eq!(found[0].1.properties["label"], "lift");
}

#[test]
fn tile_objects_carry_properties_without_string_parsing() {
    let text = r####"
cell = 2.0
rows = ["p."]
[tiles.p]
height = 1.0
[tiles.p.object]
kind = "platform"
axis = "z"
distance = 3.0
period = 4.0
[tiles."."]
"####;
    let level = Level::parse(text).unwrap();
    let found = level.tile_objects("platform");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, Vec3::new(-1.0, 1.0, 0.0));
    assert_eq!(found[0].1.offset(), Vec3::new(0.0, 0.0, 3.0));
}

#[test]
fn binary_round_trips_metadata_and_grid_and_refuses_truncation() {
    let level = Level::parse(SLOPED).unwrap();
    let bytes = level.to_binary();
    assert_eq!(&bytes[..4], b"GLVL");
    let back = Level::from_binary(&bytes).unwrap();
    assert_eq!(back.metadata, level.metadata);
    assert_eq!(back.rows, level.rows);
    assert_eq!(back.cell, level.cell);
    assert!(Level::from_binary(&bytes[..6]).is_err());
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
