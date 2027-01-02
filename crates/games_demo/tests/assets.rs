use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use glasswork::Renderer;
use glasswork_games_demo::app::App;
use glasswork_games_demo::course::Course;
use glasswork_games_demo::headless::renderer;
use glasswork_games_demo::kit::{Assets, ICONS, MODELS};

const SIZE: (f32, f32) = (640.0, 360.0);

fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

fn copy_to(folder: &Path) {
    for entry in std::fs::read_dir(shipped()).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, folder.join(path.file_name().unwrap())).unwrap();
    }
}

fn still(app: &mut App, r: &mut Renderer) -> Vec<u8> {
    let painted = app.frame(r, &[], 0.0, SIZE.0, SIZE.1);
    r.render(&painted).unwrap();
    r.read_rgba().unwrap().2
}

#[test]
fn every_model_and_texture_is_listed_with_its_source() {
    let listed = Assets::open(None).unwrap().list().unwrap();
    assert_eq!(listed.len(), MODELS.len() + ICONS.len());
    assert!(listed.iter().all(|a| a.from == "embedded"));
}

#[test]
fn a_changed_model_and_texture_change_the_drawn_still() {
    let folder = tempfile::tempdir().unwrap();
    copy_to(folder.path());
    let mut r = renderer().unwrap();
    let mut app = App::new(Course::all().unwrap()).unwrap();
    app.use_assets(Assets::open(Some(folder.path())).unwrap());
    app.open(0);
    still(&mut app, &mut r);
    let mut before = still(&mut app, &mut r);
    assert_eq!(before, still(&mut app, &mut r));

    for (from, to) in [
        ("tree.glb", "coin_gold.glb"),
        ("heart.png", "coin_gold.png"),
    ] {
        std::fs::copy(shipped().join(from), folder.path().join(to)).unwrap();
        let began = Instant::now();
        let mut after = still(&mut app, &mut r);
        while after == before {
            assert!(
                began.elapsed() < Duration::from_secs(60),
                "{to} never redrawn"
            );
            std::thread::sleep(Duration::from_millis(50));
            after = still(&mut app, &mut r);
        }
        std::thread::sleep(Duration::from_millis(500));
        still(&mut app, &mut r);
        before = still(&mut app, &mut r);
    }
}
