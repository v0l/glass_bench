use glasswork_game::store::{SCHEMA_VERSION, Store};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

fn sandbox() -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!("glasswork_game_test_{}_{}", std::process::id(), n))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Record {
    seconds: f32,
    stars: [bool; 3],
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
    assert_eq!(store.version(), SCHEMA_VERSION);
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
fn migrate_v1_drops_legacy_best_and_keeps_new_keys() {
    let dir = sandbox();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("progress.json"), r#"{"version":1,"values":{"legacy_best":12.0,"best:A":{"seconds":9.0,"stars":[true,true,false]}}}"#).unwrap();
    let store = Store::open(&dir).unwrap();
    assert_eq!(store.version(), SCHEMA_VERSION);
    assert_eq!(store.get::<u32>("legacy_best").unwrap(), None);
    assert_eq!(
        store.get::<Record>("best:A").unwrap().map(|r| r.seconds),
        Some(9.0)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn migrate_bare_values_file_without_version() {
    let dir = sandbox();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("progress.json"), r#"{"values":{"unlocked":3}}"#).unwrap();
    let store = Store::open(&dir).unwrap();
    assert_eq!(store.get::<u32>("unlocked").unwrap(), Some(3));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn future_version_is_refused() {
    let dir = sandbox();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("progress.json"), r#"{"version":99,"values":{}}"#).unwrap();
    assert!(Store::open(&dir).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_file_is_moved_aside_and_reported() {
    let dir = sandbox();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("progress.json"), "{not json").unwrap();
    assert!(Store::open(&dir).is_err());
    assert!(dir.join("progress.json.corrupt").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sandbox_helper_stays_in_temp() {
    let mut store = Store::open_in_sandbox().unwrap();
    store.set("k", &1u32).unwrap();
    assert_eq!(store.get::<u32>("k").unwrap(), Some(1));
    assert!(store.path().starts_with(std::env::temp_dir()));
}
