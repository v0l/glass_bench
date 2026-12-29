use glass_bench_core::control::{Control, ControlState};
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{
    Instance, Item, KIND_FILL, KIND_IMAGE, KIND_RADIAL, KIND_RING, KIND_SHADOW, Painter, TextAlign,
    TextItem, TextureId,
};

use crate::contrast::{ContrastKind, Fill, WCAG_NON_TEXT, contrast, effective_background_over};
use crate::geom::{Labelled, outside, overlap_area};
use crate::scene::{Finding, Screen, color_of, fill_of, instance_rect, quad_clip};

pub const WCAG_FOCUS_RING_DP: f32 = 2.0;
const SAME_SHAPE: f32 = 0.5;
const UNDER_MOST: f32 = 0.5;
const FACE_COVERED: f32 = 0.25;
const NO_CONTRAST: f32 = 1.0;

#[derive(Clone, Copy, Debug)]
enum Ink {
    Fill(Instance),
    Ring(Color, f32),
    Glow(Instance),
    Picture,
}

struct Part {
    index: usize,
    rect: Rect,
    clip: Rect,
    ink: Ink,
    owner: Option<usize>,
    shape: bool,
}

#[derive(Clone, Copy, Debug)]
struct Seen {
    ground: Color,
    fill: Color,
    fill_known: bool,
    shaped: bool,
    ring: Option<Color>,
    ring_around: Option<Color>,
    mark: Color,
    content: bool,
}

fn area(r: Rect) -> f32 {
    r.w.max(0.0) * r.h.max(0.0)
}

fn likeness(a: Rect, b: Rect) -> f32 {
    let shared = overlap_area(a, b);
    shared / (area(a) + area(b) - shared).max(f32::EPSILON)
}

fn own(controls: &[Control], rect: Rect, slack: f32) -> (Option<usize>, bool) {
    let by_area =
        |a: &usize, b: &usize| area(controls[*b].rect).total_cmp(&area(controls[*a].rect));
    let same = (0..controls.len())
        .filter(|i| likeness(controls[*i].rect, rect) >= SAME_SHAPE)
        .max_by(|a, b| {
            likeness(controls[*a].rect, rect)
                .total_cmp(&likeness(controls[*b].rect, rect))
                .then(by_area(a, b))
        });
    if same.is_some() {
        return (same, true);
    }
    let inside = (0..controls.len())
        .filter(|i| outside(rect, controls[*i].rect, slack).is_none())
        .max_by(by_area);
    (inside, false)
}

fn parts(p: &Painter, screen: &Screen) -> Vec<Part> {
    let (controls, slack) = (&screen.controls, screen.tolerance);
    let profile = screen.quality.profile();
    p.items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let Item::Quad(q, tex) = item else {
                return None;
            };
            if !q.drawn_by(&profile) {
                return None;
            }
            let (a, b) = (color_of(q.c0), color_of(q.c1));
            let kind = q.misc[2];
            let ink = if (kind == KIND_FILL || kind == KIND_RADIAL) && *tex == TextureId::WHITE {
                Ink::Fill(*q)
            } else if kind == KIND_RING {
                Ink::Ring(if b.a < a.a { b } else { a }, q.misc[1])
            } else if kind == KIND_SHADOW {
                Ink::Glow(*q)
            } else if kind == KIND_IMAGE && *tex != TextureId::GLASS {
                Ink::Picture
            } else {
                return None;
            };
            let rect = instance_rect(q);
            let clip = quad_clip(q);
            let shown = rect.intersect(&clip)?;
            if a.a.max(b.a).max(q.mid_stop().map_or(0.0, |m| m[3])) <= 0.0 {
                return None;
            }
            let (owner, shape) = own(controls, shown, slack);
            Some(Part {
                index,
                rect,
                clip,
                ink,
                owner,
                shape,
            })
        })
        .collect()
}

fn color_at(base: Color, parts: &[Part], spot: (f32, f32), keep: impl Fn(&Part) -> bool) -> Color {
    let under: Vec<Fill> = parts
        .iter()
        .filter(|q| q.rect.contains(spot.0, spot.1) && q.clip.contains(spot.0, spot.1) && keep(q))
        .filter_map(|q| match q.ink {
            Ink::Fill(f) => Some(fill_of(&f, spot)),
            _ => None,
        })
        .collect();
    effective_background_over(base, &under)
}

fn edge_cover(glow: &Instance, body: Rect, band: f32) -> f32 {
    let (cx, cy) = body.center();
    [
        (body.x - band, cy),
        (body.right() + band, cy),
        (cx, body.y - band),
        (cx, body.bottom() + band),
    ]
    .into_iter()
    .map(|(x, y)| glow.shadow_cover(x, y))
    .fold(f32::INFINITY, f32::min)
}

fn holds(outer: Rect, inner: Rect) -> bool {
    area(outer) > area(inner) && outer.contains(inner.center().0, inner.center().1)
}

struct Judge<'a> {
    screen: &'a Screen,
    parts: Vec<Part>,
    texts: Vec<&'a TextItem>,
}

impl<'a> Judge<'a> {
    fn new(p: &'a Painter, screen: &'a Screen) -> Judge<'a> {
        Judge {
            screen,
            parts: parts(p, screen),
            texts: p
                .items
                .iter()
                .filter_map(|i| match i {
                    Item::Text(t) if t.visible() => Some(t),
                    _ => None,
                })
                .collect(),
        }
    }

    fn on_screen(&self, c: &Control) -> bool {
        let (x, y) = c.rect.center();
        self.screen.bounds().contains(x, y)
    }

    fn face_covered(&self, at: usize) -> f32 {
        let (x, y) = self.screen.controls[at].rect.center();
        let mine = self.parts.iter().filter(|q| q.owner == Some(at) && q.shape);
        mine.fold(0.0, |seen, q| match q.ink {
            Ink::Glow(g) => {
                let a = color_of(g.c0).a * g.shadow_cover(x, y);
                seen + (1.0 - seen) * a
            }
            Ink::Fill(f) => seen * (1.0 - fill_of(&f, (x, y)).mean().a),
            Ink::Picture => 0.0,
            Ink::Ring(..) => seen,
        })
    }

    fn seen(&self, at: usize) -> Seen {
        let controls = &self.screen.controls;
        let c = &controls[at];
        let mine: Vec<&Part> = self.parts.iter().filter(|q| q.owner == Some(at)).collect();
        let first = mine.first().map_or(usize::MAX, |q| q.index);
        let last = mine.last().map_or(0, |q| q.index);
        let nested = |q: &Part| {
            q.owner
                .is_some_and(|o| o != at && !holds(controls[o].rect, c.rect))
        };
        let under_most = |q: &Part| overlap_area(q.rect, c.rect) >= area(c.rect) * UNDER_MOST;
        let below = |q: &Part| q.index < first && !nested(q) && under_most(q);
        let shown = |q: &Part| q.index <= last && !nested(q);
        let shape = |q: &Part| shown(q) && (q.owner != Some(at) || q.shape);
        let base = self.screen.base;
        let center = c.rect.center();
        let ground = color_at(base, &self.parts, center, below);
        let shaped = mine
            .iter()
            .any(|q| q.shape && matches!(q.ink, Ink::Fill(_) | Ink::Ring(..)));
        let fill = if shaped {
            color_at(base, &self.parts, center, shape)
        } else {
            ground
        };
        let fill_known = !mine
            .iter()
            .any(|q| q.shape && matches!(q.ink, Ink::Picture));
        let mark = mine
            .iter()
            .filter(|q| !q.shape && matches!(q.ink, Ink::Fill(_)))
            .map(|q| color_at(base, &self.parts, q.rect.center(), shown))
            .max_by(|a, b| contrast(*a, ground).total_cmp(&contrast(*b, ground)))
            .unwrap_or(ground);
        let wide_enough = WCAG_FOCUS_RING_DP * self.screen.dp_scale;
        let min_ring = if c.state.is_rest() { 0.0 } else { wide_enough };
        let body = mine
            .iter()
            .filter(|q| q.shape && matches!(q.ink, Ink::Fill(_) | Ink::Picture))
            .map(|q| q.rect)
            .reduce(|a, b| if area(a) > area(b) { a } else { b })
            .unwrap_or(c.rect);
        let ring = |around: bool| {
            mine.iter()
                .filter(|q| q.shape)
                .filter_map(|q| match q.ink {
                    Ink::Ring(color, width) if width >= min_ring => {
                        let shown = q.rect.intersect(&q.clip)?;
                        let past = outside(shown, body, wide_enough - self.screen.tolerance);
                        let under = if around { ground } else { fill };
                        (past.is_some() == around && (around || fill_known))
                            .then(|| effective_background_over(under, &[Fill::flat(color)]))
                    }
                    _ => None,
                })
                .max_by(|a, b| contrast(*a, ground).total_cmp(&contrast(*b, ground)))
        };
        let lit_by = |bg: Color, q: &&Part| match q.ink {
            Ink::Glow(g) if q.shape && g.is_glow() => {
                let k = edge_cover(&g, body, wide_enough);
                effective_background_over(bg, &[Fill::flat(color_of(g.c0).fade(k))])
            }
            _ => bg,
        };
        let halo = mine.iter().fold(ground, lit_by);
        let around = [ring(true), Some(halo).filter(|h| *h != ground)]
            .into_iter()
            .flatten()
            .max_by(|a, b| contrast(*a, ground).total_cmp(&contrast(*b, ground)));
        let judged_inside = controls.iter().any(|o| {
            holds(c.rect, o.rect) && outside(o.rect, c.rect, self.screen.tolerance).is_none()
        });
        let content = judged_inside
            || mine.iter().any(|q| matches!(q.ink, Ink::Picture))
            || self.texts.iter().any(|t| {
                let slack = t.style.max_width.unwrap_or(0.0) * t.scale;
                let along = match t.style.align {
                    TextAlign::Left => 0.0,
                    TextAlign::Center => slack * 0.5,
                    TextAlign::Right => slack,
                };
                let line = t.style.size * t.scale;
                c.rect.contains(t.x + along, t.y + line * 0.5) && t.inked()
            });
        Seen {
            ground,
            fill,
            fill_known,
            shaped,
            ring: ring(false),
            ring_around: around,
            mark,
            content,
        }
    }
}

impl Seen {
    fn best(&self, state: ControlState) -> (f32, Color) {
        let mut best = (NO_CONTRAST, self.ground);
        let mut offer = |c: Color| {
            let ratio = contrast(c, self.ground);
            if ratio > best.0 {
                best = (ratio, c);
            }
        };
        if self.fill_known {
            offer(self.fill);
        }
        for r in [self.ring, self.ring_around].into_iter().flatten() {
            offer(r);
        }
        if (!self.shaped || state.is_rest()) && self.fill_known {
            offer(self.mark);
        }
        best
    }

    fn edge(&self) -> Option<Color> {
        self.ring.or(self.fill_known.then_some(self.fill))
    }

    fn surround(&self) -> Color {
        self.ring_around.unwrap_or(self.ground)
    }

    fn apart_from(&self, other: &Seen) -> (f32, Color, Color) {
        let known = self.fill_known && other.fill_known;
        let fills = known.then_some((self.fill, other.fill));
        let edges = self.edge().zip(other.edge());
        let ringed = self.ring_around.is_some() || other.ring_around.is_some();
        let surrounds = ringed.then_some((self.surround(), other.surround()));
        [fills, edges, surrounds]
            .into_iter()
            .flatten()
            .map(|(a, b)| (contrast(a, b), a, b))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((NO_CONTRAST, self.ground, other.ground))
    }
}

fn labelled(c: &Control) -> Labelled<Rect> {
    Labelled::new(c.label.clone(), c.rect)
}

fn same_look(c: &Control, a: &Seen, other: &Control, b: &Seen) -> Option<Finding> {
    let (ratio, fg, bg) = a.apart_from(b);
    let needed = ContrastKind::NonText.needed();
    (ratio < needed).then(|| Finding::SameLook {
        control: labelled(c),
        state: c.state,
        other: labelled(other),
        other_state: other.state,
        ratio,
        needed,
        fg,
        bg,
    })
}

pub(crate) struct Label<'a> {
    pub text: &'a str,
    pub rect: Rect,
}

pub(crate) fn ring_findings(p: &Painter, screen: &Screen, texts: &[Label]) -> Vec<Finding> {
    let mut out = Vec::new();
    for q in &parts(p, screen) {
        let (Ink::Ring(..), true, Some(at)) = (q.ink, q.shape, q.owner) else {
            continue;
        };
        let c = &screen.controls[at];
        let Some(room) = q.clip.intersect(&screen.bounds()) else {
            continue;
        };
        if !c.state.has_cursor() || outside(c.rect, room, screen.tolerance).is_some() {
            continue;
        }
        if let Some(by) = outside(q.rect, room, screen.tolerance) {
            out.push(Finding::RingCut {
                control: labelled(c),
                state: c.state,
                ring: q.rect,
                by,
            });
        }
        out.extend(
            texts
                .iter()
                .filter(|t| q.rect.contains(t.rect.x, t.rect.y))
                .filter(|t| outside(t.rect, q.rect, screen.tolerance).is_some())
                .map(|t| Finding::RingCrossesText {
                    control: labelled(c),
                    state: c.state,
                    ring: q.rect,
                    text: Labelled::new(t.text, t.rect),
                }),
        );
    }
    out
}

pub(crate) fn state_ratios(p: &Painter, screen: &Screen) -> Vec<(Control, f32)> {
    let judge = Judge::new(p, screen);
    screen
        .controls
        .iter()
        .enumerate()
        .filter(|(_, c)| judge.on_screen(c))
        .map(|(i, c)| (c.clone(), judge.seen(i).best(c.state).0))
        .collect()
}

pub(crate) fn state_findings(p: &Painter, screen: &Screen) -> Vec<Finding> {
    let judge = Judge::new(p, screen);
    let needed = ContrastKind::NonText.needed();
    let looks: Vec<Option<Seen>> = screen
        .controls
        .iter()
        .enumerate()
        .map(|(i, c)| judge.on_screen(c).then(|| judge.seen(i)))
        .collect();
    let mut out = Vec::new();
    for (i, c) in screen.controls.iter().enumerate() {
        let share = judge.face_covered(i);
        if looks[i].is_some() && c.state.has_cursor() && share > FACE_COVERED {
            out.push(Finding::CoveredFace {
                control: labelled(c),
                state: c.state,
                share,
            });
        }
        let Some(look) = &looks[i] else { continue };
        let (ratio, fg) = look.best(c.state);
        let known_by_content = c.state.is_rest() && look.content;
        if ratio < needed && !known_by_content {
            out.push(Finding::HiddenState {
                control: labelled(c),
                state: c.state,
                ratio,
                needed,
                fg,
                bg: look.ground,
            });
        }
        let stands_out = |s: &ControlState| (s.has_cursor(), s.active);
        if !(c.state.has_cursor() || c.state.active) {
            continue;
        }
        for (j, other) in screen.controls.iter().enumerate() {
            let Some(b) = &looks[j] else { continue };
            let comparable =
                c.state.has_cursor() || contrast(look.ground, b.ground) < WCAG_NON_TEXT;
            let sibling = i != j
                && comparable
                && other.group == c.group
                && !other.state.has_cursor()
                && stands_out(&c.state) != stands_out(&other.state)
                && !holds(c.rect, other.rect)
                && !holds(other.rect, c.rect);
            if sibling {
                out.extend(same_look(c, look, other, b));
            }
        }
    }
    out
}

pub(crate) fn change_findings(rest: (&Painter, &Screen), lit: (&Painter, &Screen)) -> Vec<Finding> {
    let (before, after) = (Judge::new(rest.0, rest.1), Judge::new(lit.0, lit.1));
    let lit_up = |c: &ControlState| c.has_cursor();
    lit.1
        .controls
        .iter()
        .enumerate()
        .filter(|(_, c)| lit_up(&c.state) && after.on_screen(c))
        .filter_map(|(i, c)| {
            let j = rest
                .1
                .controls
                .iter()
                .position(|o| o.label == c.label && o.group == c.group && !lit_up(&o.state))?;
            let other = &rest.1.controls[j];
            before
                .on_screen(other)
                .then(|| same_look(c, &after.seen(i), other, &before.seen(j)))?
        })
        .collect()
}
