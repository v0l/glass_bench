use super::area::{self, LANES};
use super::environment::SKY_PATCHES;
use super::pass::{
    COMMON, PassTiming, Shape, attachment, bind, fullscreen, module, run, run_layer,
};
use super::{Up, V3, View, add, cross, dot, norm, scale, sub};
use wgpu::BindingResource::TextureView;

const COVERAGE: wgpu::TextureFormat = super::pass::HDR;

pub(super) struct Occlusion {
    gather: wgpu::RenderPipeline,
    smooth: wgpu::RenderPipeline,
    areas: wgpu::RenderPipeline,
    smooth_areas: wgpu::RenderPipeline,
}

pub(super) struct AreaScreens {
    pub lights: u32,
    pub whole: wgpu::TextureView,
    layers: Vec<wgpu::TextureView>,
    frame: wgpu::BindGroup,
    smooth: [wgpu::BindGroup; 2],
}

pub(super) struct OcclusionTargets {
    pub depth: wgpu::TextureView,
    pub smoothed: wgpu::TextureView,
    raw: wgpu::TextureView,
    frame: wgpu::BindGroup,
    smooth: [wgpu::BindGroup; 2],
}

pub(super) fn cascade_constants() -> String {
    format!(
        "const MOST_SHADOWS: u32 = {MOST_SHADOWS}u;\nconst CASCADE_BLEND: f32 = {CASCADE_BLEND:?};\nconst AREA_LANES: u32 = {LANES}u;"
    )
}

pub(super) fn local_constants(device: &wgpu::Device) -> String {
    format!("const LOCAL_LIGHTS: u32 = {}u;", super::local::count(device))
}

impl Occlusion {
    pub(super) fn new(device: &wgpu::Device) -> Occlusion {
        let cascades = cascade_constants();
        let locals = local_constants(device);
        let parts = [
            COMMON,
            &cascades,
            &locals,
            "const SKY_SHADOWED: bool = true;",
            include_str!("frame.wgsl"),
            include_str!("depth.wgsl"),
            include_str!("shadow.wgsl"),
            area::SHARED,
            include_str!("area_shadow.wgsl"),
            include_str!("occlusion.wgsl"),
        ];
        let shader = module(device, "scene3d occlusion", &parts);
        let make =
            |vertex, fragment| fullscreen(device, &shader, (vertex, fragment), COVERAGE, None);
        Occlusion {
            gather: make("fullscreen_vertex", "occlusion_fragment"),
            smooth: make("fullscreen_vertex", "smooth_fragment"),
            areas: make("areas_vertex", "areas_fragment"),
            smooth_areas: make("fullscreen_vertex", "smooth_areas_fragment"),
        }
    }

    pub(super) fn area_screens(
        &self,
        device: &wgpu::Device,
        (size, lights, gl): ([u32; 2], u32, bool),
        targets: &OcclusionTargets,
        frame: &wgpu::Buffer,
    ) -> AreaScreens {
        let layers = lights.div_ceil(LANES).max(1);
        let shape = Shape {
            layers: if gl { layers.max(2) } else { layers },
            ..Shape::flat(size, COVERAGE)
        };
        let texture = attachment(device, "scene3d area shadows", shape);
        let view = |dimension, first, count| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(dimension),
                base_array_layer: first,
                array_layer_count: Some(count),
                ..Default::default()
            })
        };
        let framed = |pipeline: &wgpu::RenderPipeline| {
            let layout = pipeline.get_bind_group_layout(0);
            bind(device, &layout, &[(0, frame.as_entire_binding())])
        };
        AreaScreens {
            lights,
            whole: view(wgpu::TextureViewDimension::D2Array, 0, layers),
            layers: (0..layers)
                .map(|i| view(wgpu::TextureViewDimension::D2, i, 1))
                .collect(),
            frame: framed(&self.areas),
            smooth: [
                framed(&self.smooth_areas),
                bind(
                    device,
                    &self.smooth_areas.get_bind_group_layout(1),
                    &[
                        (0, TextureView(&targets.depth)),
                        (1, TextureView(&targets.raw)),
                    ],
                ),
            ],
        }
    }

    pub(super) fn shade_areas(
        &self,
        device: &wgpu::Device,
        (encoder, timing): (&mut wgpu::CommandEncoder, PassTiming),
        (targets, screens): (&OcclusionTargets, &AreaScreens),
        (shadow, table): (&wgpu::TextureView, &wgpu::TextureView),
    ) {
        let maps = bind(
            device,
            &self.areas.get_bind_group_layout(1),
            &[
                (0, TextureView(&targets.depth)),
                (2, TextureView(shadow)),
                (4, TextureView(shadow)),
                (5, TextureView(table)),
            ],
        );
        for (layer, into) in screens.layers.iter().enumerate() {
            run_layer(
                (&mut *encoder, timing),
                &self.areas,
                &[&screens.frame, &maps],
                &targets.raw,
                (false, layer as u32),
            );
            run(
                (&mut *encoder, timing),
                &self.smooth_areas,
                &screens.smooth.each_ref(),
                into,
                false,
            );
        }
    }

    pub(super) fn targets(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        depth: wgpu::TextureFormat,
        frame: &wgpu::Buffer,
    ) -> OcclusionTargets {
        let view = |label, format| {
            attachment(device, label, Shape::flat(size, format)).create_view(&Default::default())
        };
        let depth = view("scene3d surface depth", depth);
        let raw = view("scene3d raw occlusion", COVERAGE);
        let groups = |pipeline: &wgpu::RenderPipeline,
                      textures: &[(u32, wgpu::BindingResource)]| {
            [
                bind(
                    device,
                    &pipeline.get_bind_group_layout(0),
                    &[(0, frame.as_entire_binding())],
                ),
                bind(device, &pipeline.get_bind_group_layout(1), textures),
            ]
        };
        OcclusionTargets {
            frame: bind(
                device,
                &self.gather.get_bind_group_layout(0),
                &[(0, frame.as_entire_binding())],
            ),
            smooth: groups(
                &self.smooth,
                &[(0, TextureView(&depth)), (1, TextureView(&raw))],
            ),
            smoothed: view("scene3d occlusion", COVERAGE),
            depth,
            raw,
        }
    }

    pub(super) fn gather(
        &self,
        device: &wgpu::Device,
        (encoder, timing): (&mut wgpu::CommandEncoder, PassTiming),
        (targets, veil): (&OcclusionTargets, &wgpu::TextureView),
        (shadow, sky, sampler): (&wgpu::TextureView, &wgpu::TextureView, &wgpu::Sampler),
    ) {
        let maps = bind(
            device,
            &self.gather.get_bind_group_layout(1),
            &[
                (0, TextureView(&targets.depth)),
                (2, TextureView(shadow)),
                (3, wgpu::BindingResource::Sampler(sampler)),
                (4, TextureView(shadow)),
                (6, TextureView(sky)),
                (7, TextureView(veil)),
            ],
        );
        run(
            (&mut *encoder, timing),
            &self.gather,
            &[&targets.frame, &maps],
            &targets.raw,
            false,
        );
        run(
            (encoder, timing),
            &self.smooth,
            &targets.smooth.each_ref(),
            &targets.smoothed,
            false,
        );
    }
}

pub(super) const MOST_CASCADES: usize = 4;
pub(super) const MOST_LIGHT_SHADOWS: usize = MOST_CASCADES + 1;
pub(super) const MOST_SHADOWS: usize = MOST_LIGHT_SHADOWS + SKY_PATCHES;
pub(super) const CASCADE_BLEND: f32 = 0.1;
const LOG_SHARE: f32 = 0.95;

#[derive(Clone, Copy, Debug)]
pub(super) struct Cascade {
    pub matrix: [[f32; 4]; 4],
    pub radius: f32,
    pub far: f32,
}

#[derive(Clone, Copy)]
struct Ball {
    centre: V3,
    radius: f32,
}

fn ball_around(points: &[V3]) -> Ball {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in points {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let centre = scale(add(lo, hi), 0.5);
    let radius = points
        .iter()
        .map(|p| sub(*p, centre))
        .map(|d| dot(d, d).sqrt())
        .fold(1.0e-6, f32::max);
    Ball { centre, radius }
}

fn slice(view: &View, ortho: bool, size: [f32; 2], range: [f32; 2]) -> [V3; 8] {
    std::array::from_fn(|i| {
        let away = range[i >> 2];
        let across = if ortho { view.dist } else { away } / view.focal * 0.5;
        let side = |bit: usize, length: f32| {
            if i & bit == 0 {
                -length * across
            } else {
                length * across
            }
        };
        let middle = add(view.eye, scale(view.forward, away));
        add(
            middle,
            add(
                scale(view.right, side(1, size[0])),
                scale(view.up, side(2, size[1])),
            ),
        )
    })
}

pub(super) struct Sight<'a> {
    pub view: &'a View,
    pub ortho: bool,
    pub size: [u32; 2],
    pub near: f32,
    pub far: f32,
    pub up: Up,
}

const FACES: [[usize; 4]; 6] = [
    [0, 1, 3, 2],
    [4, 5, 7, 6],
    [0, 1, 5, 4],
    [2, 3, 7, 6],
    [0, 2, 6, 4],
    [1, 3, 7, 5],
];

pub(super) fn clip(polygon: &[V3], inside: impl Fn(V3) -> f32) -> Vec<V3> {
    let mut kept = Vec::new();
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (from, to) = (inside(*a), inside(b));
        if from >= 0.0 {
            kept.push(*a);
        }
        if (from >= 0.0) != (to >= 0.0) {
            kept.push(add(*a, scale(sub(b, *a), from / (from - to))));
        }
    }
    kept
}

pub(super) fn each_visible(corners: &[[V3; 8]], sight: &Sight, mut show: impl FnMut(&[V3])) {
    let view = sight.view;
    let away = |p: V3| dot(sub(p, view.eye), view.forward);
    let edge = |axis: V3, side: f32, length: u32| {
        move |p: V3| {
            let across = if sight.ortho { view.dist } else { away(p) } / view.focal * 0.5;
            length as f32 * across - side * dot(sub(p, view.eye), axis)
        }
    };
    for box_ in corners {
        let mut whole = true;
        let mut outside = false;
        let mut against = |inside: &dyn Fn(V3) -> f32| {
            let kept = box_.iter().filter(|p| inside(**p) >= 0.0).count();
            whole &= kept == box_.len();
            outside |= kept == 0;
        };
        if !sight.ortho {
            against(&|p| away(p) - sight.near);
            against(&|p| sight.far - away(p));
        }
        for (axis, length) in [(view.right, sight.size[0]), (view.up, sight.size[1])] {
            for side in [-1.0, 1.0] {
                against(&edge(axis, side, length));
            }
        }
        if outside {
            continue;
        }
        if !sight.ortho && holds(box_, view.eye) {
            show(&[view.eye]);
        }
        for face in FACES {
            let face = face.map(|i| box_[i]);
            if whole {
                show(&face);
                continue;
            }
            let mut polygon = face.to_vec();
            if !sight.ortho {
                polygon = clip(&polygon, |p| away(p) - sight.near);
                polygon = clip(&polygon, |p| sight.far - away(p));
            }
            for (axis, length) in [(view.right, sight.size[0]), (view.up, sight.size[1])] {
                for side in [-1.0, 1.0] {
                    polygon = clip(&polygon, edge(axis, side, length));
                }
            }
            show(&polygon);
        }
    }
}

fn visible_range(corners: &[[V3; 8]], sight: &Sight) -> [f32; 2] {
    let view = sight.view;
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    each_visible(corners, sight, |polygon| {
        for p in polygon {
            let away = dot(sub(*p, view.eye), view.forward);
            lo = lo.min(away);
            hi = hi.max(away);
        }
    });
    if hi < lo {
        return [sight.near, sight.far];
    }
    let around_eye = !sight.ortho && corners.iter().any(|box_| holds(box_, view.eye));
    let margin = (hi - lo).max(view.dist * 1.0e-3) * 0.01;
    let lo = if around_eye { sight.near } else { lo - margin };
    [
        if sight.ortho { lo } else { lo.max(sight.near) },
        hi + margin,
    ]
}

fn holds(box_: &[V3; 8], p: V3) -> bool {
    [1, 2, 4].into_iter().all(|k| {
        let edge = sub(box_[k], box_[0]);
        (0.0..=dot(edge, edge)).contains(&dot(sub(p, box_[0]), edge))
    })
}

pub(super) fn whole_cascade(
    corners: &[[V3; 8]],
    toward: V3,
    texels: u32,
    up: Up,
) -> Option<Cascade> {
    let points: Vec<V3> = corners.iter().flatten().copied().collect();
    if points.is_empty() {
        return None;
    }
    let ball = ball_around(&points);
    let depth = depth_along(&points, toward, ball.radius);
    Some(cascade(ball, toward, texels, depth, up))
}

pub(super) fn sky_cascade(
    corners: &[[V3; 8]],
    toward: V3,
    texels: u32,
    sight: &Sight,
) -> Option<Cascade> {
    let points: Vec<V3> = corners.iter().flatten().copied().collect();
    if points.is_empty() {
        return None;
    }
    let whole = ball_around(&points);
    let size = sight.size.map(|v| v as f32);
    let range = visible_range(corners, sight);
    let seen = ball_around(&slice(sight.view, sight.ortho, size, range));
    let ball = if seen.radius < whole.radius {
        seen
    } else {
        whole
    };
    let depth = depth_along(&points, toward, whole.radius);
    Some(cascade(ball, toward, texels, depth, sight.up))
}

fn depth_along(points: &[V3], toward: V3, radius: f32) -> [f32; 2] {
    let along = points.iter().map(|p| dot(toward, *p));
    let (low, high) = along.fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let margin = (high - low).max(radius * 1.0e-3) * 0.01;
    [low - margin, high + margin]
}

pub(super) fn cascades(
    corners: &[[V3; 8]],
    toward: V3,
    texels: u32,
    softness: f32,
    sight: &Sight,
) -> Vec<Cascade> {
    let points: Vec<V3> = corners.iter().flatten().copied().collect();
    if points.is_empty() {
        return Vec::new();
    }
    let whole = ball_around(&points);
    let depth = depth_along(&points, toward, whole.radius);
    let size = sight.size.map(|v| v as f32);
    let [start, end] = visible_range(corners, sight);
    let near = if sight.ortho {
        start
    } else {
        start.max(end * 1.0e-3)
    };
    let split = |i: usize| {
        let share = i as f32 / MOST_CASCADES as f32;
        let even = near + (end - near) * share;
        if sight.ortho {
            even
        } else {
            even + (near * (end / near).powf(share) - even) * LOG_SHARE
        }
    };
    let mut made = Vec::new();
    for i in 0..MOST_CASCADES {
        let from = if i == 0 {
            start
        } else {
            split(i) - split(i).abs() * CASCADE_BLEND
        };
        let seen = ball_around(&slice(sight.view, sight.ortho, size, [from, split(i + 1)]));
        let reach = seen.radius + softness * 2.0;
        let reach = 2.0f32.powf((reach.log2() * 8.0).ceil() / 8.0);
        let last = i + 1 == MOST_CASCADES || reach >= whole.radius;
        let ball = if reach >= whole.radius {
            whole
        } else {
            Ball {
                centre: seen.centre,
                radius: reach,
            }
        };
        let far = if last { f32::MAX } else { split(i + 1) };
        made.push(Cascade {
            far,
            ..cascade(ball, toward, texels, depth, sight.up)
        });
        if last {
            break;
        }
    }
    made
}

fn cascade(ball: Ball, toward: V3, texels: u32, [low, high]: [f32; 2], up: Up) -> Cascade {
    let texels = texels.max(8) as f32;
    let radius = ball.radius * (1.0 + 4.0 / texels);
    let helper = if dot(toward, up.axis()).abs() < 0.9 {
        up.axis()
    } else {
        [1.0, 0.0, 0.0]
    };
    let right = norm(cross(helper, toward));
    let up = cross(toward, right);
    let step = 2.0 * radius / texels;
    let snapped = |axis: V3| (dot(axis, ball.centre) / step).floor() * step;
    let row = |axis: V3, k: f32, w: f32| [axis[0] * k, axis[1] * k, axis[2] * k, w];
    let rows = [
        row(right, 1.0 / radius, -snapped(right) / radius),
        row(up, 1.0 / radius, -snapped(up) / radius),
        row(toward, -1.0 / (high - low), high / (high - low)),
        [0.0, 0.0, 0.0, 1.0],
    ];
    Cascade {
        matrix: std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c])),
        radius,
        far: f32::MAX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, Scene, Viewer, point};
    use std::sync::Arc;

    fn seen(cascade: &Cascade, p: V3) -> V3 {
        [0, 1, 2].map(|r| {
            (0..3).map(|c| cascade.matrix[c][r] * p[c]).sum::<f32>() + cascade.matrix[3][r]
        })
    }

    fn boxed(lo: V3, hi: V3) -> [V3; 8] {
        std::array::from_fn(|i| {
            std::array::from_fn(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] })
        })
    }

    fn view(radius: f32, ortho: bool) -> View {
        let scene = Arc::new(Scene::<()> {
            radius,
            ..Default::default()
        });
        Viewer::new(
            scene,
            Camera {
                pitch: 0.4,
                ortho,
                ..Camera::default()
            },
        )
        .view(point(1280.0, 720.0))
    }

    #[test]
    fn every_visible_point_of_the_scene_is_inside_the_cascade_chosen_for_it() {
        for half in [2.0, 40.0, 2000.0] {
            let box_ = boxed([-half, -half, 0.0], [half, half, 3.0]);
            for ortho in [false, true] {
                let view = view(3.0, ortho);
                let (near, far) = crate::depth_range(&[box_], &view, ortho);
                let sight = Sight {
                    view: &view,
                    ortho,
                    size: [1280, 720],
                    near,
                    far,
                    up: Up::Z,
                };
                for toward in [[0.0, 0.0, 1.0], [0.3, -0.5, 0.8], [-0.9, 0.2, 0.2]] {
                    let made = cascades(&[box_], norm(toward), 2048, 0.05, &sight);
                    assert!((1..=MOST_CASCADES).contains(&made.len()));
                    for i in 0..1000 {
                        let away = near + (far - near) * (i as f32 / 999.0).powi(3);
                        for p in slice(&view, ortho, [1280.0, 720.0], [away, away]) {
                            if (0..3).any(|k| p[k] < box_[0][k] || p[k] > box_[7][k]) {
                                continue;
                            }
                            for shift in [1.0, 1.0 + CASCADE_BLEND] {
                                let chosen = made.iter().find(|c| away * shift <= c.far).unwrap();
                                let [x, y, z] = seen(chosen, p);
                                assert!(
                                    x.abs() <= 1.0 && y.abs() <= 1.0 && (0.0..=1.0).contains(&z),
                                    "half {half} ortho {ortho} at {away}: {x} {y} {z}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_huge_floor_keeps_the_first_cascade_sharp() {
        let first = |half: f32, ortho: bool| {
            let view = view(3.0, ortho);
            let box_ = boxed([-half, -half, 0.0], [half, half, 3.0]);
            let (near, far) = crate::depth_range(&[box_], &view, ortho);
            let sight = Sight {
                view: &view,
                ortho,
                size: [1280, 720],
                near,
                far,
                up: Up::Z,
            };
            cascades(&[box_], [0.0, 0.0, 1.0], 2048, 0.05, &sight)[0].radius
        };
        for ortho in [false, true] {
            assert!(
                first(500.0, ortho) < 12.0,
                "ortho {ortho}: the first cascade spans {}",
                first(500.0, ortho)
            );
        }
        let view = view(3.0, false);
        assert!(
            cascades(
                &[],
                [0.0, 0.0, 1.0],
                2048,
                0.0,
                &Sight {
                    view: &view,
                    ortho: false,
                    size: [1, 1],
                    near: 0.1,
                    far: 1.0,
                    up: Up::Z,
                }
            )
            .is_empty()
        );
    }
}
