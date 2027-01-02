use glasswork_3d::Model;
use glasswork_game::assets::ModelAsset;
use glasswork_game::assets::assets_manager::FileAsset;
use glasswork_game::level::{EmbeddedModels, ModelLoaderError, ModelLoaders};

pub fn glb_loaders() -> ModelLoaders<Model> {
    let mut loaders = ModelLoaders::new();
    loaders.register("glb", |bytes| {
        ModelAsset::from_bytes(bytes.into())
            .map(|asset| asset.0)
            .map_err(|e| format!("{e}"))
    });
    loaders
}

pub fn load_course_models(
    models: &EmbeddedModels,
    loaders: &ModelLoaders<Model>,
) -> Result<std::collections::BTreeMap<String, Model>, ModelLoaderError> {
    models.load(loaders)
}
