use glam::Vec3;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::time::Instant;

pub const MAX_MODEL_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmbeddedModel {
    pub name: String,
    pub format: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub bytes: Option<String>,
}

fn models_map<'de, D>(deserializer: D) -> Result<BTreeMap<String, EmbeddedModel>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let list: Vec<EmbeddedModel> = Vec::deserialize(deserializer)?;
    let mut map = BTreeMap::new();
    for model in list {
        if model.name.trim().is_empty() {
            return Err(serde::de::Error::custom("model has no name"));
        }
        if map.contains_key(&model.name) {
            return Err(serde::de::Error::custom(format!(
                "duplicate model {}",
                model.name
            )));
        }
        map.insert(model.name.clone(), model);
    }
    Ok(map)
}

impl EmbeddedModel {
    pub fn payload(&self) -> Option<Vec<u8>> {
        if let Some(source) = &self.source {
            Some(source.as_bytes().to_vec())
        } else if let Some(bytes) = &self.bytes {
            use base64::Engine;
            let compact: String = bytes.chars().filter(|c| !c.is_whitespace()).collect();
            base64::engine::general_purpose::STANDARD.decode(compact).ok()
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedModel {
    pub model: String,
    pub at: [f32; 3],
    #[serde(default)]
    pub yaw: f32,
    #[serde(default = "default_scale")]
    pub scale: f32,
}

fn default_scale() -> f32 {
    1.0
}

impl PlacedModel {
    pub fn at_vec(&self) -> Vec3 {
        Vec3::from_array(self.at)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tile {
    #[serde(default)]
    pub height: f32,
    #[serde(default)]
    pub colour: Option<[f32; 3]>,
    #[serde(default)]
    pub mark: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub cell: f32,
    pub rows: Vec<String>,
    pub tiles: BTreeMap<char, Tile>,
    #[serde(default, deserialize_with = "models_map")]
    pub models: BTreeMap<String, EmbeddedModel>,
    #[serde(default)]
    pub placements: Vec<PlacedModel>,
}

pub type ModelLoader<M> = Box<dyn Fn(&[u8]) -> Result<M, String> + Send + Sync>;

pub struct ModelLoaders<M> {
    loaders: BTreeMap<String, ModelLoader<M>>,
}

impl<M> ModelLoaders<M> {
    pub fn new() -> Self {
        Self {
            loaders: BTreeMap::new(),
        }
    }

    pub fn register<F: Fn(&[u8]) -> Result<M, String> + Send + Sync + 'static>(
        &mut self,
        format: &str,
        loader: F,
    ) {
        self.loaders.insert(format.to_string(), Box::new(loader));
    }

    pub fn has(&self, format: &str) -> bool {
        self.loaders.contains_key(format)
    }

    pub fn formats(&self) -> Vec<&str> {
        self.loaders.keys().map(String::as_str).collect()
    }
}

impl<M> Default for ModelLoaders<M> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
pub enum ModelLoaderError {
    UnknownFormat { model: String, format: String },
    Failed { model: String, reason: String },
}

impl fmt::Display for ModelLoaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelLoaderError::UnknownFormat { model, format } => {
                write!(f, "model {model:?} has no loader for format {format:?}")
            }
            ModelLoaderError::Failed { model, reason } => {
                write!(f, "model {model:?} failed to load: {reason}")
            }
        }
    }
}

impl std::error::Error for ModelLoaderError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub tile: char,
    pub center: Vec3,
    pub half: Vec3,
}

#[derive(Debug)]
pub enum LevelError {
    Read(std::io::Error),
    Parse(Box<toml::de::Error>),
    Invalid(String),
}

impl fmt::Display for LevelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LevelError::Read(e) => write!(f, "level not read: {e}"),
            LevelError::Parse(e) => write!(f, "level not parsed: {e}"),
            LevelError::Invalid(why) => write!(f, "level refused: {why}"),
        }
    }
}

impl std::error::Error for LevelError {}

impl Level {
    pub fn parse(text: &str) -> Result<Level, LevelError> {
        let level: Level = toml::from_str(text).map_err(|e| LevelError::Parse(Box::new(e)))?;
        level.check()?;
        Ok(level)
    }

    pub fn load(path: &Path) -> Result<Level, LevelError> {
        Level::parse(&std::fs::read_to_string(path).map_err(LevelError::Read)?)
    }

    fn check(&self) -> Result<(), LevelError> {
        let refuse = |why: String| Err(LevelError::Invalid(why));
        if !(self.cell > 0.0 && self.cell.is_finite()) {
            return refuse(format!("cell {} is not a positive size", self.cell));
        }
        if self.rows.is_empty() {
            return refuse("no rows".into());
        }
        for (tile, t) in &self.tiles {
            if !(t.height >= 0.0 && t.height.is_finite()) {
                return refuse(format!("tile {tile:?} has height {}", t.height));
            }
        }
        for (z, row) in self.rows.iter().enumerate() {
            if let Some(c) = row.chars().find(|c| !self.tiles.contains_key(c)) {
                return refuse(format!("row {z} uses {c:?}, which is not in tiles"));
            }
        }
        for (name, model) in &self.models {
            if name.trim().is_empty() || name != &model.name {
                return refuse(format!("model entry named {name:?} does not match its name"));
            }
            if model.format.trim().is_empty() {
                return refuse(format!("model {name:?} has no format"));
            }
            match (&model.source, &model.bytes) {
                (Some(_), Some(_)) => {
                    return refuse(format!(
                        "model {name:?} has both source and bytes, pick one"
                    ))
                }
                (None, None) => {
                    return refuse(format!("model {name:?} has no source or bytes"))
                }
                (Some(source), None) => {
                    if source.len() > MAX_MODEL_BYTES {
                        return refuse(format!(
                            "model {name:?} source is {} bytes, over the {} byte limit",
                            source.len(),
                            MAX_MODEL_BYTES
                        ));
                    }
                }
                (None, Some(bytes)) => {
                    use base64::Engine;
                    let compact: String =
                        bytes.chars().filter(|c| !c.is_whitespace()).collect();
                    match base64::engine::general_purpose::STANDARD.decode(compact) {
                        Ok(decoded) => {
                            if decoded.len() > MAX_MODEL_BYTES {
                                return refuse(format!(
                                    "model {name:?} bytes decode to {} bytes, over the {} byte limit",
                                    decoded.len(),
                                    MAX_MODEL_BYTES
                                ));
                            }
                        }
                        Err(e) => {
                            return refuse(format!("model {name:?} bytes are not base64: {e}"))
                        }
                    }
                }
            }
        }
        for placement in &self.placements {
            if !self.models.contains_key(&placement.model) {
                return refuse(format!(
                    "placement uses {model:?}, which is not in models",
                    model = placement.model
                ));
            }
            if placement
                .at
                .iter()
                .any(|v| !v.is_finite())
                || !placement.yaw.is_finite()
                || !(placement.scale > 0.0 && placement.scale.is_finite())
            {
                return refuse(format!(
                    "placement of {:?} has bad position, yaw or scale",
                    placement.model
                ));
            }
        }
        Ok(())
    }

    pub fn load_models<M>(&self, loaders: &ModelLoaders<M>) -> Result<BTreeMap<String, M>, ModelLoaderError> {
        let mut loaded = BTreeMap::new();
        for (name, model) in &self.models {
            let started = Instant::now();
            let Some(loader) = loaders.loaders.get(&model.format) else {
                log::error!(
                    "model {name:?} has no loader for format {:?}",
                    model.format
                );
                return Err(ModelLoaderError::UnknownFormat {
                    model: name.clone(),
                    format: model.format.clone(),
                });
            };
            let payload = model
                .payload()
                .expect("checked model payload");
            match loader(&payload) {
                Ok(value) => {
                    log::info!(
                        "model {name:?} ({} bytes, format {:?}) loaded in {:?}",
                        payload.len(),
                        model.format,
                        started.elapsed()
                    );
                    loaded.insert(name.clone(), value);
                }
                Err(reason) => {
                    log::error!(
                        "model {name:?} failed to load in {:?}: {reason}",
                        started.elapsed()
                    );
                    return Err(ModelLoaderError::Failed {
                        model: name.clone(),
                        reason,
                    });
                }
            }
        }
        Ok(loaded)
    }

    pub fn size(&self) -> (f32, f32) {
        let wide = self.rows.iter().map(|r| r.chars().count()).max();
        (
            wide.unwrap_or(0) as f32 * self.cell,
            self.rows.len() as f32 * self.cell,
        )
    }

    pub fn placements_of(&self, model: &str) -> Vec<&PlacedModel> {
        self.placements
            .iter()
            .filter(|placement| placement.model == model)
            .collect()
    }

    fn cells(&self) -> impl Iterator<Item = (char, &Tile, Vec3)> {
        let (width, depth) = self.size();
        self.rows.iter().enumerate().flat_map(move |(z, row)| {
            row.chars().enumerate().filter_map(move |(x, c)| {
                let at = Vec3::new(
                    (x as f32 + 0.5) * self.cell - width * 0.5,
                    0.0,
                    (z as f32 + 0.5) * self.cell - depth * 0.5,
                );
                self.tiles.get(&c).map(|t| (c, t, at))
            })
        })
    }

    pub fn blocks(&self) -> Vec<Block> {
        let side = self.cell * 0.5;
        self.cells()
            .filter(|(_, t, _)| t.height > 0.0)
            .map(|(tile, t, at)| Block {
                tile,
                center: at + Vec3::Y * (t.height * 0.5),
                half: Vec3::new(side, t.height * 0.5, side),
            })
            .collect()
    }

    pub fn marks(&self, mark: &str) -> Vec<Vec3> {
        self.cells()
            .filter(|(_, t, _)| t.mark.as_deref() == Some(mark))
            .map(|(_, _, at)| at)
            .collect()
    }
}

pub fn describe(level: &Level) -> String {
    let mut text = String::new();
    for (name, model) in &level.models {
        text.push_str(&format!(
            "model {name} format {} placements {}\n",
            model.format,
            level.placements_of(name).len()
        ));
    }
    for (i, placement) in level.placements.iter().enumerate() {
        text.push_str(&format!(
            "placement {i} model {} at [{}, {}, {}] yaw {} scale {}\n",
            placement.model,
            placement.at[0],
            placement.at[1],
            placement.at[2],
            placement.yaw,
            placement.scale
        ));
    }
    text
}
