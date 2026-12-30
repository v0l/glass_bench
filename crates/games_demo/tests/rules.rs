use glasswork_game::glam::{Vec2, Vec3};
use glasswork_games_demo::levels;
use glasswork_games_demo::rules::{LIVES, Outcome, THROWS};
use glasswork_games_demo::world::{Demo, Intent, World};

const DT: f32 = 1.0 / 60.0;

fn world(demo: Demo) -> World {
    let level = levels(None).unwrap()[demo as usize].clone();
    World::new(demo, level)
}

fn run(world: &mut World, steps: u32) {
    for _ in 0..steps {
        world.step(Intent::default(), DT, 1.6);
    }
}

#[test]
fn collecting_every_gem_wins_the_run() {
    let mut w = world(Demo::Walk);
    w.guards.clear();
    let gems = w.gems.clone();
    assert!(gems.len() >= 5);
    for gem in gems {
        assert_eq!(w.rules.outcome, Outcome::Playing);
        w.put(gem);
        run(&mut w, 2);
    }
    assert_eq!(w.rules.outcome, Outcome::Won);
    assert!(w.gems.is_empty() && w.rules.score > 0);
}

#[test]
fn a_guard_costs_a_life_and_sends_you_back_until_none_are_left() {
    let mut w = world(Demo::Walk);
    let start = w.player();
    for life in (0..LIVES).rev() {
        w.put(w.guards[0].at);
        run(&mut w, 2);
        assert_eq!(w.rules.lives, life);
        assert!(w.player().distance(start) < 0.5);
        run(&mut w, 120);
    }
    assert_eq!(w.rules.outcome, Outcome::Lost);
}

#[test]
fn guards_patrol_without_walking_through_walls() {
    let mut w = world(Demo::Walk);
    let before: Vec<Vec3> = w.guards.iter().map(|g| g.at).collect();
    let (width, _) = w.level.size();
    for _ in 0..20 {
        run(&mut w, 37);
        assert!(w.guards.iter().all(|g| g.at.x.abs() < width * 0.5 - 2.0));
    }
    assert!(
        w.guards
            .iter()
            .zip(before)
            .any(|(g, b)| g.at.distance(b) > 1.0)
    );
}

#[test]
fn knockdown_is_lost_when_the_balls_run_out_and_won_when_the_stacks_are_down() {
    let mut w = world(Demo::Sandbox);
    run(&mut w, 120);
    assert_eq!(w.rules.done, 0, "stacks must stand on their own");
    for _ in 0..THROWS + 3 {
        w.step(
            Intent {
                act: true,
                ..Intent::default()
            },
            DT,
            1.6,
        );
        w.look(1.2, 0.0);
    }
    assert_eq!(w.rules.throws, 0);
    run(&mut w, 400);
    assert_eq!(w.rules.outcome, Outcome::Lost);

    let mut w = world(Demo::Sandbox);
    for cube in &mut w.cubes {
        cube.down = true;
    }
    run(&mut w, 1);
    assert_eq!(w.rules.outcome, Outcome::Won);
}

fn uv_of(world: &World, at: Vec3, aspect: f32) -> Vec2 {
    let shot = world.shot;
    let ahead = (shot.target - shot.eye).normalize();
    let right = ahead.cross(shot.up).normalize();
    let up = right.cross(ahead);
    let away = at - shot.eye;
    let half = (shot.fov_y * 0.5).tan() * away.dot(ahead);
    let x = away.dot(right) / (half * aspect);
    let y = away.dot(up) / half;
    Vec2::new((x + 1.0) * 0.5, (1.0 - y) * 0.5)
}

#[test]
fn knockdown_can_be_won_by_aiming_at_the_stacks_on_any_screen() {
    for aspect in [1280.0 / 720.0, 390.0 / 844.0, 412.0 / 900.0] {
        let mut w = world(Demo::Sandbox);
        w.step(Intent::default(), DT, aspect);
        for cube in &w.cubes {
            let uv = uv_of(&w, cube.home, aspect);
            let seen = (0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y);
            assert!(seen, "{aspect}: {} is at {uv}", cube.home);
        }
        while w.rules.playing() && w.rules.throws > 0 {
            let Some(low) = w
                .cubes
                .iter()
                .filter(|c| !c.down)
                .min_by(|a, b| a.home.y.total_cmp(&b.home.y))
            else {
                break;
            };
            let at = w.physics.current(low.solid.body).unwrap().translation;
            let uv = uv_of(&w, at, aspect);
            w.point(uv, aspect);
            for _ in 0..150 {
                w.step(Intent::default(), DT, aspect);
            }
        }
        assert_eq!(
            w.rules.outcome,
            Outcome::Won,
            "{aspect}: {}/{}",
            w.rules.done,
            w.rules.goal
        );
    }
}

#[test]
fn walking_forward_from_the_start_picks_up_a_gem() {
    let mut w = world(Demo::Walk);
    w.guards.clear();
    for _ in 0..110 {
        let intent = Intent {
            walk: Vec2::Y,
            ..Intent::default()
        };
        w.step(intent, DT, 1.6);
    }
    assert_eq!(w.rules.done, 1);
}

fn route(world: &World, from: Vec3, to: Vec3) -> Vec<Vec3> {
    let level = &world.level;
    let rows: Vec<Vec<char>> = level.rows.iter().map(|r| r.chars().collect()).collect();
    let (width, depth) = level.size();
    let cell_of = |at: Vec3| {
        (
            ((at.x + width * 0.5) / level.cell) as usize,
            ((at.z + depth * 0.5) / level.cell) as usize,
        )
    };
    let centre = |(x, z): (usize, usize)| {
        Vec3::new(
            (x as f32 + 0.5) * level.cell - width * 0.5,
            0.0,
            (z as f32 + 0.5) * level.cell - depth * 0.5,
        )
    };
    let (start, goal) = (cell_of(from), cell_of(to));
    let mut came = std::collections::BTreeMap::from([(goal, goal)]);
    let mut queue = std::collections::VecDeque::from([goal]);
    while let Some((x, z)) = queue.pop_front() {
        let near = [
            (x + 1, z),
            (x.wrapping_sub(1), z),
            (x, z + 1),
            (x, z.wrapping_sub(1)),
        ];
        for next in near {
            let open = rows
                .get(next.1)
                .and_then(|r| r.get(next.0))
                .is_some_and(|c| level.tiles[c].height == 0.0);
            if open && !came.contains_key(&next) {
                came.insert(next, (x, z));
                queue.push_back(next);
            }
        }
    }
    let mut at = start;
    let mut path = Vec::new();
    while at != goal {
        at = *came.get(&at).unwrap_or_else(|| {
            panic!(
                "no way from {from} {start:?} to {to} {goal:?}, {} done",
                world.rules.done
            )
        });
        path.push(centre(at));
    }
    path
}

fn travel(world: &mut World, to: Vec3) {
    let done = world.rules.done;
    for stop in route(world, world.player(), to) {
        for _ in 0..600 {
            let away = stop - world.player();
            if away.x.hypot(away.z) < 0.3 || world.rules.done > done || !world.rules.playing() {
                break;
            }
            world.destination = Some(stop);
            let walk = if world.demo == Demo::Walk {
                Vec2::new(away.x, -away.z).normalize_or_zero()
            } else {
                Vec2::ZERO
            };
            let intent = Intent {
                walk,
                ..Intent::default()
            };
            world.step(intent, DT, 1.6);
        }
    }
}

#[test]
fn the_courier_can_be_finished_on_time_by_driving() {
    let mut w = world(Demo::Map);
    while let Some(drop) = w.target().filter(|_| w.rules.playing()) {
        travel(&mut w, drop);
    }
    assert_eq!(w.rules.outcome, Outcome::Won, "{:?}", w.rules);
}

#[test]
fn every_gem_can_be_walked_to() {
    let mut w = world(Demo::Walk);
    w.guards.clear();
    w.rig = glasswork_games_demo::world::RigKind::TopDown;
    w.step(Intent::default(), DT, 1.6);
    while let Some(gem) = w.gems.first().copied().filter(|_| w.rules.playing()) {
        let done = w.rules.done;
        travel(&mut w, gem);
        assert!(w.rules.done > done, "stuck at {} for {gem}", w.player());
    }
    assert_eq!(w.rules.outcome, Outcome::Won);
}

#[test]
fn the_courier_wins_by_delivering_and_loses_to_the_clock() {
    let mut w = world(Demo::Map);
    let first = w.target().unwrap();
    while let Some(drop) = w.target() {
        let before = w.rules.seconds;
        w.put(drop);
        run(&mut w, 2);
        assert!(w.rules.seconds > before);
        assert_ne!(w.target(), Some(first));
    }
    assert_eq!(w.rules.outcome, Outcome::Won);

    let mut late = world(Demo::Map);
    run(&mut late, 60 * 26);
    assert_eq!(late.rules.outcome, Outcome::Lost);
}
