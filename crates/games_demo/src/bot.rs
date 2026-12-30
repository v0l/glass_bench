use crate::course::{CELL, MoverKind};
use crate::world::{Intent, World};
use glasswork_game::glam::{Vec2, Vec3};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

type Cell = (i32, i32);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Stop {
    Cell(Cell),
    Mover(usize, usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    Walk,
    Jump,
    Bounce,
    Ride,
}

const WAYS: [Cell; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

pub struct Bot {
    size: (f32, f32),
    heights: BTreeMap<Cell, f32>,
    springs: BTreeSet<Cell>,
    plan: Vec<(Stop, Way)>,
    from: Option<Stop>,
    jewels: bool,
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

impl Bot {
    pub fn new(world: &World, jewels: bool) -> Bot {
        let mut bot = Bot {
            size: world.course.ground.size(),
            heights: BTreeMap::new(),
            springs: BTreeSet::new(),
            plan: Vec::new(),
            from: None,
            jewels,
        };
        let closed: BTreeSet<Cell> = world
            .spikes
            .iter()
            .chain(&world.trees)
            .map(|at| bot.cell(*at))
            .collect();
        bot.springs = world.springs.iter().map(|(at, _)| bot.cell(*at)).collect();
        for block in world.course.ground.blocks() {
            let cell = bot.cell(block.center);
            if !closed.contains(&cell) {
                bot.heights.insert(cell, block.half.y * 2.0);
            }
        }
        bot
    }

    fn cell(&self, at: Vec3) -> Cell {
        (
            ((at.x + self.size.0 * 0.5) / CELL).floor() as i32,
            ((at.z + self.size.1 * 0.5) / CELL).floor() as i32,
        )
    }

    fn middle(&self, cell: Cell) -> Vec3 {
        Vec3::new(
            (cell.0 as f32 + 0.5) * CELL - self.size.0 * 0.5,
            self.heights.get(&cell).copied().unwrap_or(0.0),
            (cell.1 as f32 + 0.5) * CELL - self.size.1 * 0.5,
        )
    }

    fn place(&self, world: &World, stop: Stop) -> Vec3 {
        match stop {
            Stop::Cell(cell) => self.middle(cell),
            Stop::Mover(i, end) => world.movers[i].ends()[end],
        }
    }

    fn exits(&self, world: &World, from: Stop) -> Vec<(Stop, Way, u32)> {
        let mut out = Vec::new();
        let at = self.place(world, from);
        let here = self.cell(at);
        let spring = matches!(from, Stop::Cell(c) if self.springs.contains(&c));
        for way in WAYS {
            for far in 1..=3 {
                let cell = (here.0 + way.0 * far, here.1 + way.1 * far);
                let Some(height) = self.heights.get(&cell) else {
                    continue;
                };
                let rise = height - at.y;
                let walks = matches!(from, Stop::Cell(_)) && far == 1 && rise.abs() < 0.1;
                let found = if spring {
                    (far <= 2 && rise < 3.1).then_some((Way::Bounce, 3))
                } else if walks {
                    Some((Way::Walk, 1))
                } else if rise < 1.1 && (far < 3 || rise < 0.1) {
                    Some((Way::Jump, 1 + 2 * far as u32))
                } else {
                    None
                };
                if let Some((way, cost)) = found {
                    out.push((Stop::Cell(cell), way, cost));
                }
                break;
            }
        }
        for (i, mover) in world.movers.iter().enumerate() {
            if mover.kind != MoverKind::Platform || spring {
                continue;
            }
            for (end, place) in mover.ends().into_iter().enumerate() {
                let away = place - at;
                let stop = Stop::Mover(i, end);
                match from {
                    Stop::Mover(own, _) if own == i => {
                        if stop != from {
                            out.push((stop, Way::Ride, 4));
                        }
                    }
                    Stop::Mover(..) => {}
                    Stop::Cell(_) => {
                        let straight = away.x.abs() < 0.1 || away.z.abs() < 0.1;
                        if straight && flat(away).length() < CELL * 2.1 && away.y < 1.1 {
                            out.push((stop, Way::Jump, 6));
                        }
                    }
                }
            }
        }
        out
    }

    fn search(&self, world: &World, from: Stop, goals: &BTreeSet<Cell>) -> Vec<(Stop, Way)> {
        let mut best = BTreeMap::from([(from, 0)]);
        let mut came: BTreeMap<Stop, (Stop, Way)> = BTreeMap::new();
        let mut queue = BinaryHeap::from([Reverse((0, from))]);
        while let Some(Reverse((cost, at))) = queue.pop() {
            if matches!(at, Stop::Cell(c) if goals.contains(&c)) {
                let mut plan = Vec::new();
                let mut stop = at;
                while let Some((before, way)) = came.get(&stop) {
                    plan.push((stop, *way));
                    stop = *before;
                }
                return plan;
            }
            if cost > best[&at] {
                continue;
            }
            for (next, way, more) in self.exits(world, at) {
                let total = cost + more;
                if best.get(&next).is_none_or(|b| total < *b) {
                    best.insert(next, total);
                    came.insert(next, (at, way));
                    queue.push(Reverse((total, next)));
                }
            }
        }
        Vec::new()
    }

    fn replan(&mut self, world: &World) {
        let from = Stop::Cell(self.cell(world.feet()));
        self.from = Some(from);
        self.plan.clear();
        if self.jewels {
            let left = world.jewels.iter().filter(|j| !j.taken);
            let goals = left.map(|j| self.cell(j.at)).collect();
            self.plan = self.search(world, from, &goals);
        }
        if self.plan.is_empty() {
            let goals = BTreeSet::from([self.cell(world.goal)]);
            self.plan = self.search(world, from, &goals);
        }
    }

    fn press(&self, world: &World, towards: Vec3, jump: bool) -> Intent {
        let ahead = flat(world.shot.target - world.shot.eye).normalize_or(Vec3::NEG_Z);
        let right = ahead.cross(Vec3::Y);
        Intent {
            walk: Vec2::new(towards.dot(right), towards.dot(ahead)).clamp_length_max(1.0),
            turn: Vec2::ZERO,
            jump,
            hold: true,
        }
    }

    fn saw_near(&self, world: &World, at: Vec3) -> bool {
        world
            .movers
            .iter()
            .filter(|m| m.kind == MoverKind::Saw)
            .any(|m| {
                let soon = [0.0, 0.2, 0.4, 0.6].map(|t| m.path(world.time + t));
                (m.at.y - at.y).abs() < 1.2 && soon.iter().any(|s| flat(*s - at).length() < 1.7)
            })
    }

    pub fn intent(&mut self, world: &World) -> Intent {
        if !world.playing() {
            return Intent::default();
        }
        let feet = world.feet();
        let grounded = world.grounded();
        if self.plan.is_empty() && grounded {
            self.replan(world);
        }
        let Some((stop, way)) = self.plan.last().copied() else {
            let towards = (flat(world.goal - feet)).clamp_length_max(1.0);
            return self.press(world, towards, false);
        };
        let from = self.from.unwrap_or(stop);
        let target = match stop {
            Stop::Cell(_) => self.place(world, stop),
            Stop::Mover(i, _) => world.movers[i].at,
        };
        let away = flat(target - feet);
        let arrived = match way {
            Way::Ride => (world.movers_end(stop_mover(stop)) - target).length() < 0.25,
            Way::Walk => away.length() < 0.45,
            Way::Jump | Way::Bounce => away.length() < 0.8 && (feet.y - target.y).abs() < 0.2,
        };
        let spring = matches!(stop, Stop::Cell(c) if self.springs.contains(&c));
        let bounced = spring && world.rise > 9.0;
        if (grounded && arrived) || bounced {
            self.plan.pop();
            self.from = Some(stop);
            return self.press(world, away, false);
        }
        let start = self.place(world, from);
        let lost = grounded
            && matches!(from, Stop::Cell(_))
            && matches!(stop, Stop::Cell(_))
            && flat(feet - start).length() > 1.7
            && away.length() > 1.7;
        let dropped = grounded
            && matches!(from, Stop::Mover(i, _)
            if flat(feet - world.movers[i].at).length() > 1.6 && away.length() > 1.6);
        if lost || dropped {
            self.replan(world);
            return Intent::default();
        }
        if way == Way::Ride {
            return self.press(world, away * 2.0, false);
        }
        if !grounded {
            let falling = world.rise < 0.5;
            let short = away.length() > 0.7 && (feet.y < target.y + 0.5);
            let towards = away * if away.length() < 0.5 { 1.0 } else { 3.0 };
            return self.press(world, towards, way == Way::Jump && falling && short);
        }
        if way == Way::Walk {
            if self.saw_near(world, target) && !self.saw_near(world, feet) {
                return self.press(world, Vec3::ZERO, false);
            }
            let foe = world
                .foes
                .iter()
                .any(|f| f.flat.is_none() && (f.at - feet).length() < 1.5);
            return self.press(world, away * 3.0, foe);
        }
        let hub = match from {
            Stop::Cell(_) => start,
            Stop::Mover(i, _) => world.movers[i].at,
        };
        let ready = [stop, from].into_iter().all(|s| match s {
            Stop::Cell(_) => true,
            Stop::Mover(i, end) => {
                let place = world.movers[i].ends()[end];
                (world.movers[i].at - place).length() < 0.35
            }
        });
        let clear = !self.saw_near(world, target) || self.saw_near(world, feet);
        if !ready || !clear {
            return self.press(world, flat(hub - feet) * 2.0, false);
        }
        let line = flat(target - hub).normalize_or_zero();
        let gone = flat(feet - hub).dot(line);
        self.press(world, away * 3.0, gone > 0.55)
    }
}

fn stop_mover(stop: Stop) -> (usize, usize) {
    match stop {
        Stop::Mover(i, end) => (i, end),
        Stop::Cell(_) => (0, 0),
    }
}
