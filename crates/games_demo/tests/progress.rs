use glasswork_game::store::Store;
use glasswork_games_demo::app::{App, Best, best_key};
use glasswork_games_demo::course::Course;

#[test]
fn best_times_and_unlocks_survive_a_restart() {
    let dir = std::env::temp_dir().join(format!("glasswork_demo_progress_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = Store::open(&dir).unwrap();
    store
        .set(
            &best_key("First Steps"),
            &Best {
                seconds: 33.0,
                stars: [true, false, true],
            },
        )
        .unwrap();
    store.set("unlocked", &3u32).unwrap();
    drop(store);
    let store = Store::open(&dir).unwrap();
    let app = App::with_store(Course::all().unwrap(), Some(store)).unwrap();
    assert_eq!(
        app.best[0],
        Some(Best {
            seconds: 33.0,
            stars: [true, false, true]
        })
    );
    assert_eq!(app.best[1], None);
    assert_eq!(app.unlocked(), 3);
    assert_eq!(app.screen(), glasswork_games_demo::app::Screen::Title);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn locked_courses_refuse_to_open() {
    let dir = std::env::temp_dir().join(format!("glasswork_demo_locked_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::open(&dir).unwrap();
    let mut app = App::with_store(Course::all().unwrap(), Some(store)).unwrap();
    assert_eq!(app.unlocked(), 1);
    app.open(2);
    assert_eq!(app.screen(), glasswork_games_demo::app::Screen::Title);
    app.open(0);
    assert_eq!(app.screen(), glasswork_games_demo::app::Screen::Course(0));
    let _ = std::fs::remove_dir_all(&dir);
}
