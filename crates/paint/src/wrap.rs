use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::scene::TextStyle;

pub trait LineWidth {
    fn line_width(&mut self, text: &str, style: &TextStyle) -> f32;
}

pub fn is_truncated<S: AsRef<str>>(
    text: &str,
    shown: &[S],
    widest: f32,
    max_width: Option<f32>,
) -> bool {
    let ink = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let kept: String = shown.iter().map(|l| ink(l.as_ref())).collect();
    max_width.is_some_and(|w| widest > w + 0.01) || kept != ink(text)
}

pub fn break_lines(fs: &mut dyn LineWidth, text: &str, style: &TextStyle) -> Vec<String> {
    let max_w = style.max_width.unwrap_or(f32::MAX);
    let limit = if style.max_lines == 0 {
        usize::MAX
    } else {
        style.max_lines
    };
    let mut out: Vec<String> = Vec::new();
    if style.css_wrap {
        return css_lines(fs, text, style, max_w, limit);
    }
    for para in text.split('\n') {
        let mut line = String::new();
        let words: Vec<&str> = para.split(' ').collect();
        let mut i = 0;
        while i < words.len() {
            let w = words[i];
            if w.is_empty() && line.is_empty() {
                i += 1;
                continue;
            }
            let candidate = if line.is_empty() {
                w.to_string()
            } else {
                format!("{line} {w}")
            };
            if line.is_empty() || fs.line_width(&candidate, style) <= max_w {
                if line.is_empty() && fs.line_width(w, style) > max_w {
                    let mut rest = w.to_string();
                    loop {
                        if fs.line_width(&rest, style) <= max_w || out.len() + 1 >= limit {
                            break;
                        }
                        let (head, tail) = split_word(fs, &rest, style, max_w);
                        out.push(head);
                        rest = tail;
                    }
                    line = rest;
                } else {
                    line = candidate;
                }
                i += 1;
            } else {
                out.push(core::mem::take(&mut line));
            }
            if out.len() >= limit {
                break;
            }
        }
        if out.len() < limit && (!line.is_empty() || words.is_empty()) {
            out.push(line);
        }
        if out.len() >= limit {
            break;
        }
    }
    let consumed_all = {
        let joined: Vec<&str> = text.split_whitespace().collect();
        let shown: Vec<String> = out
            .iter()
            .flat_map(|l| l.split_whitespace().map(str::to_string))
            .collect();
        shown.len() >= joined.len()
    };
    if out.len() > limit {
        out.truncate(limit);
    }
    let last_too_wide = match out.last() {
        Some(l) => fs.line_width(l, style) > max_w,
        None => false,
    };
    if (!consumed_all || last_too_wide)
        && let Some(last) = out.last_mut()
    {
        *last = ellipsize(fs, last, style, max_w);
    }
    for l in &mut out {
        *l = l.trim().to_string();
    }
    out
}

fn css_lines(
    fs: &mut dyn LineWidth,
    text: &str,
    style: &TextStyle,
    max_w: f32,
    limit: usize,
) -> Vec<String> {
    let atoms: Vec<(&str, bool)> = text
        .split_whitespace()
        .flat_map(|w| {
            w.split_inclusive('-')
                .enumerate()
                .map(|(i, part)| (part, i == 0))
        })
        .collect();
    let join = |line: &str, (atom, space): (&str, bool)| match (line.is_empty(), space) {
        (true, _) => atom.to_string(),
        (false, true) => format!("{line} {atom}"),
        (false, false) => format!("{line}{atom}"),
    };
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for atom in &atoms {
        let candidate = join(&line, *atom);
        if fs.line_width(&candidate, style) <= max_w {
            line = candidate;
        } else if out.len() + 1 >= limit {
            out.push(ellipsize(fs, &line, style, max_w));
            return out;
        } else {
            if !line.is_empty() {
                out.push(core::mem::take(&mut line));
            }
            line = atom.0.to_string();
            while fs.line_width(&line, style) > max_w && out.len() + 1 < limit {
                let (head, tail) = split_word(fs, &line, style, max_w);
                out.push(head);
                line = tail;
            }
        }
    }
    if fs.line_width(&line, style) > max_w {
        line = ellipsize(fs, &line, style, max_w);
    }
    out.push(line);
    out
}

fn split_word(
    fs: &mut dyn LineWidth,
    word: &str,
    style: &TextStyle,
    max_w: f32,
) -> (String, String) {
    let chars: Vec<char> = word.chars().collect();
    let mut n = chars.len();
    while n > 1 {
        let head: String = chars[..n].iter().collect();
        if fs.line_width(&head, style) <= max_w {
            break;
        }
        n -= 1;
    }
    (chars[..n].iter().collect(), chars[n..].iter().collect())
}

fn ellipsize(fs: &mut dyn LineWidth, line: &str, style: &TextStyle, max_w: f32) -> String {
    let mut chars: Vec<char> = line.trim_end().chars().collect();
    loop {
        let s: String = chars.iter().collect::<String>().trim_end().to_string();
        let with = format!("{s}\u{2026}");
        if chars.is_empty() || fs.line_width(&with, style) <= max_w {
            return with;
        }
        chars.pop();
    }
}
