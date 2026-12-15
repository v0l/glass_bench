use crate::prelude::*;
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Index(usize),
    Number(f32),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    Toggle(bool),
    Choice {
        options: Vec<String>,
        selected: usize,
    },
    Number {
        value: f32,
        min: f32,
        max: f32,
        step: f32,
    },
    Text(String),
    Action,
    Link(Vec<Row>),
    Heading,
    Info(String),
    Picker {
        options: Vec<String>,
        selected: usize,
    },
    Custom,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    pub value: Option<String>,
    pub unit: Option<String>,
    pub kind: RowKind,
}

impl Row {
    fn new(id: &str, label: &str, kind: RowKind) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: None,
            value: None,
            unit: None,
            kind,
        }
    }

    pub fn toggle(id: &str, label: &str, on: bool) -> Self {
        Self::new(id, label, RowKind::Toggle(on))
    }

    pub fn choice(id: &str, label: &str, options: &[&str], selected: usize) -> Self {
        Self::new(
            id,
            label,
            RowKind::Choice {
                options: options.iter().map(|s| s.to_string()).collect(),
                selected: selected.min(options.len().saturating_sub(1)),
            },
        )
    }

    pub fn number(id: &str, label: &str, value: f32, min: f32, max: f32, step: f32) -> Self {
        Self::new(
            id,
            label,
            RowKind::Number {
                value: value.clamp(min, max),
                min,
                max,
                step,
            },
        )
    }

    pub fn text(id: &str, label: &str, value: &str) -> Self {
        Self::new(id, label, RowKind::Text(value.into()))
    }

    pub fn action(id: &str, label: &str) -> Self {
        Self::new(id, label, RowKind::Action)
    }

    pub fn link(id: &str, label: &str, rows: Vec<Row>) -> Self {
        Self::new(id, label, RowKind::Link(rows))
    }

    pub fn heading(id: &str, label: &str) -> Self {
        Self::new(id, label, RowKind::Heading)
    }

    pub fn info(id: &str, label: &str, value: &str) -> Self {
        Self::new(id, label, RowKind::Info(value.into()))
    }

    pub fn picker(id: &str, label: &str, options: &[&str], selected: usize) -> Self {
        Self::new(
            id,
            label,
            RowKind::Picker {
                options: options.iter().map(|s| s.to_string()).collect(),
                selected: selected.min(options.len().saturating_sub(1)),
            },
        )
    }

    pub fn custom(id: &str, label: &str) -> Self {
        Self::new(id, label, RowKind::Custom)
    }

    pub fn detail(mut self, d: &str) -> Self {
        self.detail = Some(d.into());
        self
    }

    pub fn value(mut self, v: &str) -> Self {
        self.value = Some(v.into());
        self
    }

    pub fn unit(mut self, u: &str) -> Self {
        self.unit = Some(u.into());
        self
    }

    pub fn focusable(&self) -> bool {
        !matches!(self.kind, RowKind::Heading | RowKind::Info(_))
    }

    pub fn summary(&self) -> String {
        match &self.kind {
            RowKind::Toggle(on) => if *on { "On" } else { "Off" }.into(),
            RowKind::Choice { options, selected } => {
                options.get(*selected).cloned().unwrap_or_default()
            }
            RowKind::Number { value, step, .. } => {
                if step.fract() == 0.0 && value.fract() == 0.0 {
                    format!("{}", *value as i64)
                } else {
                    format!("{value:.1}")
                }
            }
            RowKind::Text(t) => t.clone(),
            RowKind::Info(v) => v.clone(),
            RowKind::Picker { options, selected } => {
                options.get(*selected).cloned().unwrap_or_default()
            }
            RowKind::Action | RowKind::Link(_) => self.value.clone().unwrap_or_default(),
            RowKind::Heading | RowKind::Custom => String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Category {
    pub id: String,
    pub label: String,
    pub rows: Vec<Row>,
    pub icon: Option<String>,
    pub summary: Option<String>,
    pub tint: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    pub rows: Vec<Row>,
}

impl Section {
    pub fn new(title: &str, rows: Vec<Row>) -> Self {
        Self {
            title: title.into(),
            rows,
        }
    }
}

impl Category {
    pub fn new(id: &str, label: &str, rows: Vec<Row>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            rows,
            icon: None,
            summary: None,
            tint: None,
        }
    }

    pub fn sections(id: &str, label: &str, sections: Vec<Section>) -> Self {
        let mut rows = Vec::new();
        for (i, s) in sections.into_iter().enumerate() {
            rows.push(Row::heading(&format!("section{i}"), &s.title));
            rows.extend(s.rows);
        }
        Self::new(id, label, rows)
    }

    pub fn tint(mut self, rgb: u32) -> Self {
        self.tint = Some(rgb);
        self
    }

    pub fn icon(mut self, key: &str) -> Self {
        self.icon = Some(key.into());
        self
    }

    pub fn summary(mut self, text: &str) -> Self {
        self.summary = Some(text.into());
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub path: String,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Changed(Change),
    Run(String),
    Opened(String),
    EditText(String),
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub path: String,
    pub label: String,
    pub trail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Columns,
    Stack,
}

pub const WIDE_DP: f32 = 840.0;

pub fn layout_for_size(width: f32, height: f32) -> Layout {
    if width >= WIDE_DP && width >= height {
        Layout::Columns
    } else {
        Layout::Stack
    }
}

pub fn layout_for(width_dp: f32) -> Layout {
    if width_dp >= WIDE_DP {
        Layout::Columns
    } else {
        Layout::Stack
    }
}

#[derive(Clone, Debug)]
pub struct SettingsModel {
    categories: Vec<Category>,
}

fn walk<'a>(rows: &'a [Row], path: &[&str]) -> Option<&'a Row> {
    let (first, rest) = path.split_first()?;
    let row = rows.iter().find(|r| r.id == *first)?;
    if rest.is_empty() {
        return Some(row);
    }
    match &row.kind {
        RowKind::Link(children) => walk(children, rest),
        _ => None,
    }
}

fn walk_mut<'a>(rows: &'a mut [Row], path: &[&str]) -> Option<&'a mut Row> {
    let (first, rest) = path.split_first()?;
    let row = rows.iter_mut().find(|r| r.id == *first)?;
    if rest.is_empty() {
        return Some(row);
    }
    match &mut row.kind {
        RowKind::Link(children) => walk_mut(children, rest),
        _ => None,
    }
}

fn collect(rows: &[Row], base: &str, trail: &str, q: &str, out: &mut Vec<Hit>) {
    for r in rows {
        let path = format!("{base}/{}", r.id);
        let hay = format!(
            "{} {}",
            r.label.to_lowercase(),
            r.detail.as_deref().unwrap_or("").to_lowercase()
        );
        let searchable = !matches!(r.kind, RowKind::Heading);
        if searchable && q.split_whitespace().all(|w| hay.contains(w)) {
            out.push(Hit {
                path: path.clone(),
                label: r.label.clone(),
                trail: trail.to_string(),
            });
        }
        if let RowKind::Link(children) = &r.kind {
            let t = format!("{trail} / {}", r.label);
            collect(children, &path, &t, q, out);
        }
    }
}

impl SettingsModel {
    pub fn new(categories: Vec<Category>) -> Self {
        Self { categories }
    }

    pub fn categories(&self) -> &[Category] {
        &self.categories
    }

    fn split(path: &str) -> Vec<&str> {
        path.split('/').filter(|s| !s.is_empty()).collect()
    }

    pub fn category(&self, id: &str) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }

    pub fn page(&self, path: &str) -> Option<(&str, &[Row])> {
        let trimmed = path.trim_matches('/');
        if !trimmed.is_empty() && !trimmed.contains('/') {
            let c = self.category(trimmed)?;
            return Some((&c.label, &c.rows));
        }
        let parts = Self::split(path);
        let (cat, rest) = parts.split_first()?;
        let c = self.category(cat)?;
        if rest.is_empty() {
            return Some((&c.label, &c.rows));
        }
        match &walk(&c.rows, rest)?.kind {
            RowKind::Link(rows) => Some((&walk(&c.rows, rest)?.label, rows)),
            _ => None,
        }
    }

    pub fn picker(&self, path: &str) -> Option<(&Row, &[String], usize)> {
        let row = self.row(path)?;
        match &row.kind {
            RowKind::Picker { options, selected } => Some((row, options, *selected)),
            _ => None,
        }
    }

    pub fn row(&self, path: &str) -> Option<&Row> {
        let parts = Self::split(path);
        let (cat, rest) = parts.split_first()?;
        walk(&self.category(cat)?.rows, rest)
    }

    pub fn resolve(&self, path: &str) -> Option<DeepLink> {
        let parts = Self::split(path);
        let (cat, rest) = parts.split_first()?;
        let c = self.category(cat)?;
        if rest.is_empty() {
            return Some(DeepLink {
                page: cat.to_string(),
                row: None,
            });
        }
        let row = walk(&c.rows, rest)?;
        match &row.kind {
            RowKind::Link(_) => Some(DeepLink {
                page: parts.join("/"),
                row: None,
            }),
            _ => Some(DeepLink {
                page: parts[..parts.len() - 1].join("/"),
                row: Some(parts[parts.len() - 1].to_string()),
            }),
        }
    }

    pub fn search(&self, query: &str) -> Vec<Hit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for c in &self.categories {
            collect(&c.rows, &c.id, &c.label, &q, &mut out);
        }
        out
    }

    pub fn set(&mut self, path: &str, value: Value) -> bool {
        let parts = Self::split(path);
        let Some((cat, rest)) = parts.split_first() else {
            return false;
        };
        let Some(c) = self.categories.iter_mut().find(|c| c.id == *cat) else {
            return false;
        };
        if rest.is_empty() {
            return match value {
                Value::Text(s) => {
                    c.summary = Some(s);
                    true
                }
                _ => false,
            };
        }
        let Some(row) = walk_mut(&mut c.rows, rest) else {
            return false;
        };
        match (&mut row.kind, value) {
            (RowKind::Toggle(v), Value::Bool(b)) => *v = b,
            (RowKind::Choice { options, selected }, Value::Index(i)) if i < options.len() => {
                *selected = i
            }
            (
                RowKind::Number {
                    value, min, max, ..
                },
                Value::Number(n),
            ) => *value = n.clamp(*min, *max),
            (RowKind::Text(t), Value::Text(s)) => *t = s,
            (RowKind::Info(t), Value::Text(s)) => *t = s,
            (RowKind::Picker { options, selected }, Value::Index(i)) if i < options.len() => {
                *selected = i
            }
            (RowKind::Link(_) | RowKind::Action, Value::Text(s)) => row.value = Some(s),
            _ => return false,
        }
        true
    }

    pub fn activate(&mut self, path: &str) -> Outcome {
        let Some(row) = self.row(path).cloned() else {
            return Outcome::Nothing;
        };
        match row.kind {
            RowKind::Toggle(on) => self.commit(path, Value::Bool(!on)),
            RowKind::Choice { options, selected } => {
                let next = (selected + 1) % options.len().max(1);
                self.commit(path, Value::Index(next))
            }
            RowKind::Number { .. } => Outcome::Nothing,
            RowKind::Text(_) => Outcome::EditText(path.into()),
            RowKind::Action => Outcome::Run(path.into()),
            RowKind::Link(_) | RowKind::Picker { .. } => Outcome::Opened(path.into()),
            RowKind::Heading | RowKind::Info(_) | RowKind::Custom => Outcome::Nothing,
        }
    }

    pub fn adjust(&mut self, path: &str, direction: i32) -> Outcome {
        let Some(row) = self.row(path).cloned() else {
            return Outcome::Nothing;
        };
        match row.kind {
            RowKind::Number {
                value,
                min,
                max,
                step,
            } => {
                let next = (value + step * direction as f32).clamp(min, max);
                if next == value {
                    return Outcome::Nothing;
                }
                self.commit(path, Value::Number(next))
            }
            RowKind::Choice { options, selected } => {
                let n = options.len() as i32;
                if n == 0 {
                    return Outcome::Nothing;
                }
                let next = (selected as i32 + direction).rem_euclid(n) as usize;
                self.commit(path, Value::Index(next))
            }
            RowKind::Toggle(on) => {
                let want = direction > 0;
                if want == on {
                    Outcome::Nothing
                } else {
                    self.commit(path, Value::Bool(want))
                }
            }
            _ => Outcome::Nothing,
        }
    }

    fn commit(&mut self, path: &str, value: Value) -> Outcome {
        if self.set(path, value.clone()) {
            Outcome::Changed(Change {
                path: path.into(),
                value,
            })
        } else {
            Outcome::Nothing
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeepLink {
    pub page: String,
    pub row: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> SettingsModel {
        SettingsModel::new(vec![
            Category::new(
                "audio",
                "Audio",
                vec![
                    Row::toggle("night", "Night mode", false),
                    Row::link(
                        "output",
                        "Output",
                        vec![
                            Row::choice("device", "Device", &["Speakers", "HDMI", "Optical"], 0),
                            Row::number("delay", "Delay", 0.0, -100.0, 100.0, 10.0),
                        ],
                    ),
                ],
            ),
            Category::new(
                "network",
                "Network",
                vec![
                    Row::text("name", "Device name", "Living room")
                        .detail("Shown to other devices"),
                    Row::action("reset", "Reset network"),
                ],
            ),
        ])
    }

    #[test]
    fn a_deep_link_resolves_to_a_page_and_a_row() {
        let m = model();
        assert_eq!(
            m.resolve("audio/output"),
            Some(DeepLink {
                page: "audio/output".into(),
                row: None
            })
        );
        assert_eq!(
            m.resolve("audio/output/device"),
            Some(DeepLink {
                page: "audio/output".into(),
                row: Some("device".into())
            })
        );
        assert_eq!(
            m.resolve("network/name"),
            Some(DeepLink {
                page: "network".into(),
                row: Some("name".into())
            })
        );
        assert_eq!(m.resolve("audio/missing"), None);
        assert_eq!(m.resolve("nothing"), None);
    }

    #[test]
    fn pages_list_the_rows_of_a_category_or_a_sub_list() {
        let m = model();
        assert_eq!(m.page("audio").unwrap().1.len(), 2);
        let (title, rows) = m.page("audio/output").unwrap();
        assert_eq!(title, "Output");
        assert_eq!(rows.len(), 2);
        assert!(m.page("audio/night").is_none());
    }

    #[test]
    fn search_finds_rows_in_sub_lists_and_details() {
        let m = model();
        let hits = m.search("dev");
        let paths: Vec<&str> = hits.iter().map(|h| h.path.as_str()).collect();
        assert!(paths.contains(&"audio/output/device"));
        assert!(paths.contains(&"network/name"));
        assert_eq!(m.search("shown other")[0].path, "network/name");
        assert!(m.search("   ").is_empty());
        assert!(m.search("zzz").is_empty());
        assert_eq!(m.search("device")[0].trail, "Audio / Output");
    }

    #[test]
    fn activating_a_toggle_flips_it_and_reports_the_change() {
        let mut m = model();
        let out = m.activate("audio/night");
        assert_eq!(
            out,
            Outcome::Changed(Change {
                path: "audio/night".into(),
                value: Value::Bool(true)
            })
        );
        assert_eq!(m.row("audio/night").unwrap().summary(), "On");
    }

    #[test]
    fn a_choice_cycles_and_adjusts_both_ways() {
        let mut m = model();
        m.activate("audio/output/device");
        assert_eq!(m.row("audio/output/device").unwrap().summary(), "HDMI");
        m.adjust("audio/output/device", -1);
        m.adjust("audio/output/device", -1);
        assert_eq!(m.row("audio/output/device").unwrap().summary(), "Optical");
    }

    #[test]
    fn a_number_steps_within_its_range() {
        let mut m = model();
        for _ in 0..15 {
            m.adjust("audio/output/delay", 1);
        }
        assert_eq!(m.row("audio/output/delay").unwrap().summary(), "100");
        assert_eq!(m.adjust("audio/output/delay", 1), Outcome::Nothing);
        assert_eq!(m.activate("audio/output/delay"), Outcome::Nothing);
    }

    #[test]
    fn text_action_and_link_rows_ask_the_app() {
        let mut m = model();
        assert_eq!(
            m.activate("network/name"),
            Outcome::EditText("network/name".into())
        );
        assert_eq!(
            m.activate("network/reset"),
            Outcome::Run("network/reset".into())
        );
        assert_eq!(
            m.activate("audio/output"),
            Outcome::Opened("audio/output".into())
        );
        assert_eq!(m.activate("audio/gone"), Outcome::Nothing);
    }

    #[test]
    fn the_app_writes_values_back_and_wrong_types_are_refused() {
        let mut m = model();
        assert!(m.set("network/name", Value::Text("Den".into())));
        assert_eq!(m.row("network/name").unwrap().summary(), "Den");
        assert!(!m.set("network/name", Value::Bool(true)));
        assert!(!m.set("audio/output/device", Value::Index(9)));
    }

    #[test]
    fn a_portrait_screen_stacks_even_when_its_dp_width_is_large() {
        assert_eq!(layout_for_size(1500.0, 3200.0), Layout::Stack);
        assert_eq!(layout_for_size(1920.0, 1080.0), Layout::Columns);
        assert_eq!(layout_for_size(700.0, 500.0), Layout::Stack);
    }

    #[test]
    fn wide_screens_use_columns_and_narrow_ones_a_stack() {
        assert_eq!(layout_for(1280.0), Layout::Columns);
        assert_eq!(layout_for(412.0), Layout::Stack);
        assert_eq!(layout_for(WIDE_DP), Layout::Columns);
    }

    fn rich() -> SettingsModel {
        SettingsModel::new(vec![
            Category::sections(
                "sys",
                "System",
                vec![
                    Section::new(
                        "About",
                        vec![
                            Row::info("ver", "Version", "1.2").detail("Build 40"),
                            Row::picker("lang", "Language", &["English", "Irish"], 0),
                        ],
                    ),
                    Section::new(
                        "Update",
                        vec![
                            Row::link("upd", "Updates", vec![Row::toggle("auto", "Auto", true)])
                                .value("Up to date"),
                            Row::number("vol", "Volume", 5.0, 0.0, 10.0, 1.0).unit("dB"),
                        ],
                    ),
                ],
            )
            .icon("gear")
            .summary("Version and updates"),
        ])
    }

    #[test]
    fn sections_become_headings_that_focus_and_search_skip() {
        let m = rich();
        let rows = &m.category("sys").unwrap().rows;
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].kind, RowKind::Heading);
        assert_eq!(rows[3].kind, RowKind::Heading);
        assert!(!rows[0].focusable());
        assert!(rows[2].focusable());
        assert!(m.search("about").is_empty());
        assert_eq!(m.search("version").len(), 1);
    }

    #[test]
    fn info_rows_raise_nothing_and_headings_too() {
        let mut m = rich();
        assert_eq!(m.activate("sys/ver"), Outcome::Nothing);
        assert_eq!(m.adjust("sys/ver", 1), Outcome::Nothing);
        assert_eq!(m.activate("sys/section0"), Outcome::Nothing);
        assert!(!m.row("sys/ver").unwrap().focusable());
    }

    #[test]
    fn a_picker_opens_and_set_picks_an_option() {
        let mut m = rich();
        assert_eq!(m.row("sys/lang").unwrap().summary(), "English");
        assert_eq!(m.activate("sys/lang"), Outcome::Opened("sys/lang".into()));
        assert!(m.picker("sys/lang").is_some());
        assert!(m.set("sys/lang", Value::Index(1)));
        assert_eq!(m.row("sys/lang").unwrap().summary(), "Irish");
        assert!(!m.set("sys/lang", Value::Index(2)));
    }

    #[test]
    fn link_rows_carry_a_live_value_that_set_replaces() {
        let mut m = rich();
        assert_eq!(m.row("sys/upd").unwrap().summary(), "Up to date");
        assert!(m.set("sys/upd", Value::Text("Checking".into())));
        assert_eq!(m.row("sys/upd").unwrap().value.as_deref(), Some("Checking"));
        assert!(m.set("sys/ver", Value::Text("1.3".into())));
        assert_eq!(m.row("sys/ver").unwrap().summary(), "1.3");
    }

    #[test]
    fn categories_carry_an_icon_and_a_summary_that_set_replaces() {
        let mut m = rich();
        let c = m.category("sys").unwrap();
        assert_eq!(c.icon.as_deref(), Some("gear"));
        assert_eq!(c.summary.as_deref(), Some("Version and updates"));
        assert!(m.set("sys", Value::Text("Update ready".into())));
        assert_eq!(
            m.category("sys").unwrap().summary.as_deref(),
            Some("Update ready")
        );
        assert!(!m.set("nope", Value::Text("x".into())));
    }

    #[test]
    fn the_unit_label_is_kept_on_number_rows() {
        let m = rich();
        assert_eq!(m.row("sys/vol").unwrap().unit.as_deref(), Some("dB"));
    }
}
