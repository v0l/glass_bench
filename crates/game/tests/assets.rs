#![cfg(all(feature = "assets", not(target_arch = "wasm32")))]

use std::path::Path;
use std::time::{Duration, Instant};

use glasswork_game::assets::assets_manager::{
    self, AssetCache,
    source::{Embedded, Zip, embed},
};
use glasswork_game::assets::{ModelAsset, TextureAsset};

fn fixtures() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets")
}

fn loads_both(cache: &AssetCache) {
    let model = cache.load::<ModelAsset>("coin_gold").unwrap().read();
    assert!(model.0.rig.triangles() > 0);
    let texture = cache.load::<TextureAsset>("coin_gold").unwrap().read();
    assert_eq!((texture.width, texture.height), (256, 256));
    assert_eq!(texture.rgba.len(), 256 * 256 * 4);
}

#[test]
fn a_model_and_a_texture_load_from_a_folder() {
    loads_both(&AssetCache::new(fixtures()).unwrap());
}

#[test]
fn a_model_and_a_texture_load_from_an_embedded_source() {
    loads_both(&AssetCache::with_source(Embedded::from(embed!(
        "crates/game/tests/assets"
    ))));
}

#[test]
fn a_model_and_a_texture_load_from_a_deflated_zip() {
    let zip = Zip::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets.zip")).unwrap();
    loads_both(&AssetCache::with_source(zip));
}

#[test]
fn a_broken_file_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("junk.png"), "junk").unwrap();
    std::fs::write(folder.path().join("junk.glb"), "junk").unwrap();
    let cache = AssetCache::new(folder.path()).unwrap();
    assert!(cache.load::<TextureAsset>("junk").is_err());
    assert!(cache.load::<ModelAsset>("junk").is_err());
}

#[test]
fn a_changed_file_is_reloaded() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("coin_gold.png");
    std::fs::copy(fixtures().join("coin_gold.png"), &path).unwrap();
    let cache = AssetCache::new(folder.path()).unwrap();
    assert!(cache.is_hot_reloaded());
    let handle = cache.load::<TextureAsset>("coin_gold").unwrap();
    let mut watcher = handle.reload_watcher();
    assert!(!watcher.reloaded());
    image::RgbaImage::new(2, 3).save(&path).unwrap();
    let began = Instant::now();
    while !watcher.reloaded() {
        assert!(began.elapsed() < Duration::from_secs(30), "never reloaded");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!((handle.read().width, handle.read().height), (2, 3));
}
