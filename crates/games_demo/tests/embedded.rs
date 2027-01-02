use glasswork_game::level::Level;
use glasswork_games_demo::course::Course;
use glasswork_games_demo::loaders::{glb_loaders, load_course_models};

#[test]
fn first_course_carries_an_embedded_glb_placed_twice() {
    let course = Course::all().unwrap().into_iter().next().unwrap();
    assert_eq!(course.models.len(), 1);
    let model = &course.models["star"];
    assert_eq!(model.format, "glb");
    assert_eq!(course.placements.len(), 2);
    assert!(course.placements.iter().all(|p| p.model == "star"));
}

#[test]
fn embedded_glb_loads_through_the_registered_loader() {
    let course = Course::all().unwrap().into_iter().next().unwrap();
    let loaders = glb_loaders();
    let level = Level {
        cell: 2.0,
        rows: Vec::new(),
        tiles: Default::default(),
        models: course.models.clone(),
        placements: course.placements.clone(),
    };
    let loaded = load_course_models(&level, &loaders).expect("embedded glb loads");
    assert_eq!(loaded.len(), 1);
    assert!(loaded.contains_key("star"));
}
