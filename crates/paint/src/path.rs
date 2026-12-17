use alloc::vec::Vec;
use glass_bench_core::geom::{Color, Rect};
#[cfg(not(feature = "std"))]
use glass_bench_core::prelude::F32Math;

use crate::scene::Painter;

pub type Point = (f32, f32);

pub const FLATTEN_TOLERANCE_PX: f32 = 0.125;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Seg {
    Move(Point),
    Line(Point),
    Cubic(Point, Point, Point),
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    segs: Vec<Seg>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathError {
    Number(usize),
    Command(char),
    Missing(char),
}

struct Scan<'a> {
    src: &'a [u8],
    at: usize,
}

impl Scan<'_> {
    fn skip(&mut self) {
        while self.at < self.src.len() && matches!(self.src[self.at], b' ' | b',' | b'\n' | b'\t') {
            self.at += 1;
        }
    }

    fn number_ahead(&mut self) -> bool {
        self.skip();
        self.at < self.src.len() && matches!(self.src[self.at], b'0'..=b'9' | b'-' | b'+' | b'.')
    }

    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.at;
        let mut dot = false;
        let mut exp = false;
        while self.at < self.src.len() {
            let c = self.src[self.at];
            let ok = match c {
                b'0'..=b'9' => true,
                b'-' | b'+' => self.at == start || matches!(self.src[self.at - 1], b'e' | b'E'),
                b'.' if !dot && !exp => {
                    dot = true;
                    true
                }
                b'e' | b'E' if !exp && self.at > start => {
                    exp = true;
                    true
                }
                _ => false,
            };
            if !ok {
                break;
            }
            self.at += 1;
        }
        core::str::from_utf8(&self.src[start..self.at])
            .ok()?
            .parse()
            .ok()
    }
}

impl Path {
    pub fn parse(d: &str) -> Result<Path, PathError> {
        let mut sc = Scan {
            src: d.as_bytes(),
            at: 0,
        };
        let mut segs = Vec::new();
        let mut cur = (0.0, 0.0);
        let mut start = cur;
        let mut cmd = 0u8;
        loop {
            sc.skip();
            if sc.at >= sc.src.len() {
                break;
            }
            let c = sc.src[sc.at];
            if c.is_ascii_alphabetic() {
                cmd = c;
                sc.at += 1;
                if matches!(cmd, b'z' | b'Z') {
                    segs.push(Seg::Close);
                    cur = start;
                    continue;
                }
            } else if !sc.number_ahead() || cmd == 0 {
                return Err(PathError::Number(sc.at));
            }
            let rel = cmd.is_ascii_lowercase();
            let origin = if rel { cur } else { (0.0, 0.0) };
            let num = |sc: &mut Scan| sc.number().ok_or(PathError::Missing(cmd as char));
            match cmd.to_ascii_uppercase() {
                b'M' | b'L' => {
                    let p = (origin.0 + num(&mut sc)?, origin.1 + num(&mut sc)?);
                    if cmd.eq_ignore_ascii_case(&b'M') {
                        segs.push(Seg::Move(p));
                        start = p;
                        cmd = if rel { b'l' } else { b'L' };
                    } else {
                        segs.push(Seg::Line(p));
                    }
                    cur = p;
                }
                b'H' => {
                    cur = (origin.0 + num(&mut sc)?, cur.1);
                    segs.push(Seg::Line(cur));
                }
                b'V' => {
                    cur = (cur.0, origin.1 + num(&mut sc)?);
                    segs.push(Seg::Line(cur));
                }
                b'C' => {
                    let pt = |sc: &mut Scan| -> Result<Point, PathError> {
                        Ok((origin.0 + num(sc)?, origin.1 + num(sc)?))
                    };
                    let a = pt(&mut sc)?;
                    let b = pt(&mut sc)?;
                    let e = pt(&mut sc)?;
                    segs.push(Seg::Cubic(a, b, e));
                    cur = e;
                }
                _ => return Err(PathError::Command(cmd as char)),
            }
        }
        Ok(Path { segs })
    }

    pub fn flatten(&self, tolerance: f32) -> Vec<Polyline> {
        let tol = tolerance.max(1.0e-4);
        let mut out: Vec<Polyline> = Vec::new();
        let mut cur: Vec<Point> = Vec::new();
        let flush = |pts: &mut Vec<Point>, closed: bool, out: &mut Vec<Polyline>| {
            if pts.len() > 1 {
                out.push(Polyline {
                    points: core::mem::take(pts),
                    closed,
                });
            } else {
                pts.clear();
            }
        };
        for seg in &self.segs {
            match *seg {
                Seg::Move(p) => {
                    flush(&mut cur, false, &mut out);
                    cur.push(p);
                }
                Seg::Line(p) => cur.push(p),
                Seg::Cubic(a, b, e) => {
                    let s = *cur.last().unwrap_or(&(0.0, 0.0));
                    let steps = cubic_steps(s, a, b, e, tol);
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        cur.push(cubic_at(s, a, b, e, t));
                    }
                }
                Seg::Close => {
                    let first = cur.first().copied();
                    if let (Some(f), Some(l)) = (first, cur.last().copied())
                        && f == l
                    {
                        cur.pop();
                    }
                    flush(&mut cur, true, &mut out);
                    if let Some(f) = first {
                        cur.push(f);
                    }
                }
            }
        }
        flush(&mut cur, false, &mut out);
        out
    }
}

fn cubic_steps(p0: Point, p1: Point, p2: Point, p3: Point, tol: f32) -> usize {
    let d1 = (p0.0 - 2.0 * p1.0 + p2.0, p0.1 - 2.0 * p1.1 + p2.1);
    let d2 = (p1.0 - 2.0 * p2.0 + p3.0, p1.1 - 2.0 * p2.1 + p3.1);
    let dd = (d1.0 * d1.0 + d1.1 * d1.1)
        .max(d2.0 * d2.0 + d2.1 * d2.1)
        .sqrt();
    let n = (0.75 * dd / tol).sqrt().ceil();
    (n as usize).clamp(1, 1024)
}

fn cubic_at(p0: Point, p1: Point, p2: Point, p3: Point, t: f32) -> Point {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
        a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
    )
}

#[derive(Clone, Debug, PartialEq)]
pub struct Polyline {
    pub points: Vec<Point>,
    pub closed: bool,
}

impl Polyline {
    pub fn bounds(lines: &[Polyline]) -> Option<Rect> {
        let mut it = lines.iter().flat_map(|l| l.points.iter().copied());
        let first = it.next()?;
        let (mut x0, mut y0, mut x1, mut y1) = (first.0, first.1, first.0, first.1);
        for (x, y) in it {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
    }

    pub fn placed(&self, scale: f32, dx: f32, dy: f32) -> Polyline {
        Polyline {
            points: self
                .points
                .iter()
                .map(|p| (p.0 * scale + dx, p.1 * scale + dy))
                .collect(),
            closed: self.closed,
        }
    }
}

impl Painter {
    pub fn flatten_tolerance(&self) -> f32 {
        FLATTEN_TOLERANCE_PX / self.current_transform().s.max(1.0e-4)
    }

    pub fn stroke_path(&mut self, lines: &[Polyline], width: f32, color: Color) {
        for l in lines {
            let n = l.points.len();
            let last = if l.closed { n } else { n.saturating_sub(1) };
            for i in 0..last {
                self.line(l.points[i], l.points[(i + 1) % n], width, color);
            }
        }
    }

    pub fn fill_path(&mut self, lines: &[Polyline], color: Color) {
        let Some(b) = Polyline::bounds(lines) else {
            return;
        };
        let t = self.current_transform();
        let s = t.s.max(1.0e-4);
        let first = (b.y * s + t.ty).floor() as i64;
        let last = ((b.y + b.h) * s + t.ty).ceil() as i64;
        let row_h = 1.0 / s;
        let mut xs: Vec<f32> = Vec::new();
        for row in first..last {
            let y = (row as f32 + 0.5 - t.ty) / s;
            xs.clear();
            for l in lines {
                let n = l.points.len();
                for i in 0..n {
                    let (a, e) = (l.points[i], l.points[(i + 1) % n]);
                    if (a.1 <= y) != (e.1 <= y) {
                        xs.push(a.0 + (y - a.1) / (e.1 - a.1) * (e.0 - a.0));
                    }
                }
            }
            xs.sort_by(|p, q| p.total_cmp(q));
            for pair in xs.as_chunks::<2>().0 {
                let top = (row as f32 - t.ty) / s;
                self.fill(
                    Rect::new(pair[0], top, pair[1] - pair[0], row_h),
                    0.0,
                    color,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEART: &str = "M12 21C5 15 2 11.5 2 8.2 2 5.4 4.2 3.5 6.7 3.5c1.9 0 3.7 1 5.3 3 1.6-2 3.4-3 5.3-3C19.8 3.5 22 5.4 22 8.2 22 11.5 19 15 12 21z";

    #[test]
    fn a_heart_parses_with_implicit_repeats_and_relative_curves() {
        let path = Path::parse(HEART).unwrap();
        let cubics = path
            .segs
            .iter()
            .filter(|s| matches!(s, Seg::Cubic(..)))
            .count();
        assert_eq!(cubics, 6);
        assert_eq!(path.segs.last(), Some(&Seg::Close));
        let lines = path.flatten(0.05);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].closed);
        let b = Polyline::bounds(&lines).unwrap();
        assert!((b.x - 2.0).abs() < 0.01 && (b.right() - 22.0).abs() < 0.01);
        assert!((b.bottom() - 21.0).abs() < 0.01);
    }

    #[test]
    fn a_finer_tolerance_makes_more_points() {
        let path = Path::parse(HEART).unwrap();
        let coarse = path.flatten(0.5)[0].points.len();
        let fine = path.flatten(0.02)[0].points.len();
        assert!(fine > coarse, "{fine} <= {coarse}");
    }

    #[test]
    fn bad_path_data_names_the_problem() {
        assert_eq!(Path::parse("M1"), Err(PathError::Missing('M')));
        assert_eq!(Path::parse("M1 1 Q2 2 3 3"), Err(PathError::Command('Q')));
        assert!(Path::parse("12 4").is_err());
    }

    #[test]
    fn lines_and_relative_moves_parse() {
        let p = Path::parse("m1 1h2v2H1z").unwrap();
        let l = &p.flatten(0.1)[0];
        assert_eq!(l.points, [(1.0, 1.0), (3.0, 1.0), (3.0, 3.0), (1.0, 3.0)]);
    }

    #[test]
    fn a_filled_square_covers_one_row_span_per_device_row() {
        let sq = Path::parse("M2 2H6V6H2z").unwrap().flatten(0.1);
        let mut p = Painter::new(10.0, 10.0);
        p.fill_path(&sq, Color::WHITE);
        assert_eq!(p.item_count(), 4);
        assert!(
            p.items.iter().all(
                |i| matches!(i, crate::Item::Quad(q, _) if q.rect[0] == 2.0 && q.rect[2] == 4.0)
            )
        );
    }

    #[test]
    fn a_stroked_closed_path_closes_the_loop() {
        let sq = Path::parse("M2 2H6V6H2z").unwrap().flatten(0.1);
        let mut p = Painter::new(10.0, 10.0);
        p.stroke_path(&sq, 1.0, Color::WHITE);
        assert_eq!(p.item_count(), 4);
    }
}
