use glass_bench_core::prelude::*;
#[cfg(feature = "std")]
use std::sync::Mutex;

use crate::sync::{Lazy, Shared};
use glass_bench_core::Color;
use glass_bench_paint::TextStyle;

use crate::input::{TabularMeasure, TextMeasure};

use crate::effects::{Colors, Tone};
use crate::look::Look;

pub trait TokenSection {
    fn keys(&self) -> &'static [&'static str];
    #[cfg(feature = "toml")]
    fn set_toml(&mut self, key: &str, v: &toml::Value, at: &str) -> Result<(), String>;
    #[cfg(feature = "toml")]
    fn to_toml(&self) -> toml::Table;
}

#[cfg(feature = "toml")]
trait TomlToken: Sized {
    fn from_toml(v: &toml::Value, at: &str) -> Result<Self, String>;
    fn to_toml(&self) -> toml::Value;
    fn to_toml_entry(&self) -> Option<toml::Value> {
        Some(self.to_toml())
    }
}

#[cfg(feature = "toml")]
impl<T: TomlToken> TomlToken for Option<T> {
    fn from_toml(v: &toml::Value, at: &str) -> Result<Option<T>, String> {
        T::from_toml(v, at).map(Some)
    }
    fn to_toml(&self) -> toml::Value {
        self.as_ref()
            .map_or_else(|| toml::Value::Table(toml::Table::new()), T::to_toml)
    }
    fn to_toml_entry(&self) -> Option<toml::Value> {
        self.as_ref().map(T::to_toml)
    }
}

#[cfg(feature = "toml")]
impl TomlToken for f32 {
    fn from_toml(v: &toml::Value, at: &str) -> Result<f32, String> {
        if v.as_str() == Some("pill") {
            return Ok(PILL);
        }
        toml_num(v, at)
    }
    fn to_toml(&self) -> toml::Value {
        if *self == PILL {
            return toml::Value::String("pill".into());
        }
        toml::Value::Float(f64::from(*self))
    }
}

#[cfg(feature = "toml")]
impl TomlToken for bool {
    fn from_toml(v: &toml::Value, at: &str) -> Result<bool, String> {
        v.as_bool()
            .ok_or_else(|| format!("{at} must be true or false"))
    }
    fn to_toml(&self) -> toml::Value {
        toml::Value::Boolean(*self)
    }
}

#[cfg(feature = "toml")]
impl TomlToken for u16 {
    fn from_toml(v: &toml::Value, at: &str) -> Result<u16, String> {
        v.as_integer()
            .and_then(|i| u16::try_from(i).ok())
            .ok_or_else(|| format!("{at} must be a whole number from 0 to 65535"))
    }
    fn to_toml(&self) -> toml::Value {
        toml::Value::Integer(i64::from(*self))
    }
}

#[cfg(feature = "toml")]
impl TomlToken for usize {
    fn from_toml(v: &toml::Value, at: &str) -> Result<usize, String> {
        v.as_integer()
            .and_then(|i| usize::try_from(i).ok())
            .ok_or_else(|| format!("{at} must be a whole number"))
    }
    fn to_toml(&self) -> toml::Value {
        toml::Value::Integer(*self as i64)
    }
}

#[cfg(feature = "toml")]
fn color_to_toml(c: &Color) -> toml::Value {
    toml::Value::Array(
        [c.r, c.g, c.b, c.a]
            .iter()
            .map(|x| toml::Value::Float(f64::from(*x)))
            .collect(),
    )
}

#[cfg(feature = "toml")]
impl TomlToken for Color {
    fn from_toml(v: &toml::Value, at: &str) -> Result<Color, String> {
        let c = toml_swatch(v, at)?;
        Ok(c.resolve(&Colors {
            paper: Color::WHITE,
            ink: Color::BLACK,
            accent: Color::WHITE,
            palette: Palette::EMPTY,
        }))
    }
    fn to_toml(&self) -> toml::Value {
        color_to_toml(self)
    }
}

#[cfg(feature = "toml")]
impl TomlToken for CaretColour {
    fn from_toml(v: &toml::Value, at: &str) -> Result<CaretColour, String> {
        match v.as_str() {
            Some("auto") => Ok(CaretColour::Auto),
            Some("ink") => Ok(CaretColour::Ink),
            Some("paper") => Ok(CaretColour::Paper),
            _ => Color::from_toml(v, at).map(CaretColour::Explicit),
        }
    }
    fn to_toml(&self) -> toml::Value {
        match self {
            CaretColour::Auto => toml::Value::String("auto".into()),
            CaretColour::Ink => toml::Value::String("ink".into()),
            CaretColour::Paper => toml::Value::String("paper".into()),
            CaretColour::Explicit(c) => color_to_toml(c),
        }
    }
}

macro_rules! token_struct {
    ($(#[$m:meta])* pub struct $name:ident { $(pub $f:ident: $t:ty,)* }) => {
        $(#[$m])*
        pub struct $name {
            $(pub $f: $t,)*
        }

        impl TokenSection for $name {
            fn keys(&self) -> &'static [&'static str] {
                &[$(stringify!($f)),*]
            }

            #[cfg(feature = "toml")]
            fn set_toml(&mut self, key: &str, v: &toml::Value, at: &str) -> Result<(), String> {
                match key {
                    $(stringify!($f) => self.$f = <$t as TomlToken>::from_toml(v, at)?,)*
                    _ => return Err(format!("{at}: unknown key {key}")),
                }
                Ok(())
            }

            #[cfg(feature = "toml")]
            fn to_toml(&self) -> toml::Table {
                let mut t = toml::Table::new();
                $(if let Some(v) = <$t as TomlToken>::to_toml_entry(&self.$f) { t.insert(stringify!($f).to_string(), v); })*
                t
            }
        }
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Color(Color),
    Tone(Tone),
}

impl Paint {
    pub fn resolve(self, c: &Colors) -> Color {
        match self {
            Paint::Color(color) => color,
            Paint::Tone(t) => c.tone(t),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swatch {
    pub from: Paint,
    pub to: Paint,
    pub t: f32,
    pub alpha: Option<f32>,
}

impl Swatch {
    pub const fn solid(p: Paint) -> Swatch {
        Swatch {
            from: p,
            to: p,
            t: 0.0,
            alpha: None,
        }
    }

    pub fn resolve(self, c: &Colors) -> Color {
        let a = self.from.resolve(c);
        let mixed = if self.t == 0.0 {
            a
        } else {
            a.mix(self.to.resolve(c), self.t)
        };
        match self.alpha {
            Some(alpha) => mixed.alpha(alpha),
            None => mixed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Palette {
    entries: &'static [(&'static str, Swatch)],
}

impl Palette {
    pub const EMPTY: Palette = Palette { entries: &[] };

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.entries.iter().map(|(n, _)| *n)
    }

    pub fn swatch(&self, name: &str) -> Option<Swatch> {
        self.entries
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, s)| *s)
    }

    pub fn set(&mut self, name: &str, color: Color) {
        self.set_swatch(name, Swatch::solid(Paint::Color(color)))
    }

    pub fn set_swatch(&mut self, name: &str, swatch: Swatch) {
        self.set_all(&[(name, swatch)]);
    }

    pub fn set_all(&mut self, add: &[(&str, Swatch)]) {
        if add.is_empty() {
            return;
        }
        let mut v: Vec<(&'static str, Swatch)> = self.entries.to_vec();
        for (name, swatch) in add {
            match v.iter_mut().find(|(n, _)| n == name) {
                Some(slot) => slot.1 = *swatch,
                None => v.push((crate::intern::name(name), *swatch)),
            }
        }
        static TABLES: crate::intern::Slices<(&str, Swatch)> =
            crate::intern::Slices::new(Vec::new());
        self.entries = crate::intern::slice(&TABLES, v);
    }

    #[cfg(test)]
    pub(crate) fn same_table(&self, other: &Palette) -> bool {
        core::ptr::eq(self.entries, other.entries)
    }
}

pub const FLAT_FRAME: FrameStyle = FrameStyle {
    radius: 0.0,
    pad: Insets::all(6.0),
    gap: 2.0,
    border: 1.0,
    min_height: 44.0,
};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Insets {
    pub const fn all(v: f32) -> Insets {
        Insets {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    pub const fn symmetric(horizontal: f32, vertical: f32) -> Insets {
        Insets {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStyle {
    pub radius: f32,
    pub pad: Insets,
    pub gap: f32,
    pub border: f32,
    pub min_height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct FrameStyleOverride {
    pub radius: Option<f32>,
    pub pad: Option<Insets>,
    pub gap: Option<f32>,
    pub border: Option<f32>,
    pub min_height: Option<f32>,
}

impl FrameStyle {
    pub fn override_with(self, o: FrameStyleOverride) -> FrameStyle {
        FrameStyle {
            radius: o.radius.unwrap_or(self.radius),
            pad: o.pad.unwrap_or(self.pad),
            gap: o.gap.unwrap_or(self.gap),
            border: o.border.unwrap_or(self.border),
            min_height: o.min_height.unwrap_or(self.min_height),
        }
    }
}

impl FrameStyleOverride {
    pub const NONE: FrameStyleOverride = FrameStyleOverride {
        radius: None,
        pad: None,
        gap: None,
        border: None,
        min_height: None,
    };

    pub fn then(self, o: FrameStyleOverride) -> FrameStyleOverride {
        FrameStyleOverride {
            radius: o.radius.or(self.radius),
            pad: o.pad.or(self.pad),
            gap: o.gap.or(self.gap),
            border: o.border.or(self.border),
            min_height: o.min_height.or(self.min_height),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Framed {
    Panel,
    Card,
    Skeleton,
    ListRow,
    TextInput,
    Segmented,
    SliderTrack,
    Toast,
    Settings,
    ChartBar,
    PlanTile,
    ImageCard,
}

impl Framed {
    pub const ALL: [Framed; 12] = [
        Framed::Panel,
        Framed::Card,
        Framed::Skeleton,
        Framed::ListRow,
        Framed::TextInput,
        Framed::Segmented,
        Framed::SliderTrack,
        Framed::Toast,
        Framed::Settings,
        Framed::ChartBar,
        Framed::PlanTile,
        Framed::ImageCard,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Framed::Panel => "panel",
            Framed::Card => "card",
            Framed::Skeleton => "skeleton",
            Framed::ListRow => "list_row",
            Framed::TextInput => "text_input",
            Framed::Segmented => "segmented",
            Framed::SliderTrack => "slider_track",
            Framed::Toast => "toast",
            Framed::Settings => "settings",
            Framed::ChartBar => "chart_bar",
            Framed::PlanTile => "plan_tile",
            Framed::ImageCard => "image_card",
        }
    }

    pub fn parse(s: &str) -> Option<Framed> {
        Framed::ALL.iter().copied().find(|f| f.name() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct FrameOverrides {
    pub panel: FrameStyleOverride,
    pub card: FrameStyleOverride,
    pub skeleton: FrameStyleOverride,
    pub list_row: FrameStyleOverride,
    pub text_input: FrameStyleOverride,
    pub segmented: FrameStyleOverride,
    pub slider_track: FrameStyleOverride,
    pub toast: FrameStyleOverride,
    pub settings: FrameStyleOverride,
    pub chart_bar: FrameStyleOverride,
    pub plan_tile: FrameStyleOverride,
    pub image_card: FrameStyleOverride,
}

impl FrameOverrides {
    pub const NONE: FrameOverrides = FrameOverrides {
        panel: FrameStyleOverride::NONE,
        card: FrameStyleOverride::NONE,
        skeleton: FrameStyleOverride::NONE,
        list_row: FrameStyleOverride::NONE,
        text_input: FrameStyleOverride::NONE,
        segmented: FrameStyleOverride::NONE,
        slider_track: FrameStyleOverride::NONE,
        toast: FrameStyleOverride::NONE,
        settings: FrameStyleOverride::NONE,
        chart_bar: FrameStyleOverride::NONE,
        plan_tile: FrameStyleOverride::NONE,
        image_card: FrameStyleOverride::NONE,
    };

    pub fn get(&self, part: Framed) -> &FrameStyleOverride {
        match part {
            Framed::Panel => &self.panel,
            Framed::Card => &self.card,
            Framed::Skeleton => &self.skeleton,
            Framed::ListRow => &self.list_row,
            Framed::TextInput => &self.text_input,
            Framed::Segmented => &self.segmented,
            Framed::SliderTrack => &self.slider_track,
            Framed::Toast => &self.toast,
            Framed::Settings => &self.settings,
            Framed::ChartBar => &self.chart_bar,
            Framed::PlanTile => &self.plan_tile,
            Framed::ImageCard => &self.image_card,
        }
    }

    pub fn get_mut(&mut self, part: Framed) -> &mut FrameStyleOverride {
        match part {
            Framed::Panel => &mut self.panel,
            Framed::Card => &mut self.card,
            Framed::Skeleton => &mut self.skeleton,
            Framed::ListRow => &mut self.list_row,
            Framed::TextInput => &mut self.text_input,
            Framed::Segmented => &mut self.segmented,
            Framed::SliderTrack => &mut self.slider_track,
            Framed::Toast => &mut self.toast,
            Framed::Settings => &mut self.settings,
            Framed::ChartBar => &mut self.chart_bar,
            Framed::PlanTile => &mut self.plan_tile,
            Framed::ImageCard => &mut self.image_card,
        }
    }
}

pub const PILL: f32 = f32::INFINITY;

impl FrameStyleOverride {
    pub fn from_style(s: FrameStyle) -> FrameStyleOverride {
        FrameStyleOverride {
            radius: Some(s.radius),
            pad: Some(s.pad),
            gap: Some(s.gap),
            border: Some(s.border),
            min_height: Some(s.min_height),
        }
    }

    pub fn clear_where_set(self, by: FrameStyleOverride) -> FrameStyleOverride {
        FrameStyleOverride {
            radius: self.radius.filter(|_| by.radius.is_none()),
            pad: self.pad.filter(|_| by.pad.is_none()),
            gap: self.gap.filter(|_| by.gap.is_none()),
            border: self.border.filter(|_| by.border.is_none()),
            min_height: self.min_height.filter(|_| by.min_height.is_none()),
        }
    }
}

#[cfg(feature = "toml")]
fn frame_to_toml(o: &FrameStyleOverride) -> toml::Table {
    let mut t = toml::Table::new();
    if let Some(r) = o.radius {
        let v: toml::Value = if r == PILL {
            "pill".into()
        } else {
            f64::from(r).into()
        };
        t.insert("radius".into(), v);
    }
    if let Some(p) = o.pad {
        let a = [p.top, p.right, p.bottom, p.left];
        t.insert(
            "pad".into(),
            toml::Value::Array(a.iter().map(|x| f64::from(*x).into()).collect()),
        );
    }
    if let Some(g) = o.gap {
        t.insert("gap".into(), f64::from(g).into());
    }
    if let Some(b) = o.border {
        t.insert("border".into(), f64::from(b).into());
    }
    if let Some(m) = o.min_height {
        t.insert("min_height".into(), f64::from(m).into());
    }
    t
}

#[cfg(feature = "toml")]
fn paint_to_string(p: &Paint) -> String {
    match p {
        Paint::Tone(t) => t.name().to_string(),
        Paint::Color(c) => {
            let b = |x: f32| (x * 255.0).round() as u32;
            format!("#{:02x}{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b), b(c.a))
        }
    }
}

#[cfg(feature = "toml")]
fn swatch_to_string(s: &Swatch) -> String {
    let mut out = if s.t == 0.0 {
        paint_to_string(&s.from)
    } else {
        format!(
            "mix {} {} {}",
            paint_to_string(&s.from),
            paint_to_string(&s.to),
            s.t
        )
    };
    if let Some(a) = s.alpha {
        out.push_str(&format!(" {a}"));
    }
    out
}

#[cfg(feature = "toml")]
fn toml_num(v: &toml::Value, at: &str) -> Result<f32, String> {
    v.as_float()
        .map(|f| f as f32)
        .or_else(|| v.as_integer().map(|i| i as f32))
        .ok_or_else(|| format!("{at} must be a number"))
}

#[cfg(feature = "toml")]
fn toml_frame(t: &toml::Table, at: &str) -> Result<FrameStyleOverride, String> {
    let mut o = FrameStyleOverride::NONE;
    for (k, v) in t {
        let key = format!("{at}.{k}");
        match k.as_str() {
            "radius" => {
                o.radius = Some(if v.as_str() == Some("pill") {
                    PILL
                } else {
                    toml_num(v, &key)?
                })
            }
            "pad" => {
                o.pad = Some(match v.as_array() {
                    Some(a) => {
                        let n: Vec<f32> = a
                            .iter()
                            .map(|x| toml_num(x, &key))
                            .collect::<Result<_, _>>()?;
                        match n[..] {
                            [all] => Insets::all(all),
                            [vertical, horizontal] => Insets::symmetric(horizontal, vertical),
                            [top, right, bottom, left] => Insets {
                                top,
                                right,
                                bottom,
                                left,
                            },
                            _ => return Err(format!("{key} takes 1, 2 or 4 numbers")),
                        }
                    }
                    None => Insets::all(toml_num(v, &key)?),
                })
            }
            "gap" => o.gap = Some(toml_num(v, &key)?),
            "border" => o.border = Some(toml_num(v, &key)?),
            "min_height" => o.min_height = Some(toml_num(v, &key)?),
            other => return Err(format!("{at}: unknown key {other}")),
        }
    }
    Ok(o)
}

fn parse_hex(s: &str) -> Option<Color> {
    let h = s.strip_prefix('#')?;
    let n = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 => Some(Color::hex(n)),
        8 => Some(Color::hex(n >> 8).alpha((n & 0xff) as f32 / 255.0)),
        _ => None,
    }
}

fn parse_paint(s: &str) -> Option<Paint> {
    if s.starts_with('#') {
        parse_hex(s).map(Paint::Color)
    } else {
        Tone::parse(s).map(Paint::Tone)
    }
}

pub fn parse_swatch(s: &str) -> Result<Swatch, String> {
    let words: Vec<&str> = s.split_whitespace().collect();
    let paint =
        |w: &str| parse_paint(w).ok_or_else(|| format!("{w} is not a #hex colour or a tone"));
    let num = |t: &str| t.parse::<f32>().map_err(|e| format!("{t}: {e}"));
    match words[..] {
        [one] => Ok(Swatch::solid(paint(one)?)),
        [one, a] => Ok(Swatch {
            alpha: Some(num(a)?),
            ..Swatch::solid(paint(one)?)
        }),
        ["mix", a, b, t] => Ok(Swatch {
            from: paint(a)?,
            to: paint(b)?,
            t: num(t)?,
            alpha: None,
        }),
        ["mix", a, b, t, alpha] => Ok(Swatch {
            from: paint(a)?,
            to: paint(b)?,
            t: num(t)?,
            alpha: Some(num(alpha)?),
        }),
        _ => Err(format!(
            "{s}: expected #rrggbb, #rrggbbaa or a tone, then an optional alpha, or mix A B t [alpha]"
        )),
    }
}

#[cfg(feature = "toml")]
fn toml_swatch(v: &toml::Value, at: &str) -> Result<Swatch, String> {
    if let Some(s) = v.as_str() {
        return parse_swatch(s).map_err(|e| format!("{at}: {e}"));
    }
    let n: Vec<f32> = v
        .as_array()
        .ok_or_else(|| format!("{at} must be a string or an array"))?
        .iter()
        .map(|x| toml_num(x, at))
        .collect::<Result<_, _>>()?;
    match n[..] {
        [r, g, b] => Ok(Swatch::solid(Paint::Color(Color::new(r, g, b, 1.0)))),
        [r, g, b, a] => Ok(Swatch::solid(Paint::Color(Color::new(r, g, b, a)))),
        _ => Err(format!("{at} takes 3 or 4 numbers")),
    }
}

#[cfg(feature = "toml")]
fn toml_table<'a>(v: &'a toml::Value, at: &str) -> Result<&'a toml::Table, String> {
    v.as_table().ok_or_else(|| format!("{at} must be a table"))
}

impl Theme {
    pub fn colors(&self) -> Colors {
        Colors {
            paper: self.paper,
            ink: self.ink,
            accent: self.accent,
            palette: self.palette,
        }
    }

    #[cfg(feature = "toml")]
    fn part_color(&self, v: &toml::Value, at: &str) -> Result<Color, String> {
        if let Some(text) = v.as_str() {
            let (name, alpha) = text.split_once('/').unwrap_or((text, ""));
            if let Some(c) = self.color(name) {
                return match alpha.parse::<f32>() {
                    Ok(a) => Ok(c.alpha(a)),
                    Err(_) if alpha.is_empty() => Ok(c),
                    Err(_) => Err(format!("{at}: {alpha} is not an alpha")),
                };
            }
        }
        Ok(toml_swatch(v, at)?.resolve(&self.colors()))
    }

    pub fn color(&self, name: &str) -> Option<Color> {
        self.palette
            .swatch(name)
            .map(|s| s.resolve(&self.colors()))
            .or_else(|| (name == "accent_text").then(|| self.accent_text()))
    }

    pub fn accent_text(&self) -> Color {
        let panel = self
            .ink
            .mix(self.accent, ACCENT_BACKDROP_ALPHA)
            .mix(self.paper, ACCENT_PANEL_ALPHA);
        let lift = self.text.accent_lift;
        (0..=100u8)
            .map(|i| {
                self.accent
                    .mix(self.paper, lift + (1.0 - lift) * f32::from(i) / 100.0)
            })
            .find(|c| crate::contrast_ratio(*c, panel) >= READABLE_TEXT)
            .unwrap_or(self.paper)
    }

    #[cfg(feature = "toml")]
    pub fn from_toml(base: Theme, text: &str) -> Result<Theme, String> {
        let doc: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        Theme::from_table(base, &doc)
    }

    #[cfg(feature = "toml")]
    pub(crate) fn from_table(base: Theme, doc: &toml::Table) -> Result<Theme, String> {
        let mut theme = base;
        if let Some(body) = doc.get("colors") {
            for (k, v) in toml_table(body, "colors")? {
                let at = format!("colors.{k}");
                let c = toml_swatch(v, &at)?.resolve(&theme.colors());
                match k.as_str() {
                    "paper" => theme.paper = c,
                    "ink" => theme.ink = c,
                    "accent" => theme.accent = c,
                    "on_accent" => theme.on_accent = c,
                    _ => {
                        return Err(format!(
                            "{at}: unknown colour, use paper, ink, accent or on_accent"
                        ));
                    }
                }
            }
        }
        if let Some(body) = doc.get("palette") {
            let mut add = Vec::new();
            for (k, v) in toml_table(body, "palette")? {
                add.push((k.as_str(), toml_swatch(v, &format!("palette.{k}"))?));
            }
            theme.palette.set_all(&add);
        }
        if let Some(body) = doc.get("parts") {
            let mut parts = theme.parts;
            parts.read(toml_table(body, "parts")?, &|v, at| theme.part_color(v, at))?;
            theme.parts = parts;
        }
        if let Some(body) = doc.get("frame") {
            let table = body
                .as_table()
                .ok_or_else(|| "frame must be a table".to_string())?;
            let o = toml_frame(table, "frame")?;
            theme.frame = theme.frame.override_with(o);
            for part in Framed::ALL {
                let slot = theme.frames.get_mut(part);
                *slot = slot.clear_where_set(o);
            }
        }
        for (name, body) in doc {
            if matches!(
                name.as_str(),
                "frame" | "colors" | "palette" | "parts" | "look" | "style" | "tokens"
            ) {
                continue;
            }
            let table = body
                .as_table()
                .ok_or_else(|| format!("{name} must be a table"))?;
            let part = Framed::parse(name).ok_or_else(|| format!("unknown component {name}"))?;
            for (k, v) in table {
                if k != "frame" {
                    return Err(format!("{name}: unknown key {k}"));
                }
                let t = v
                    .as_table()
                    .ok_or_else(|| format!("{name}.frame must be a table"))?;
                let o = toml_frame(t, &format!("{name}.frame"))?;
                let slot = theme.frames.get_mut(part);
                *slot = slot.then(o);
            }
        }
        theme = theme.resolve();
        if let Some(body) = doc.get("tokens") {
            theme.set_tokens(toml_table(body, "tokens")?)?;
        }
        Ok(theme)
    }
}

pub fn corner(radius: f32, pill: f32) -> f32 {
    if radius.is_infinite() { pill } else { radius }
}

#[derive(Clone, Copy)]
struct Defaults {
    theme: Theme,
    look: Option<Look>,
}

static DEFAULT_THEME: Lazy<Shared<Defaults>> = Lazy::new(|| {
    Shared::new(Defaults {
        theme: Theme::cinema(),
        look: None,
    })
});
#[cfg(feature = "std")]
static DEFAULT_THEME_TEST: Mutex<()> = Mutex::new(());

fn defaults() -> Defaults {
    *DEFAULT_THEME.read()
}

fn set_defaults(d: Defaults) {
    *DEFAULT_THEME.write() = d;
}

pub fn default_theme() -> Theme {
    defaults().theme
}

pub fn read_default_theme<R>(f: impl FnOnce(&Theme) -> R) -> R {
    f(&DEFAULT_THEME.read().theme)
}

pub fn default_look() -> Look {
    let d = defaults();
    d.look.unwrap_or_else(|| Look::from_theme(d.theme))
}

pub fn palette_color(name: &str) -> Option<Color> {
    read_default_theme(|t| t.color(name))
}

pub fn set_default_theme(theme: Theme) {
    set_defaults(Defaults { theme, look: None });
}

pub fn set_default_look(look: Look) {
    set_defaults(Defaults {
        theme: look.theme,
        look: Some(look),
    });
}

pub fn set_default_frame(frame: FrameStyle) {
    let mut g = DEFAULT_THEME.write();
    let theme = g.theme.with_frame(frame);
    g.theme = theme;
    if let Some(look) = g.look.as_mut() {
        look.theme = theme;
    }
}

struct Restore(Defaults);

impl Drop for Restore {
    fn drop(&mut self) {
        set_defaults(self.0);
    }
}

#[cfg(feature = "std")]
fn with_defaults<R>(d: Defaults, f: impl FnOnce() -> R) -> R {
    let _lock = if HOLDING.with(|h| h.get()) {
        None
    } else {
        let g = DEFAULT_THEME_TEST.lock().unwrap_or_else(|e| e.into_inner());
        HOLDING.with(|h| h.set(true));
        Some(Held(g))
    };
    let _restore = Restore(defaults());
    set_defaults(d);
    f()
}

#[cfg(not(feature = "std"))]
fn with_defaults<R>(d: Defaults, f: impl FnOnce() -> R) -> R {
    let _restore = Restore(defaults());
    set_defaults(d);
    f()
}

pub fn with_default_theme<R>(theme: Theme, f: impl FnOnce() -> R) -> R {
    with_defaults(Defaults { theme, look: None }, f)
}

pub fn with_default_look<R>(look: Look, f: impl FnOnce() -> R) -> R {
    with_defaults(
        Defaults {
            theme: look.theme,
            look: Some(look),
        },
        f,
    )
}

#[cfg(feature = "std")]
std::thread_local! {
    static HOLDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(feature = "std")]
struct Held(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);

#[cfg(feature = "std")]
impl Drop for Held {
    fn drop(&mut self) {
        HOLDING.with(|h| h.set(false));
    }
}

impl Default for Theme {
    fn default() -> Theme {
        default_theme()
    }
}

impl Default for Skin {
    fn default() -> Skin {
        Skin::new(default_theme())
    }
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassTokens {
    pub tint: f32,
    pub ring_alpha: f32,
    pub ring_width: f32,
    pub blur: f32,
    pub high_contrast_fill: f32,
    pub high_contrast_ring_alpha: f32,
    pub high_contrast_ring_width: f32,
    pub rim_width: f32,
    pub rim_angle: f32,
    pub rim_top_alpha: f32,
    pub rim_bottom_alpha: f32,
    pub inner_shadow_alpha: f32,
    pub inner_shadow_blur: f32,
    pub inner_shadow_dy: f32,
}
}

pub const READABLE_LARGE: f32 = 3.0;
const READABLE_TEXT: f32 = 4.5;
const ACCENT_BACKDROP_ALPHA: f32 = 0.35;
const ACCENT_PANEL_ALPHA: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectedLook {
    pub fill: f32,
    pub ring: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerRing {
    pub width: f32,
    pub grow: f32,
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusTokens {
    pub fill: f32,
    pub glow_alpha: f32,
    pub pointer_rest_cap: f32,
    pub pointer_ring_alpha: f32,
    pub pointer_ring_width: f32,
    pub pointer_ring_grow: f32,
    pub tab_glow_blur: f32,
    pub tab_scale_gain: f32,
    pub button_glow_blur: f32,
    pub button_glow_alpha: f32,
    pub button_scale_gain: f32,
    pub high_contrast_ring_width: f32,
    pub high_contrast_ring_grow: f32,
    pub text_flip: f32,
    pub selected_ring_alpha: f32,
    pub selected_ring_width: f32,
    pub hover_ring_alpha: f32,
    pub high_contrast_selected_fill: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    pub panel: f32,
    pub card: f32,
    pub skeleton: f32,
    pub pill: f32,
    pub track: f32,
    pub thumb: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuTokens {
    pub row_h: f32,
    pub column_w: f32,
    pub mark_size: f32,
    pub mark_stroke: f32,
    pub separator_h: f32,
    pub separator_w: f32,
    pub separator_alpha: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    pub tab: f32,
    pub button: f32,
    pub title: f32,
    pub hint: f32,
    pub caption: f32,
    pub display: f32,
    pub bold: u16,
    pub medium: u16,
    pub regular: u16,
    pub line_height: f32,
    pub tabular: bool,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    pub tab_height: f32,
    pub tab_pad: f32,
    pub tab_gap: f32,
    pub button_height: f32,
    pub button_pad: f32,
    pub pill_gap: f32,
    pub message_gap: f32,
    pub toast_max_w: f32,
    pub control_inset: f32,
    pub value_slider_w: f32,
    pub value_slider_narrow_w: f32,
    pub small_radius: f32,
    pub scroll_anchor: f32,
    pub min_target: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionPreset {
    pub focus_stiffness: f32,
    pub focus_damping: f32,
    pub shine_seconds: f32,
    pub focus_move_seconds: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardTokens {
    pub focus_scale_gain: f32,
    pub rest_shadow_blur: f32,
    pub rest_shadow_alpha: f32,
    pub rest_shadow_dy: f32,
    pub focus_shadow_blur: f32,
    pub focus_shadow_gain: f32,
    pub focus_shadow_alpha: f32,
    pub focus_shadow_dy: f32,
    pub focus_shadow_dy_gain: f32,
    pub glow_inflate: f32,
    pub glow_blur: f32,
    pub glow_blur_gain: f32,
    pub glow_alpha: f32,
    pub pointer_ring_grow: f32,
    pub pointer_ring_width: f32,
    pub pointer_ring_alpha: f32,
    pub dim: f32,
    pub high_contrast_dim_factor: f32,
    pub high_contrast_ring_grow: f32,
    pub high_contrast_ring_width: f32,
    pub edge_ring_alpha: f32,
    pub halo_alpha: f32,
    pub halo_blur: f32,
    pub halo_inflate: f32,
    pub halo_ring_width: f32,
    pub edge_ring_width: f32,
    pub accent_ring_alpha: f32,
    pub accent_ring_mix: f32,
    pub shine_alpha: f32,
    pub title_size: f32,
    pub title_gap: f32,
    pub title_focus_lift: f32,
    pub title_rest_alpha: f32,
    pub initial_size: f32,
    pub initial_alpha: f32,
    pub progress_inset: f32,
    pub progress_bottom: f32,
    pub progress_height: f32,
    pub progress_fade_height: f32,
    pub progress_fade_alpha: f32,
    pub progress_track_alpha: f32,
    pub progress_fill_alpha: f32,
    pub chip_size: f32,
    pub chip_inset: f32,
    pub chip_height: f32,
    pub chip_pad: f32,
    pub art_tint_mix: f32,
    pub wash_from: Color,
    pub wash_to: Color,
    pub wash_angle: f32,
    pub wash_alpha: f32,
    pub art_angle: f32,
    pub fade_angle: f32,
    pub chip_text_slack: f32,
    pub hero_title_grow: f32,
    pub hero_inset_extra: f32,
    pub chip_fill_alpha: f32,
    pub chip_ring_alpha: f32,
    pub chip_ring_width: f32,
    pub chip_text_dy: f32,
    pub initial_top: f32,
    pub parallax_gain: f32,
    pub parallax_div: f32,
    pub image_focus_y: f32,
    pub placeholder_shine_alpha: f32,
    pub placeholder_shine_rate: f32,
    pub placeholder_shine_period: f32,
    pub shadow_color: Color,
    pub pill_h_ratio: f32,
    pub pill_h_min: f32,
    pub pill_h_max: f32,
    pub pill_gap: f32,
    pub pill_inset: f32,
    pub pill_lift_progress: f32,
    pub pill_lift: f32,
    pub high_contrast_ring_color: Color,
    pub accent_ring_tint: Color,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeroTokens {
    pub title_leading: f32,
    pub title_shrink: f32,
    pub title_gap: f32,
    pub meta_size: f32,
    pub meta_alpha: f32,
    pub meta_gap: f32,
    pub body_size: f32,
    pub body_alpha: f32,
    pub body_leading: f32,
    pub body_max_width: f32,
    pub note_size: f32,
    pub note_alpha: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListTokens {
    pub row_radius: f32,
    pub cell_pad: f32,
    pub cell_gap: f32,
    pub zebra_alpha: f32,
    pub selected_alpha: f32,
    pub focus_glow: f32,
    pub skeleton_alpha: f32,
    pub skeleton_shine_alpha: f32,
    pub bar_width: f32,
    pub bar_touch_width: f32,
    pub bar_inset: f32,
    pub min_thumb: f32,
    pub bar_alpha: f32,
    pub bar_hold: f32,
    pub bar_fade: f32,
    pub fling_decay: f32,
    pub fling_stop: f32,
    pub glide_stiffness: f32,
    pub glide_damping: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentedTokens {
    pub height: f32,
    pub pad: f32,
    pub gap: f32,
    pub track_pad: f32,
    pub row_gap: f32,
    pub text_size: f32,
    pub count_scale: f32,
    pub icon_gap: f32,
    pub count_gap: f32,
    pub track_dark: f32,
    pub selected_alpha: f32,
    pub selected_ring_alpha: f32,
    pub label_alpha: f32,
    pub selected_label_alpha: f32,
    pub count_alpha: f32,
    pub focus_glow: f32,
    pub select_stiffness: f32,
    pub select_damping: f32,
    pub scroll_stiffness: f32,
    pub scroll_damping: f32,
    pub radius: f32,
    pub border: f32,
    pub track_ring_alpha: f32,
    pub press_alpha: f32,
    pub select_min: f32,
    pub count_lit_alpha: f32,
    pub text_slack: f32,
    pub mark_size: f32,
    pub mark_gap: f32,
    pub float_inset: f32,
    pub min_cell_w: f32,
    pub float_shadow_blur: f32,
    pub float_shadow_alpha: f32,
    pub float_shadow_dy: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomTileTokens {
    pub name_alpha: f32,
    pub line_alpha: f32,
    pub focus_epsilon: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedStackTokens {
    pub retain_epsilon: f32,
    pub alpha_epsilon: f32,
    pub glass_dark: f32,
    pub ring_ratio: f32,
    pub initial_fade: f32,
    pub text_alpha: f32,
    pub title_slack: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyboardTokens {
    pub width_epsilon: f32,
    pub unit_ratio: f32,
    pub label_ratio: f32,
    pub rest_alpha: f32,
    pub tone_alpha: f32,
    pub radius_ratio: f32,
    pub glow_ratio: f32,
    pub ink_alpha: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EpgTokens {
    pub block_radius: f32,
    pub block_pad: f32,
    pub min_text_w: f32,
    pub min_time_w: f32,
    pub rest_empty: f32,
    pub rest: f32,
    pub ring_focus: f32,
    pub ring_rest: f32,
    pub ring_width: f32,
    pub sub_alpha: f32,
    pub title_alpha: f32,
    pub bar_bottom: f32,
    pub bar_h: f32,
    pub bar_radius: f32,
    pub bar_min_w: f32,
    pub bar_lit_alpha: f32,
    pub bar_lit_bg_alpha: f32,
    pub bar_idle_alpha: f32,
    pub bar_idle_bg_alpha: f32,
    pub title_size: f32,
    pub title_dy: f32,
    pub time_size: f32,
    pub time_dy: f32,
    pub tick_label_size: f32,
    pub tick_label_dy: f32,
    pub tick_label_alpha: f32,
    pub tick_w: f32,
    pub tick_top: f32,
    pub tick_h: f32,
    pub tick_paper_alpha: f32,
    pub logo_inset: f32,
    pub logo_radius: f32,
    pub logo_image_radius: f32,
    pub underline_alpha: f32,
    pub now_w: f32,
    pub now_top: f32,
    pub now_min_h: f32,
    pub now_radius: f32,
    pub now_alpha: f32,
    pub now_head_w: f32,
    pub now_head_h: f32,
    pub now_head_radius: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransportTokens {
    pub mark_edge: f32,
    pub knob_r: f32,
    pub knob_r_focus: f32,
    pub track_alpha: f32,
    pub played_alpha: f32,
    pub mark_w: f32,
    pub mark_lift: f32,
    pub mark_radius: f32,
    pub mark_alpha: f32,
    pub knob_glow_blur: f32,
    pub knob_glow_alpha: f32,
    pub time_alpha: f32,
    pub remain_alpha: f32,
    pub focus_glow_alpha: f32,
    pub open_alpha: f32,
    pub contrast_ink_alpha: f32,
    pub contrast_ring_width: f32,
    pub contrast_ring_alpha: f32,
    pub rest_alpha: f32,
    pub rest_ring_alpha: f32,
    pub chip_ink_alpha: f32,
    pub level_track_alpha: f32,
    pub bubble_radius: f32,
    pub bubble_shadow_blur: f32,
    pub bubble_shadow_alpha: f32,
    pub bubble_shadow_dy: f32,
    pub bubble_fill_alpha: f32,
    pub plate_pad: f32,
    pub plate_epsilon: f32,
    pub plate_radius: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderTokens {
    pub min_height: f32,
    pub track_h: f32,
    pub track_radius: f32,
    pub thumb_d: f32,
    pub ring_grow: f32,
    pub ring_width: f32,
    pub ring_alpha: f32,
    pub glow_blur: f32,
    pub glow_alpha: f32,
    pub track_alpha: f32,
    pub fill_alpha: f32,
    pub thumb_alpha: f32,
    pub thumb_shadow_blur: f32,
    pub thumb_shadow_alpha: f32,
    pub label_w: f32,
    pub label_size: f32,
    pub gap: f32,
    pub thumb_stiffness: f32,
    pub thumb_damping: f32,
    pub stepper_button: f32,
    pub stepper_max_w: f32,
    pub stepper_gap: f32,
    pub stepper_rest_alpha: f32,
    pub button_inset: f32,
    pub button_alpha: f32,
    pub pressed_alpha: f32,
    pub disabled_alpha: f32,
    pub glyph_len: f32,
    pub glyph_w: f32,
    pub focus_epsilon: f32,
    pub label_alpha: f32,
    pub ink_alpha: f32,
    pub thumb_shadow_dy: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageCardTokens {
    pub radius: Option<f32>,
    pub inset: f32,
    pub gap: f32,
    pub title_min: Option<f32>,
    pub title_max: Option<f32>,
    pub title_width_ratio: f32,
    pub title_lines: usize,
    pub meta_size: Option<f32>,
    pub meta_alpha: f32,
    pub scrim_alpha: f32,
    pub scrim_extra: f32,
    pub placeholder_mix: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanTokens {
    pub radius: f32,
    pub pad: f32,
    pub gap: f32,
    pub fill_alpha: f32,
    pub name_scale: f32,
    pub hero_scale: f32,
    pub line_scale: f32,
    pub focus_ring_width: f32,
    pub focus_ring_grow: f32,
    pub focus_ring_alpha: f32,
    pub alarm_color: Color,
    pub alarm_ring_width: f32,
    pub alarm_ring_alpha: f32,
    pub lit_color: Color,
    pub lit_alpha: f32,
    pub lit_flat_share: f32,
    pub breath_depth: f32,
    pub breath_period: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartTokens {
    pub spark_fill_alpha: f32,
    pub spark_line_w: f32,
    pub cell_gap: f32,
    pub axis_scale: f32,
    pub value_scale: f32,
    pub axis_text_alpha: f32,
    pub gap: f32,
    pub target_ticks: usize,
    pub min_plot_h: f32,
    pub grid_w: f32,
    pub grid_alpha: f32,
    pub baseline_alpha: f32,
    pub line_w: f32,
    pub line_alpha: f32,
    pub line_mix: f32,
    pub point_d: f32,
    pub point_alpha: f32,
    pub focus_point_gain: f32,
    pub guide_w: f32,
    pub guide_alpha: f32,
    pub ring_grow: f32,
    pub ring_width: f32,
    pub ring_alpha: f32,
    pub glow_blur: f32,
    pub glow_alpha: f32,
    pub bar_gap_ratio: f32,
    pub bar_max_w: f32,
    pub min_bar_h: f32,
    pub bar_radius: f32,
    pub bar_alpha: f32,
    pub char_w: f32,
    pub readout_alpha: f32,
    pub focus_epsilon: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelTokens {
    pub pad_share: f32,
    pub pad_min: f32,
    pub pad_grow: f32,
    pub margin: f32,
    pub min_w: f32,
    pub min_h: f32,
    pub gap: f32,
    pub drawer_share: f32,
    pub drawer_min_w: f32,
    pub drawer_max_w: f32,
    pub drawer_glide: f32,
    pub dialog_max_w: f32,
    pub dialog_stack_share: f32,
    pub dialog_stack_slack: f32,
    pub dialog_title_scale: f32,
    pub dialog_chrome: f32,
    pub dialog_body_dy: f32,
    pub dialog_body_lines: f32,
    pub dialog_stack_gap: f32,
    pub scrim_alpha: f32,
    pub scrim_color: Option<Color>,
    pub scrim_blur: f32,
    pub glass_alpha: f32,
    pub title_alpha: f32,
    pub body_alpha: f32,
    pub button_label_alpha: f32,
    pub button_fill: f32,
    pub button_glow_share: f32,
    pub wash_from: Color,
    pub wash_to: Color,
    pub wash_angle: f32,
    pub wash_alpha: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsTokens {
    pub row_h: f32,
    pub gap: f32,
    pub column_share: f32,
    pub column_min: f32,
    pub column_max: f32,
    pub column_gap: f32,
    pub search_gap: f32,
    pub text_share: f32,
    pub title_grow: f32,
    pub title_alpha: f32,
    pub label_selected_alpha: f32,
    pub label_alpha: f32,
    pub label_width_share: f32,
    pub char_w: f32,
    pub toggle_w_ratio: f32,
    pub toggle_on_alpha: f32,
    pub toggle_off_alpha: f32,
    pub knob_inset: f32,
    pub knob_off_alpha: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconTokens {
    pub stroke: f32,
    pub glyph: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextTokens {
    pub secondary: f32,
    pub dim: f32,
    pub accent_lift: f32,
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ChipShape {
    #[default]
    Pill,
    Rounded,
}

#[cfg(feature = "toml")]
impl TomlToken for ChipShape {
    fn from_toml(v: &toml::Value, at: &str) -> Result<ChipShape, String> {
        match v.as_str() {
            Some("pill") => Ok(ChipShape::Pill),
            Some("rounded") => Ok(ChipShape::Rounded),
            _ => Err(format!("{at} must be \"pill\" or \"rounded\"")),
        }
    }
    fn to_toml(&self) -> toml::Value {
        toml::Value::String(match self {
            ChipShape::Pill => "pill".into(),
            ChipShape::Rounded => "rounded".into(),
        })
    }
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabTokens {
    pub radius: f32,
    pub selected_fill: f32,
    pub selected_ink: f32,
    pub rest_ink: f32,
    pub measure_ink: f32,
    pub text_gap: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollViewTokens {
    pub fade: f32,
    pub edge_alpha: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackPillTokens {
    pub pad_ratio: f32,
    pub fill_alpha: f32,
    pub focus_fill: f32,
    pub glow_ratio: f32,
    pub ink_alpha: f32,
    pub chevron_arm: f32,
    pub chevron_x: f32,
    pub chevron_stroke: f32,
    pub chevron_len: f32,
    pub arm_rise: f32,
    pub arm_h: f32,
    pub arm_drop: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyHintTokens {
    pub cap_size: f32,
    pub label_size: f32,
    pub cap_pad: f32,
    pub cap_gap: f32,
    pub cell_gap: f32,
    pub cap_h: f32,
    pub bar_h: f32,
    pub bar_pad: f32,
    pub room_margin: f32,
    pub cap_radius: f32,
    pub cap_alpha: f32,
    pub cap_dy: f32,
    pub cap_text_dy: f32,
    pub label_dy: f32,
    pub label_slack: f32,
    pub label_alpha: f32,
    pub bar_dark: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChipTokens {
    pub shape: ChipShape,
    pub radius: f32,
    pub text_ratio: f32,
    pub pad_ratio: f32,
    pub inset_ratio: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct HeaderBarTokens {
    pub height: Option<f32>,
    pub pad: Option<f32>,
    pub gap: Option<f32>,
    pub title_size: Option<f32>,
    pub title_alpha: Option<f32>,
    pub fill_alpha: Option<f32>,
    pub rule_width: Option<f32>,
    pub rule_alpha: Option<f32>,
    pub centre_max_w: Option<f32>,
}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderBarMetrics {
    pub height: f32,
    pub pad: f32,
    pub gap: f32,
    pub title_size: f32,
    pub title_alpha: f32,
    pub fill_alpha: f32,
    pub rule_width: f32,
    pub rule_alpha: f32,
    pub centre_max_w: f32,
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct AvatarTokens {
    pub ring_width: Option<f32>,
    pub ring_color: Option<Color>,
    pub gap: Option<f32>,
    pub size: Option<f32>,
    pub small_size: Option<f32>,
    pub large_size: Option<f32>,
}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvatarMetrics {
    pub ring_width: f32,
    pub ring_color: Color,
    pub gap: f32,
    pub size: f32,
    pub small_size: f32,
    pub large_size: f32,
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct BadgeTokens {
    pub inset: Option<f32>,
    pub pad_x: Option<f32>,
    pub pad_y: Option<f32>,
    pub text: Option<f32>,
    pub mark: Option<f32>,
    pub dot: Option<f32>,
    pub gap: Option<f32>,
    pub radius: Option<f32>,
    pub fill_alpha: Option<f32>,
    pub halo: Option<f32>,
    pub halo_alpha: Option<f32>,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonTokens {
    pub radius: f32,
    pub accent_radius: Option<f32>,
    pub fill: Option<Color>,
    pub fill_alpha: f32,
    pub primary_fill_alpha: f32,
    pub ring_alpha: f32,
    pub high_contrast_ring_alpha: f32,
    pub shadow_blur: f32,
    pub shadow_alpha: f32,
    pub shadow_dy: f32,
    pub hover_grow: f32,
    pub hover_ring_width: f32,
    pub hover_ring_alpha: f32,
    pub label_alpha: f32,
    pub shine_alpha: f32,
    pub text_gap: f32,
}
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastTokens {
    pub radius: f32,
    pub pad: f32,
    pub height_pad_factor: f32,
    pub action_pad_factor: f32,
    pub wrap_slack: f32,
    pub glass_alpha: f32,
    pub text_alpha: f32,
    pub text_slack: f32,
}
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum CaretColour {
    #[default]
    Auto,
    Ink,
    Paper,
    Explicit(Color),
}

impl CaretColour {
    pub fn resolve(self, auto: Color, ink: Color, paper: Color) -> Color {
        match self {
            CaretColour::Auto => auto,
            CaretColour::Ink => ink,
            CaretColour::Paper => paper,
            CaretColour::Explicit(c) => c,
        }
    }
}

token_struct! {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInputTokens {
    pub caret: CaretColour,
    pub min_height: f32,
    pub pad: f32,
    pub radius: f32,
    pub text_size: f32,
    pub caret_width: f32,
    pub caret_margin: f32,
    pub blink_period: f32,
    pub selection_alpha: f32,
    pub placeholder_alpha: f32,
    pub underline_height: f32,
    pub rest_alpha: f32,
    pub glow_blur: f32,
    pub selection_radius: f32,
    pub text_alpha: f32,
    pub slice_slack: f32,
    pub caret_min_fade: f32,
}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub paper: Color,
    pub ink: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub glass: GlassTokens,
    pub focus: FocusTokens,
    pub card: CardTokens,
    pub hero: HeroTokens,
    pub list: ListTokens,
    pub segmented: SegmentedTokens,
    pub slider: SliderTokens,
    pub text_input: TextInputTokens,
    pub chart: ChartTokens,
    pub plan: PlanTokens,
    pub image_card: ImageCardTokens,
    pub panel: PanelTokens,
    pub settings: SettingsTokens,
    pub toast: ToastTokens,
    pub button: ButtonTokens,
    pub tab: TabTokens,
    pub chip: ChipTokens,
    pub key_hints: KeyHintTokens,
    pub back_pill: BackPillTokens,
    pub scroll_view: ScrollViewTokens,
    pub transport: TransportTokens,
    pub epg: EpgTokens,
    pub keyboard: KeyboardTokens,
    pub feed_stack: FeedStackTokens,
    pub room_tile: RoomTileTokens,
    pub badge: BadgeTokens,
    pub avatar: AvatarTokens,
    pub header_bar: HeaderBarTokens,
    pub icons: IconTokens,
    pub text: TextTokens,
    pub palette: Palette,
    pub parts: crate::parts::Parts,
    pub frame: FrameStyle,
    pub frames: FrameOverrides,
    pub radii: Radii,
    pub menu: MenuTokens,
    pub type_scale: TypeScale,
    pub spacing: Spacing,
    pub motion: MotionPreset,
    pub high_contrast: bool,
    pub reduced_motion: bool,
}

impl Theme {
    pub fn header_bar_metrics(&self) -> HeaderBarMetrics {
        let h = &self.header_bar;
        HeaderBarMetrics {
            height: h.height.unwrap_or(self.spacing.tab_height),
            pad: h.pad.unwrap_or(self.spacing.tab_pad),
            gap: h.gap.unwrap_or(self.spacing.tab_gap),
            title_size: h.title_size.unwrap_or(self.type_scale.title),
            title_alpha: h.title_alpha.unwrap_or(self.panel.title_alpha),
            fill_alpha: h.fill_alpha.unwrap_or(0.0),
            rule_width: h.rule_width.unwrap_or(self.card.edge_ring_width),
            rule_alpha: h.rule_alpha.unwrap_or(0.0),
            centre_max_w: h.centre_max_w.unwrap_or(f32::INFINITY),
        }
    }

    pub fn avatar_metrics(&self) -> AvatarMetrics {
        let a = &self.avatar;
        AvatarMetrics {
            ring_width: a.ring_width.unwrap_or(self.card.edge_ring_width),
            ring_color: a.ring_color.unwrap_or(self.accent),
            gap: a.gap.unwrap_or(self.spacing.pill_gap * 0.5),
            size: a.size.unwrap_or(self.spacing.tab_height),
            small_size: a.small_size.unwrap_or(self.spacing.tab_height * 0.75),
            large_size: a.large_size.unwrap_or(self.spacing.tab_height * 2.0),
        }
    }

    pub fn image_card_radius(&self) -> f32 {
        self.image_card.radius.unwrap_or(self.radii.card)
    }

    pub fn image_card_title_range(&self) -> (f32, f32) {
        let t = &self.image_card;
        let lo = t.title_min.unwrap_or(self.type_scale.title);
        let hi = t.title_max.unwrap_or(self.type_scale.display).max(lo);
        (lo, hi)
    }

    pub fn image_card_meta_size(&self) -> f32 {
        self.image_card.meta_size.unwrap_or(self.type_scale.caption)
    }

    pub fn badge_metrics(&self) -> BadgeMetrics {
        let b = &self.badge;
        let text = b.text.unwrap_or(self.type_scale.caption);
        let step = self.spacing.pill_gap;
        let dot = b.dot.unwrap_or(text * 0.5);
        let pad_x = b.pad_x.unwrap_or(step);
        BadgeMetrics {
            inset: b.inset.unwrap_or(step),
            pad_x,
            pad_y: b.pad_y.unwrap_or(step * 0.5),
            text,
            mark: b.mark.unwrap_or(text),
            dot,
            gap: b.gap.unwrap_or(step * 0.5),
            radius: b.radius.unwrap_or(self.spacing.small_radius),
            fill_alpha: b.fill_alpha.unwrap_or(self.card.chip_fill_alpha),
            halo: b.halo.unwrap_or((dot * 0.5).min(pad_x * 0.5)),
            halo_alpha: b.halo_alpha.unwrap_or(self.card.accent_ring_alpha),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeMetrics {
    pub inset: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub text: f32,
    pub mark: f32,
    pub dot: f32,
    pub gap: f32,
    pub radius: f32,
    pub fill_alpha: f32,
    pub halo: f32,
    pub halo_alpha: f32,
}

impl BadgeMetrics {
    pub fn bare(mut self) -> BadgeMetrics {
        self.inset = 0.0;
        self.pad_x = 0.0;
        self.pad_y = 0.0;
        self.fill_alpha = 0.0;
        self
    }
}

impl Theme {
    pub fn cinema() -> Theme {
        Theme {
            name: "cinema",
            paper: Color::new(0.953, 0.933, 0.902, 1.0),
            ink: Color::new(0.043, 0.063, 0.086, 1.0),
            accent: Color::new(0.5, 0.6, 0.9, 1.0),
            on_accent: Color::new(0.043, 0.063, 0.086, 1.0),
            glass: GlassTokens {
                tint: 0.055,
                ring_alpha: 0.16,
                ring_width: 1.5,
                blur: 1.0,
                high_contrast_fill: 0.96,
                high_contrast_ring_alpha: 0.7,
                high_contrast_ring_width: 2.5,
                rim_width: 1.0,
                rim_angle: 180.0,
                rim_top_alpha: 0.0,
                rim_bottom_alpha: 0.0,
                inner_shadow_alpha: 0.0,
                inner_shadow_blur: 4.0,
                inner_shadow_dy: 1.0,
            },
            focus: FocusTokens {
                fill: 0.96,
                glow_alpha: 0.3,
                pointer_rest_cap: 0.2,
                pointer_ring_alpha: 0.92,
                pointer_ring_width: 3.0,
                pointer_ring_grow: 3.0,
                tab_glow_blur: 36.0,
                tab_scale_gain: 0.08,
                button_glow_blur: 50.0,
                button_glow_alpha: 0.55,
                button_scale_gain: 0.07,
                high_contrast_ring_width: 5.0,
                high_contrast_ring_grow: 6.0,
                text_flip: 1.0,
                selected_ring_alpha: 0.6,
                selected_ring_width: 2.0,
                hover_ring_alpha: 0.6,
                high_contrast_selected_fill: 0.36,
            },
            card: CardTokens {
                focus_scale_gain: 0.11,
                rest_shadow_blur: 22.0,
                rest_shadow_alpha: 0.35,
                rest_shadow_dy: 8.0,
                focus_shadow_blur: 30.0,
                focus_shadow_gain: 80.0,
                focus_shadow_alpha: 0.6,
                focus_shadow_dy: 12.0,
                focus_shadow_dy_gain: 34.0,
                glow_inflate: 6.0,
                glow_blur: 50.0,
                glow_blur_gain: 50.0,
                glow_alpha: 0.75,
                pointer_ring_grow: 4.0,
                pointer_ring_width: 4.0,
                pointer_ring_alpha: 0.95,
                dim: 0.3,
                high_contrast_dim_factor: 0.4,
                high_contrast_ring_grow: 7.0,
                high_contrast_ring_width: 6.0,
                edge_ring_alpha: 0.10,
                halo_alpha: 0.65,
                halo_blur: 18.0,
                halo_inflate: 6.0,
                halo_ring_width: 6.0,
                edge_ring_width: 3.0,
                accent_ring_alpha: 0.38,
                accent_ring_mix: 0.4,
                shine_alpha: 0.34,
                title_size: 26.0,
                title_gap: 20.0,
                title_focus_lift: 8.0,
                title_rest_alpha: 0.62,
                initial_size: 0.34,
                initial_alpha: 0.7,
                progress_inset: 18.0,
                progress_bottom: 26.0,
                progress_height: 8.0,
                progress_fade_height: 90.0,
                progress_fade_alpha: 0.7,
                progress_track_alpha: 0.25,
                progress_fill_alpha: 0.95,
                chip_size: 22.0,
                chip_inset: 14.0,
                chip_height: 40.0,
                chip_pad: 14.0,
                art_tint_mix: 0.35,
                wash_from: Color::WHITE,
                wash_to: Color::BLACK,
                wash_angle: 160.0,
                wash_alpha: 0.0,
                art_angle: 160.0,
                fade_angle: 180.0,
                chip_text_slack: 4.0,
                hero_title_grow: 6.0,
                hero_inset_extra: 6.0,
                chip_fill_alpha: 0.55,
                chip_ring_alpha: 0.2,
                chip_ring_width: 1.0,
                chip_text_dy: 7.0,
                initial_top: 0.28,
                parallax_gain: 0.03,
                parallax_div: 16.0,
                image_focus_y: 0.35,
                placeholder_shine_alpha: 0.12,
                placeholder_shine_rate: 0.7,
                placeholder_shine_period: 1.6,
                shadow_color: Color::BLACK,
                pill_h_ratio: 0.11,
                pill_h_min: 26.0,
                pill_h_max: 36.0,
                pill_gap: 8.0,
                pill_inset: 14.0,
                pill_lift_progress: 44.0,
                pill_lift: 20.0,
                high_contrast_ring_color: Color::WHITE,
                accent_ring_tint: Color::WHITE,
            },
            hero: HeroTokens {
                title_leading: 1.05,
                title_shrink: 0.82,
                title_gap: 22.0,
                meta_size: 28.0,
                meta_alpha: 0.8,
                meta_gap: 14.0,
                body_size: 30.0,
                body_alpha: 0.78,
                body_leading: 1.35,
                body_max_width: 820.0,
                note_size: 24.0,
                note_alpha: 0.7,
            },
            list: ListTokens {
                row_radius: 8.0,
                cell_pad: 14.0,
                cell_gap: 10.0,
                zebra_alpha: 0.035,
                selected_alpha: 0.14,
                focus_glow: 14.0,
                skeleton_alpha: 0.07,
                skeleton_shine_alpha: 0.1,
                bar_width: 6.0,
                bar_touch_width: 12.0,
                bar_inset: 4.0,
                min_thumb: 40.0,
                bar_alpha: 0.45,
                bar_hold: 1.2,
                bar_fade: 0.4,
                fling_decay: 3.0,
                fling_stop: 30.0,
                glide_stiffness: 320.0,
                glide_damping: 36.0,
            },
            segmented: SegmentedTokens {
                height: 56.0,
                pad: 24.0,
                gap: 4.0,
                track_pad: 4.0,
                row_gap: 8.0,
                text_size: 26.0,
                count_scale: 0.8,
                icon_gap: 10.0,
                count_gap: 10.0,
                track_dark: 0.35,
                selected_alpha: 0.22,
                selected_ring_alpha: 0.6,
                label_alpha: 0.7,
                selected_label_alpha: 0.98,
                count_alpha: 0.78,
                focus_glow: 16.0,
                select_stiffness: 360.0,
                select_damping: 34.0,
                scroll_stiffness: 320.0,
                scroll_damping: 36.0,
                radius: PILL,
                border: 1.5,
                track_ring_alpha: 0.12,
                press_alpha: 0.12,
                select_min: 0.01,
                count_lit_alpha: 0.7,
                text_slack: 4.0,
                mark_size: 28.0,
                mark_gap: 6.0,
                float_inset: 16.0,
                min_cell_w: glass_bench_core::scale::MIN_TOUCH_DP,
                float_shadow_blur: 24.0,
                float_shadow_alpha: 0.35,
                float_shadow_dy: 8.0,
            },
            slider: SliderTokens {
                min_height: 44.0,
                track_h: 8.0,
                track_radius: PILL,
                thumb_d: 28.0,
                ring_grow: 6.0,
                ring_width: 3.0,
                ring_alpha: 0.92,
                glow_blur: 24.0,
                glow_alpha: 0.45,
                track_alpha: 0.16,
                fill_alpha: 0.75,
                thumb_alpha: 0.96,
                thumb_shadow_blur: 10.0,
                thumb_shadow_alpha: 0.35,
                label_w: 72.0,
                label_size: 24.0,
                gap: 12.0,
                thumb_stiffness: 380.0,
                thumb_damping: 26.0,
                stepper_button: 48.0,
                stepper_max_w: 260.0,
                stepper_gap: 8.0,
                stepper_rest_alpha: 0.1,
                button_inset: 4.0,
                button_alpha: 0.14,
                pressed_alpha: 0.55,
                disabled_alpha: 0.35,
                glyph_len: 18.0,
                glyph_w: 3.0,
                focus_epsilon: 0.02,
                label_alpha: 0.9,
                ink_alpha: 0.95,
                thumb_shadow_dy: 2.0,
            },
            text_input: TextInputTokens {
                min_height: 48.0,
                pad: 16.0,
                radius: 24.0,
                text_size: 24.0,
                caret: CaretColour::Auto,
                caret_width: 2.0,
                caret_margin: 4.0,
                blink_period: 1.06,
                selection_alpha: 0.4,
                placeholder_alpha: 0.7,
                underline_height: 2.0,
                rest_alpha: 0.1,
                glow_blur: 24.0,
                selection_radius: 3.0,
                text_alpha: 0.95,
                slice_slack: 4.0,
                caret_min_fade: 0.6,
            },
            chart: ChartTokens {
                spark_fill_alpha: 0.25,
                spark_line_w: 2.0,
                cell_gap: 3.0,
                axis_scale: 0.8,
                value_scale: 1.0,
                axis_text_alpha: 0.75,
                gap: 10.0,
                target_ticks: 4,
                min_plot_h: 40.0,
                grid_w: 1.0,
                grid_alpha: 0.1,
                baseline_alpha: 0.3,
                line_w: 4.0,
                line_alpha: 0.95,
                line_mix: 0.25,
                point_d: 12.0,
                point_alpha: 0.96,
                focus_point_gain: 1.6,
                guide_w: 2.0,
                guide_alpha: 0.25,
                ring_grow: 6.0,
                ring_width: 3.0,
                ring_alpha: 0.92,
                glow_blur: 24.0,
                glow_alpha: 0.5,
                bar_gap_ratio: 0.35,
                bar_max_w: 72.0,
                min_bar_h: 2.0,
                bar_radius: 8.0,
                bar_alpha: 0.7,
                char_w: 0.68,
                readout_alpha: 0.95,
                focus_epsilon: 0.02,
            },
            image_card: ImageCardTokens {
                radius: None,
                inset: 14.0,
                gap: 10.0,
                title_min: None,
                title_max: None,
                title_width_ratio: 0.07,
                title_lines: 2,
                meta_size: None,
                meta_alpha: 0.8,
                scrim_alpha: 0.85,
                scrim_extra: 40.0,
                placeholder_mix: 0.6,
            },
            plan: PlanTokens {
                radius: 20.0,
                pad: 14.0,
                gap: 10.0,
                fill_alpha: 0.55,
                name_scale: 0.8,
                hero_scale: 1.0,
                line_scale: 0.7,
                focus_ring_width: 3.0,
                focus_ring_grow: 4.0,
                focus_ring_alpha: 0.92,
                alarm_color: Color::new(0.94, 0.27, 0.27, 1.0),
                alarm_ring_width: 4.0,
                alarm_ring_alpha: 1.0,
                lit_color: Color::new(1.0, 0.82, 0.45, 1.0),
                lit_alpha: 0.6,
                lit_flat_share: 0.3,
                breath_depth: 0.12,
                breath_period: 4.0,
            },
            panel: PanelTokens {
                pad_share: 0.05,
                pad_min: 16.0,
                pad_grow: 20.0,
                margin: 24.0,
                min_w: 120.0,
                min_h: 80.0,
                gap: 16.0,
                drawer_share: 0.3,
                drawer_min_w: 280.0,
                drawer_max_w: 420.0,
                drawer_glide: 0.32,
                dialog_max_w: 640.0,
                dialog_stack_share: 0.9,
                dialog_stack_slack: 72.0,
                dialog_title_scale: 0.7,
                dialog_chrome: 120.0,
                dialog_body_dy: 8.0,
                dialog_body_lines: 3.0,
                dialog_stack_gap: 20.0,
                scrim_alpha: 0.55,
                scrim_color: None,
                scrim_blur: 0.0,
                glass_alpha: 0.3,
                title_alpha: 0.96,
                body_alpha: 0.8,
                button_label_alpha: 0.95,
                button_fill: 0.12,
                button_glow_share: 0.4,
                wash_from: Color::WHITE,
                wash_to: Color::BLACK,
                wash_angle: 160.0,
                wash_alpha: 0.0,
            },
            settings: SettingsTokens {
                row_h: 56.0,
                gap: 6.0,
                column_share: 0.28,
                column_min: 200.0,
                column_max: 360.0,
                column_gap: 24.0,
                search_gap: 12.0,
                text_share: 0.38,
                title_grow: 1.2,
                title_alpha: 0.95,
                label_selected_alpha: 0.98,
                label_alpha: 0.7,
                label_width_share: 0.55,
                char_w: 0.6,
                toggle_w_ratio: 1.1,
                toggle_on_alpha: 0.85,
                toggle_off_alpha: 0.2,
                knob_inset: 3.0,
                knob_off_alpha: 0.8,
            },
            toast: ToastTokens {
                radius: PILL,
                pad: 32.0,
                height_pad_factor: 1.6,
                action_pad_factor: 1.5,
                wrap_slack: 1.1,
                glass_alpha: 0.35,
                text_alpha: 0.95,
                text_slack: 4.0,
            },
            tab: TabTokens {
                radius: PILL,
                selected_fill: 0.14,
                selected_ink: 0.98,
                rest_ink: 0.7,
                measure_ink: 0.86,
                text_gap: 4.0,
            },
            badge: BadgeTokens {
                inset: None,
                pad_x: None,
                pad_y: None,
                text: None,
                mark: None,
                dot: None,
                gap: None,
                radius: None,
                fill_alpha: None,
                halo: None,
                halo_alpha: None,
            },
            avatar: AvatarTokens {
                ring_width: None,
                ring_color: None,
                gap: None,
                size: None,
                small_size: None,
                large_size: None,
            },
            header_bar: HeaderBarTokens {
                height: None,
                pad: None,
                gap: None,
                title_size: None,
                title_alpha: None,
                fill_alpha: None,
                rule_width: None,
                rule_alpha: None,
                centre_max_w: None,
            },
            chip: ChipTokens {
                shape: ChipShape::Pill,
                radius: 12.0,
                text_ratio: 0.55,
                pad_ratio: 1.1,
                inset_ratio: 0.55,
            },
            icons: IconTokens {
                stroke: 2.5,
                glyph: 44.0,
            },
            key_hints: KeyHintTokens {
                cap_size: 24.0,
                label_size: 26.0,
                cap_pad: 28.0,
                cap_gap: 12.0,
                cell_gap: 36.0,
                cap_h: 42.0,
                bar_h: 68.0,
                bar_pad: 24.0,
                room_margin: 80.0,
                cap_radius: 12.0,
                cap_alpha: 0.92,
                cap_dy: 13.0,
                cap_text_dy: 6.0,
                label_dy: 18.0,
                label_slack: 4.0,
                label_alpha: 0.9,
                bar_dark: 0.5,
            },
            scroll_view: ScrollViewTokens {
                fade: 28.0,
                edge_alpha: 0.55,
            },
            transport: TransportTokens {
                mark_edge: 0.002,
                knob_r: 12.0,
                knob_r_focus: 18.0,
                track_alpha: 0.2,
                played_alpha: 0.95,
                mark_w: 4.0,
                mark_lift: 6.0,
                mark_radius: 2.0,
                mark_alpha: 0.9,
                knob_glow_blur: 36.0,
                knob_glow_alpha: 0.6,
                time_alpha: 0.9,
                remain_alpha: 0.7,
                focus_glow_alpha: 0.5,
                open_alpha: 0.9,
                contrast_ink_alpha: 0.96,
                contrast_ring_width: 2.0,
                contrast_ring_alpha: 0.8,
                rest_alpha: 0.12,
                rest_ring_alpha: 0.2,
                chip_ink_alpha: 0.95,
                level_track_alpha: 0.2,
                bubble_radius: 20.0,
                bubble_shadow_blur: 30.0,
                bubble_shadow_alpha: 0.5,
                bubble_shadow_dy: 8.0,
                bubble_fill_alpha: 0.96,
                plate_pad: 18.0,
                plate_epsilon: 0.01,
                plate_radius: 16.0,
            },
            epg: EpgTokens {
                block_radius: 14.0,
                block_pad: 14.0,
                min_text_w: 70.0,
                min_time_w: 150.0,
                rest_empty: 0.05,
                rest: 0.13,
                ring_focus: 0.55,
                ring_rest: 0.1,
                ring_width: 1.0,
                sub_alpha: 0.65,
                title_alpha: 0.95,
                bar_bottom: 9.0,
                bar_h: 4.0,
                bar_radius: 2.0,
                bar_min_w: 6.0,
                bar_lit_alpha: 0.6,
                bar_lit_bg_alpha: 0.15,
                bar_idle_alpha: 0.6,
                bar_idle_bg_alpha: 0.15,
                title_size: 24.0,
                title_dy: 8.0,
                time_size: 19.0,
                time_dy: 40.0,
                tick_label_size: 22.0,
                tick_label_dy: 6.0,
                tick_label_alpha: 0.7,
                tick_w: 1.5,
                tick_top: 4.0,
                tick_h: 30.0,
                tick_paper_alpha: 0.18,
                logo_inset: 4.0,
                logo_radius: 14.0,
                logo_image_radius: 8.0,
                underline_alpha: 0.95,
                now_w: 3.0,
                now_top: 2.0,
                now_min_h: 8.0,
                now_radius: 1.5,
                now_alpha: 0.9,
                now_head_w: 14.0,
                now_head_h: 8.0,
                now_head_radius: 4.0,
            },
            keyboard: KeyboardTokens {
                width_epsilon: 0.001,
                unit_ratio: 1.25,
                label_ratio: 0.42,
                rest_alpha: 0.09,
                tone_alpha: 0.24,
                radius_ratio: 0.28,
                glow_ratio: 0.3,
                ink_alpha: 0.95,
            },
            feed_stack: FeedStackTokens {
                retain_epsilon: 0.002,
                alpha_epsilon: 0.001,
                glass_dark: 0.35,
                ring_ratio: 0.2,
                initial_fade: 0.6,
                text_alpha: 0.95,
                title_slack: 4.0,
            },
            room_tile: RoomTileTokens {
                name_alpha: 0.8,
                line_alpha: 0.8,
                focus_epsilon: 0.02,
            },
            back_pill: BackPillTokens {
                pad_ratio: 0.6,
                fill_alpha: 0.55,
                focus_fill: 0.12,
                glow_ratio: 0.5,
                ink_alpha: 0.95,
                chevron_arm: 0.28,
                chevron_x: 0.55,
                chevron_stroke: 0.12,
                chevron_len: 1.6,
                arm_rise: 0.9,
                arm_h: 1.2,
                arm_drop: 0.3,
            },
            button: ButtonTokens {
                radius: PILL,
                accent_radius: None,
                fill: None,
                fill_alpha: 0.12,
                primary_fill_alpha: 0.16,
                ring_alpha: 0.2,
                high_contrast_ring_alpha: 0.8,
                shadow_blur: 40.0,
                shadow_alpha: 0.45,
                shadow_dy: 10.0,
                hover_grow: 3.0,
                hover_ring_width: 4.0,
                hover_ring_alpha: 0.95,
                label_alpha: 0.95,
                shine_alpha: 0.35,
                text_gap: 4.0,
            },
            text: TextTokens {
                secondary: 0.8,
                dim: 0.8,
                accent_lift: 0.1,
            },
            frame: FrameStyle {
                radius: 8.0,
                pad: Insets::all(14.0),
                gap: 10.0,
                border: 1.5,
                min_height: 44.0,
            },
            frames: FrameOverrides {
                panel: FrameStyleOverride {
                    radius: Some(44.0),
                    pad: Some(Insets::all(16.0)),
                    gap: Some(16.0),
                    border: None,
                    min_height: Some(80.0),
                },
                card: FrameStyleOverride {
                    radius: Some(20.0),
                    pad: None,
                    gap: Some(8.0),
                    border: Some(3.0),
                    min_height: None,
                },
                skeleton: FrameStyleOverride {
                    radius: Some(20.0),
                    ..FrameStyleOverride::NONE
                },
                list_row: FrameStyleOverride::NONE,
                text_input: FrameStyleOverride {
                    radius: Some(24.0),
                    pad: Some(Insets::all(16.0)),
                    gap: None,
                    border: None,
                    min_height: Some(48.0),
                },
                segmented: FrameStyleOverride {
                    radius: Some(PILL),
                    pad: Some(Insets::all(24.0)),
                    gap: Some(4.0),
                    border: None,
                    min_height: Some(56.0),
                },
                slider_track: FrameStyleOverride {
                    radius: Some(PILL),
                    gap: Some(12.0),
                    ..FrameStyleOverride::NONE
                },
                toast: FrameStyleOverride {
                    radius: Some(PILL),
                    pad: Some(Insets::all(32.0)),
                    ..FrameStyleOverride::NONE
                },
                settings: FrameStyleOverride {
                    gap: Some(6.0),
                    min_height: Some(56.0),
                    ..FrameStyleOverride::NONE
                },
                chart_bar: FrameStyleOverride::NONE,
                plan_tile: FrameStyleOverride {
                    radius: Some(20.0),
                    ..FrameStyleOverride::NONE
                },
                image_card: FrameStyleOverride::NONE,
            },
            radii: Radii {
                panel: 44.0,
                card: 20.0,
                skeleton: 20.0,
                pill: PILL,
                track: PILL,
                thumb: PILL,
            },
            menu: MenuTokens {
                row_h: 56.0,
                column_w: 40.0,
                mark_size: 20.0,
                mark_stroke: 2.0,
                separator_h: 13.0,
                separator_w: 1.0,
                separator_alpha: 0.18,
            },
            type_scale: TypeScale {
                tab: 30.0,
                button: 32.0,
                title: 34.0,
                hint: 28.0,
                caption: 20.0,
                display: 52.0,
                bold: 700,
                medium: 500,
                regular: 400,
                line_height: 1.25,
                tabular: false,
            },
            spacing: Spacing {
                tab_height: 80.0,
                tab_pad: 32.0,
                tab_gap: 12.0,
                button_height: 88.0,
                button_pad: 48.0,
                pill_gap: 12.0,
                message_gap: 14.0,
                toast_max_w: 420.0,
                control_inset: 4.0,
                value_slider_w: 280.0,
                value_slider_narrow_w: 140.0,
                small_radius: 3.0,
                scroll_anchor: 0.35,
                min_target: glass_bench_core::scale::MIN_TOUCH_DP,
            },
            motion: MotionPreset {
                focus_stiffness: 380.0,
                focus_damping: 26.0,
                shine_seconds: 0.9,
                focus_move_seconds: 0.22,
            },
            palette: Palette::EMPTY,
            parts: crate::parts::Parts::EMPTY,
            high_contrast: false,
            reduced_motion: false,
        }
    }

    pub fn daylight() -> Theme {
        let mut t = Theme::cinema();
        t.name = "daylight";
        t.paper = Color::new(0.07, 0.09, 0.13, 1.0);
        t.ink = Color::new(0.96, 0.95, 0.92, 1.0);
        t.accent = Color::new(0.118, 0.275, 0.686, 1.0);
        t.on_accent = Color::new(0.96, 0.95, 0.92, 1.0);
        t.glass.tint = 0.09;
        t.glass.ring_alpha = 0.22;
        t.radii.panel = 24.0;
        t.radii.card = 12.0;
        t.radii.skeleton = 12.0;
        t.type_scale.bold = 600;
        t.focus.glow_alpha = 0.18;
        t.focus.tab_glow_blur = 22.0;
        t.focus.selected_ring_alpha = 0.72;
        t.focus.hover_ring_alpha = 0.72;
        t.segmented.selected_ring_alpha = 0.72;
        t.card.focus_shadow_alpha = 0.3;
        t.card.rest_shadow_alpha = 0.18;
        t.card.dim = 0.12;
        t.card.halo_alpha = 0.85;
        t.hero.body_alpha = 0.85;
        t.spacing.tab_pad = 28.0;
        t.toast.pad = 28.0;
        t.text.accent_lift = 0.3;
        t.slider.track_h = 6.0;
        t.slider.thumb_d = 24.0;
        t.slider.fill_alpha = 0.85;
        t.chart.line_w = 3.0;
        t.chart.bar_radius = 4.0;
        t.chart.bar_alpha = 0.85;
        t.chart.grid_alpha = 0.14;
        t.text_input.radius = 12.0;
        t.text_input.selection_alpha = 0.5;
        t.frames.panel.radius = Some(24.0);
        t.frames.card.radius = Some(12.0);
        t.frames.skeleton.radius = Some(12.0);
        t.frames.text_input.radius = Some(12.0);
        t.frames.toast.pad = Some(Insets::all(28.0));
        t.frames.chart_bar.radius = Some(4.0);
        t.frames.plan_tile.radius = Some(12.0);
        t.plan.radius = 12.0;
        t
    }

    pub fn with_frame(mut self, frame: FrameStyle) -> Theme {
        self.frame = frame;
        self.frames = FrameOverrides::NONE;
        self.resolve()
    }

    pub fn with_frame_override(mut self, part: Framed, o: FrameStyleOverride) -> Theme {
        let slot = self.frames.get_mut(part);
        *slot = slot.then(o);
        self.resolve()
    }

    pub fn frame_for(&self, part: Framed) -> FrameStyle {
        self.frame.override_with(*self.frames.get(part))
    }

    pub const SECTIONS: [&'static str; 35] = [
        "menu",
        "glass",
        "focus",
        "card",
        "hero",
        "list",
        "segmented",
        "slider",
        "text_input",
        "chart",
        "plan",
        "image_card",
        "panel",
        "settings",
        "toast",
        "button",
        "tab",
        "chip",
        "key_hints",
        "back_pill",
        "scroll_view",
        "transport",
        "epg",
        "keyboard",
        "feed_stack",
        "room_tile",
        "badge",
        "avatar",
        "header_bar",
        "icons",
        "text",
        "radii",
        "type_scale",
        "spacing",
        "motion",
    ];

    pub fn section(&self, name: &str) -> Option<&dyn TokenSection> {
        Some(match name {
            "menu" => &self.menu,
            "glass" => &self.glass,
            "focus" => &self.focus,
            "card" => &self.card,
            "hero" => &self.hero,
            "list" => &self.list,
            "segmented" => &self.segmented,
            "slider" => &self.slider,
            "text_input" => &self.text_input,
            "chart" => &self.chart,
            "plan" => &self.plan,
            "image_card" => &self.image_card,
            "panel" => &self.panel,
            "settings" => &self.settings,
            "toast" => &self.toast,
            "button" => &self.button,
            "tab" => &self.tab,
            "chip" => &self.chip,
            "key_hints" => &self.key_hints,
            "back_pill" => &self.back_pill,
            "scroll_view" => &self.scroll_view,
            "transport" => &self.transport,
            "epg" => &self.epg,
            "keyboard" => &self.keyboard,
            "feed_stack" => &self.feed_stack,
            "room_tile" => &self.room_tile,
            "badge" => &self.badge,
            "avatar" => &self.avatar,
            "header_bar" => &self.header_bar,
            "icons" => &self.icons,
            "text" => &self.text,
            "radii" => &self.radii,
            "type_scale" => &self.type_scale,
            "spacing" => &self.spacing,
            "motion" => &self.motion,
            _ => return None,
        })
    }

    #[cfg(feature = "toml")]
    fn section_mut(&mut self, name: &str) -> Option<&mut dyn TokenSection> {
        Some(match name {
            "menu" => &mut self.menu,
            "glass" => &mut self.glass,
            "focus" => &mut self.focus,
            "card" => &mut self.card,
            "hero" => &mut self.hero,
            "list" => &mut self.list,
            "segmented" => &mut self.segmented,
            "slider" => &mut self.slider,
            "text_input" => &mut self.text_input,
            "chart" => &mut self.chart,
            "plan" => &mut self.plan,
            "image_card" => &mut self.image_card,
            "panel" => &mut self.panel,
            "settings" => &mut self.settings,
            "toast" => &mut self.toast,
            "button" => &mut self.button,
            "tab" => &mut self.tab,
            "chip" => &mut self.chip,
            "key_hints" => &mut self.key_hints,
            "back_pill" => &mut self.back_pill,
            "scroll_view" => &mut self.scroll_view,
            "transport" => &mut self.transport,
            "epg" => &mut self.epg,
            "keyboard" => &mut self.keyboard,
            "feed_stack" => &mut self.feed_stack,
            "room_tile" => &mut self.room_tile,
            "badge" => &mut self.badge,
            "avatar" => &mut self.avatar,
            "header_bar" => &mut self.header_bar,
            "icons" => &mut self.icons,
            "text" => &mut self.text,
            "radii" => &mut self.radii,
            "type_scale" => &mut self.type_scale,
            "spacing" => &mut self.spacing,
            "motion" => &mut self.motion,
            _ => return None,
        })
    }

    #[cfg(feature = "toml")]
    fn set_tokens(&mut self, table: &toml::Table) -> Result<(), String> {
        for (k, v) in table {
            let at = format!("tokens.{k}");
            match k.as_str() {
                "name" => {
                    let s = v.as_str().ok_or_else(|| format!("{at} must be a string"))?;
                    self.name = crate::intern::name(s);
                }
                "high_contrast" => {
                    self.high_contrast = v
                        .as_bool()
                        .ok_or_else(|| format!("{at} must be true or false"))?
                }
                "reduced_motion" => {
                    self.reduced_motion = v
                        .as_bool()
                        .ok_or_else(|| format!("{at} must be true or false"))?
                }
                section => {
                    let body = v
                        .as_table()
                        .ok_or_else(|| format!("{at}: unknown key {section}"))?;
                    let target = self
                        .section_mut(section)
                        .ok_or_else(|| format!("{at}: unknown section {section}"))?;
                    for (key, value) in body {
                        target.set_toml(key, value, &format!("{at}.{key}"))?;
                    }
                }
            }
        }
        Ok(())
    }

    #[cfg(feature = "toml")]
    pub fn to_toml(&self) -> String {
        let mut doc = toml::Table::new();
        let mut colors = toml::Table::new();
        colors.insert("paper".into(), color_to_toml(&self.paper));
        colors.insert("ink".into(), color_to_toml(&self.ink));
        colors.insert("accent".into(), color_to_toml(&self.accent));
        colors.insert("on_accent".into(), color_to_toml(&self.on_accent));
        doc.insert("colors".into(), colors.into());
        let mut palette = toml::Table::new();
        for name in self.palette.names() {
            if let Some(s) = self.palette.swatch(name) {
                palette.insert(name.into(), swatch_to_string(&s).into());
            }
        }
        if !palette.is_empty() {
            doc.insert("palette".into(), palette.into());
        }
        if !self.parts.is_empty() {
            doc.insert("parts".into(), self.parts.write().into());
        }
        doc.insert(
            "frame".into(),
            frame_to_toml(&FrameStyleOverride::from_style(self.frame)).into(),
        );
        let mut tokens = toml::Table::new();
        tokens.insert("name".into(), self.name.into());
        tokens.insert("high_contrast".into(), self.high_contrast.into());
        tokens.insert("reduced_motion".into(), self.reduced_motion.into());
        for name in Theme::SECTIONS {
            if let Some(s) = self.section(name) {
                tokens.insert(name.into(), s.to_toml().into());
            }
        }
        doc.insert("tokens".into(), tokens.into());
        for part in Framed::ALL {
            let o = *self.frames.get(part);
            if o != FrameStyleOverride::NONE {
                let mut t = toml::Table::new();
                t.insert("frame".into(), frame_to_toml(&o).into());
                doc.insert(part.name().into(), t.into());
            }
        }
        toml::to_string(&doc).unwrap_or_default()
    }

    pub fn resolve(mut self) -> Theme {
        let f = |p: Framed| self.frame_for(p);
        let panel = f(Framed::Panel);
        let card = f(Framed::Card);
        let skeleton = f(Framed::Skeleton);
        let row = f(Framed::ListRow);
        let input = f(Framed::TextInput);
        let seg = f(Framed::Segmented);
        let track = f(Framed::SliderTrack);
        let toast = f(Framed::Toast);
        let settings = f(Framed::Settings);
        let bar = f(Framed::ChartBar);
        let tile = f(Framed::PlanTile);
        let image = f(Framed::ImageCard);
        self.radii.panel = panel.radius;
        self.panel.pad_min = panel.pad.left;
        self.panel.gap = panel.gap;
        self.panel.min_h = panel.min_height;
        self.glass.ring_width = panel.border;
        self.radii.card = card.radius;
        self.card.chip_inset = card.pad.left;
        self.card.pill_inset = card.pad.left;
        self.card.pill_gap = card.gap;
        self.card.edge_ring_width = card.border;
        self.radii.skeleton = skeleton.radius;
        self.list.row_radius = row.radius;
        self.list.cell_pad = row.pad.left;
        self.list.cell_gap = row.gap;
        self.text_input.radius = input.radius;
        self.text_input.pad = input.pad.left;
        self.text_input.min_height = input.min_height;
        self.segmented.radius = seg.radius;
        self.segmented.pad = seg.pad.left;
        self.segmented.gap = seg.gap;
        self.segmented.border = seg.border;
        self.segmented.height = seg.min_height;
        self.slider.track_radius = track.radius;
        self.slider.gap = track.gap;
        self.slider.min_height = track.min_height;
        self.toast.radius = toast.radius;
        self.toast.pad = toast.pad.left;
        self.settings.gap = settings.gap;
        self.settings.row_h = settings.min_height;
        self.chart.bar_radius = bar.radius;
        self.plan.radius = tile.radius;
        self.plan.pad = tile.pad.left;
        self.plan.gap = tile.gap;
        self.image_card.radius = self.frames.image_card.radius;
        self.image_card.inset = image.pad.left;
        self.image_card.gap = image.gap;
        self
    }

    pub fn text_alpha(&self, a: f32) -> f32 {
        if self.high_contrast {
            (0.55 + a * 0.45).min(1.0)
        } else {
            a
        }
    }

    pub fn selected_look(&self, fill: f32) -> SelectedLook {
        SelectedLook {
            fill,
            ring: self.focus.selected_ring_alpha,
        }
    }

    pub fn ring_room(&self, area: glass_bench_core::Rect) -> glass_bench_core::Rect {
        area.inflate(self.pointer_ring().grow.max(self.card.halo_ring_width))
    }

    pub fn pointer_fill(&self, rest: f32) -> f32 {
        if self.high_contrast {
            rest
        } else {
            self.focus.pointer_rest_cap.max(rest)
        }
    }

    pub fn pointer_ring(&self) -> PointerRing {
        let t = &self.focus;
        if self.high_contrast {
            PointerRing {
                width: t.high_contrast_ring_width,
                grow: t.high_contrast_ring_grow,
            }
        } else {
            PointerRing {
                width: t.pointer_ring_width,
                grow: t.pointer_ring_grow,
            }
        }
    }

    pub fn with_high_contrast(mut self, on: bool) -> Theme {
        self.high_contrast = on;
        self
    }

    pub fn with_reduced_motion(mut self, on: bool) -> Theme {
        self.reduced_motion = on;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub theme: Theme,
    pub pointer: bool,
}

impl TypeScale {
    pub fn style(&self, size: f32, weight: u16, color: Color) -> TextStyle {
        let mut style = TextStyle::new(size, weight, color);
        style.tabular = self.tabular;
        style
    }

    pub fn measure<'a>(&self, inner: &'a mut dyn TextMeasure) -> TabularMeasure<'a> {
        TabularMeasure {
            inner,
            tabular: self.tabular,
        }
    }
}

impl Skin {
    pub fn new(theme: Theme) -> Skin {
        Skin {
            theme,
            pointer: false,
        }
    }

    pub fn with_pointer(mut self, on: bool) -> Skin {
        self.pointer = on;
        self
    }

    pub fn paper(&self, a: f32) -> Color {
        self.theme.paper.alpha(a)
    }

    pub fn ink(&self, a: f32) -> Color {
        self.theme.ink.alpha(a)
    }

    pub fn on_accent(&self, fill: Color) -> Color {
        let (ink, paper) = (self.theme.ink, self.theme.paper);
        if crate::contrast_ratio(ink, fill) >= crate::contrast_ratio(paper, fill) {
            ink
        } else {
            paper
        }
    }

    pub fn ink_on(&self, fill: Color, wanted: Color) -> Color {
        let shown = fill.mix(wanted.alpha(1.0), wanted.a);
        if crate::contrast_ratio(shown, fill) >= crate::READABLE_LARGE {
            wanted
        } else {
            self.on_accent(fill).alpha(wanted.a)
        }
    }

    pub fn accent_text(&self) -> Color {
        self.theme.accent_text()
    }

    pub fn flipped(&self, k: f32) -> Skin {
        let t = &self.theme;
        Skin {
            theme: Theme {
                paper: t.paper.mix(t.ink, k),
                ink: t.ink.mix(t.paper, k),
                ..*t
            },
            ..*self
        }
    }

    pub fn secondary(&self) -> Color {
        self.txt(self.theme.text.secondary)
    }

    pub fn dim(&self) -> Color {
        self.txt(self.theme.text.dim)
    }

    pub fn txt(&self, a: f32) -> Color {
        self.paper(self.theme.text_alpha(a))
    }

    pub fn hover_split(&self, f: f32) -> (f32, f32) {
        if self.pointer {
            (0.0, f.clamp(0.0, 1.0))
        } else {
            (f, 0.0)
        }
    }
}
