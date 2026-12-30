pub mod app;
pub mod headless;
pub mod rules;
pub mod script;
pub mod view;
pub mod world;

use glasswork_game::level::{Level, LevelError};
use std::path::Path;
use world::Demo;

pub fn levels(replace: Option<(Demo, &Path)>) -> Result<[Level; 3], LevelError> {
    let load = |demo: Demo| match replace {
        Some((of, path)) if of == demo => Level::load(path),
        _ => Level::parse(demo.built_in()),
    };
    Ok([load(Demo::Walk)?, load(Demo::Sandbox)?, load(Demo::Map)?])
}
