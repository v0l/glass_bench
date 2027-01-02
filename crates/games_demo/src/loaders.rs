use glasswork_3d::{LoadOptions, Model, Up};
use glasswork_game::level::{EmbeddedModels, ModelLoaderError, ModelLoaders};

pub fn glb_loaders() -> ModelLoaders<Model> {
    let mut loaders = ModelLoaders::new();
    loaders.register("glb", |bytes| {
        Model::load_for(Up::Y, bytes, LoadOptions::default()).map_err(|e| format!("{e}"))
    });
    loaders
}

pub fn load_course_models(
    models: &EmbeddedModels,
    loaders: &ModelLoaders<Model>,
) -> Result<std::collections::BTreeMap<String, Model>, ModelLoaderError> {
    models.load(loaders)
}
