use glam::Vec3;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::time::Instant;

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

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmbeddedModels {
    #[serde(default, deserialize_with = "models_map")]
    pub models: BTreeMap<String, EmbeddedModel>,
    #[serde(default)]
    pub placements: Vec<PlacedModel>,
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

impl EmbeddedModels {
    pub fn new(
        models: Vec<EmbeddedModel>,
        placements: Vec<PlacedModel>,
        max_bytes: Option<usize>,
    ) -> Result<Self, String> {
        let mut map = BTreeMap::new();
        for model in models {
            if model.name.trim().is_empty() {
                return Err("model has no name".into());
            }
            if map.contains_key(&model.name) {
                return Err(format!("duplicate model {}", model.name));
            }
            map.insert(model.name.clone(), model);
        }
        let checked = Self {
            models: map,
            placements,
        };
        checked.check(max_bytes)?;
        Ok(checked)
    }

    pub fn empty() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.models.len()
    }

    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }

    pub fn model(&self, name: &str) -> Option<&EmbeddedModel> {
        self.models.get(name)
    }

    pub fn placements_of(&self, model: &str) -> Vec<&PlacedModel> {
        self.placements
            .iter()
            .filter(|placement| placement.model == model)
            .collect()
    }

    pub fn check(&self, max_bytes: Option<usize>) -> Result<(), String> {
        for (name, model) in &self.models {
            if name.trim().is_empty() || name != &model.name {
                return Err(format!(
                    "model entry named {name:?} does not match its name"
                ));
            }
            if model.format.trim().is_empty() {
                return Err(format!("model {name:?} has no format"));
            }
            let payload = match (&model.source, &model.bytes) {
                (Some(_), Some(_)) => {
                    return Err(format!(
                        "model {name:?} has both source and bytes, pick one"
                    ));
                }
                (None, None) => return Err(format!("model {name:?} has no source or bytes")),
                (Some(source), None) => source.as_bytes().to_vec(),
                (None, Some(bytes)) => {
                    use base64::Engine;
                    let compact: String = bytes.chars().filter(|c| !c.is_whitespace()).collect();
                    base64::engine::general_purpose::STANDARD
                        .decode(compact)
                        .map_err(|e| format!("model {name:?} bytes are not base64: {e}"))?
                }
            };
            if let Some(limit) = max_bytes
                && payload.len() > limit
            {
                return Err(format!(
                    "model {name:?} is {} bytes, over the {} byte limit",
                    payload.len(),
                    limit
                ));
            }
        }
        for placement in &self.placements {
            if !self.models.contains_key(&placement.model) {
                return Err(format!(
                    "placement uses {model:?}, which is not in models",
                    model = placement.model
                ));
            }
            if placement.at.iter().any(|v| !v.is_finite())
                || !placement.yaw.is_finite()
                || !(placement.scale > 0.0 && placement.scale.is_finite())
            {
                return Err(format!(
                    "placement of {:?} has bad position, yaw or scale",
                    placement.model
                ));
            }
        }
        Ok(())
    }

    pub fn load<M>(
        &self,
        loaders: &ModelLoaders<M>,
    ) -> Result<BTreeMap<String, M>, ModelLoaderError> {
        let mut loaded = BTreeMap::new();
        for (name, model) in &self.models {
            let Some(loader) = loaders.loaders.get(&model.format) else {
                log::error!("model {name:?} has no loader for format {:?}", model.format);
                return Err(ModelLoaderError::UnknownFormat {
                    model: name.clone(),
                    format: model.format.clone(),
                });
            };
            let Some(payload) = model.payload() else {
                log::error!("model {name:?} has no usable source");
                return Err(ModelLoaderError::Failed {
                    model: name.clone(),
                    reason: "model has no source or bytes".into(),
                });
            };
            let started = Instant::now();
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
}

impl EmbeddedModel {
    pub fn payload(&self) -> Option<Vec<u8>> {
        if let Some(source) = &self.source {
            Some(source.as_bytes().to_vec())
        } else if let Some(bytes) = &self.bytes {
            use base64::Engine;
            let compact: String = bytes.chars().filter(|c| !c.is_whitespace()).collect();
            base64::engine::general_purpose::STANDARD
                .decode(compact)
                .ok()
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SlopeDir {
    East,
    West,
    South,
    North,
}

impl SlopeDir {
    pub fn step(self) -> (i32, i32) {
        match self {
            Self::East => (1, 0),
            Self::West => (-1, 0),
            Self::South => (0, 1),
            Self::North => (0, -1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slope {
    pub dir: SlopeDir,
    pub rise: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub fn vec(self, amount: f32) -> Vec3 {
        match self {
            Self::X => Vec3::X * amount,
            Self::Y => Vec3::Y * amount,
            Self::Z => Vec3::Z * amount,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectDef {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub axis: Option<Axis>,
    #[serde(default)]
    pub distance: f32,
    #[serde(default)]
    pub period: f32,
    #[serde(default)]
    pub top: f32,
    #[serde(default)]
    pub properties: BTreeMap<String, String>,
}

impl ObjectDef {
    pub fn offset(&self) -> Vec3 {
        self.axis.map_or(Vec3::ZERO, |axis| axis.vec(self.distance))
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelObject {
    pub at: [usize; 2],
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub axis: Option<Axis>,
    #[serde(default)]
    pub distance: f32,
    #[serde(default)]
    pub period: f32,
    #[serde(default)]
    pub top: f32,
    #[serde(default)]
    pub properties: BTreeMap<String, String>,
}

impl LevelObject {
    pub fn offset(&self) -> Vec3 {
        self.axis.map_or(Vec3::ZERO, |axis| axis.vec(self.distance))
    }
    pub fn position(&self, cell: f32, size: (f32, f32)) -> Vec3 {
        Vec3::new(
            (self.at[0] as f32 + 0.5) * cell - size.0 * 0.5,
            0.0,
            (self.at[1] as f32 + 0.5) * cell - size.1 * 0.5,
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelMetadata {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub target_times: Vec<f32>,
    #[serde(default)]
    pub par: f32,
    #[serde(default)]
    pub snow: bool,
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
    #[serde(default)]
    pub slope: Option<Slope>,
    #[serde(default)]
    pub object: Option<ObjectDef>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub cell: f32,
    pub rows: Vec<String>,
    pub tiles: BTreeMap<char, Tile>,
    #[serde(default)]
    pub objects: Vec<LevelObject>,
    #[serde(default)]
    pub metadata: LevelMetadata,
    #[serde(default, flatten)]
    pub models: EmbeddedModels,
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
            if let Some(slope) = t.slope {
                if !(slope.rise >= 0.0 && slope.rise.is_finite()) {
                    return refuse(format!("tile {tile:?} slope rise {}", slope.rise));
                }
                if slope.rise > t.height && t.height > 0.0 {
                    return refuse(format!(
                        "tile {tile:?} slope rise {} above height {}",
                        slope.rise, t.height
                    ));
                }
            }
            if let Some(obj) = &t.object {
                if !obj.kind.trim().is_empty() && !(obj.distance.is_finite() && obj.distance >= 0.0)
                {
                    return refuse(format!("tile {tile:?} object distance {}", obj.distance));
                }
                if !(obj.period.is_finite() && obj.period >= 0.0) {
                    return refuse(format!("tile {tile:?} object period {}", obj.period));
                }
            }
        }
        for (z, row) in self.rows.iter().enumerate() {
            if let Some(c) = row.chars().find(|c| !self.tiles.contains_key(c)) {
                return refuse(format!("row {z} uses {c:?}, which is not in tiles"));
            }
        }
        for (i, obj) in self.objects.iter().enumerate() {
            if obj.at[1] >= self.rows.len() || obj.at[0] >= self.rows[obj.at[1]].chars().count() {
                return refuse(format!("object {i} at {:?} is outside the grid", obj.at));
            }
            if !(obj.distance.is_finite() && obj.distance >= 0.0) {
                return refuse(format!("object {i} distance {}", obj.distance));
            }
            if !(obj.period.is_finite() && obj.period >= 0.0) {
                return refuse(format!("object {i} period {}", obj.period));
            }
        }
        self.models.check(None).map_err(LevelError::Invalid)?;
        Ok(())
    }

    pub fn load_models<M>(
        &self,
        loaders: &ModelLoaders<M>,
        max_bytes: Option<usize>,
    ) -> Result<BTreeMap<String, M>, ModelLoaderError> {
        self.models.check(max_bytes).map_err(|why| {
            let (model, reason) = why
                .split_once("model ")
                .and_then(|(_, rest)| rest.split_once(' '))
                .map_or(("".to_string(), why.clone()), |(name, rest)| {
                    (name.trim_matches('"').to_string(), rest.to_string())
                });
            ModelLoaderError::Failed { model, reason }
        })?;
        self.models.load(loaders)
    }

    pub fn size(&self) -> (f32, f32) {
        let wide = self.rows.iter().map(|r| r.chars().count()).max();
        (
            wide.unwrap_or(0) as f32 * self.cell,
            self.rows.len() as f32 * self.cell,
        )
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
            .map(|(_, t, at)| at + Vec3::Y * t.height)
            .collect()
    }

    pub fn surface_height(&self, at: Vec3) -> f32 {
        let (width, depth) = self.size();
        let x = ((at.x + width * 0.5) / self.cell).floor() as i32;
        let z = ((at.z + depth * 0.5) / self.cell).floor() as i32;
        if x < 0 || z < 0 {
            return 0.0;
        }
        self.rows
            .get(z as usize)
            .and_then(|row| row.chars().nth(x as usize))
            .and_then(|c| self.tiles.get(&c))
            .map_or(0.0, |t| match t.slope {
                Some(slope) => {
                    let along = match slope.dir {
                        SlopeDir::East | SlopeDir::West => {
                            (at.x + width * 0.5) / self.cell - x as f32
                        }
                        SlopeDir::South | SlopeDir::North => {
                            (at.z + depth * 0.5) / self.cell - z as f32
                        }
                    };
                    let frac = match slope.dir {
                        SlopeDir::East | SlopeDir::South => along,
                        SlopeDir::West | SlopeDir::North => 1.0 - along,
                    };
                    t.height - slope.rise * (1.0 - frac).clamp(0.0, 1.0)
                }
                None => t.height,
            })
    }

    pub fn objects(&self, kind: &str) -> Vec<(Vec3, &LevelObject)> {
        let size = self.size();
        self.objects
            .iter()
            .filter(|o| o.kind == kind)
            .map(|o| (o.position(self.cell, size), o))
            .collect()
    }

    pub fn tile_objects(&self, kind: &str) -> Vec<(Vec3, &ObjectDef)> {
        self.cells()
            .filter(|(_, t, _)| t.object.as_ref().is_some_and(|o| o.kind == kind))
            .map(|(_, t, at)| (at + Vec3::Y * t.height, t.object.as_ref().unwrap()))
            .collect()
    }

    pub const BINARY_MAGIC: &[u8; 4] = b"GLVL";
    pub const BINARY_VERSION: u32 = 1;

    pub fn to_binary(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(Self::BINARY_MAGIC);
        out.extend_from_slice(&Self::BINARY_VERSION.to_le_bytes());
        out.extend_from_slice(&self.cell.to_le_bytes());
        let write_len =
            |out: &mut Vec<u8>, len: usize| out.extend_from_slice(&(len as u32).to_le_bytes());
        write_len(&mut out, self.metadata.name.len());
        out.extend_from_slice(self.metadata.name.as_bytes());
        write_len(&mut out, self.metadata.target_times.len());
        for t in &self.metadata.target_times {
            out.extend_from_slice(&t.to_le_bytes());
        }
        out.extend_from_slice(&self.metadata.par.to_le_bytes());
        out.push(self.metadata.snow as u8);
        write_len(&mut out, self.rows.len());
        for row in &self.rows {
            write_len(&mut out, row.len());
            out.extend_from_slice(row.as_bytes());
        }
        out
    }

    pub fn from_binary(data: &[u8]) -> Result<Level, LevelError> {
        let mut pos = 0usize;
        let take = |pos: &mut usize, n: usize| -> Result<&[u8], LevelError> {
            if *pos + n > data.len() {
                return Err(LevelError::Invalid("binary level is truncated".into()));
            }
            let slice = &data[*pos..*pos + n];
            *pos += n;
            Ok(slice)
        };
        let _magic = take(&mut pos, 4)?;
        let _version = u32::from_le_bytes(take(&mut pos, 4)?.try_into().unwrap());
        let cell = f32::from_le_bytes(take(&mut pos, 4)?.try_into().unwrap());
        let name_len = u32::from_le_bytes(take(&mut pos, 4)?.try_into().unwrap()) as usize;
        let name = String::from_utf8_lossy(take(&mut pos, name_len)?).into_owned();
        let count = u32::from_le_bytes(take(&mut pos, 4)?.try_into().unwrap()) as usize;
        let mut target_times = Vec::with_capacity(count);
        for _ in 0..count {
            target_times.push(f32::from_le_bytes(take(&mut pos, 4)?.try_into().unwrap()));
        }
        let par = f32::from_le_bytes(take(&mut pos, 4)?.try_into().unwrap());
        let snow = take(&mut pos, 1)?[0] != 0;
        let row_count = u32::from_le_bytes(take(&mut pos, 4)?.try_into().unwrap()) as usize;
        let mut rows = Vec::with_capacity(row_count);
        for _ in 0..row_count {
            let len = u32::from_le_bytes(take(&mut pos, 4)?.try_into().unwrap()) as usize;
            rows.push(String::from_utf8_lossy(take(&mut pos, len)?).into_owned());
        }
        let mut tiles = BTreeMap::new();
        for row in &rows {
            for c in row.chars() {
                tiles.entry(c).or_insert_with(|| Tile {
                    height: 0.0,
                    colour: None,
                    mark: None,
                    slope: None,
                    object: None,
                });
            }
        }
        let level = Level {
            cell,
            rows,
            tiles,
            objects: Vec::new(),
            metadata: LevelMetadata {
                name,
                target_times,
                par,
                snow,
            },
            models: EmbeddedModels::empty(),
        };
        level.check()?;
        Ok(level)
    }
}

pub fn describe(models: &EmbeddedModels) -> String {
    let mut text = String::new();
    for (name, model) in &models.models {
        text.push_str(&format!(
            "model {name} format {} placements {}\n",
            model.format,
            models.placements_of(name).len()
        ));
    }
    for (i, placement) in models.placements.iter().enumerate() {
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
