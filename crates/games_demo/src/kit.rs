use std::path::Path;

use anyhow::{Context, Result, anyhow};
use glasswork_3d::Model;
use glasswork_game::assets::assets_manager::{
    self, AssetCache, ReloadId,
    source::{Embedded, Zip, embed},
};
use glasswork_game::assets::{ModelAsset, TextureAsset};
use serde::Serialize;

pub const MODELS: &[&str] = &[
    "character_oobi",
    "character_oozi",
    "block_grass_large",
    "block_snow_large",
    "block_moving_blue",
    "coin_gold",
    "jewel",
    "star",
    "flag",
    "spring",
    "saw",
    "trap_spikes",
    "tree",
    "tree_pine",
    "tree_snow",
    "tree_pine_snow",
    "rocks",
    "flowers",
    "mushrooms",
    "grass",
];

pub const ICONS: &[(&str, &str)] = &[
    ("coin", "coin_gold"),
    ("jewel", "jewel"),
    ("heart", "heart"),
    ("star", "star"),
];

#[derive(Debug, Serialize)]
pub struct Loaded {
    pub id: String,
    pub kind: &'static str,
    pub detail: String,
    pub from: String,
}

pub struct Assets {
    cache: AssetCache,
    from: String,
    seen: Vec<ReloadId>,
}

impl Assets {
    pub fn open(from: Option<&Path>) -> Result<Assets> {
        let (cache, from) = match from {
            None => (
                AssetCache::with_source(Embedded::from(embed!("crates/games_demo/assets"))),
                "embedded".to_string(),
            ),
            Some(path) if path.is_dir() => (
                AssetCache::new(path)
                    .with_context(|| format!("asset folder {}", path.display()))?,
                format!("folder {}", path.display()),
            ),
            Some(path) => (
                AssetCache::with_source(
                    Zip::open(path).with_context(|| format!("asset zip {}", path.display()))?,
                ),
                format!("zip {}", path.display()),
            ),
        };
        log::info!(
            "assets from {from}, hot reload {}",
            if cache.is_hot_reloaded() { "on" } else { "off" }
        );
        Ok(Assets {
            cache,
            from,
            seen: Vec::new(),
        })
    }

    pub fn source(&self) -> &str {
        &self.from
    }

    pub fn model(&self, name: &str) -> Result<Model> {
        let handle = self
            .cache
            .load::<ModelAsset>(name)
            .map_err(|e| anyhow!("model {name} from {}: {}", self.from, e.reason()))?;
        Ok(handle.read().0.clone())
    }

    pub fn texture(&self, name: &str) -> Result<(u32, u32, Vec<u8>)> {
        let handle = self
            .cache
            .load::<TextureAsset>(name)
            .map_err(|e| anyhow!("texture {name} from {}: {}", self.from, e.reason()))?;
        let texture = handle.read();
        Ok((texture.width, texture.height, texture.rgba.clone()))
    }

    pub fn changed(&mut self) -> bool {
        let mut now: Vec<ReloadId> = MODELS
            .iter()
            .filter_map(|name| self.cache.get::<ModelAsset>(name))
            .map(|h| h.last_reload_id())
            .collect();
        now.extend(
            ICONS
                .iter()
                .filter_map(|(_, file)| self.cache.get::<TextureAsset>(file))
                .map(|h| h.last_reload_id()),
        );
        let changed = now.len() == self.seen.len() && now != self.seen;
        if changed {
            log::info!("assets changed in {}", self.from);
        }
        self.seen = now;
        changed
    }

    pub fn list(&self) -> Result<Vec<Loaded>> {
        let loaded = |id: &str, kind, detail| Loaded {
            id: id.to_string(),
            kind,
            detail,
            from: self.from.clone(),
        };
        let mut all = Vec::new();
        for name in MODELS {
            let model = self.model(name)?;
            let detail = format!(
                "{} triangles, {} clips",
                model.rig.triangles(),
                model.clips.len()
            );
            all.push(loaded(name, "model", detail));
        }
        for (_, file) in ICONS {
            let (w, h, _) = self.texture(file)?;
            all.push(loaded(file, "texture", format!("{w}x{h}")));
        }
        Ok(all)
    }
}
