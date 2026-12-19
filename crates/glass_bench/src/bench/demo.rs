use glass_bench_core::{Color, Rect};
use glass_bench_render::{Painter, Renderer, TextAlign, TextStyle};
use glass_bench_ui::{Skin, blur_ramp, glass};

use super::images::ImagePool;
use super::stage::{backdrop, hue};

pub const SCENES: [&str; 6] = ["particles", "carousel", "glass", "type", "scope", "finale"];

const TEXTURE_PLAN: [(u32, usize); 2] = [(256, 24), (512, 8)];
const GOLDEN_ANGLE: f32 = 2.399_963;

pub fn scene_at(elapsed: f32, total: f32) -> usize {
    let per = (total / SCENES.len() as f32).max(0.001);
    ((elapsed.max(0.0) / per) as usize).min(SCENES.len() - 1)
}

struct Frame<'a> {
    p: Painter,
    skin: &'a Skin,
    textures: Vec<(glass_bench_render::TextureId, u32)>,
    w: f32,
    h: f32,
    u: f32,
    clock: f32,
}

impl Frame<'_> {
    fn particles(&mut self, count: usize) {
        let (cx, cy) = (self.w * 0.5, self.h * 0.5);
        let reach = self.w.max(self.h) * 0.55;
        for i in 0..count {
            let f = i as f32;
            let lane = (f / count as f32).sqrt();
            let turn = f * GOLDEN_ANGLE + self.clock * (0.15 + 0.5 * (1.0 - lane));
            let breathe = 1.0 + 0.12 * (self.clock * 1.3 + f * 0.05).sin();
            let dist = reach * lane * breathe;
            let size = self.u * (5.0 + 22.0 * (0.5 + 0.5 * (f * 1.7 + self.clock * 2.0).sin()));
            let rect = Rect::new(
                cx + dist * turn.cos() - size,
                cy + dist * turn.sin() * 0.62 - size,
                size * 2.0,
                size * 2.0,
            );
            let c = hue(i, self.clock * 0.6);
            self.p.radial(rect, size, c.alpha(0.85), c.alpha(0.0));
        }
        for i in 0..count / 40 {
            let a = self.clock * 0.35 + i as f32 * 0.9;
            let size = self.u * (140.0 + 80.0 * (a * 1.7).sin());
            let rect = Rect::new(
                cx + self.w * 0.42 * (a * 0.8).sin() - size,
                cy + self.h * 0.4 * (a * 1.1).cos() - size,
                size * 2.0,
                size * 2.0,
            );
            let c = hue(i * 5, 1.0 + self.clock * 0.2);
            self.p.radial(rect, size, c.alpha(0.35), c.alpha(0.0));
        }
    }

    fn card(&mut self, i: usize, rect: Rect, title: bool) {
        let u = self.u;
        let (tex, size) = self.textures[i % self.textures.len()];
        let pulse = 1.0 + 0.06 * (self.clock * 2.2 + i as f32 * 0.8).sin();
        self.p
            .push_scale_about(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5, pulse);
        self.p.shadow(
            rect,
            18.0 * u,
            40.0 * u,
            Color::BLACK.alpha(0.6),
            0.0,
            14.0 * u,
        );
        if i.is_multiple_of(3) {
            self.p
                .glow(rect, 18.0 * u, 34.0 * u, hue(i, self.clock).alpha(0.7));
        }
        self.p
            .image_cover(tex, (size, size), rect, 18.0 * u, (0.5, 0.5), Color::WHITE);
        self.p.gradient(
            Rect::new(rect.x, rect.y + rect.h * 0.55, rect.w, rect.h * 0.45),
            18.0 * u,
            Color::BLACK.alpha(0.0),
            Color::BLACK.alpha(0.75),
            90.0,
        );
        let sweep = (self.clock * 0.45 + i as f32 * 0.137).fract();
        self.p
            .shine(rect, 18.0 * u, sweep, Color::WHITE.alpha(0.45));
        self.p
            .ring(rect, 18.0 * u, 2.5 * u, Color::WHITE.alpha(0.55));
        if title {
            self.p.text(
                rect.x + 14.0 * u,
                rect.y + rect.h - 44.0 * u,
                &format!("Title {:03}", i),
                TextStyle::new(
                    24.0 * u,
                    self.skin.theme.type_scale.bold,
                    self.skin.paper(0.95),
                )
                .width(rect.w - 28.0 * u)
                .lines(1),
            );
        }
        self.p.pop_transform();
    }

    fn carousel(&mut self, rows: usize, title: bool) {
        let u = self.u;
        let rows = ((self.h / (360.0 * u * 3.0 / rows as f32)).round() as usize).max(1);
        let card_h = (self.h - 80.0 * u) / rows as f32 - 36.0 * u;
        let card_w = card_h * 0.7;
        let pitch = card_w + 30.0 * u;
        let columns = (self.w / pitch) as usize + 3;
        for row in 0..rows {
            let speed = 140.0 * u * (1.0 + row as f32 * 0.6);
            let dir = if row.is_multiple_of(2) { 1.0 } else { -1.0 };
            let travel = (self.clock * speed).rem_euclid(pitch);
            let y = 50.0 * u + row as f32 * (card_h + 36.0 * u);
            let skip = (self.clock * speed / pitch) as usize;
            for col in 0..columns {
                let x = (col as f32 - 1.0) * pitch - dir * travel
                    + if dir < 0.0 { -pitch } else { 0.0 };
                let id = row * 97 + col + skip;
                self.card(id, Rect::new(x, y, card_w, card_h), title);
            }
        }
    }

    fn frosted(&mut self, panels: usize, layers: usize) {
        let u = self.u;
        let radius = self.skin.theme.radii.panel * u;
        for layer in 0..layers {
            self.p.snapshot_backdrop();
            for i in 0..panels {
                let k = (layer * panels + i) as f32;
                let a = self.clock * (0.5 + 0.07 * k) + k * 1.3;
                let (pw, ph) = (
                    u * (340.0 + 90.0 * (k * 0.7).sin()),
                    u * (220.0 + 50.0 * (k * 1.1).cos()),
                );
                let rect = Rect::new(
                    (self.w - pw) * (0.5 + 0.48 * (a * 0.9).sin()),
                    (self.h - ph) * (0.5 + 0.48 * (a * 0.63 + k).cos()),
                    pw,
                    ph,
                );
                glass(
                    &mut self.p,
                    self.skin,
                    rect,
                    radius,
                    0.15 + 0.1 * layer as f32,
                );
                self.p.text(
                    rect.x + 20.0 * u,
                    rect.y + 18.0 * u,
                    &format!("Layer {} panel {:02}", layer + 1, i),
                    TextStyle::new(
                        24.0 * u,
                        self.skin.theme.type_scale.bold,
                        self.skin.paper(0.95),
                    )
                    .width(rect.w - 40.0 * u)
                    .lines(1),
                );
            }
        }
        blur_ramp(
            &mut self.p,
            Rect::new(0.0, self.h - 140.0 * u, self.w, 140.0 * u),
            6,
        );
    }

    fn type_wall(&mut self, columns: usize, frame: u64) {
        let u = self.u;
        let sizes = [14.0, 20.0, 28.0, 40.0, 56.0, 84.0];
        let words = [
            "Glass",
            "Frosted backdrop",
            "Rounded corners and rings",
            "Äpfel, Öl und Übergrößen",
            "Привет, экран",
            "こんにちは、画面",
        ];
        let columns = ((self.w / (1920.0 * u / columns as f32)).round() as usize).max(1);
        let col_w = self.w / columns as f32;
        for col in 0..columns {
            let size = sizes[col % sizes.len()] * u;
            let line_h = size * 1.35;
            let speed = (30.0 + 25.0 * col as f32) * u;
            let dir = if col.is_multiple_of(2) { 1.0 } else { -1.0 };
            let offset = (self.clock * speed).rem_euclid(line_h);
            let first = (self.clock * speed / line_h) as usize;
            let lines = (self.h / line_h) as usize + 2;
            self.p
                .push_clip(Rect::new(col as f32 * col_w, 0.0, col_w - 8.0 * u, self.h));
            for line in 0..lines {
                let n = first + line;
                let y = if dir > 0.0 {
                    line as f32 * line_h - offset
                } else {
                    self.h - (line as f32 + 1.0) * line_h + offset
                };
                let text = if line.is_multiple_of(3) {
                    format!(
                        "{:07} {}",
                        frame * (col as u64 + 1) + n as u64,
                        words[n % words.len()]
                    )
                } else {
                    format!("{} {}", words[(n + col) % words.len()], n % 100)
                };
                self.p.text(
                    col as f32 * col_w + 8.0 * u,
                    y,
                    &text,
                    TextStyle::new(
                        size,
                        if n.is_multiple_of(2) {
                            self.skin.theme.type_scale.bold
                        } else {
                            self.skin.theme.type_scale.medium
                        },
                        hue(n + col, 0.5).alpha(0.95),
                    )
                    .width(col_w - 16.0 * u)
                    .lines(1),
                );
            }
            self.p.pop_clip();
        }
        let big = 220.0 * u;
        self.p.push_alpha(0.5 + 0.4 * (self.clock * 1.5).sin());
        self.p.text(
            0.0,
            self.h * 0.5 - big * 0.6,
            &format!("{:06}", frame),
            TextStyle::new(big, self.skin.theme.type_scale.bold, Color::WHITE)
                .width(self.w)
                .align(TextAlign::Center),
        );
        self.p.pop_alpha();
    }

    fn scope(&mut self, traces: usize, segments: usize) {
        let u = self.u;
        for t in 0..traces {
            let k = t as f32;
            let base = self.h * (k + 0.5) / traces as f32;
            let amp = self.h / traces as f32 * 0.45;
            let color = hue(t * 3, self.clock * 0.3);
            let point = |i: usize, clock: f32, w: f32| {
                let x = i as f32 / segments as f32;
                let y = (x * (6.0 + k) + clock * (1.0 + k * 0.3)).sin()
                    * (x * 31.0 - clock * 2.0 + k).cos();
                (x * w, base + amp * y)
            };
            let mut prev = point(0, self.clock, self.w);
            for i in 1..=segments {
                let next = point(i, self.clock, self.w);
                self.p.line(prev, next, 9.0 * u, color.alpha(0.18));
                self.p.line(prev, next, 2.5 * u, color);
                prev = next;
            }
        }
        let (cx, cy) = (self.w * 0.5, self.h * 0.5);
        let spokes = segments / 2;
        for i in 0..spokes {
            let a = i as f32 / spokes as f32 * std::f32::consts::TAU + self.clock * 0.4;
            let len = self.h * (0.25 + 0.2 * (a * 5.0 + self.clock * 3.0).sin());
            self.p.line(
                (cx, cy),
                (cx + len * a.cos(), cy + len * a.sin()),
                1.5 * u,
                hue(i, self.clock).alpha(0.5),
            );
        }
        for i in 0..6 {
            let a = self.clock * 0.7 + i as f32;
            let size = self.h * 0.3;
            let rect = Rect::new(
                (self.w - size) * (0.5 + 0.5 * a.sin()),
                (self.h - size) * (0.5 + 0.5 * (a * 1.3).cos()),
                size,
                size,
            );
            self.p.push_clip(rect);
            self.p.gradient(
                Rect::new(0.0, 0.0, self.w, self.h),
                0.0,
                hue(i, self.clock).alpha(0.25),
                hue(i + 3, self.clock).alpha(0.05),
                self.clock * 40.0 + i as f32 * 60.0,
            );
            self.p.pop_clip();
            self.p
                .ring(rect, 12.0 * u, 2.0 * u, Color::WHITE.alpha(0.6));
        }
    }
}

pub fn paint(
    r: &mut Renderer,
    pool: &mut ImagePool,
    skin: &Skin,
    size: (f32, f32),
    clock: f32,
    frame: u64,
    scene: usize,
) -> Painter {
    pool.ensure(r, &TEXTURE_PLAN);
    let (w, h) = size;
    let mut f = Frame {
        p: Painter::new(w, h),
        skin,
        textures: pool.live().to_vec(),
        w,
        h,
        u: (w * h / (1920.0 * 1080.0)).sqrt(),
        clock,
    };
    backdrop(&mut f.p, skin, w, h);
    match SCENES[scene.min(SCENES.len() - 1)] {
        "particles" => f.particles(2400),
        "carousel" => f.carousel(3, true),
        "glass" => {
            f.carousel(4, false);
            f.frosted(12, 2);
        }
        "type" => f.type_wall(8, frame),
        "scope" => f.scope(8, 240),
        _ => {
            f.carousel(3, true);
            f.particles(900);
            f.scope(3, 160);
            f.frosted(8, 2);
            f.type_wall(4, frame);
        }
    }
    f.p
}
