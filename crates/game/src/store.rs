use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: u32 = 2;
pub const SAVE_FILE: &str = "progress.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreError(String);

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StoreError {}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError(e.to_string())
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(e: serde_json::Error) -> Self {
        StoreError(e.to_string())
    }
}

pub type StoreResult<T> = Result<T, StoreError>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StoreFile {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub values: BTreeMap<String, serde_json::Value>,
}

impl StoreFile {
    fn migrate(self) -> StoreResult<Self> {
        if self.version > SCHEMA_VERSION {
            return Err(StoreError(format!(
                "unsupported store version {}",
                self.version
            )));
        }
        let mut file = self;
        while file.version < SCHEMA_VERSION {
            match file.version {
                0 | 1 => file = migrate_v1(file)?,
                _ => {
                    return Err(StoreError(format!(
                        "unsupported store version {}",
                        file.version
                    )));
                }
            }
        }
        Ok(file)
    }
}

fn migrate_v1(mut file: StoreFile) -> StoreResult<StoreFile> {
    let _ = file.values.remove("legacy_best");
    file.version = 2;
    Ok(file)
}

#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
    file: StoreFile,
}

impl Store {
    pub fn open(dir: impl Into<PathBuf>) -> StoreResult<Store> {
        let dir = dir.into();
        let path = dir.join(SAVE_FILE);
        let file = match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<StoreFile>(&text) {
                Ok(file) if file.version == 0 && !file.values.is_empty() => StoreFile {
                    version: 1,
                    values: file.values,
                }
                .migrate()?,
                Ok(file) => file.migrate()?,
                Err(e) => {
                    let backup = path.with_extension("json.corrupt");
                    let _ = std::fs::rename(&path, backup);
                    return Err(StoreError(format!(
                        "saved progress unreadable, moved aside: {e}"
                    )));
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => StoreFile::default(),
            Err(e) => return Err(StoreError(e.to_string())),
        };
        Ok(Store { dir, file })
    }

    pub fn open_in_sandbox() -> StoreResult<Store> {
        let dir = std::env::temp_dir()
            .join("glasswork_game_store")
            .join(std::process::id().to_string());
        std::fs::create_dir_all(&dir)?;
        Self::open(dir)
    }

    pub fn default_dir(app_id: &str) -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", app_id).map(|dirs| dirs.data_dir().to_path_buf())
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(SAVE_FILE)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn version(&self) -> u32 {
        self.file.version
    }

    pub fn get<T: serde::de::DeserializeOwned>(&self, key: &str) -> StoreResult<Option<T>> {
        match self.file.values.get(key) {
            None => Ok(None),
            Some(value) => serde_json::from_value(value.clone())
                .map(Some)
                .map_err(|e| StoreError(format!("value for {key} unreadable: {e}"))),
        }
    }

    pub fn set<T: Serialize>(&mut self, key: &str, value: &T) -> StoreResult<()> {
        let stored = serde_json::to_value(value)?;
        self.file.values.insert(key.to_string(), stored);
        self.save()
    }

    pub fn remove(&mut self, key: &str) -> StoreResult<()> {
        self.file.values.remove(key);
        self.save()
    }

    pub fn list(&self) -> Vec<String> {
        self.file.values.keys().cloned().collect()
    }

    fn save(&self) -> StoreResult<()> {
        std::fs::create_dir_all(&self.dir)?;
        let text = serde_json::to_string_pretty(&self.file)?;
        let tmp = self.path().with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, self.path())?;
        Ok(())
    }
}
