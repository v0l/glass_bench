use super::{ImageEncoding, Material, Scene};
use std::collections::BTreeMap;

#[derive(Clone)]
pub(super) struct LiveImage {
    pub view: wgpu::TextureView,
    encoding: ImageEncoding,
}

pub(super) type LiveImages = BTreeMap<usize, LiveImage>;

impl LiveImage {
    pub fn new(view: wgpu::TextureView, encoding: ImageEncoding) -> LiveImage {
        LiveImage { view, encoding }
    }

    pub fn decoded_by_sampler(&self) -> bool {
        self.encoding == ImageEncoding::Linear || self.view.texture().format().is_srgb()
    }

    fn refusal(&self, features: wgpu::Features) -> Option<&'static str> {
        let texture = self.view.texture();
        if !texture
            .usage()
            .contains(wgpu::TextureUsages::TEXTURE_BINDING)
        {
            return Some("a live image's texture needs TEXTURE_BINDING usage");
        }
        if texture.dimension() != wgpu::TextureDimension::D2
            || texture.depth_or_array_layers() != 1
            || texture.sample_count() != 1
        {
            return Some("a live image must be a single sampled, single layer 2D texture");
        }
        let kind = texture.format().sample_type(None, Some(features));
        (kind != Some(wgpu::TextureSampleType::Float { filterable: true }))
            .then_some("a live image's format must be a filterable float colour format")
    }
}

pub(super) fn refusal<M: Material>(
    scene: &Scene<M>,
    live: &LiveImages,
    features: wgpu::Features,
) -> Option<&'static str> {
    live.iter().find_map(|(slot, image)| {
        if *slot >= scene.images.len() {
            Some("a live image names a slot the scene's images do not have")
        } else if scene.explicit_images.contains_key(slot) {
            Some("a live image cannot replace an explicit mip image")
        } else {
            image.refusal(features)
        }
    })
}
