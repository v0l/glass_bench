#![cfg(feature = "level")]

use glasswork_game::glam::Vec3;
use glasswork_game::level::Level;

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
