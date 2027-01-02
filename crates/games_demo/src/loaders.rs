use glasswork_3d::{LoadOptions, Model, Up};
use glasswork_game::level::{Level, ModelLoaders, ModelLoaderError};

pub fn glb_loaders() -> ModelLoaders<Model> {
    let mut loaders = ModelLoaders::new();
    loaders.register("glb", |bytes| {
        Model::load_for(Up::Y, bytes, LoadOptions::default())
            .map_err(|e| format!("{e}"))
    });
    loaders
}

pub fn load_course_models(
    level: &Level,
    loaders: &ModelLoaders<Model>,
) -> Result<std::collections::BTreeMap<String, Model>, ModelLoaderError> {
    level.load_models(loaders)
}
