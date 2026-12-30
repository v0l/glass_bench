use glam::Vec3;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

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
}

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
        Ok(())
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
            .map(|(_, _, at)| at)
            .collect()
    }
}
