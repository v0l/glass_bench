use std::borrow::Cow;

pub use assets_manager;
use assets_manager::{BoxedError, FileAsset};

pub struct TextureAsset {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl FileAsset for TextureAsset {
    const EXTENSIONS: &'static [&'static str] = &["png", "jpg", "jpeg"];

    fn from_bytes(bytes: Cow<[u8]>) -> Result<Self, BoxedError> {
        let picture = image::load_from_memory(&bytes)?.into_rgba8();
        let (width, height) = picture.dimensions();
        log::debug!(
            "texture decoded, {width}x{height} from {} bytes",
            bytes.len()
        );
        Ok(TextureAsset {
            width,
            height,
            rgba: picture.into_raw(),
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod model {
    use std::borrow::Cow;

    use assets_manager::{BoxedError, FileAsset};
    use glasswork_3d::{Image, LoadOptions, Model, Up};

    use super::TextureAsset;

    pub struct ModelAsset(pub Model);

    impl FileAsset for ModelAsset {
        const EXTENSIONS: &'static [&'static str] = &["glb", "vrm"];

        fn from_bytes(bytes: Cow<[u8]>) -> Result<Self, BoxedError> {
            Ok(ModelAsset(Model::load_for(
                Up::Y,
                &bytes,
                LoadOptions::default(),
            )?))
        }
    }

    impl From<&TextureAsset> for Image {
        fn from(texture: &TextureAsset) -> Image {
            Image {
                width: texture.width as usize,
                height: texture.height as usize,
                rgba: texture.rgba.clone(),
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use model::ModelAsset;
