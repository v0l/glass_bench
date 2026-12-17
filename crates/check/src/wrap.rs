use glass_bench_paint::{LineWidth, TextMeasurer, TextStyle, break_lines};

#[derive(Clone, Debug, PartialEq)]
pub struct WrapReport {
    pub text: String,
    pub lines: Vec<String>,
    pub line_count: usize,
    pub truncated: bool,
    pub widest: f32,
    pub overflow: f32,
    pub max_width: f32,
}

struct Natural<'a>(&'a mut dyn TextMeasurer);

impl LineWidth for Natural<'_> {
    fn line_width(&mut self, text: &str, style: &TextStyle) -> f32 {
        let mut one = *style;
        one.max_width = None;
        one.max_lines = 0;
        self.0.measure_text(text, &one).width
    }
}

pub fn wrap_report(
    m: &mut dyn TextMeasurer,
    text: &str,
    style: &TextStyle,
    max_width: f32,
) -> WrapReport {
    let styled = style.width(max_width);
    let lines = break_lines(&mut Natural(m), text, &styled);
    let mut natural = Natural(m);
    let widest = lines
        .iter()
        .map(|l| natural.line_width(l, &styled))
        .fold(0.0, f32::max);
    let truncated = m.measure_text(text, &styled).truncated;
    WrapReport {
        text: text.to_string(),
        line_count: lines.len(),
        lines,
        truncated,
        widest,
        overflow: (widest - max_width).max(0.0),
        max_width,
    }
}

pub fn words_split_mid_word(report: &WrapReport) -> bool {
    split_line(&report.text, &report.lines).is_some()
}

pub fn split_line(text: &str, lines: &[String]) -> Option<usize> {
    let mut tokens = lines
        .iter()
        .enumerate()
        .flat_map(|(i, l)| {
            l.split_whitespace()
                .map(move |w| (i, w.trim_end_matches('\u{2026}')))
        })
        .peekable();
    for word in text.split_whitespace() {
        let mut rest = word;
        let mut first_line = None;
        let mut pieces = 0;
        while !rest.is_empty() {
            let Some(&(line, token)) = tokens.peek() else {
                return None;
            };
            if token.is_empty() || !rest.starts_with(token) {
                break;
            }
            tokens.next();
            first_line.get_or_insert(line);
            pieces += 1;
            rest = &rest[token.len()..];
            if token.ends_with('-') {
                pieces = 0;
                first_line = None;
            }
        }
        if pieces > 1 && rest.is_empty() {
            return first_line;
        }
    }
    None
}
