use std::fmt::Write;

use glass_bench_core::control::{Control, ControlState};
use glass_bench_core::scale::MIN_TOUCH_DP;
use glass_bench_core::{Color, Rect, Scale};
use glass_bench_paint::{
    Instance, Item, KIND_FILL, KIND_RADIAL, KIND_SHADOW, Painter, Quality, QualityProfile,
    TextItem, TextMeasurer, TextureId,
};

use crate::contrast::{ContrastKind, Fill, contrast, effective_background_over};
use crate::geom::{Labelled, Overshoot, outside, overlap_area, overlaps, target_dp};
use crate::states::{Label, change_findings, ring_findings, state_findings};
use crate::wrap::{split_line, wrap_report};

pub const SUBPIXEL_TOLERANCE_PX: f32 = 0.5;

#[derive(Clone, Debug)]
pub struct Screen {
    pub width: f32,
    pub height: f32,
    pub dp_scale: f32,
    pub min_touch_dp: f32,
    pub tolerance: f32,
    pub base: Color,
    pub targets: Vec<Labelled<Rect>>,
    pub controls: Vec<Control>,
    pub quality: Quality,
}

impl Screen {
    pub fn new(painter: &Painter, scale: Scale) -> Screen {
        let (width, height) = painter.size();
        Screen {
            width,
            height,
            dp_scale: scale.factor,
            min_touch_dp: MIN_TOUCH_DP,
            tolerance: SUBPIXEL_TOLERANCE_PX,
            base: Color::BLACK,
            targets: Vec::new(),
            controls: Vec::new(),
            quality: Quality::High,
        }
    }

    pub fn min_touch_dp(mut self, dp: f32) -> Screen {
        self.min_touch_dp = dp;
        self
    }

    pub fn base(mut self, c: Color) -> Screen {
        self.base = c;
        self
    }

    pub fn tolerance(mut self, px: f32) -> Screen {
        self.tolerance = px;
        self
    }

    pub fn target(mut self, label: impl Into<String>, rect: Rect) -> Screen {
        self.targets.push(Labelled::new(label, rect));
        self
    }

    pub fn targets(mut self, list: impl IntoIterator<Item = Labelled<Rect>>) -> Screen {
        self.targets.extend(list);
        self
    }

    pub fn state_ratios(&self, p: &Painter) -> Vec<(Control, f32)> {
        crate::states::state_ratios(p, self)
    }

    pub fn quality(mut self, q: Quality) -> Screen {
        self.quality = q;
        self
    }

    pub fn controls(mut self, list: impl IntoIterator<Item = Control>) -> Screen {
        self.controls.extend(list);
        self
    }

    pub(crate) fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width, self.height)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingKind {
    Overlap,
    Clipped,
    LowContrast,
    Truncated,
    MidWordWrap,
    TinyTarget,
    HiddenState,
    SameLook,
    RingCut,
    RingCrossesText,
    LetterColumn,
    CoveredFace,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Finding {
    Overlap {
        a: Labelled<Rect>,
        b: Labelled<Rect>,
        area: f32,
    },
    Clipped {
        text: Labelled<Rect>,
        container: String,
        by: Overshoot,
    },
    LowContrast {
        text: Labelled<Rect>,
        ratio: f32,
        needed: f32,
        fg: Color,
        bg: Color,
    },
    Truncated {
        text: Labelled<Rect>,
        shown: String,
    },
    MidWordWrap {
        text: Labelled<Rect>,
        line: usize,
    },
    TinyTarget {
        rect: Labelled<Rect>,
        dp: f32,
        needed: f32,
    },
    HiddenState {
        control: Labelled<Rect>,
        state: ControlState,
        ratio: f32,
        needed: f32,
        fg: Color,
        bg: Color,
    },
    SameLook {
        control: Labelled<Rect>,
        state: ControlState,
        other: Labelled<Rect>,
        other_state: ControlState,
        ratio: f32,
        needed: f32,
        fg: Color,
        bg: Color,
    },
    RingCut {
        control: Labelled<Rect>,
        state: ControlState,
        ring: Rect,
        by: Overshoot,
    },
    RingCrossesText {
        control: Labelled<Rect>,
        state: ControlState,
        ring: Rect,
        text: Labelled<Rect>,
    },
    LetterColumn {
        text: Labelled<Rect>,
        lines: usize,
    },
    CoveredFace {
        control: Labelled<Rect>,
        state: ControlState,
        share: f32,
    },
}

fn at(r: &Rect) -> String {
    format!("{:.0},{:.0} {:.0}x{:.0}", r.x, r.y, r.w, r.h)
}

impl Finding {
    pub fn kind(&self) -> FindingKind {
        match self {
            Finding::Overlap { .. } => FindingKind::Overlap,
            Finding::Clipped { .. } => FindingKind::Clipped,
            Finding::LowContrast { .. } => FindingKind::LowContrast,
            Finding::Truncated { .. } => FindingKind::Truncated,
            Finding::MidWordWrap { .. } => FindingKind::MidWordWrap,
            Finding::TinyTarget { .. } => FindingKind::TinyTarget,
            Finding::HiddenState { .. } => FindingKind::HiddenState,
            Finding::SameLook { .. } => FindingKind::SameLook,
            Finding::RingCut { .. } => FindingKind::RingCut,
            Finding::RingCrossesText { .. } => FindingKind::RingCrossesText,
            Finding::LetterColumn { .. } => FindingKind::LetterColumn,
            Finding::CoveredFace { .. } => FindingKind::CoveredFace,
        }
    }

    pub fn labels(&self) -> Vec<&str> {
        match self {
            Finding::Overlap { a, b, .. } => vec![&a.label, &b.label],
            Finding::Clipped { text, .. }
            | Finding::LowContrast { text, .. }
            | Finding::Truncated { text, .. }
            | Finding::MidWordWrap { text, .. } => vec![&text.label],
            Finding::TinyTarget { rect, .. } => vec![&rect.label],
            Finding::HiddenState { control, .. }
            | Finding::CoveredFace { control, .. }
            | Finding::RingCut { control, .. } => {
                vec![&control.label]
            }
            Finding::RingCrossesText { control, text, .. } => vec![&control.label, &text.label],
            Finding::LetterColumn { text, .. } => vec![&text.label],
            Finding::SameLook { control, other, .. } => vec![&control.label, &other.label],
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Finding::Overlap { a, b, area } => format!(
                "overlap: {:?} [{}] over {:?} [{}], {:.0} px2. Fix: give them separate rows or lay them out through one stack",
                a.label,
                at(&a.value),
                b.label,
                at(&b.value),
                area
            ),
            Finding::Clipped {
                text,
                container,
                by,
            } => format!(
                "clipped: {:?} [{}] leaves {} by left {:.0} top {:.0} right {:.0} bottom {:.0}. Fix: give it a max width inside the container or shorten it",
                text.label,
                at(&text.value),
                container,
                by.left,
                by.top,
                by.right,
                by.bottom
            ),
            Finding::LowContrast {
                text,
                ratio,
                needed,
                fg,
                bg,
            } => format!(
                "low contrast: {:?} [{}] is {:.2}:1, needs {:.1}:1 (text {:?}, background {:?}). Fix: use the theme ink on its panel or raise the panel fill",
                text.label,
                at(&text.value),
                ratio,
                needed,
                fg.to_rgba8(),
                bg.to_rgba8()
            ),
            Finding::Truncated { text, shown } => format!(
                "truncated: {:?} [{}] shows {:?}. Fix: widen the box, allow more lines or shorten the text",
                text.label,
                at(&text.value),
                shown
            ),
            Finding::MidWordWrap { text, line } => format!(
                "mid word wrap: {:?} [{}] breaks a word at line {}. Fix: widen the box or use a shorter label",
                text.label,
                at(&text.value),
                line
            ),
            Finding::TinyTarget { rect, dp, needed } => format!(
                "tiny target: {:?} [{}] is {:.1} dp, needs {:.1} dp. Fix: pad the hit area to the theme touch size",
                rect.label,
                at(&rect.value),
                dp,
                needed
            ),
            Finding::RingCut {
                control,
                state,
                ring,
                by,
            } => format!(
                "ring cut: the ring [{}] of {:?} [{}] {state} leaves its clip by left {:.0} top {:.0} right {:.0} bottom {:.0}. Fix: give the clip room for the ring or keep the control's growth inside it",
                at(ring),
                control.label,
                at(&control.value),
                by.left,
                by.top,
                by.right,
                by.bottom
            ),
            Finding::RingCrossesText {
                control,
                state,
                ring,
                text,
            } => format!(
                "ring crosses text: the ring [{}] of {:?} [{}] {state} cuts {:?} [{}]. Fix: make the control as large as its content",
                at(ring),
                control.label,
                at(&control.value),
                text.label,
                at(&text.value)
            ),
            Finding::CoveredFace {
                control,
                state,
                share,
            } => format!(
                "covered face: a glow or shadow paints {:.0} percent over the face of {:?} [{}] {state}. Fix: draw it with Painter::halo or outer_shadow, or give the control an opaque face",
                share * 100.0,
                control.label,
                at(&control.value)
            ),
            Finding::LetterColumn { text, lines } => format!(
                "letter column: {:?} [{}] is squeezed to one letter on each of {lines} lines. Fix: put the control beside it on its own line",
                text.label,
                at(&text.value)
            ),
            Finding::HiddenState {
                control,
                state,
                ratio,
                needed,
                fg,
                bg,
            } => format!(
                "hidden state: {:?} [{}] {state} is {:.2}:1 against the fill under it, needs {:.1}:1 (control {:?}, under it {:?}). Fix: take the state fill or ring from the theme for the ground it sits on",
                control.label,
                at(&control.value),
                ratio,
                needed,
                fg.to_rgba8(),
                bg.to_rgba8()
            ),
            Finding::SameLook {
                control,
                state,
                other,
                other_state,
                ratio,
                needed,
                fg,
                bg,
            } => format!(
                "same look: {:?} [{}] {state} is {:.2}:1 apart from {:?} [{}] {other_state}, needs {:.1}:1 (this {:?}, other {:?}). Fix: give the state its own fill or a ring in the theme",
                control.label,
                at(&control.value),
                ratio,
                other.label,
                at(&other.value),
                needed,
                fg.to_rgba8(),
                bg.to_rgba8()
            ),
        }
    }
}

#[derive(Clone, Debug)]
struct Allow {
    kind: FindingKind,
    label: String,
    reason: String,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub findings: Vec<Finding>,
    allows: Vec<Allow>,
}

impl Report {
    pub fn allow(mut self, kind: FindingKind, label: &str, reason: &str) -> Report {
        self.allows.push(Allow {
            kind,
            label: label.to_string(),
            reason: reason.to_string(),
        });
        self
    }

    fn allowed_by(&self, f: &Finding) -> Option<&Allow> {
        self.allows
            .iter()
            .find(|a| a.kind == f.kind() && f.labels().contains(&a.label.as_str()))
    }

    pub fn remaining(&self) -> Vec<&Finding> {
        self.findings
            .iter()
            .filter(|f| self.allowed_by(f).is_none())
            .collect()
    }

    pub fn used_allows(&self) -> Vec<String> {
        let mut out = Vec::new();
        for f in &self.findings {
            if let Some(a) = self.allowed_by(f) {
                let line = format!("allowed {:?} {:?}: {}", a.kind, a.label, a.reason);
                if !out.contains(&line) {
                    out.push(line);
                }
            }
        }
        out
    }

    pub fn count(&self, kind: FindingKind) -> usize {
        self.remaining().iter().filter(|f| f.kind() == kind).count()
    }

    pub fn is_clean(&self) -> bool {
        self.remaining().is_empty()
    }

    pub fn message(&self) -> String {
        let rest = self.remaining();
        let mut out = format!("scene audit found {} problem(s)", rest.len());
        for f in rest {
            let _ = write!(out, "\n- {}", f.describe());
        }
        for line in self.used_allows() {
            let _ = write!(out, "\n  {line}");
        }
        out
    }

    pub fn assert_clean(&self) {
        if !self.is_clean() {
            panic!("{}", self.message());
        }
        for line in self.used_allows() {
            eprintln!("{line}");
        }
    }
}

struct Panel {
    label: String,
    rect: Rect,
    full: Rect,
}

pub(crate) fn instance_rect(q: &Instance) -> Rect {
    Rect::new(q.rect[0], q.rect[1], q.rect[2], q.rect[3])
}

pub(crate) fn quad_clip(q: &Instance) -> Rect {
    Rect::new(q.clip[0], q.clip[1], q.clip[2], q.clip[3])
}

pub(crate) fn color_of(c: [f32; 4]) -> Color {
    Color::new(c[0], c[1], c[2], c[3])
}

pub(crate) fn fill_of(q: &Instance, spot: (f32, f32)) -> Fill {
    let (from, to) = q.fill_ends(spot.0, spot.1);
    Fill::gradient(color_of(from), color_of(to))
}

fn fills_under(
    p: &Painter,
    profile: &QualityProfile,
    text_index: usize,
    spot: (f32, f32),
) -> Vec<Fill> {
    p.items[..text_index]
        .iter()
        .filter_map(|i| match i {
            Item::Quad(q, _) if q.misc[2] == KIND_SHADOW => {
                let shown = q.drawn_by(profile) && quad_clip(q).contains(spot.0, spot.1);
                let cover = q.shadow_cover(spot.0, spot.1);
                shown.then(|| Fill::flat(color_of(q.c0).fade(cover)))
            }
            Item::Quad(q, tex)
                if (q.misc[2] == KIND_FILL || q.misc[2] == KIND_RADIAL)
                    && *tex == TextureId::WHITE
                    && q.fill_ends(spot.0, spot.1).0[3] > 0.0
                    && instance_rect(q).contains(spot.0, spot.1)
                    && quad_clip(q).contains(spot.0, spot.1) =>
            {
                Some(fill_of(q, spot))
            }
            _ => None,
        })
        .collect()
}

fn on_surface(full: Rect, seen: Rect, clip: Rect, screen: Rect) -> Option<Rect> {
    let top = if full.y < clip.y {
        seen.y.max(screen.y)
    } else {
        seen.y
    };
    let mut bottom = seen.y + seen.h;
    if full.y + full.h > clip.y + clip.h {
        bottom = bottom.min(screen.y + screen.h);
    }
    (bottom > top).then(|| Rect::new(seen.x, top, seen.w, bottom - top))
}

fn text_label(t: &TextItem) -> String {
    t.text.clone()
}

pub fn audit_states(m: &mut dyn TextMeasurer, p: &Painter, screen: &Screen) -> Report {
    let texts = visible_texts(m, p);
    let mut findings: Vec<Finding> = texts
        .iter()
        .filter_map(|t| low_contrast(p, screen, t))
        .collect();
    findings.extend(shape_findings(m, p, screen, &texts));
    findings.extend(state_findings(p, screen));
    Report {
        findings,
        allows: Vec::new(),
    }
}

type Shown<'a> = (usize, &'a TextItem, Labelled<Rect>, Rect);

fn visible_texts<'a>(m: &mut dyn TextMeasurer, p: &'a Painter) -> Vec<Shown<'a>> {
    let mut texts = Vec::new();
    for (index, item) in p.items.iter().enumerate() {
        let Item::Text(t) = item else { continue };
        if !t.visible() {
            continue;
        }
        let metrics = m.measure_text(&t.text, &t.style);
        let full = t.measured_rect(&metrics);
        let Some(seen) = full.intersect(&t.clip) else {
            continue;
        };
        texts.push((index, t, Labelled::new(text_label(t), full), seen));
    }
    texts
}

fn shape_findings(
    m: &mut dyn TextMeasurer,
    p: &Painter,
    screen: &Screen,
    texts: &[Shown],
) -> Vec<Finding> {
    let labels: Vec<Label> = texts
        .iter()
        .map(|(_, t, a, _)| Label {
            text: &t.text,
            rect: a.value,
        })
        .collect();
    let mut out = ring_findings(p, screen, &labels);
    for (_, t, a, _) in texts {
        let Some(w) = t.style.max_width else { continue };
        let lines = wrap_report(m, &t.text, &t.style, w).lines;
        let letters = lines.iter().all(|l| l.trim().chars().count() <= 1);
        if letters && lines.len() > 2 {
            out.push(Finding::LetterColumn {
                text: a.clone(),
                lines: lines.len(),
            });
        }
    }
    out
}

fn low_contrast(p: &Painter, screen: &Screen, (index, t, a, seen): &Shown) -> Option<Finding> {
    let on_screen = seen.intersect(&screen.bounds())?;
    let under = fills_under(p, &screen.quality.profile(), *index, on_screen.center());
    let bg = effective_background_over(screen.base, &under);
    let ratio = contrast(t.style.color, bg);
    let size_dp = t.style.size * t.scale / screen.dp_scale;
    let needed = ContrastKind::for_text(size_dp, t.style.weight).needed();
    (ratio < needed).then(|| Finding::LowContrast {
        text: a.clone(),
        ratio,
        needed,
        fg: t.style.color,
        bg,
    })
}

pub fn audit_change(rest: (&Painter, &Screen), lit: (&Painter, &Screen)) -> Report {
    Report {
        findings: change_findings(rest, lit),
        allows: Vec::new(),
    }
}

pub struct Scene;

impl Scene {
    pub fn audit(m: &mut dyn TextMeasurer, p: &Painter, screen: &Screen) -> Report {
        audit(m, p, screen)
    }
}

pub fn audit(m: &mut dyn TextMeasurer, p: &Painter, screen: &Screen) -> Report {
    let mut findings = Vec::new();
    let panels: Vec<Panel> = p
        .panel_instances(KIND_FILL)
        .map(|q| {
            let full = instance_rect(q);
            let r = full.intersect(&quad_clip(q)).unwrap_or(full);
            Panel {
                label: format!("panel {}", at(&r)),
                rect: r,
                full,
            }
        })
        .collect();
    let texts = visible_texts(m, p);

    for (i, (_, _, a, a_seen)) in texts.iter().enumerate() {
        for (_, _, b, b_seen) in &texts[i + 1..] {
            if overlaps(*a_seen, *b_seen, screen.tolerance) {
                findings.push(Finding::Overlap {
                    a: a.clone(),
                    b: b.clone(),
                    area: overlap_area(*a_seen, *b_seen),
                });
            }
        }
    }

    for (_, t, a, seen) in &texts {
        let anchor = (a.value.x, a.value.y);
        let owner = panels
            .iter()
            .filter(|pn| pn.rect.contains(anchor.0, anchor.1))
            .min_by(|x, y| (x.rect.w * x.rect.h).total_cmp(&(y.rect.w * y.rect.h)));
        for pn in &panels {
            let is_owner = pn.rect.contains(anchor.0, anchor.1);
            if !is_owner && overlaps(*seen, pn.rect, screen.tolerance) {
                findings.push(Finding::Overlap {
                    a: a.clone(),
                    b: Labelled::new(pn.label.clone(), pn.rect),
                    area: overlap_area(*seen, pn.rect),
                });
            }
        }
        if let Some(on) = on_surface(a.value, *seen, t.clip, screen.bounds())
            && let Some(by) = outside(on, screen.bounds(), screen.tolerance)
        {
            findings.push(Finding::Clipped {
                text: a.clone(),
                container: "screen".to_string(),
                by,
            });
        }
        if let Some(pn) = owner
            && let Some(by) = outside(a.value, pn.full, screen.tolerance)
        {
            findings.push(Finding::Clipped {
                text: a.clone(),
                container: pn.label.clone(),
                by,
            });
        }
    }

    for shown in &texts {
        let (_, t, a, _) = shown;
        if a.value.intersect(&screen.bounds()).is_none() {
            continue;
        }
        findings.extend(low_contrast(p, screen, shown));
        let metrics = m.measure_text(&t.text, &t.style);
        if metrics.truncated {
            let shown = match t.style.max_width {
                Some(w) => wrap_report(m, &t.text, &t.style, w).lines.join(" "),
                None => t.text.clone(),
            };
            findings.push(Finding::Truncated {
                text: a.clone(),
                shown,
            });
        }
        if let Some(w) = t.style.max_width {
            let report = wrap_report(m, &t.text, &t.style, w);
            if let Some(line) = split_line(&t.text, &report.lines) {
                findings.push(Finding::MidWordWrap {
                    text: a.clone(),
                    line,
                });
            }
        }
    }

    for target in &screen.targets {
        let dp = target_dp(target.value, screen.dp_scale);
        if dp < screen.min_touch_dp {
            findings.push(Finding::TinyTarget {
                rect: target.clone(),
                dp,
                needed: screen.min_touch_dp,
            });
        }
    }

    findings.extend(shape_findings(m, p, screen, &texts));
    findings.extend(state_findings(p, screen));

    Report {
        findings,
        allows: Vec::new(),
    }
}
