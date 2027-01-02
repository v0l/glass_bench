use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: u32 = 2;
pub const SAVE_FILE: &str = "progress.redb";
const VALUES: TableDefinition<&str, &[u8]> = TableDefinition::new("values");
const META: TableDefinition<&str, u64> = TableDefinition::new("meta");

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

impl From<redb::Error> for StoreError {
    fn from(e: redb::Error) -> Self {
        StoreError(e.to_string())
    }
}

impl From<redb::StorageError> for StoreError {
    fn from(e: redb::StorageError) -> Self {
        StoreError(e.to_string())
    }
}

impl From<redb::CommitError> for StoreError {
    fn from(e: redb::CommitError) -> Self {
        StoreError(e.to_string())
    }
}

impl From<redb::DatabaseError> for StoreError {
    fn from(e: redb::DatabaseError) -> Self {
        StoreError(e.to_string())
    }
}

impl From<redb::TableError> for StoreError {
    fn from(e: redb::TableError) -> Self {
        StoreError(e.to_string())
    }
}

impl From<redb::TransactionError> for StoreError {
    fn from(e: redb::TransactionError) -> Self {
        StoreError(e.to_string())
    }
}

pub type StoreResult<T> = Result<T, StoreError>;

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    db: Database,
    _sandbox: Option<tempfile::TempDir>,
}

fn init(db: &Database) -> StoreResult<()> {
    let txn = db.begin_write()?;
    {
        let _ = txn.open_table(VALUES)?;
        let mut meta = txn.open_table(META)?;
        meta.insert("version", SCHEMA_VERSION as u64)?;
    }
    txn.commit()?;
    log::info!("progress store initialised at schema {SCHEMA_VERSION}");
    Ok(())
}

fn migrate(db: &Database, version: u32) -> StoreResult<u32> {
    if version > SCHEMA_VERSION {
        return Err(StoreError(format!("unsupported store version {version}")));
    }
    let mut current = version;
    while current < SCHEMA_VERSION {
        let txn = db.begin_write()?;
        {
            let mut values = txn.open_table(VALUES)?;
            let mut meta = txn.open_table(META)?;
            match current {
                1 => {
                    values.remove("legacy_best")?;
                }
                _ => {
                    return Err(StoreError(format!("unsupported store version {current}")));
                }
            }
            current += 1;
            meta.insert("version", current as u64)?;
        }
        txn.commit()?;
        log::info!("progress store migrated from version {version} to {current}");
    }
    Ok(current)
}

fn is_corrupt(e: &redb::DatabaseError) -> bool {
    match e {
        redb::DatabaseError::Storage(redb::StorageError::Corrupted(_)) => true,
        redb::DatabaseError::Storage(redb::StorageError::Io(e)) => {
            e.kind() == std::io::ErrorKind::InvalidData
        }
        _ => false,
    }
}

impl Store {
    pub fn open(dir: impl Into<PathBuf>) -> StoreResult<Store> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(SAVE_FILE);
        let existed = path.exists();
        let db = if existed {
            match Database::open(path.clone()) {
                Ok(db) => db,
                Err(e) if is_corrupt(&e) => {
                    let backup = path.with_extension("redb.corrupt");
                    std::fs::rename(&path, &backup).map_err(|rename| {
                        StoreError(format!(
                            "progress store corrupt but could not move aside: {rename}"
                        ))
                    })?;
                    log::warn!(
                        "progress store corrupt, moved aside to {}: {e}",
                        backup.display()
                    );
                    Database::create(&path)?
                }
                Err(e) => return Err(StoreError(e.to_string())),
            }
        } else {
            Database::create(&path)?
        };
        let store = Store {
            dir,
            db,
            _sandbox: None,
        };
        let version = store.version()?;
        if version == 0 {
            init(&store.db)?;
        } else if version < SCHEMA_VERSION {
            migrate(&store.db, version)?;
        } else if version > SCHEMA_VERSION {
            return Err(StoreError(format!("unsupported store version {version}")));
        } else if existed {
            log::info!(
                "progress store loaded from {} version {version}",
                path.display()
            );
        }
        Ok(store)
    }

    pub fn open_in_sandbox() -> StoreResult<Store> {
        let sandbox = tempfile::Builder::new()
            .prefix("glasswork_game_store_")
            .tempdir()
            .map_err(StoreError::from)?;
        let mut store = Self::open(sandbox.path())?;
        store._sandbox = Some(sandbox);
        Ok(store)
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

    pub fn version(&self) -> StoreResult<u32> {
        let read = self.db.begin_read()?;
        match read.open_table(META) {
            Ok(meta) => Ok(meta.get("version")?.map(|v| v.value() as u32).unwrap_or(0)),
            Err(redb::TableError::TableDoesNotExist(_)) => Ok(0),
            Err(e) => Err(e.into()),
        }
    }

    pub fn get<T: for<'a> Deserialize<'a>>(&self, key: &str) -> StoreResult<Option<T>> {
        let read = self.db.begin_read()?;
        let values = match read.open_table(VALUES) {
            Ok(values) => values,
            Err(redb::TableError::TableDoesNotExist(_)) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        match values.get(key)? {
            None => Ok(None),
            Some(bytes) => serde_json::from_slice::<T>(bytes.value())
                .map(Some)
                .map_err(|e| StoreError(format!("value for {key} unreadable: {e}"))),
        }
    }

    pub fn set<T: Serialize>(&mut self, key: &str, value: &T) -> StoreResult<()> {
        let bytes = serde_json::to_vec(value)?;
        let result = (|| -> StoreResult<()> {
            let txn = self.db.begin_write()?;
            {
                txn.open_table(META)?;
                let mut values = txn.open_table(VALUES)?;
                values.insert(key, bytes.as_slice())?;
            }
            txn.commit()?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                log::debug!("progress store saved {key}");
                Ok(())
            }
            Err(e) => {
                log::error!("progress store save failed for {key}: {e}");
                Err(e)
            }
        }
    }

    pub fn remove(&mut self, key: &str) -> StoreResult<()> {
        let result = (|| -> StoreResult<()> {
            let txn = self.db.begin_write()?;
            {
                let mut values = txn.open_table(VALUES)?;
                values.remove(key)?;
            }
            txn.commit()?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                log::debug!("progress store removed {key}");
                Ok(())
            }
            Err(e) => {
                log::error!("progress store remove failed for {key}: {e}");
                Err(e)
            }
        }
    }

    pub fn list(&self) -> Vec<String> {
        let read = match self.db.begin_read() {
            Ok(read) => read,
            Err(_) => return Vec::new(),
        };
        let values = match read.open_table(VALUES) {
            Ok(values) => values,
            Err(_) => return Vec::new(),
        };
        values
            .iter()
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok().map(|(key, _)| key.value().to_string()))
            .collect()
    }
}
