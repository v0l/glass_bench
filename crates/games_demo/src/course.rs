use glasswork_game::glam::Vec3;
use glasswork_game::level::{EmbeddedModel, Level, PlacedModel, Tile};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

pub const CELL: f32 = 2.0;
pub const OVER_GAP: f32 = 1.0;
const BUILT_IN: [&str; 5] = [
    include_str!("../courses/1-first-steps.toml"),
    include_str!("../courses/2-lift-off.toml"),
    include_str!("../courses/3-bounce-house.toml"),
    include_str!("../courses/4-frost-mill.toml"),
    include_str!("../courses/5-the-summit.toml"),
];
const THINGS: [(char, &str); 10] = [
    ('c', "coin"),
    ('j', "jewel"),
    ('o', "foe"),
    ('k', "flag"),
    ('s', "start"),
    ('g', "goal"),
    ('^', "spikes"),
    ('=', "spring"),
    ('t', "tree"),
    ('.', ""),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MoverKind {
    Platform,
    Saw,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoverPlan {
    pub kind: MoverKind,
    pub top: f32,
    pub to: [f32; 3],
    pub seconds: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    name: String,
    par: f32,
    #[serde(default)]
    snow: bool,
    ground: Vec<String>,
    things: Vec<String>,
    #[serde(default)]
    movers: BTreeMap<char, MoverPlan>,
    #[serde(default)]
    models: Vec<EmbeddedModel>,
    #[serde(default)]
    placements: Vec<PlacedModel>,
}

#[derive(Clone, Debug)]
pub struct Course {
    pub name: String,
    pub par: f32,
    pub snow: bool,
    pub ground: Level,
    pub movers: Vec<(Vec3, MoverPlan)>,
    pub models: BTreeMap<String, EmbeddedModel>,
    pub placements: Vec<PlacedModel>,
    things: Level,
}

fn tile(height: f32, mark: &str) -> Tile {
    Tile {
        height,
        colour: None,
        mark: (!mark.is_empty()).then(|| mark.to_string()),
    }
}

fn check(rows: &[String], tiles: &BTreeMap<char, Tile>, what: &str) -> Result<(), String> {
    for (z, row) in rows.iter().enumerate() {
        if let Some(c) = row.chars().find(|c| !tiles.contains_key(c)) {
            return Err(format!("{what} row {z} uses {c:?}, which means nothing"));
        }
    }
    Ok(())
}

impl Course {
    pub fn all() -> Result<Vec<Course>, String> {
        BUILT_IN.iter().map(|text| Course::parse(text)).collect()
    }

    pub fn load(path: &Path) -> Result<Course, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("course {} not read: {e}", path.display()))?;
        Course::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Course, String> {
        let plan: Plan = toml::from_str(text).map_err(|e| format!("course not parsed: {e}"))?;
        let mut tiles = BTreeMap::from([('.', tile(0.0, ""))]);
        for height in 1..=9u8 {
            tiles.insert(char::from(b'0' + height), tile(f32::from(height), ""));
        }
        check(&plan.ground, &tiles, "ground")?;
        let mut marks: BTreeMap<char, Tile> =
            THINGS.iter().map(|(c, m)| (*c, tile(0.0, m))).collect();
        for c in plan.movers.keys() {
            marks.insert(*c, tile(0.0, &c.to_string()));
        }
        check(&plan.things, &marks, "things")?;
        let shape =
            |rows: &[String]| -> Vec<usize> { rows.iter().map(|r| r.chars().count()).collect() };
        if shape(&plan.ground) != shape(&plan.things) {
            return Err("ground and things are not the same shape".into());
        }
        let ground = Level {
            cell: CELL,
            rows: plan.ground,
            tiles,
            models: Default::default(),
            placements: Default::default(),
        };
        let mut models: BTreeMap<String, EmbeddedModel> = BTreeMap::new();
        for model in plan.models {
            if model.name.trim().is_empty() {
                return Err("model has no name".into());
            }
            if models.contains_key(&model.name) {
                return Err(format!("duplicate model {}", model.name));
            }
            models.insert(model.name.clone(), model);
        }
        for placement in &plan.placements {
            if !models.contains_key(&placement.model) {
                return Err(format!("placement uses unknown model {}", placement.model));
            }
        }
        let things = Level {
            cell: CELL,
            rows: plan.things,
            tiles: marks,
            models,
            placements: plan.placements,
        };
        let mut movers = Vec::new();
        for (c, mover) in plan.movers {
            if mover.seconds.is_nan() || mover.seconds <= 0.0 {
                return Err(format!("mover {c} takes {} seconds", mover.seconds));
            }
            for at in things.marks(&c.to_string()) {
                movers.push((at + Vec3::Y * mover.top, mover.clone()));
            }
        }
        let course = Course {
            name: plan.name,
            par: plan.par,
            snow: plan.snow,
            ground,
            movers,
            models: things.models.clone(),
            placements: things.placements.clone(),
            things,
        };
        for (mark, wanted) in [("start", 1), ("goal", 1)] {
            let found = course.places(mark).len();
            if found != wanted {
                return Err(format!("{found} {mark} marks, needs {wanted}"));
            }
        }
        Ok(course)
    }

    pub fn height(&self, at: Vec3) -> f32 {
        let (width, depth) = self.ground.size();
        let x = ((at.x + width * 0.5) / CELL).floor();
        let z = ((at.z + depth * 0.5) / CELL).floor();
        if x < 0.0 || z < 0.0 {
            return 0.0;
        }
        self.ground
            .rows
            .get(z as usize)
            .and_then(|row| row.chars().nth(x as usize))
            .and_then(|c| self.ground.tiles.get(&c))
            .map_or(0.0, |t| t.height)
    }

    pub fn places(&self, mark: &str) -> Vec<Vec3> {
        let near = [Vec3::ZERO, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z];
        self.things
            .marks(mark)
            .into_iter()
            .map(|at| {
                let own = self.height(at);
                let around = near
                    .iter()
                    .map(|way| self.height(at + *way * CELL))
                    .fold(0.0, f32::max);
                at + Vec3::Y * if own > 0.0 { own } else { around + OVER_GAP }
            })
            .collect()
    }
}
