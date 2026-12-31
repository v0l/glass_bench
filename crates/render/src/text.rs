use std::collections::HashMap;

use glyphon::{
    Attrs, Buffer, Color as GColor, CustomGlyph, Family, FontSystem, Metrics, Shaping, SwashCache,
    TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, Weight, Wrap,
    cosmic_text::{Align, fontdb},
};

use crate::moving_text::{MovingGlyphs, ScaleHistory, moving_glyph_scale};
use glasswork_paint::{TextAlign, TextItem, TextMetrics, TextStyle};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug, Default)]
pub struct FontSet {
    pub family: String,
    pub faces: Vec<std::borrow::Cow<'static, [u8]>>,
    pub emoji_candidates: Option<std::sync::Arc<fontdb::Database>>,
}

impl FontSet {
    pub fn new(family: &str) -> FontSet {
        FontSet {
            family: family.to_string(),
            faces: Vec::new(),
            emoji_candidates: None,
        }
    }

    pub fn with_emoji_candidates(mut self, db: fontdb::Database) -> FontSet {
        self.emoji_candidates = Some(std::sync::Arc::new(db));
        self
    }

    pub fn with_face(mut self, bytes: impl Into<std::borrow::Cow<'static, [u8]>>) -> FontSet {
        self.faces.push(bytes.into());
        self
    }

    #[cfg(feature = "bundled-fonts")]
    pub fn bundled() -> FontSet {
        let mut set = FontSet::new(glasswork_fonts::FAMILY);
        for f in glasswork_fonts::all() {
            set = set.with_face(f);
        }
        set
    }
}

fn wants_colour_glyphs(cluster: &str) -> bool {
    cluster
        .chars()
        .any(|c| matches!(c, '\u{FE0F}' | '\u{20E3}') || c as u32 >= 0x1F000)
}

fn emoji_spans<'a>(
    text: &'a str,
    base: &Attrs<'a>,
    family: Option<&'a str>,
) -> Vec<(&'a str, Attrs<'a>)> {
    let mut spans: Vec<(&str, Attrs)> = Vec::new();
    let mut start = 0;
    let mut current: Option<bool> = None;
    for (i, cluster) in text.grapheme_indices(true) {
        let emoji = family.is_some() && wants_colour_glyphs(cluster);
        if let Some(c) = current.filter(|c| *c != emoji) {
            spans.push((&text[start..i], span_attrs(base, c, family)));
            start = i;
        }
        current = Some(emoji);
    }
    if let Some(c) = current {
        spans.push((&text[start..], span_attrs(base, c, family)));
    }
    spans
}

fn span_attrs<'a>(base: &Attrs<'a>, emoji: bool, family: Option<&'a str>) -> Attrs<'a> {
    match family {
        Some(name) if emoji => base.clone().family(Family::Name(name)),
        _ => base.clone(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    size: u32,
    weight: u16,
    leading: u32,
    width: u32,
    lines: usize,
    align: u8,
    keep_edge_spaces: bool,
    family: Option<&'static str>,
    letter_spacing: u32,
    tabular: bool,
    css_wrap: bool,
}

fn attrs_for(style: &TextStyle) -> Attrs<'static> {
    let attrs = Attrs::new()
        .family(style.family.map_or(Family::SansSerif, Family::Name))
        .weight(Weight(style.weight));
    let attrs = if style.tabular {
        let mut features = glyphon::cosmic_text::FontFeatures::new();
        features.enable(glyphon::cosmic_text::FeatureTag::new(b"tnum"));
        attrs.font_features(features)
    } else {
        attrs
    };
    if style.letter_spacing == 0.0 || style.size <= 0.0 {
        attrs
    } else {
        attrs.letter_spacing(style.letter_spacing / style.size)
    }
}

fn key_for(s: &TextStyle) -> Key {
    Key {
        size: (s.size * 64.0) as u32,
        weight: s.weight,
        leading: (s.line_height * 1000.0) as u32,
        width: s
            .max_width
            .map(|w| ((w * 64.0) as u32).saturating_add(1))
            .unwrap_or(0),
        lines: s.max_lines,
        keep_edge_spaces: s.keep_edge_spaces,
        family: s.family,
        letter_spacing: s.letter_spacing.to_bits(),
        tabular: s.tabular,
        css_wrap: s.css_wrap,
        align: match s.align {
            TextAlign::Left => 0,
            TextAlign::Center => 1,
            TextAlign::Right => 2,
        },
    }
}

struct Entry {
    buffer: Buffer,
    metrics: TextMetrics,
    used: u64,
    scales: ScaleHistory,
}

pub struct TextEngine {
    pub(crate) font_system: FontSystem,
    emoji_family: Option<String>,
    optical: Vec<(&'static str, f32, &'static str)>,
    cache: HashMap<Key, HashMap<String, Entry>>,
    generation: u64,
    blank: Buffer,
    placed: Vec<CustomGlyph>,
    moving_at: Option<u64>,
    motion_since: u64,
}

impl TextEngine {
    #[cfg(feature = "bundled-fonts")]
    pub fn new(system_fonts: bool) -> Self {
        Self::with_fonts(system_fonts, &FontSet::bundled())
    }

    pub fn with_fonts(system_fonts: bool, fonts: &FontSet) -> Self {
        let mut db = fontdb::Database::new();
        if system_fonts {
            db.load_system_fonts();
        }
        for f in &fonts.faces {
            db.load_font_data(f.to_vec());
        }
        if !fonts.family.is_empty() {
            db.set_sans_serif_family(fonts.family.as_str());
            db.set_serif_family(fonts.family.as_str());
            db.set_monospace_family(fonts.family.as_str());
        }
        let emoji_family = crate::emoji::install_colour_emoji(&mut db, fonts);
        let font_system = FontSystem::new_with_locale_and_db("en-US".to_string(), db);
        Self {
            font_system,
            emoji_family,
            optical: Vec::new(),
            cache: HashMap::new(),
            generation: 0,
            blank: Buffer::new_empty(Metrics::new(1.0, 1.0)),
            placed: Vec::new(),
            moving_at: None,
            motion_since: 0,
        }
    }

    pub fn add_family(&mut self, name: &str, bytes: impl Into<Vec<u8>>) -> bool {
        let db = self.font_system.db_mut();
        let source = fontdb::Source::Binary(std::sync::Arc::new(bytes.into()));
        let mut added = false;
        for id in db.load_font_source(source) {
            let Some(mut face) = db.face(id).cloned() else {
                continue;
            };
            face.families = vec![(name.to_string(), fontdb::Language::English_UnitedStates)];
            db.remove_face(id);
            db.push_face_info(face);
            added = true;
        }
        self.cache.clear();
        added
    }

    pub fn add_optical(
        &mut self,
        name: &'static str,
        size: f32,
        bytes: impl Into<Vec<u8>>,
    ) -> bool {
        let face: &'static str = Box::leak(format!("{name} {size}").into_boxed_str());
        let added = self.add_family(face, bytes);
        if added {
            self.optical.push((name, size, face));
        }
        added
    }

    fn at_optical_size(&self, style: &TextStyle) -> TextStyle {
        let nearest = self
            .optical
            .iter()
            .filter(|o| Some(o.0) == style.family)
            .min_by(|a, b| {
                (a.1 - style.size)
                    .abs()
                    .total_cmp(&(b.1 - style.size).abs())
            });
        TextStyle {
            family: nearest.map(|o| o.2).or(style.family),
            ..*style
        }
    }

    pub fn has_family(&self, name: &str) -> bool {
        self.font_system
            .db()
            .faces()
            .any(|f| f.families.iter().any(|(n, _)| n == name))
    }

    pub fn set_default_family(&mut self, name: &str) {
        let db = self.font_system.db_mut();
        db.set_sans_serif_family(name);
        db.set_serif_family(name);
        db.set_monospace_family(name);
        self.cache.clear();
    }

    pub fn begin_frame(&mut self) {
        self.generation += 1;
        if self.cache.values().map(HashMap::len).sum::<usize>() > 2048 {
            let g = self.generation;
            for entries in self.cache.values_mut() {
                entries.retain(|_, e| g - e.used < 120);
            }
            self.cache.retain(|_, entries| !entries.is_empty());
        }
    }

    fn ensure(&mut self, text: &str, style: &TextStyle) -> Key {
        let style = &self.at_optical_size(style);
        let key = key_for(style);
        if let Some(e) = self.cache.get_mut(&key).and_then(|m| m.get_mut(text)) {
            e.used = self.generation;
            return key;
        }
        let leading = style.size * style.line_height;
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(style.size, leading));
        let wrap_on = style.max_width.is_some();
        buffer.set_wrap(Wrap::None);
        buffer.set_size(style.max_width, None);
        let attrs =
            attrs_for(style).cache_key_flags(glyphon::cosmic_text::CacheKeyFlags::DISABLE_HINTING);
        let align = match style.align {
            TextAlign::Left => None,
            TextAlign::Center => Some(Align::Center),
            TextAlign::Right => Some(Align::Right),
        };
        let lines_vec = if wrap_on && !style.keep_edge_spaces {
            break_lines(&mut self.font_system, text, style)
        } else {
            vec![text.to_string()]
        };
        let shown = lines_vec.join("\n");
        buffer.set_rich_text(
            emoji_spans(&shown, &attrs, self.emoji_family.as_deref()),
            &attrs,
            Shaping::Advanced,
            align,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);
        let mut width: f32 = 0.0;
        let mut lines = 0usize;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w);
            lines += 1;
        }
        let shown_height = lines as f32 * leading;
        let truncated = glasswork_paint::is_truncated(text, &lines_vec, width, style.max_width);
        self.cache.entry(key).or_default().insert(
            text.to_string(),
            Entry {
                buffer,
                metrics: TextMetrics {
                    width,
                    height: shown_height,
                    lines,
                    truncated,
                },
                used: self.generation,
                scales: ScaleHistory::default(),
            },
        );
        key
    }

    pub fn wrap_lines(&mut self, text: &str, style: &TextStyle) -> Vec<String> {
        if style.max_width.is_none() {
            return vec![text.to_string()];
        }
        let style = self.at_optical_size(style);
        break_lines(&mut self.font_system, text, &style)
    }

    pub fn measure(&mut self, text: &str, style: &TextStyle) -> TextMetrics {
        let key = self.ensure(text, style);
        self.cache[&key][text].metrics
    }

    pub fn lines(&mut self, text: &str, style: &TextStyle) -> Vec<String> {
        break_lines(&mut self.font_system, text, style)
    }

    pub(crate) fn forget_motion(&mut self) {
        self.motion_since = self.generation + 1;
    }

    pub(crate) fn settling(&self) -> bool {
        self.moving_at == Some(self.generation)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &mut self,
        renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &mut TextAtlas,
        viewport: &Viewport,
        swash: &mut SwashCache,
        moving: &mut MovingGlyphs,
        items: &[TextItem],
    ) -> Result<(), glyphon::PrepareError> {
        let keys: Vec<Key> = items
            .iter()
            .map(|it| self.ensure(&it.text, &it.style))
            .collect();
        let has_room = moving.has_room();
        self.placed.clear();
        let scales: Vec<(f32, Option<std::ops::Range<usize>>)> = keys
            .iter()
            .zip(items)
            .map(|(k, it)| {
                let entry = self
                    .cache
                    .get_mut(k)
                    .and_then(|m| m.get_mut(it.text.as_str()))
                    .expect("ensure cached this text");
                let changing = entry
                    .scales
                    .is_moving(it.scale, self.generation, self.motion_since);
                let scale = ladder_scale(it.style.size, it.scale, entry.metrics.width);
                if !changing || !has_room {
                    return (scale, None);
                }
                self.moving_at = Some(self.generation);
                let glyph_scale = moving_glyph_scale(it.style.size, scale);
                let start = self.placed.len();
                for run in entry.buffer.layout_runs() {
                    let top = it.y + run.line_top * scale;
                    if top > it.clip.bottom() || top + run.line_height * scale < it.clip.y {
                        continue;
                    }
                    self.placed.extend(run.glyphs.iter().filter_map(|g| {
                        moving.place(
                            g,
                            (it.x, it.y),
                            run.line_y,
                            (scale, glyph_scale),
                            &mut self.font_system,
                            swash,
                        )
                    }));
                }
                (scale, Some(start..self.placed.len()))
            })
            .collect();
        let cache = &self.cache;
        let areas: Vec<TextArea> = keys
            .iter()
            .zip(items)
            .zip(scales)
            .map(|((k, it), (scale, range))| {
                let c = it.clip;
                let big = 1.0e6;
                let glyphs = range.map(|r| &self.placed[r]);
                let (buffer, left, top, scale) = match glyphs {
                    Some(_) => (&self.blank, 0.0, 0.0, 1.0),
                    None => (&cache[k][it.text.as_str()].buffer, it.x, it.y, scale),
                };
                TextArea {
                    buffer,
                    left,
                    top,
                    scale,
                    bounds: TextBounds {
                        left: c.x.clamp(-big, big) as i32,
                        top: c.y.clamp(-big, big) as i32,
                        right: c.right().clamp(-big, big) as i32,
                        bottom: c.bottom().clamp(-big, big) as i32,
                    },
                    default_color: GColor::rgba(
                        (it.style.color.r * 255.0).round() as u8,
                        (it.style.color.g * 255.0).round() as u8,
                        (it.style.color.b * 255.0).round() as u8,
                        (it.style.color.a * 255.0).round() as u8,
                    ),
                    custom_glyphs: glyphs.unwrap_or_default(),
                }
            })
            .collect();
        renderer.prepare_with_custom(
            device,
            queue,
            &mut self.font_system,
            atlas,
            viewport,
            areas,
            swash,
            |ask| moving.image(ask),
        )
    }
}

pub(crate) fn ladder_scale(size: f32, scale: f32, width: f32) -> f32 {
    if (scale - 1.0).abs() < 1.0e-4 || size <= 0.0 {
        return scale;
    }
    let steps = (width * 2.0).ceil().clamp(2.0, 2048.0);
    (scale * steps).round().max(1.0) / steps
}

fn natural_width(fs: &mut FontSystem, text: &str, style: &TextStyle) -> f32 {
    let mut b = Buffer::new(fs, Metrics::new(style.size, style.size * style.line_height));
    b.set_wrap(Wrap::None);
    b.set_size(None, None);
    let attrs = attrs_for(style);
    b.set_text(text, &attrs, Shaping::Advanced, None);
    b.shape_until_scroll(fs, false);
    b.layout_runs().map(|r| r.line_w).fold(0.0, f32::max)
}

impl glasswork_paint::TextMeasurer for TextEngine {
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> TextMetrics {
        self.measure(text, style)
    }
}

struct Natural<'a>(&'a mut FontSystem);

impl glasswork_paint::LineWidth for Natural<'_> {
    fn line_width(&mut self, text: &str, style: &TextStyle) -> f32 {
        natural_width(self.0, text, style)
    }
}

fn break_lines(fs: &mut FontSystem, text: &str, style: &TextStyle) -> Vec<String> {
    glasswork_paint::break_lines(&mut Natural(fs), text, style)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boundless_width_has_a_cache_key() {
        let style = TextStyle::new(14.0, 400, glasswork_core::geom::Color::WHITE);
        assert_eq!(key_for(&style.width(f32::MAX)).width, u32::MAX);
    }
    use glasswork_core::geom::Color;

    #[test]
    fn lines_keep_every_word_and_agree_with_the_measured_count() {
        let mut t = TextEngine::new(false);
        let text = "several plain words that need more than one line to be shown";
        let style = TextStyle::new(16.0, 400, Color::WHITE).width(120.0);
        let lines = t.lines(text, &style);
        assert!(lines.len() > 1);
        assert_eq!(lines.len(), t.measure(text, &style).lines);
        assert_eq!(
            lines
                .iter()
                .flat_map(|l| l.split_whitespace())
                .collect::<Vec<_>>(),
            text.split_whitespace().collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_label_that_fits_its_box_is_not_truncated() {
        let mut t = TextEngine::new(false);
        for text in [
            "Library",
            "Settings",
            "Someone",
            "12 items",
            "Two words here",
        ] {
            let style = TextStyle::new(16.0, 400, Color::WHITE);
            let natural = t.measure(text, &style).width;
            for spare in [0.0, 1.0] {
                let m = t.measure(text, &style.width(natural + spare).lines(1));
                assert!(!m.truncated, "{text:?} spare {spare}");
            }
            let narrow = style.width(natural * 0.7).lines(1);
            assert!(t.measure(text, &narrow).truncated);
        }
    }

    fn style(width: f32, lines: usize) -> TextStyle {
        TextStyle::new(40.0, 700, Color::WHITE)
            .width(width)
            .lines(lines)
    }

    #[test]
    fn no_wrapped_line_starts_or_ends_with_whitespace() {
        let mut t = TextEngine::new(false);
        let title = "Episode 3: A Light Goes Out";
        for w in [200.0, 260.0, 320.0, 480.0] {
            let lines = t.wrap_lines(title, &style(w, 0));
            assert!(!lines.is_empty());
            for l in &lines {
                assert_eq!(l, l.trim(), "width {w}: {lines:?}");
            }
        }
        let wrapped = t.wrap_lines(title, &style(300.0, 0));
        assert!(wrapped.len() >= 2, "{wrapped:?}");
        assert_eq!(wrapped.join(" "), title);
    }

    #[test]
    fn a_named_family_and_tracking_change_the_measured_width() {
        let mut t = TextEngine::new(false);
        let face = glasswork_fonts::all()[0].to_vec();
        assert!(t.add_family("Second", face));
        let base = TextStyle::new(20.0, 400, Color::WHITE);
        let plain = t.measure("Twelve chars", &base).width;
        let named = t.measure("Twelve chars", &base.family("Second")).width;
        let tight = t.measure("Twelve chars", &base.tracking(-1.0)).width;
        assert!((plain - named).abs() < 0.5, "{plain} {named}");
        assert!((plain - tight - 12.0).abs() < 0.5, "{plain} {tight}");
    }

    #[test]
    fn an_optical_family_uses_the_face_drawn_nearest_the_size() {
        let mut t = TextEngine::new(false);
        t.add_optical("Shown", 16.0, glasswork_fonts::all()[0].to_vec());
        t.add_optical("Shown", 40.0, glasswork_fonts::all()[2].to_vec());
        let style = |size| TextStyle::new(size, 400, Color::WHITE).family("Shown");
        assert_eq!(t.at_optical_size(&style(20.0)).family, Some("Shown 16"));
        assert_eq!(t.at_optical_size(&style(46.0)).family, Some("Shown 40"));
        let other = TextStyle::new(46.0, 400, Color::WHITE);
        assert_eq!(t.at_optical_size(&other).family, None);
    }

    #[test]
    fn tabular_digits_are_all_one_width() {
        let mut t = TextEngine::new(false);
        let style = TextStyle::new(40.0, 400, Color::WHITE);
        let ones = t.measure("1111", &style.tabular()).width;
        let zeros = t.measure("0000", &style.tabular()).width;
        assert!((ones - zeros).abs() < 0.5, "{ones} {zeros}");
        assert!(t.measure("1111", &style).width < ones - 1.0);
    }

    #[test]
    fn css_wrap_breaks_after_a_hyphen_and_ellipsizes_only_the_words_that_fit() {
        let mut t = TextEngine::new(false);
        let text = "one two three extraordinarily long";
        let style = TextStyle::new(20.0, 400, Color::WHITE)
            .width(
                t.measure(
                    "one two three extra",
                    &TextStyle::new(20.0, 400, Color::WHITE),
                )
                .width,
            )
            .lines(1);
        let words = t.wrap_lines(text, &style);
        let css = t.wrap_lines(text, &style.css_wrap());
        assert_eq!(words, ["one two three\u{2026}"]);
        assert_eq!(css, words);
        let hyphen = TextStyle::new(20.0, 400, Color::WHITE);
        let width = t.measure("Self-Liberati", &hyphen).width;
        assert_eq!(
            t.wrap_lines("Self-Liberation", &hyphen.width(width).css_wrap()),
            ["Self-", "Liberation"]
        );
    }

    #[test]
    fn description_wraps_without_leading_space() {
        let mut t = TextEngine::new(false);
        let s = TextStyle::new(30.0, 400, Color::WHITE).width(560.0);
        let lines = t.wrap_lines(
            "A conductor returns to her home town to save the failing orchestra that raised her.",
            &s,
        );
        assert!(lines.len() >= 2);
        assert!(lines.iter().all(|l| !l.starts_with(' ')), "{lines:?}");
    }

    #[test]
    fn lines_never_exceed_width() {
        let mut t = TextEngine::new(false);
        let s = style(300.0, 0);
        for l in t.wrap_lines("Episode 3: A Light Goes Out and then some more words", &s) {
            assert!(natural_width(&mut t.font_system, &l, &s) <= 300.5, "{l}");
        }
    }

    #[test]
    fn max_lines_ends_with_ellipsis_inside_width() {
        let mut t = TextEngine::new(false);
        let s = style(300.0, 2);
        let lines = t.wrap_lines(
            "The Long Way Round Through the Northern Provinces and Back Again",
            &s,
        );
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with('\u{2026}'), "{lines:?}");
        assert!(natural_width(&mut t.font_system, &lines[1], &s) <= 300.5);
    }

    #[test]
    fn every_supported_script_shapes_to_real_glyphs() {
        let mut t = TextEngine::new(false);
        let s = TextStyle::new(40.0, 700, Color::WHITE);
        let samples = [
            ("japanese", "千と千尋の神隠し ひらがな カタカナ"),
            ("chinese", "让子弹飞 臥虎藏龍"),
            ("korean", "기생충 올드보이"),
            ("arabic", "الرجل الذي باع العالم"),
            ("hebrew", "ואלס עם באשיר"),
            ("thai", "ต้มยำกุ้ง"),
            ("devanagari", "दंगल और लगान"),
        ];
        for (name, text) in samples {
            let mut buffer = Buffer::new(&mut t.font_system, Metrics::new(40.0, 50.0));
            let attrs = Attrs::new()
                .family(Family::SansSerif)
                .weight(Weight(s.weight));
            buffer.set_text(text, &attrs, Shaping::Advanced, None);
            buffer.shape_until_scroll(&mut t.font_system, false);
            let mut glyphs = 0;
            for run in buffer.layout_runs() {
                for g in run.glyphs {
                    glyphs += 1;
                    assert_ne!(
                        g.glyph_id,
                        0,
                        "{name}: .notdef glyph for {:?}",
                        &text[g.start..g.end]
                    );
                }
            }
            assert!(glyphs > 0, "{name}");
        }
    }

    #[cfg(feature = "color-emoji")]
    #[test]
    fn every_emoji_sequence_is_one_glyph_in_a_system_style_font() {
        let Ok(data) = std::fs::read("/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf") else {
            return;
        };
        let mut db = fontdb::Database::new();
        db.load_font_data(data);
        let mut t = TextEngine::with_fonts(false, &FontSet::bundled().with_emoji_candidates(db));
        let s = TextStyle::new(40.0, 400, Color::WHITE);
        let sequences = [
            "\u{1F389}",
            "\u{2764}\u{FE0F}",
            "\u{1F1EE}\u{1F1EA}",
            "\u{1F44D}\u{1F3FD}",
            "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
            "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}",
            "\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}",
        ];
        for text in sequences {
            let key = t.ensure(text, &s);
            let buffer = &t.cache[&key][text].buffer;
            let n = buffer.layout_runs().flat_map(|r| r.glyphs.iter()).count();
            assert_eq!(n, 1, "{text:?}");
        }
    }

    #[test]
    fn latin_still_uses_inter() {
        let mut t = TextEngine::new(false);
        let mut buffer = Buffer::new(&mut t.font_system, Metrics::new(40.0, 50.0));
        let attrs = Attrs::new().family(Family::SansSerif);
        buffer.set_text("Hello Привет Γειά", &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut t.font_system, false);
        let ids: std::collections::HashSet<_> = buffer
            .layout_runs()
            .flat_map(|r| r.glyphs.iter().map(|g| g.font_id))
            .collect();
        assert_eq!(ids.len(), 1);
    }

    #[test]
    fn short_text_is_one_line_without_ellipsis() {
        let mut t = TextEngine::new(false);
        let lines = t.wrap_lines("Salt and Signal", &style(600.0, 2));
        assert_eq!(lines, vec!["Salt and Signal".to_string()]);
    }

    #[test]
    fn edge_spaces_grow_the_width_when_kept_for_editing() {
        let mut t = TextEngine::new(false);
        let base = style(100000.0, 1);
        let edit = base.keep_edge_spaces();
        let a = t.measure("a", &edit).width;
        let space = t.measure("a b", &edit).width - t.measure("ab", &edit).width;
        assert!(space > 1.0);
        for (text, n) in [("a ", 1.0), ("a  ", 2.0), (" a", 1.0), ("   a", 3.0)] {
            let w = t.measure(text, &edit).width;
            assert!((w - a - space * n).abs() < 0.01, "{text:?} {w} {a} {space}");
        }
        let only = t.measure("    ", &edit).width;
        assert!((only - 4.0 * space).abs() < 0.01, "{only}");
        assert_eq!(t.measure("a ", &base).width, a);
    }

    #[test]
    fn inner_runs_of_spaces_are_kept_and_edges_trimmed() {
        let mut t = TextEngine::new(false);
        let lines = t.wrap_lines("2023   1 h 58 min   PG", &style(900.0, 0));
        assert_eq!(lines, vec!["2023   1 h 58 min   PG".to_string()]);
        let narrow = t.wrap_lines(
            "2023   1 h 58 min   PG   Drama   Thriller",
            &style(330.0, 0),
        );
        for l in &narrow {
            assert_eq!(l, l.trim(), "{narrow:?}");
        }
    }

    #[test]
    fn ladder_scale_stays_within_half_a_pixel_of_width_and_is_stable() {
        assert_eq!(ladder_scale(20.0, 1.0, 300.0), 1.0);
        let width = 300.0;
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..1000 {
            let scale = 1.0 + i as f32 * 0.0001;
            let snapped = ladder_scale(20.0, scale, width);
            assert!(width * (snapped - scale).abs() <= 0.25 + 1.0e-3);
            seen.insert(snapped.to_bits());
        }
        assert!(seen.len() <= 70, "{}", seen.len());
    }

    #[test]
    fn one_huge_word_is_broken_not_overflowed() {
        let mut t = TextEngine::new(false);
        let s = style(200.0, 0);
        let lines = t.wrap_lines("Supercalifragilisticexpialidocious", &s);
        assert!(lines.len() >= 2);
        for l in &lines {
            assert!(natural_width(&mut t.font_system, l, &s) <= 200.5, "{l}");
        }
    }
}
