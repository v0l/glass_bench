use std::fmt;
use std::sync::OnceLock;

use glyphon::cosmic_text::fontdb::{Database, Source};
use ttf_parser::{Face, RawFace, Tag};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColourFormat {
    Colr,
    Cbdt,
    Sbix,
}

impl ColourFormat {
    pub const ALL: [ColourFormat; 3] = [ColourFormat::Colr, ColourFormat::Cbdt, ColourFormat::Sbix];

    pub const fn tables(self) -> &'static [&'static [u8; 4]] {
        match self {
            ColourFormat::Colr => &[b"COLR"],
            ColourFormat::Cbdt => &[b"CBDT", b"CBLC"],
            ColourFormat::Sbix => &[b"sbix"],
        }
    }

    pub const fn drawn_by_renderer(self) -> bool {
        match self {
            ColourFormat::Colr | ColourFormat::Cbdt | ColourFormat::Sbix => true,
        }
    }
}

pub const DEFAULT_PROBES: [char; 3] = ['\u{1F600}', '\u{1F44D}', '\u{1F389}'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    Unreadable,
    NotColour,
    Undrawable(Vec<ColourFormat>),
    MissingGlyph(char),
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rejection::Unreadable => write!(f, "unreadable"),
            Rejection::NotColour => write!(f, "no colour glyph tables"),
            Rejection::Undrawable(formats) => write!(f, "formats {formats:?} not drawn"),
            Rejection::MissingGlyph(c) => write!(f, "no glyph for U+{:X}", *c as u32),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub readable: bool,
    pub formats: Vec<ColourFormat>,
    pub missing: Option<char>,
}

pub fn judge(facts: &Facts) -> Result<Vec<ColourFormat>, Rejection> {
    if !facts.readable {
        return Err(Rejection::Unreadable);
    }
    if facts.formats.is_empty() {
        return Err(Rejection::NotColour);
    }
    let drawn: Vec<ColourFormat> = facts
        .formats
        .iter()
        .copied()
        .filter(|f| f.drawn_by_renderer())
        .collect();
    if drawn.is_empty() {
        return Err(Rejection::Undrawable(facts.formats.clone()));
    }
    if let Some(c) = facts.missing {
        return Err(Rejection::MissingGlyph(c));
    }
    Ok(drawn)
}

pub fn inspect(data: &[u8], index: u32, probes: &[char]) -> Facts {
    let Ok(raw) = RawFace::parse(data, index) else {
        return Facts::default();
    };
    let formats: Vec<ColourFormat> = ColourFormat::ALL
        .into_iter()
        .filter(|f| {
            f.tables()
                .iter()
                .all(|t| raw.table(Tag::from_bytes(t)).is_some())
        })
        .collect();
    if formats.is_empty() {
        return Facts {
            readable: true,
            ..Facts::default()
        };
    }
    let Ok(face) = Face::parse(data, index) else {
        return Facts::default();
    };
    let missing = probes
        .iter()
        .copied()
        .find(|c| face.glyph_index(*c).is_none());
    Facts {
        readable: true,
        formats,
        missing,
    }
}

#[derive(Clone)]
pub struct EmojiChoice {
    pub family: String,
    pub formats: Vec<ColourFormat>,
    source: Source,
}

impl fmt::Debug for EmojiChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EmojiChoice")
            .field("family", &self.family)
            .field("formats", &self.formats)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tried {
    pub family: String,
    pub rejection: Rejection,
}

#[derive(Clone, Debug, Default)]
pub struct EmojiPlan {
    pub accepted: Vec<EmojiChoice>,
    pub tried: Vec<Tried>,
}

impl EmojiPlan {
    pub fn from_database(db: &Database, probes: &[char]) -> EmojiPlan {
        let mut plan = EmojiPlan::default();
        for face in db.faces() {
            let family = face
                .families
                .first()
                .map(|(name, _)| name.clone())
                .unwrap_or_default();
            let facts = db
                .with_face_data(face.id, |data, index| inspect(data, index, probes))
                .unwrap_or_default();
            match judge(&facts) {
                Ok(formats) => plan.accepted.push(EmojiChoice {
                    family,
                    formats,
                    source: face.source.clone(),
                }),
                Err(rejection) => plan.tried.push(Tried { family, rejection }),
            }
        }
        plan
    }

    pub fn from_judgements(entries: Vec<(String, Facts)>) -> EmojiPlan {
        let mut plan = EmojiPlan::default();
        for (family, facts) in entries {
            match judge(&facts) {
                Ok(formats) => plan.accepted.push(EmojiChoice {
                    family,
                    formats,
                    source: Source::Binary(std::sync::Arc::new(Vec::<u8>::new())),
                }),
                Err(rejection) => plan.tried.push(Tried { family, rejection }),
            }
        }
        plan
    }

    pub fn install_with<F: FnMut(&EmojiChoice) -> bool>(
        &self,
        mut load: F,
    ) -> (Option<&EmojiChoice>, Vec<Tried>) {
        let mut failed = Vec::new();
        for choice in &self.accepted {
            if load(choice) {
                return (Some(choice), failed);
            }
            failed.push(Tried {
                family: choice.family.clone(),
                rejection: Rejection::Unreadable,
            });
        }
        (None, failed)
    }

    pub fn install(&self, db: &mut Database) -> Option<String> {
        let (chosen, failed) =
            self.install_with(|choice| !db.load_font_source(choice.source.clone()).is_empty());
        for f in &failed {
            log::warn!("colour emoji: {} failed to load, trying the next", f.family);
        }
        chosen.map(|c| c.family.clone())
    }

    pub fn summary(&self) -> String {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for t in &self.tried {
            let key = match &t.rejection {
                Rejection::MissingGlyph(_) => "colour font missing a glyph".to_string(),
                other => other.to_string(),
            };
            match counts.iter_mut().find(|(k, _)| *k == key) {
                Some((_, n)) => *n += 1,
                None => counts.push((key, 1)),
            }
        }
        counts
            .into_iter()
            .map(|(k, n)| format!("{n} faces: {k}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

pub fn install_colour_emoji(db: &mut Database, fonts: &crate::text::FontSet) -> Option<String> {
    if !cfg!(feature = "color-emoji") {
        return None;
    }
    match &fonts.emoji_candidates {
        Some(candidates) => {
            let plan = EmojiPlan::from_database(candidates, &DEFAULT_PROBES);
            let installed = plan.install(db);
            log_outcome(&plan, installed.as_deref());
            installed
        }
        None => system_plan().install(db),
    }
}

fn log_outcome(plan: &EmojiPlan, installed: Option<&str>) {
    match installed {
        Some(family) => log::info!("colour emoji: using {family}"),
        None => log::warn!(
            "colour emoji: nothing usable among {} faces ({})",
            plan.tried.len(),
            plan.summary()
        ),
    }
}

pub fn system_plan() -> &'static EmojiPlan {
    static PLAN: OnceLock<EmojiPlan> = OnceLock::new();
    PLAN.get_or_init(|| {
        let mut db = Database::new();
        db.load_system_fonts();
        let plan = EmojiPlan::from_database(&db, &DEFAULT_PROBES);
        match plan.accepted.first() {
            Some(first) => log::info!(
                "colour emoji: {} system fonts qualify, first {:?} {:?}",
                plan.accepted.len(),
                first.family,
                first.formats
            ),
            None => log::warn!(
                "colour emoji: no system font qualifies, searched {} faces ({}); emoji draw in the text font",
                plan.tried.len(),
                plan.summary()
            ),
        }
        plan
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(readable: bool, formats: &[ColourFormat], missing: Option<char>) -> Facts {
        Facts {
            readable,
            formats: formats.to_vec(),
            missing,
        }
    }

    #[test]
    fn every_format_the_renderer_claims_is_a_known_table_set_and_is_drawn() {
        for f in ColourFormat::ALL {
            assert!(f.drawn_by_renderer(), "{f:?}");
            assert!(!f.tables().is_empty(), "{f:?}");
        }
        let tags: Vec<&[u8; 4]> = ColourFormat::ALL
            .iter()
            .flat_map(|f| f.tables().iter().copied())
            .collect();
        for tag in [b"COLR", b"CBDT", b"CBLC", b"sbix"] {
            assert!(tags.contains(&tag), "{}", String::from_utf8_lossy(tag));
        }
    }

    #[test]
    fn the_plan_over_a_generated_matrix_picks_the_first_usable_font() {
        let options: [Option<Facts>; 8] = [
            None,
            Some(facts(false, &[], None)),
            Some(facts(true, &[], None)),
            Some(facts(true, &[ColourFormat::Colr], Some('\u{1F44D}'))),
            Some(facts(true, &[ColourFormat::Colr], None)),
            Some(facts(true, &[ColourFormat::Cbdt], None)),
            Some(facts(true, &[ColourFormat::Sbix], None)),
            Some(facts(true, &[ColourFormat::Colr, ColourFormat::Cbdt], None)),
        ];
        for a in &options {
            for b in &options {
                for c in &options {
                    let entries: Vec<(String, Facts)> = [("a", a), ("b", b), ("c", c)]
                        .into_iter()
                        .filter_map(|(n, f)| f.clone().map(|f| (n.to_string(), f)))
                        .collect();
                    let usable: Vec<&str> = entries
                        .iter()
                        .filter(|(_, f)| judge(f).is_ok())
                        .map(|(n, _)| n.as_str())
                        .collect();
                    let plan = EmojiPlan::from_judgements(entries.clone());
                    assert_eq!(plan.accepted.len() + plan.tried.len(), entries.len());
                    let (chosen, _) = plan.install_with(|_| true);
                    assert_eq!(chosen.map(|c| c.family.as_str()), usable.first().copied());
                    let (chosen, failed) = plan.install_with(|c| c.family != usable[0]);
                    if usable.len() > 1 {
                        assert_eq!(chosen.map(|c| c.family.as_str()), Some(usable[1]));
                        assert_eq!(failed.len(), 1);
                    }
                    if usable.is_empty() {
                        assert!(chosen.is_none());
                        assert_eq!(plan.tried.len(), entries.len());
                    }
                }
            }
        }
    }

    #[test]
    fn each_rejection_names_its_reason() {
        assert_eq!(judge(&facts(false, &[], None)), Err(Rejection::Unreadable));
        assert_eq!(judge(&facts(true, &[], None)), Err(Rejection::NotColour));
        assert_eq!(
            judge(&facts(true, &[ColourFormat::Sbix], Some('x'))),
            Err(Rejection::MissingGlyph('x'))
        );
    }

    #[test]
    fn garbage_bytes_are_unreadable_not_a_panic() {
        let f = inspect(&[1, 2, 3, 4, 5], 0, &DEFAULT_PROBES);
        assert!(!f.readable);
    }

    #[test]
    fn an_empty_database_has_nothing_to_try_and_installs_nothing() {
        let plan = EmojiPlan::from_database(&Database::new(), &DEFAULT_PROBES);
        assert!(plan.accepted.is_empty() && plan.tried.is_empty());
        let mut db = Database::new();
        assert_eq!(plan.install(&mut db), None);
    }

    #[test]
    fn the_real_noto_file_when_present_is_cbdt_and_drawable() {
        let Ok(data) = std::fs::read("/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf") else {
            return;
        };
        let f = inspect(&data, 0, &DEFAULT_PROBES);
        assert_eq!(f.formats, vec![ColourFormat::Cbdt]);
        assert!(judge(&f).is_ok());
    }
}
