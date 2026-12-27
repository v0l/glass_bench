use alloc::boxed::Box;
#[cfg(feature = "toml")]
use alloc::format;
#[cfg(feature = "toml")]
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use glass_bench_core::Color;
use glass_bench_paint::TextStyle;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartState {
    pub selected: bool,
    pub hover: bool,
    pub focus: bool,
}

macro_rules! part_style {
    ($($f:ident: $t:ty,)*) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct PartStyle {
            $(pub $f: Option<$t>,)*
        }

        impl PartStyle {
            pub fn over(self, top: PartStyle) -> PartStyle {
                PartStyle { $($f: top.$f.or(self.$f),)* }
            }

            #[cfg(feature = "toml")]
            fn set(&mut self, key: &str, v: &toml::Value, colour: Colours, at: &str) -> Result<(), String> {
                match key {
                    $(stringify!($f) => self.$f = Some(<$t as PartToken>::read(v, colour, at)?),)*
                    _ => return Err(format!("{at}: unknown key {key}")),
                }
                Ok(())
            }

            #[cfg(feature = "toml")]
            fn table(&self) -> toml::Table {
                let mut t = toml::Table::new();
                $(if let Some(v) = &self.$f { t.insert(stringify!($f).into(), v.write()); })*
                t
            }
        }
    };
}

part_style! {
    fill: Color,
    stops: [Color; 3],
    angle: f32,
    line: Color,
    line_width: f32,
    line_edges: [f32; 4],
    bar: Color,
    bar_width: f32,
    halo: Color,
    halo_width: f32,
    outline: Color,
    outline_width: f32,
    outline_offset: f32,
    radius: f32,
    alpha: f32,
    clip: bool,
    pad: [f32; 4],
    margin: [f32; 4],
    gap: [f32; 2],
    width: f32,
    height: f32,
    max_width: f32,
    max_height: f32,
    color: Color,
    family: &'static str,
    size: f32,
    weight: u16,
    leading: f32,
    tracking: f32,
    tabular: bool,
    lines: usize,
    max_ch: f32,
    hit: f32,
}

impl PartStyle {
    pub fn edges(&self) -> [f32; 4] {
        let ring = self.line_width.unwrap_or(0.0);
        self.line_edges.unwrap_or([0.0; 4]).map(|e| e + ring)
    }

    pub fn text(&self, size: Option<f32>, color: Color) -> Option<TextStyle> {
        let size = size.or(self.size)?;
        let mut style = TextStyle::new(size, self.weight.unwrap_or(400), color)
            .leading(self.leading.unwrap_or(1.5))
            .tracking(self.tracking.unwrap_or(0.0) * size);
        if let Some(family) = self.family {
            style = style.family(family);
        }
        if self.tabular == Some(true) {
            style = style.tabular();
        }
        let lines = self.lines.unwrap_or(1);
        if lines > 1 {
            style = style.css_wrap();
        }
        Some(style.lines(lines))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Parts {
    entries: &'static [(&'static str, PartStyle)],
}

impl Parts {
    pub const EMPTY: Parts = Parts { entries: &[] };

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.entries.iter().map(|e| e.0)
    }

    pub fn get(&self, name: &str) -> Option<PartStyle> {
        self.entries.iter().find(|e| e.0 == name).map(|e| e.1)
    }

    fn variant(&self, name: &str, state: &str) -> PartStyle {
        self.entries
            .iter()
            .find(|e| {
                e.0.strip_prefix(name)
                    .and_then(|rest| rest.strip_prefix(':'))
                    == Some(state)
            })
            .map_or(PartStyle::default(), |e| e.1)
    }

    pub fn resolve(&self, name: &str, state: PartState) -> PartStyle {
        let mut style = self.get(name).unwrap_or_default();
        for (on, variant) in [
            (state.selected, "selected"),
            (state.hover, "hover"),
            (state.focus, "focus"),
        ] {
            if on {
                style = style.over(self.variant(name, variant));
            }
        }
        style
    }

    pub fn set(&mut self, name: &str, style: PartStyle) {
        let mut all: Vec<_> = self.entries.to_vec();
        match all.iter_mut().find(|e| e.0 == name) {
            Some(e) => e.1 = e.1.over(style),
            None => all.push((leak(name), style)),
        }
        self.entries = Box::leak(all.into_boxed_slice());
    }
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

#[cfg(feature = "toml")]
type Colours<'a> = &'a dyn Fn(&toml::Value, &str) -> Result<Color, String>;

#[cfg(feature = "toml")]
trait PartToken: Sized {
    fn read(v: &toml::Value, colour: Colours, at: &str) -> Result<Self, String>;
    fn write(&self) -> toml::Value;
}

#[cfg(feature = "toml")]
fn number(v: &toml::Value, at: &str) -> Result<f32, String> {
    v.as_float()
        .or_else(|| v.as_integer().map(|i| i as f64))
        .map(|f| f as f32)
        .ok_or_else(|| format!("{at} must be a number"))
}

#[cfg(feature = "toml")]
fn numbers(v: &toml::Value, at: &str) -> Result<Vec<f32>, String> {
    match v.as_array() {
        Some(a) => a.iter().map(|n| number(n, at)).collect(),
        None => Ok(alloc::vec![number(v, at)?]),
    }
}

#[cfg(feature = "toml")]
fn list(v: &[f32]) -> toml::Value {
    toml::Value::Array(v.iter().map(|n| toml::Value::Float(*n as f64)).collect())
}

#[cfg(feature = "toml")]
mod tokens {
    use super::*;

    impl PartToken for f32 {
        fn read(v: &toml::Value, _: Colours, at: &str) -> Result<f32, String> {
            number(v, at)
        }
        fn write(&self) -> toml::Value {
            toml::Value::Float(*self as f64)
        }
    }

    impl PartToken for u16 {
        fn read(v: &toml::Value, _: Colours, at: &str) -> Result<u16, String> {
            number(v, at).map(|n| n as u16)
        }
        fn write(&self) -> toml::Value {
            toml::Value::Integer(*self as i64)
        }
    }

    impl PartToken for usize {
        fn read(v: &toml::Value, _: Colours, at: &str) -> Result<usize, String> {
            number(v, at).map(|n| n as usize)
        }
        fn write(&self) -> toml::Value {
            toml::Value::Integer(*self as i64)
        }
    }

    impl PartToken for bool {
        fn read(v: &toml::Value, _: Colours, at: &str) -> Result<bool, String> {
            v.as_bool()
                .ok_or_else(|| format!("{at} must be true or false"))
        }
        fn write(&self) -> toml::Value {
            toml::Value::Boolean(*self)
        }
    }

    impl PartToken for &'static str {
        fn read(v: &toml::Value, _: Colours, at: &str) -> Result<&'static str, String> {
            v.as_str()
                .map(leak)
                .ok_or_else(|| format!("{at} must be a name"))
        }
        fn write(&self) -> toml::Value {
            (*self).into()
        }
    }

    impl PartToken for Color {
        fn read(v: &toml::Value, colour: Colours, at: &str) -> Result<Color, String> {
            colour(v, at)
        }
        fn write(&self) -> toml::Value {
            list(&[self.r, self.g, self.b, self.a])
        }
    }

    impl PartToken for [Color; 3] {
        fn read(v: &toml::Value, colour: Colours, at: &str) -> Result<[Color; 3], String> {
            match v.as_array().map(Vec::as_slice) {
                Some([a, b, c]) => Ok([colour(a, at)?, colour(b, at)?, colour(c, at)?]),
                _ => Err(format!("{at} takes three colours")),
            }
        }
        fn write(&self) -> toml::Value {
            toml::Value::Array(self.iter().map(PartToken::write).collect())
        }
    }

    impl PartToken for [f32; 2] {
        fn read(v: &toml::Value, _: Colours, at: &str) -> Result<[f32; 2], String> {
            match numbers(v, at)?[..] {
                [a] => Ok([a, a]),
                [y, x] => Ok([y, x]),
                _ => Err(format!("{at} takes one or two numbers")),
            }
        }
        fn write(&self) -> toml::Value {
            list(self)
        }
    }

    impl PartToken for [f32; 4] {
        fn read(v: &toml::Value, _: Colours, at: &str) -> Result<[f32; 4], String> {
            match numbers(v, at)?[..] {
                [a] => Ok([a; 4]),
                [y, x] => Ok([y, x, y, x]),
                [top, right, bottom, left] => Ok([top, right, bottom, left]),
                _ => Err(format!("{at} takes one, two or four numbers")),
            }
        }
        fn write(&self) -> toml::Value {
            list(self)
        }
    }
}

#[cfg(feature = "toml")]
impl Parts {
    pub(crate) fn read(&mut self, body: &toml::Table, colour: Colours) -> Result<(), String> {
        for (name, table) in body {
            let table = table
                .as_table()
                .ok_or_else(|| format!("parts.{name} must be a table"))?;
            let mut style = PartStyle::default();
            for (key, v) in table {
                style.set(key, v, colour, &format!("parts.{name}.{key}"))?;
            }
            self.set(name, style);
        }
        Ok(())
    }

    pub(crate) fn write(&self) -> toml::Table {
        let mut out = toml::Table::new();
        for (name, style) in self.entries {
            out.insert((*name).into(), style.table().into());
        }
        out
    }
}

#[cfg(all(test, feature = "toml"))]
mod tests {
    use super::*;
    use crate::Theme;

    const TOML: &str = r##"
[palette]
panel = "#102030"

[parts.chip]
fill = "panel/0.5"
pad = [2, 8]
line_edges = [0, 0, 1, 0]
size = 20
leading = 1.4
tracking = -0.025

[parts."chip:hover"]
fill = "panel"
"##;

    #[test]
    fn a_part_reads_palette_names_with_alpha_and_layers_its_states() {
        let theme = Theme::from_toml(Theme::cinema(), TOML).unwrap();
        let rest = theme.parts.resolve("chip", PartState::default());
        let hover = theme.parts.resolve(
            "chip",
            PartState {
                hover: true,
                ..PartState::default()
            },
        );
        let panel = theme.color("panel").unwrap();
        assert_eq!(rest.fill, Some(panel.alpha(0.5)));
        assert_eq!(hover.fill, Some(panel));
        assert_eq!(hover.pad, Some([2.0, 8.0, 2.0, 8.0]));
        assert_eq!(rest.edges(), [0.0, 0.0, 1.0, 0.0]);
        let text = rest.text(None, panel).unwrap();
        assert_eq!((text.size, text.line_height), (20.0, 1.4));
        assert_eq!(text.letter_spacing, -0.5);
    }

    #[test]
    fn parts_survive_a_round_trip_and_an_unknown_key_is_named() {
        let theme = Theme::from_toml(Theme::cinema(), TOML).unwrap();
        let again = Theme::from_toml(Theme::cinema(), &theme.to_toml()).unwrap();
        assert_eq!(again.parts, theme.parts);
        let wrong = Theme::from_toml(Theme::cinema(), "[parts.chip]\nfil = 1").unwrap_err();
        assert!(wrong.contains("fil"), "{wrong}");
    }
}
