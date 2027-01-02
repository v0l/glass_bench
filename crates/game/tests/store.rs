#![cfg(feature = "store")]

use glasswork_game::store::{SCHEMA_VERSION, Store};
use redb::TableDefinition;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

fn sandbox() -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!("glasswork_game_test_{}_{}", std::process::id(), n))
}

const VALUES: TableDefinition<&str, &[u8]> = TableDefinition::new("values");
const META: TableDefinition<&str, u64> = TableDefinition::new("meta");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Record {
    seconds: f32,
    stars: [bool; 3],
}

fn raw_store(dir: &PathBuf, version: u64, entries: &[(&str, &str)]) {
    std::fs::create_dir_all(dir).unwrap();
    let db = redb::Database::create(dir.join("progress.redb")).unwrap();
    let txn = db.begin_write().unwrap();
    {
        let mut meta = txn.open_table(META).unwrap();
        meta.insert("version", version).unwrap();
        let mut values = txn.open_table(VALUES).unwrap();
        for (key, value) in entries {
            values.insert(*key, value.as_bytes()).unwrap();
        }
    }
    txn.commit().unwrap();
}

#[test]
fn set_and_get_round_trip_and_list() {
    let dir = sandbox();
    let mut store = Store::open(&dir).unwrap();
    assert_eq!(store.get::<Record>("best:First Steps").unwrap(), None);
    store
        .set(
            "best:First Steps",
            &Record {
                seconds: 42.5,
                stars: [true, false, true],
            },
        )
        .unwrap();
    store.set("unlocked", &2u32).unwrap();
    assert_eq!(
        store.list(),
        vec!["best:First Steps".to_string(), "unlocked".to_string()]
    );
    drop(store);
    let store = Store::open(&dir).unwrap();
    assert_eq!(store.version().unwrap(), SCHEMA_VERSION);
    assert_eq!(
        store.get::<Record>("best:First Steps").unwrap(),
        Some(Record {
            seconds: 42.5,
            stars: [true, false, true]
        })
    );
    assert_eq!(store.get::<u32>("unlocked").unwrap(), Some(2));
    assert!(store.get::<u32>("best:First Steps").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn remove_deletes_a_key() {
    let dir = sandbox();
    let mut store = Store::open(&dir).unwrap();
    store.set("unlocked", &2u32).unwrap();
    store.remove("unlocked").unwrap();
    assert_eq!(store.get::<u32>("unlocked").unwrap(), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn migrate_v1_drops_legacy_best_and_keeps_new_keys() {
    let dir = sandbox();
    raw_store(
        &dir,
        1,
        &[
            ("legacy_best", "12.0"),
            ("best:A", r#"{"seconds":9.0,"stars":[true,true,false]}"#),
        ],
    );
    let store = Store::open(&dir).unwrap();
    assert_eq!(store.version().unwrap(), SCHEMA_VERSION);
    assert_eq!(store.get::<u32>("legacy_best").unwrap(), None);
    assert_eq!(
        store.get::<Record>("best:A").unwrap().map(|r| r.seconds),
        Some(9.0)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn future_version_is_refused() {
    let dir = sandbox();
    raw_store(&dir, 99, &[]);
    assert!(Store::open(&dir).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_file_is_moved_aside_and_a_fresh_store_opens() {
    let dir = sandbox();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("progress.redb"), "{not a database").unwrap();
    let mut store = Store::open(&dir).unwrap();
    assert!(dir.join("progress.redb.corrupt").exists());
    assert_eq!(store.get::<u32>("unlocked").unwrap(), None);
    store.set("unlocked", &1u32).unwrap();
    assert_eq!(store.get::<u32>("unlocked").unwrap(), Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn opening_the_same_folder_twice_keeps_the_first_file() {
    let dir = sandbox();
    let mut first = Store::open(&dir).unwrap();
    first.set("unlocked", &2u32).unwrap();
    assert!(Store::open(&dir).is_err());
    assert!(!dir.join("progress.redb.corrupt").exists());
    drop(first);
    let reopened = Store::open(&dir).unwrap();
    assert_eq!(reopened.get::<u32>("unlocked").unwrap(), Some(2));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sandbox_helper_stays_in_temp() {
    let mut store = Store::open_in_sandbox().unwrap();
    store.set("k", &1u32).unwrap();
    assert_eq!(store.get::<u32>("k").unwrap(), Some(1));
    assert!(store.path().starts_with(std::env::temp_dir()));
}
