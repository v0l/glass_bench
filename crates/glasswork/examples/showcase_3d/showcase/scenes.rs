use super::reacher::{BALL_RADIUS, Reacher, ball_at};
use glasswork::Color;
use glasswork_3d::{
    AlphaMode, Camera, Image, Lines, Look, Material, Pbr, Scene, Shading, Surface, add, cross, dot,
    norm, scale, sub,
};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub type V3 = [f32; 3];

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub enum Finish {
    #[default]
    Plain,
    Solid {
        rough: u8,
        metal: u8,
        coat: u8,
    },
    Glow([u8; 3]),
    Mapped,
    Cut,
    Facade,
    Lava,
    Water,
    Lattice,
    Hologram,
}

impl Finish {
    pub fn solid(rough: f32, metal: f32, coat: f32) -> Finish {
        let [rough, metal, coat] = [rough, metal, coat].map(|v| (v * 255.0).round() as u8);
        Finish::Solid { rough, metal, coat }
    }
}

impl Material for Finish {
    fn shading(&self) -> Shading {
        Shading {
            capped: *self == Finish::Cut,
            ..Shading::default()
        }
    }

    fn pbr(&self) -> Pbr {
        let base = Pbr {
            roughness: 0.45,
            ..Pbr::default()
        };
        match *self {
            Finish::Plain | Finish::Cut => base,
            Finish::Solid { rough, metal, coat } => {
                let [roughness, metallic, clearcoat] =
                    [rough, metal, coat].map(|v| v as f32 / 255.0);
                Pbr {
                    roughness,
                    metallic,
                    clearcoat,
                    ..base
                }
            }
            Finish::Glow(c) => Pbr {
                emission: c.map(|v| v as f32 / 255.0 * 5.0),
                ..base
            },
            Finish::Mapped => Pbr {
                roughness: 1.0,
                metallic: 1.0,
                emission: [4.0; 3],
                ..base
            },
            Finish::Facade => Pbr {
                roughness: 0.35,
                ..base
            },
            Finish::Lava => Pbr {
                roughness: 0.8,
                ..base
            },
            Finish::Water => Pbr {
                roughness: 0.06,
                ..base
            },
            Finish::Lattice => Pbr {
                alpha: AlphaMode::Mask { cutoff: 0.5 },
                roughness: 0.25,
                metallic: 1.0,
                ..base
            },
            Finish::Hologram => Pbr {
                alpha: AlphaMode::Blend,
                base_alpha: 0.6,
                roughness: 1.0,
                ..base
            },
        }
    }

    fn shader(&self) -> Option<&'static str> {
        match self {
            Finish::Facade => Some(include_str!("facade.wgsl")),
            Finish::Lava => Some(include_str!("lava.wgsl")),
            Finish::Water => Some(include_str!("water.wgsl")),
            Finish::Lattice => Some(include_str!("lattice.wgsl")),
            Finish::Hologram => Some(include_str!("hologram.wgsl")),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sky {
    Studio,
    Dusk,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dial {
    LightAngle,
    HourOfDay,
    CutDepth,
}

pub struct Exhibit {
    pub name: &'static str,
    pub note: &'static str,
    pub scene: Arc<Scene<Finish>>,
    pub camera: Camera,
    pub sky: Sky,
    pub backdrop: bool,
    pub background: Color,
    pub bloom: f32,
    pub fog: bool,
    pub dial: Dial,
    pub dial_start: f32,
    pub motion: fn(f32) -> Vec<Look>,
    pub character: Option<Reacher>,
}

fn still(_: f32) -> Vec<Look> {
    Vec::new()
}

fn placed(at: V3, size: V3) -> Look {
    let [x, y, z] = at;
    let [w, d, h] = size;
    let placement = [
        w, 0.0, 0.0, 0.0, 0.0, d, 0.0, 0.0, 0.0, 0.0, h, 0.0, x, y, z, 1.0,
    ];
    Look {
        placement,
        ..Look::default()
    }
}

fn sheet(
    [rows, columns]: [usize; 2],
    point: impl Fn(f32, f32) -> (V3, V3),
    colour: V3,
    material: Finish,
) -> Surface<Finish> {
    let mut made = Surface {
        colour,
        material,
        ..Default::default()
    };
    let at = |r: usize, c: usize| (r as f32 / rows as f32, c as f32 / columns as f32);
    for r in 0..rows {
        for c in 0..columns {
            let corners = [(r, c), (r + 1, c), (r + 1, c + 1), (r, c + 1)].map(|(r, c)| at(r, c));
            for triangle in [[0, 1, 2], [0, 2, 3]] {
                let mut uv = triangle.map(|i| corners[i]);
                let [a, b, c] = uv.map(|(u, v)| point(u, v));
                let face = cross(sub(b.0, a.0), sub(c.0, a.0));
                if dot(face, face) < 1.0e-14 {
                    continue;
                }
                if dot(face, add(a.1, add(b.1, c.1))) < 0.0 {
                    uv.swap(1, 2);
                }
                for (u, v) in uv {
                    let (position, normal) = point(u, v);
                    made.positions.push(position);
                    made.normals.push(normal);
                    made.uvs.push([v, u]);
                }
            }
        }
    }
    made
}

fn ball(centre: V3, radius: f32, colour: V3, material: Finish) -> Surface<Finish> {
    let point = move |u: f32, v: f32| {
        let (theta, phi) = (u * PI, v * TAU);
        let n = [
            theta.sin() * phi.cos(),
            theta.sin() * phi.sin(),
            theta.cos(),
        ];
        (add(centre, scale(n, radius)), n)
    };
    sheet([40, 80], point, colour, material)
}

pub fn capsule(ends: [V3; 2], radius: f32, colour: V3, material: Finish) -> Surface<Finish> {
    let [from, to] = ends;
    let along = sub(to, from);
    let up = if dot(along, along) > 0.0 {
        norm(along)
    } else {
        [0.0, 0.0, 1.0]
    };
    let flattest = if up[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let side = norm(cross(up, flattest));
    let front = cross(up, side);
    let point = move |u: f32, v: f32| {
        let (theta, phi) = (u * PI, v * TAU);
        let round = add(scale(side, phi.cos()), scale(front, phi.sin()));
        let n = add(scale(up, theta.cos()), scale(round, theta.sin()));
        let end = if u <= 0.5 { to } else { from };
        (add(end, scale(n, radius)), n)
    };
    sheet([24, 32], point, colour, material)
}

fn knot(centre: V3, size: f32, tube: f32, colour: V3, material: Finish) -> Surface<Finish> {
    let path = move |t: f32| {
        let a = t * TAU;
        let r = size * (0.68 + 0.3 * (3.0 * a).cos());
        [
            r * (2.0 * a).cos(),
            r * (2.0 * a).sin(),
            size * 0.42 * (3.0 * a).sin(),
        ]
    };
    let point = move |u: f32, v: f32| {
        let p = path(v);
        let along = norm(sub(path(v + 0.001), path(v - 0.001)));
        let side = norm(cross(along, [0.0, 0.0, 1.0]));
        let up = cross(side, along);
        let (s, c) = (u * TAU).sin_cos();
        let n = add(scale(side, c), scale(up, s));
        (add(centre, add(p, scale(n, tube))), n)
    };
    sheet([20, 260], point, colour, material)
}

fn floor(half: f32, z: f32, colour: V3, material: Finish, repeats: f32) -> Surface<Finish> {
    let mut made = sheet(
        [1, 1],
        |u, v| {
            (
                [(v * 2.0 - 1.0) * half, (u * 2.0 - 1.0) * half, z],
                [0.0, 0.0, 1.0],
            )
        },
        colour,
        material,
    );
    for uv in &mut made.uvs {
        *uv = uv.map(|v| v * repeats);
    }
    made
}

fn block([x, y, z]: V3, [w, d, h]: V3, colour: V3, material: Finish) -> Surface<Finish> {
    let [a, b, c] = [w * 0.5, d * 0.5, h * 0.5];
    let axes = [[a, 0.0, 0.0], [0.0, b, 0.0], [0.0, 0.0, c]];
    Surface::cuboid([x, y, z + c], axes, colour, material)
}

fn grouped(mut surface: Surface<Finish>, group: usize) -> Surface<Finish> {
    surface.group = group;
    surface
}

fn scene(surfaces: Vec<Surface<Finish>>, centre: V3, radius: f32) -> Scene<Finish> {
    Scene {
        surfaces,
        centre,
        radius,
        ..Default::default()
    }
}

fn camera(yaw: f32, pitch: f32, zoom: f32) -> Camera {
    Camera {
        yaw,
        pitch,
        zoom,
        ortho: false,
        ..Camera::default()
    }
}

const DARK: Color = Color::from_rgba8(12, 14, 20, 255);
const STONE: V3 = [0.2, 0.21, 0.24];

fn materials() -> Exhibit {
    let mut surfaces = vec![floor(200.0, 0.0, STONE, Finish::solid(0.25, 0.0, 0.0), 1.0)];
    let rows: [(V3, f32, f32); 3] = [
        ([1.0, 0.78, 0.34], 1.0, 0.0),
        ([0.75, 0.08, 0.08], 0.0, 1.0),
        ([0.15, 0.4, 0.85], 0.0, 0.0),
    ];
    for (row, (colour, metal, coat)) in rows.into_iter().enumerate() {
        for i in 0..6 {
            let rough = 0.04 + 0.92 * i as f32 / 5.0;
            let at = [i as f32 * 1.15 - 2.875, 1.2 - row as f32 * 1.2, 0.5];
            surfaces.push(grouped(
                ball(at, 0.5, colour, Finish::solid(rough, metal, coat)),
                surfaces.len(),
            ));
        }
    }
    Exhibit {
        name: "Materials",
        note: "Gold, lacquer and plastic, from polished to rough",
        scene: Arc::new(scene(surfaces, [0.0, 0.0, 0.4], 3.4)),
        camera: camera(0.25, 0.5, 1.15),
        sky: Sky::Studio,
        backdrop: false,
        background: DARK,
        bloom: 0.3,
        fog: true,
        dial: Dial::LightAngle,
        dial_start: 0.62,
        motion: still,
        character: None,
    }
}

const BARS: usize = 16;
const ROWS: usize = 6;

fn level(bar: usize, row: usize, time: f32) -> f32 {
    let t = time - row as f32 * 0.09;
    let along = bar as f32 / BARS as f32;
    let beat = (1.0 - (t * 2.0).rem_euclid(1.0)).powi(3) * (1.0 - along).powi(2);
    let hum = (t * 3.1 + along * 9.0).sin() * (t * 1.7 - along * 5.0).cos();
    (0.12 + 0.75 * beat + 0.45 * hum.abs() * (1.0 - along * 0.4)).min(1.0)
}

fn bar_place(bar: usize, row: usize) -> [f32; 2] {
    [
        bar as f32 * 0.5 - BARS as f32 * 0.25 + 0.25,
        row as f32 * 0.62 - ROWS as f32 * 0.31 + 0.31,
    ]
}

fn spectrum_motion(time: f32) -> Vec<Look> {
    let mut looks = vec![Look::default()];
    for row in 0..ROWS {
        for bar in 0..BARS {
            let [x, y] = bar_place(bar, row);
            let height = 0.08 + 2.2 * level(bar, row, time);
            looks.push(placed([x, y, 0.0], [1.0, 1.0, height]));
            looks.push(placed([x, y, height], [1.0; 3]));
        }
    }
    looks
}

fn spectrum() -> Exhibit {
    let mut surfaces = vec![floor(
        200.0,
        0.0,
        [0.12, 0.13, 0.17],
        Finish::solid(0.16, 0.0, 0.0),
        1.0,
    )];
    for row in 0..ROWS {
        for bar in 0..BARS {
            let along = bar as f32 / BARS as f32;
            let colour = [0.2 + 0.75 * along, 0.3, 0.95 - 0.55 * along];
            let body = if row % 2 == 0 {
                Finish::solid(0.35, 0.0, 0.0)
            } else {
                Finish::solid(0.6, 1.0, 0.0)
            };
            let glow = Finish::Glow(colour.map(|v| (v * 255.0) as u8));
            let group = 1 + (row * BARS + bar) * 2;
            surfaces.push(grouped(
                block([0.0; 3], [0.36, 0.36, 1.0], colour, body),
                group,
            ));
            surfaces.push(grouped(
                block([0.0; 3], [0.36, 0.36, 0.07], colour, glow),
                group + 1,
            ));
        }
    }
    Exhibit {
        name: "Spectrum",
        note: "96 moving bars with glowing caps over a glossy floor",
        scene: Arc::new(scene(surfaces, [0.0, 0.0, 0.7], 4.0)),
        camera: camera(0.45, 0.4, 1.15),
        sky: Sky::Studio,
        backdrop: false,
        background: DARK,
        bloom: 0.7,
        fog: true,
        dial: Dial::LightAngle,
        dial_start: 0.55,
        motion: spectrum_motion,
        character: None,
    }
}

const TEXELS: usize = 512;

struct Tile {
    height: f32,
    panel: f32,
    seam: f32,
    lamp: f32,
}

fn tile(u: f32, v: f32) -> Tile {
    let (cu, cv) = ((u * 4.0).rem_euclid(1.0), (v * 4.0).rem_euclid(1.0));
    let edge = cu.min(1.0 - cu).min(cv).min(1.0 - cv);
    let seam = (1.0 - edge / 0.06).clamp(0.0, 1.0);
    let from_middle = ((cu - 0.5).powi(2) + (cv - 0.5).powi(2)).sqrt();
    let corner = [cu, 1.0 - cu]
        .into_iter()
        .fold(1.0, f32::min)
        .hypot([cv, 1.0 - cv].into_iter().fold(1.0, f32::min));
    let rivet = (1.0 - (corner - 0.17).abs() / 0.04).clamp(0.0, 1.0);
    let ring = (1.0 - (from_middle - 0.24).abs() / 0.03).clamp(0.0, 1.0);
    let index = (u * 4.0).floor() as i32 + (v * 4.0).floor() as i32;
    let lit = if index.rem_euclid(3) == 0 { ring } else { 0.0 };
    Tile {
        height: 1.0 - seam + 0.4 * rivet - 0.5 * ring,
        panel: index.rem_euclid(2) as f32,
        seam,
        lamp: lit,
    }
}

fn picture(paint: impl Fn(f32, f32) -> V3) -> Image {
    let mut rgba = Vec::with_capacity(TEXELS * TEXELS * 4);
    for y in 0..TEXELS {
        for x in 0..TEXELS {
            let c = paint(
                (x as f32 + 0.5) / TEXELS as f32,
                (y as f32 + 0.5) / TEXELS as f32,
            );
            rgba.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
            rgba.push(255);
        }
    }
    Image {
        width: TEXELS,
        height: TEXELS,
        rgba,
    }
}

fn textures() -> Exhibit {
    let step = 1.0 / TEXELS as f32;
    let images = vec![
        picture(|u, v| {
            let t = tile(u, v);
            let base = if t.panel > 0.5 {
                [0.72, 0.74, 0.78]
            } else {
                [0.85, 0.5, 0.2]
            };
            scale(base, 1.0 - 0.7 * t.seam)
        }),
        picture(|u, v| {
            let slope = |a: f32, b: f32| (a - b) * 1.8;
            let x = slope(tile(u - step, v).height, tile(u + step, v).height);
            let y = slope(tile(u, v - step).height, tile(u, v + step).height);
            add(scale(norm([x, y, 1.0]), 0.5), [0.5; 3])
        }),
        picture(|u, v| {
            let t = tile(u, v);
            let grain = ((u * 90.0).sin() * (v * 70.0).cos()).abs() * 0.12;
            [
                0.0,
                0.22 + 0.5 * t.seam + 0.25 * (1.0 - t.panel) + grain,
                t.panel * (1.0 - t.seam),
            ]
        }),
        picture(|u, v| [1.0 - 0.85 * tile(u, v).seam; 3]),
        picture(|u, v| scale([0.1, 0.75, 1.0], tile(u, v).lamp)),
    ];
    let mapped = |mut s: Surface<Finish>, repeats: [f32; 2]| {
        for uv in &mut s.uvs {
            *uv = [uv[0] * repeats[0], uv[1] * repeats[1]];
        }
        (s.texture, s.normal_map, s.metal_rough_map) = (Some(0), Some(1), Some(2));
        (s.occlusion_map, s.emission_map) = (Some(3), Some(4));
        s
    };
    let surfaces = vec![
        mapped(floor(9.0, 0.0, [1.0; 3], Finish::Mapped, 1.0), [3.0, 3.0]),
        grouped(
            mapped(
                ball([-1.5, 0.2, 1.0], 1.0, [1.0; 3], Finish::Mapped),
                [2.0, 1.0],
            ),
            1,
        ),
        grouped(
            mapped(
                block([1.4, 0.5, 0.0], [1.6, 1.6, 1.6], [1.0; 3], Finish::Mapped),
                [0.5, 0.5],
            ),
            2,
        ),
        grouped(
            mapped(
                knot([0.1, -1.6, 0.62], 0.75, 0.2, [1.0; 3], Finish::Mapped),
                [6.0, 0.5],
            ),
            3,
        ),
    ];
    Exhibit {
        name: "Textures",
        note: "Colour, normal, metal, roughness, occlusion and glow maps",
        scene: Arc::new(Scene {
            images,
            ..scene(surfaces, [0.0, -0.2, 0.7], 3.1)
        }),
        camera: camera(0.35, 0.45, 1.1),
        sky: Sky::Studio,
        backdrop: false,
        background: DARK,
        bloom: 0.6,
        fog: false,
        dial: Dial::LightAngle,
        dial_start: 0.6,
        motion: still,
        character: None,
    }
}

fn chance(x: i32, y: i32) -> f32 {
    let mixed =
        (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)).wrapping_mul(83_492_791) as u32;
    (mixed >> 8) as f32 / (u32::MAX >> 8) as f32
}

fn city() -> Exhibit {
    let mut towers = Surface {
        material: Finish::Facade,
        group: 1,
        ..Default::default()
    };
    for x in -14i32..14 {
        for y in -14i32..14 {
            if x.rem_euclid(5) == 0 || y.rem_euclid(5) == 0 {
                continue;
            }
            let (luck, tone) = (chance(x, y), chance(y + 91, x - 37));
            let near = 1.0 - (x as f32).hypot(y as f32) / 20.0;
            let height = 0.5 + 5.5 * luck * luck * near.max(0.12);
            let colour = [0.42 + 0.2 * tone, 0.42 + 0.14 * tone, 0.46 + 0.06 * tone];
            let width = 0.62 + 0.24 * tone;
            let part = block(
                [x as f32 + 0.5, y as f32 + 0.5, 0.0],
                [width, width, height],
                colour,
                Finish::Facade,
            );
            towers.colours.extend(vec![colour; part.positions.len()]);
            towers.positions.extend(part.positions);
            towers.normals.extend(part.normals);
            towers.uvs.extend(part.uvs);
        }
    }
    let ground = floor(
        400.0,
        0.0,
        [0.16, 0.17, 0.18],
        Finish::solid(0.5, 0.0, 0.0),
        1.0,
    );
    Exhibit {
        name: "City",
        note: "Sun by the hour, shadows out to the horizon, depth fog",
        scene: Arc::new(scene(vec![ground, towers], [0.0, 0.0, 0.8], 9.0)),
        camera: camera(0.6, 0.38, 1.3),
        sky: Sky::None,
        backdrop: false,
        background: DARK,
        bloom: 0.6,
        fog: true,
        dial: Dial::HourOfDay,
        dial_start: 0.86,
        motion: still,
        character: None,
    }
}

fn shaders() -> Exhibit {
    let surfaces = vec![
        floor(300.0, 0.0, [0.03, 0.1, 0.14], Finish::Water, 1.0),
        grouped(ball([-1.9, 0.0, 1.1], 0.95, [0.1; 3], Finish::Lava), 1),
        grouped(
            ball([0.4, 0.7, 1.15], 0.95, [0.95, 0.75, 0.45], Finish::Lattice),
            2,
        ),
        grouped(
            ball(
                [0.4, 0.7, 1.15],
                0.42,
                [0.3, 0.8, 1.0],
                Finish::Glow([60, 190, 255]),
            ),
            3,
        ),
        grouped(
            knot(
                [2.1, -0.9, 1.0],
                0.85,
                0.2,
                [0.2, 0.9, 0.7],
                Finish::Hologram,
            ),
            4,
        ),
    ];
    Exhibit {
        name: "Shaders",
        note: "Water, lava, a cut-out shell and a hologram in custom WGSL",
        scene: Arc::new(scene(surfaces, [0.1, 0.0, 0.9], 3.2)),
        camera: camera(0.5, 0.17, 1.1),
        sky: Sky::Dusk,
        backdrop: true,
        background: DARK,
        bloom: 0.7,
        fog: false,
        dial: Dial::LightAngle,
        dial_start: 0.6,
        motion: still,
        character: None,
    }
}

fn cutaway_motion(_: f32) -> Vec<Look> {
    let glass = Look {
        opacity: 0.22,
        ..Look::default()
    };
    vec![Look::default(), Look::default(), Look::default(), glass]
}

fn cutaway() -> Exhibit {
    let ring = |z: f32| {
        let radius = (1.505f32 * 1.505 - z * z).sqrt();
        let at = move |i: usize| {
            let a = i as f32 / 72.0 * TAU;
            [radius * a.cos(), radius * a.sin(), z]
        };
        (0..72).map(move |i| [at(i), at(i + 1)])
    };
    let surfaces = vec![
        ball([0.0; 3], 1.5, [0.2, 0.42, 0.75], Finish::Cut),
        grouped(
            ball(
                [0.0; 3],
                1.05,
                [0.1, 0.55, 0.5],
                Finish::solid(0.4, 0.0, 0.0),
            ),
            1,
        ),
        grouped(
            ball([0.0; 3], 0.5, [1.0, 0.8, 0.3], Finish::Glow([255, 130, 30])),
            2,
        ),
        grouped(
            ball(
                [0.0; 3],
                1.68,
                [0.7, 0.85, 1.0],
                Finish::solid(0.05, 0.0, 0.0),
            ),
            3,
        ),
    ];
    let lines = vec![Lines {
        segments: (-4..=4).flat_map(|i| ring(i as f32 * 0.32)).collect(),
        colour: [0.75, 0.88, 1.0],
        group: 0,
        width: 1.5,
        ..Default::default()
    }];
    Exhibit {
        name: "Cutaway",
        note: "A cut plane through a solid shell with a glowing core, in glass",
        scene: Arc::new(Scene {
            lines,
            ..scene(surfaces, [0.0; 3], 2.1)
        }),
        camera: camera(0.3, 0.3, 1.0),
        sky: Sky::Studio,
        backdrop: false,
        background: DARK,
        bloom: 0.6,
        fog: false,
        dial: Dial::CutDepth,
        dial_start: 0.45,
        motion: cutaway_motion,
        character: None,
    }
}

fn reach_motion(time: f32) -> Vec<Look> {
    vec![Look::default(), placed(ball_at(time), [1.0; 3])]
}

fn reach() -> Exhibit {
    let (character, mut surfaces) = Reacher::new();
    let glow = Finish::Glow([255, 150, 50]);
    surfaces.push(floor(200.0, 0.0, STONE, Finish::solid(0.3, 0.0, 0.0), 1.0));
    surfaces.push(grouped(
        ball([0.0; 3], BALL_RADIUS, [1.0, 0.6, 0.2], glow),
        1,
    ));
    Exhibit {
        name: "Reach",
        note: "A figure follows a ball with its head and hands, feet planted",
        scene: Arc::new(scene(surfaces, [0.0, -0.1, 0.9], 1.25)),
        camera: camera(0.4, 0.15, 1.1),
        sky: Sky::Studio,
        backdrop: false,
        background: DARK,
        bloom: 0.5,
        fog: false,
        dial: Dial::LightAngle,
        dial_start: 0.62,
        motion: reach_motion,
        character: Some(character),
    }
}

pub fn all() -> Vec<Exhibit> {
    vec![
        materials(),
        spectrum(),
        textures(),
        city(),
        shaders(),
        cutaway(),
        reach(),
    ]
}
