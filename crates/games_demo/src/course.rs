use glasswork_game::glam::Vec3;
use glasswork_game::level::{EmbeddedModel, EmbeddedModels, Level, LevelObject, PlacedModel, Tile};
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

impl MoverPlan {
    pub fn from_object(object: &LevelObject) -> Result<Self, String> {
        let kind = match object.kind.as_str() {
            "platform" => MoverKind::Platform,
            "saw" => MoverKind::Saw,
            other => return Err(format!("object kind {other:?} is not a mover")),
        };
        if !(object.period.is_finite() && object.period > 0.0) {
            return Err(format!("mover takes {} seconds", object.period));
        }
        Ok(Self {
            kind,
            top: object.top,
            to: object.offset().to_array(),
            seconds: object.period,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    name: String,
    par: f32,
    #[serde(default)]
    snow: bool,
    #[serde(default)]
    target_times: Vec<f32>,
    ground: Vec<String>,
    things: Vec<String>,
    #[serde(default)]
    movers: BTreeMap<char, MoverPlan>,
    #[serde(default)]
    objects: Vec<LevelObject>,
    #[serde(default)]
    slopes: BTreeMap<String, glasswork_game::level::Slope>,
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
    pub models: EmbeddedModels,
    things: Level,
}

fn tile(height: f32, mark: &str) -> Tile {
    Tile {
        height,
        colour: None,
        mark: (!mark.is_empty()).then(|| mark.to_string()),
        slope: None,
        object: None,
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
        for key in plan.slopes.keys() {
            if let Some(c) = key.chars().next() {
                tiles.entry(c).or_insert_with(|| tile(1.0, ""));
            }
        }
        for (key, slope) in &plan.slopes {
            let c = key
                .chars()
                .next()
                .ok_or_else(|| format!("slope key {key:?} is empty"))?;
            let t = tiles
                .get_mut(&c)
                .ok_or_else(|| format!("slope key {key:?} is not a ground tile"))?;
            t.slope = Some(*slope);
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
            objects: Vec::new(),
            metadata: glasswork_game::level::LevelMetadata {
                name: plan.name.clone(),
                target_times: plan.target_times.clone(),
                par: plan.par,
                snow: plan.snow,
            },
            models: EmbeddedModels::empty(),
        };
        let models = EmbeddedModels::new(plan.models, plan.placements, None)?;
        let things = Level {
            cell: CELL,
            rows: plan.things,
            tiles: marks,
            objects: Vec::new(),
            metadata: glasswork_game::level::LevelMetadata {
                name: plan.name.clone(),
                target_times: plan.target_times.clone(),
                par: plan.par,
                snow: plan.snow,
            },
            models: models.clone(),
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
        for object in &plan.objects {
            let plan = MoverPlan::from_object(object)?;
            let home = object.position(CELL, things.size()) + Vec3::Y * plan.top;
            movers.push((home, plan));
        }
        let course = Course {
            name: plan.name,
            par: plan.par,
            snow: plan.snow,
            ground,
            movers,
            models,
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
        self.ground.surface_height(at)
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
