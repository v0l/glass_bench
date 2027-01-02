use super::gpu::{Gathered, Vertex, gather};
#[cfg(not(target_arch = "wasm32"))]
use super::maps::uv_density;
use super::rig::Rig;
use super::{LevelCut, Material, Scene, V3, cross, dot, sub};
use bytemuck::{Pod, Zeroable};
#[cfg(not(target_arch = "wasm32"))]
use meshopt::{SimplifyOptions, VertexDataAdapter};
#[cfg(not(target_arch = "wasm32"))]
use std::mem::{offset_of, size_of};
use std::ops::Range;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

const PIXELS_OFF: f32 = 0.02;
#[cfg(not(target_arch = "wasm32"))]
const FURTHEST_OFF: f32 = 0.05;
#[cfg(not(target_arch = "wasm32"))]
const FEWEST_TRIANGLES: usize = 64;
#[cfg(not(target_arch = "wasm32"))]
const WORTH_KEEPING: f32 = 0.8;
#[cfg(not(target_arch = "wasm32"))]
const NORMAL_WEIGHT: f32 = 1.0;
#[cfg(not(target_arch = "wasm32"))]
const COLOUR_WEIGHT: f32 = 1.0;

pub(super) type RigsAt = Vec<(Arc<Rig>, usize)>;

pub(super) fn key(rigs: &RigsAt) -> Vec<(u64, usize)> {
    rigs.iter().map(|(rig, first)| (rig.id, *first)).collect()
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Corner {
    vertex: Vertex,
    source: u32,
}

pub(super) struct Level {
    pub range: Range<u32>,
    pub error: f32,
}

pub type LevelChain = Vec<LevelCut>;

pub(super) fn authored(chain: &LevelChain, screen_fraction: f32) -> usize {
    if !chain.iter().any(|cut| cut.cut > 0.0) {
        return 0;
    }
    chain
        .iter()
        .position(|cut| cut.cut > 0.0 && screen_fraction >= cut.cut)
        .unwrap_or(chain.len().saturating_sub(1))
}

pub(super) struct MemberFit {
    pub levels: Vec<Level>,
    pub closed: bool,
}

impl MemberFit {
    pub fn level(&self, pixels_per_unit: f32) -> usize {
        let fits = |l: &Level| l.error * pixels_per_unit <= PIXELS_OFF;
        self.levels.iter().rposition(fits).unwrap_or(0)
    }
}

pub(super) struct Fit {
    pub key: Vec<(u64, usize)>,
    pub indices: Vec<u32>,
    pub batches: Vec<Vec<MemberFit>>,
}

#[derive(Default)]
pub(super) enum Fitting {
    #[default]
    Idle,
    Running(Receiver<Fit>),
    Failed,
}

impl Fitting {
    pub fn start<M: Material>(scene: &Arc<Scene<M>>, rigs: RigsAt) -> Fitting {
        let (send, receive) = channel();
        let scene = scene.clone();
        let work = move || {
            let began = std::time::Instant::now();
            let made = fit(&scene, &rigs);
            drop((scene, rigs));
            log::debug!("scene3d: mesh levels made in {:?}", began.elapsed());
            let _ = send.send(made);
        };
        match std::thread::Builder::new()
            .name("scene3d levels".into())
            .spawn(work)
        {
            Ok(_) => Fitting::Running(receive),
            Err(error) => {
                log::warn!("scene3d: no thread to make mesh levels: {error}");
                Fitting::Failed
            }
        }
    }

    pub fn idle(&self) -> bool {
        matches!(self, Fitting::Idle)
    }

    pub fn finished(&mut self, wait: bool) -> Option<Fit> {
        let Fitting::Running(receive) = self else {
            return None;
        };
        let answer = if wait {
            receive.recv().map_err(|_| TryRecvError::Disconnected)
        } else {
            receive.try_recv()
        };
        if answer.as_ref().is_err_and(|e| *e == TryRecvError::Empty) {
            return None;
        }
        *self = if answer.is_ok() {
            Fitting::Idle
        } else {
            log::warn!("scene3d: making mesh levels failed, drawing full detail");
            Fitting::Failed
        };
        answer.ok()
    }
}

pub(super) fn fit<M: Material>(scene: &Scene<M>, rigs: &RigsAt) -> Fit {
    let mut indices = Vec::new();
    let mut base = 0u32;
    let made: Vec<Vec<(Simplified, bool)>> = gather(scene)
        .iter()
        .map(|batch| {
            let made = batch_levels(batch, base, rigs);
            base += batch.vertices.len() as u32;
            made
        })
        .collect();
    let mut batches: Vec<Vec<MemberFit>> = made
        .iter()
        .map(|members| {
            let fit = |(_, closed): &(Simplified, bool)| MemberFit {
                levels: Vec::new(),
                closed: *closed,
            };
            members.iter().map(fit).collect()
        })
        .collect();
    let members = made.iter().flatten();
    let deepest = members.map(|(l, _)| l.len()).max().unwrap_or(0);
    for depth in 0..deepest {
        for ((levels, _), fit) in made.iter().flatten().zip(batches.iter_mut().flatten()) {
            if let Some((level, error)) = levels.get(depth) {
                let from = indices.len() as u32;
                indices.extend(level);
                fit.levels.push(Level {
                    range: from..indices.len() as u32,
                    error: *error,
                });
            }
        }
    }
    Fit {
        key: key(rigs),
        indices,
        batches,
    }
}

fn batch_levels<M>(batch: &Gathered<M>, base: u32, rigs: &RigsAt) -> Vec<(Simplified, bool)> {
    let ends = batch.members.iter().skip(1).map(|(_, start, _)| *start);
    let ends = ends.chain([batch.vertices.len()]);
    batch
        .members
        .iter()
        .zip(ends)
        .map(|((surface, start, _), end)| {
            let part = rigs.iter().find_map(|(rig, first)| {
                Some((
                    &**rig,
                    &rig.parts.get(surface.checked_sub(*first)?)?.corners[..],
                ))
            });
            let corners: Vec<Corner> = batch.vertices[*start..end]
                .iter()
                .enumerate()
                .map(|(i, vertex)| Corner {
                    vertex: *vertex,
                    source: part.map_or(0, |(_, corners)| corners[i]),
                })
                .collect();
            let rig = part.map(|(rig, _)| rig);
            let levels = simplified(&corners, rig)
                .into_iter()
                .map(|(level, error)| {
                    let first = base + *start as u32;
                    (level.into_iter().map(|i| i + first).collect(), error)
                })
                .collect();
            (levels, closed(&corners, rig))
        })
        .collect()
}

type Simplified = Vec<(Vec<u32>, f32)>;

#[cfg(target_arch = "wasm32")]
fn remap(values: &[u8]) -> (usize, Vec<u32>) {
    let mut unique: Vec<&[u8]> = Vec::new();
    let mut ids = Vec::with_capacity(values.len());
    for value in values.chunks(1) {
        let id = unique.iter().position(|seen| **seen == *value).map_or_else(
            || {
                unique.push(value);
                (unique.len() - 1) as u32
            },
            |i| i as u32,
        );
        ids.push(id);
    }
    (unique.len(), ids)
}

#[cfg(not(target_arch = "wasm32"))]
fn simplified(corners: &[Corner], rig: Option<&Rig>) -> Simplified {
    let (count, whole) = meshopt::generate_vertex_remap(corners, None);
    let mut first = vec![u32::MAX; count];
    for (corner, unique) in whole.iter().enumerate() {
        let held = &mut first[*unique as usize];
        *held = (*held).min(corner as u32);
    }
    let back = |level: &[u32]| level.iter().map(|i| first[*i as usize]).collect();
    let mut levels = vec![(back(&whole), 0.0)];
    let unique: Vec<Corner> = first.iter().map(|i| corners[*i as usize]).collect();
    let locks: Vec<bool> = unique
        .iter()
        .map(|c| rig.is_some_and(|rig| rig.morphed(c.source)))
        .collect();
    let bytes = bytemuck::cast_slice(&unique);
    let Ok(points) = VertexDataAdapter::new(bytes, size_of::<Corner>(), 0) else {
        return levels;
    };
    let extent = meshopt::simplify_scale(&points);
    if extent <= 0.0 || extent.is_nan() {
        return levels;
    }
    let triangles = corners.as_chunks::<3>().0.iter();
    let metres_per_uv =
        uv_density(triangles.map(|t| [0, 1, 2].map(|k| (t[k].vertex.position, t[k].vertex.uv))));
    let uv = metres_per_uv / extent;
    let (n, c) = (NORMAL_WEIGHT, COLOUR_WEIGHT);
    let weights = [n, n, n, c, c, c, uv, uv].map(|w| if w.is_finite() { w } else { 0.0 });
    let floats: &[f32] = bytemuck::cast_slice(&unique);
    let attributes = &floats[offset_of!(Vertex, normal) / size_of::<f32>()..];
    let mut current = whole;
    while current.len() / 3 > FEWEST_TRIANGLES {
        let mut error = 0.0;
        let next = meshopt::simplify_with_attributes_and_locks(
            &current,
            &points,
            attributes,
            &weights,
            size_of::<Corner>(),
            &locks,
            current.len() / 6 * 3,
            FURTHEST_OFF,
            SimplifyOptions::None,
            Some(&mut error),
        );
        if next.is_empty() || next.len() as f32 > current.len() as f32 * WORTH_KEEPING {
            break;
        }
        let total = levels.last().map_or(0.0, |(_, e)| *e) + error * extent;
        levels.push((
            back(&meshopt::optimize_vertex_cache(&next, unique.len())),
            total,
        ));
        current = next;
    }
    levels
}

fn root(parents: &mut [u32], mut at: u32) -> u32 {
    while parents[at as usize] != at {
        parents[at as usize] = parents[parents[at as usize] as usize];
        at = parents[at as usize];
    }
    at
}

#[cfg(target_arch = "wasm32")]
fn simplified(corners: &[Corner], _rig: Option<&Rig>) -> Simplified {
    let (count, whole) = remap(bytemuck::cast_slice(corners));
    let mut first = vec![u32::MAX; count];
    for (corner, unique) in whole.iter().enumerate() {
        let held = &mut first[*unique as usize];
        *held = (*held).min(corner as u32);
    }
    vec![(whole.iter().map(|i| first[*i as usize]).collect(), 0.0)]
}

fn closed(corners: &[Corner], rig: Option<&Rig>) -> bool {
    let places: Vec<V3> = corners
        .iter()
        .map(|c| c.vertex.position.map(|v| v + 0.0))
        .collect();
    #[cfg(target_arch = "wasm32")]
    let (count, ids) = remap(bytemuck::cast_slice(&places));
    #[cfg(not(target_arch = "wasm32"))]
    let (count, ids) = meshopt::generate_vertex_remap(&places, None);
    if let Some(rig) = rig {
        let mut held = vec![None; count];
        for (id, corner) in ids.iter().zip(corners) {
            let source = *held[*id as usize].get_or_insert(corner.source);
            if !rig.moves_alike(source, corner.source) {
                return false;
            }
        }
    }
    let mut parents: Vec<u32> = (0..count as u32).collect();
    let mut edges = Vec::with_capacity(ids.len());
    for [a, b, c] in ids.as_chunks::<3>().0 {
        if a == b || b == c || c == a {
            continue;
        }
        for (from, to) in [(a, b), (b, c), (c, a)] {
            edges.push((*from.min(to), *from.max(to), from < to));
            let (x, y) = (root(&mut parents, *from), root(&mut parents, *to));
            parents[x as usize] = y;
        }
    }
    edges.sort_unstable();
    let paired = edges.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).all(|edge| {
        let forward = edge.iter().filter(|e| e.2).count();
        forward * 2 == edge.len()
    });
    if edges.is_empty() || !paired {
        return false;
    }
    let middle = places[0];
    let mut volumes = vec![None; count];
    for ([a, b, c], p) in ids.as_chunks::<3>().0.iter().zip(places.as_chunks::<3>().0) {
        if a == b || b == c || c == a {
            continue;
        }
        let [x, y, z] = p.map(|p| sub(p, middle));
        let shell = root(&mut parents, *a) as usize;
        *volumes[shell].get_or_insert(0.0) += dot(x, cross(y, z)) as f64;
    }
    volumes.iter().flatten().all(|v| *v > 0.0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::Surface;

    pub(crate) fn ball(rings: usize, radius: f32, centre: V3) -> Surface {
        let point = |ring: usize, side: usize| {
            let down = ring as f32 / rings as f32 * std::f32::consts::PI;
            let round = (side % (rings * 2)) as f32 / rings as f32 * std::f32::consts::PI;
            let flat = if ring == 0 || ring == rings {
                0.0
            } else {
                down.sin()
            };
            [flat * round.cos(), flat * round.sin(), down.cos()]
        };
        let mut normals = Vec::new();
        for ring in 0..rings {
            for side in 0..rings * 2 {
                let [a, b] = [point(ring, side), point(ring + 1, side)];
                let [c, d] = [point(ring + 1, side + 1), point(ring, side + 1)];
                if ring + 1 < rings {
                    normals.extend([a, b, c]);
                }
                if ring > 0 {
                    normals.extend([a, c, d]);
                }
            }
        }
        let place = |n: &V3| std::array::from_fn(|k| centre[k] + n[k] * radius);
        Surface {
            positions: normals.iter().map(place).collect(),
            normals,
            colour: [0.7, 0.4, 0.3],
            ..Default::default()
        }
    }

    fn only(surface: Surface) -> Fit {
        let scene = Scene {
            surfaces: vec![surface],
            ..Default::default()
        };
        fit(&scene, &Vec::new())
    }

    #[test]
    fn authored_levels_pick_the_highest_level_that_covers_the_screen() {
        let chain = vec![
            LevelCut {
                surfaces: vec![0],
                cut: 0.5,
            },
            LevelCut {
                surfaces: vec![1],
                cut: 0.01,
            },
        ];
        assert_eq!(authored(&chain, 0.9), 0);
        assert_eq!(authored(&chain, 0.5), 0);
        assert_eq!(authored(&chain, 0.49), 1);
        assert_eq!(authored(&chain, 0.01), 1);
        assert_eq!(authored(&chain, 0.0), 1);
        let bare = vec![
            LevelCut {
                surfaces: vec![0],
                cut: 0.0,
            },
            LevelCut {
                surfaces: vec![1],
                cut: 0.0,
            },
        ];
        assert_eq!(authored(&bare, 1.0), 0);
    }

    #[test]
    fn a_ball_is_closed_and_an_open_or_inside_out_one_is_not() {
        let whole = ball(12, 1.0, [0.0; 3]);
        let mut open = whole.clone();
        open.positions.truncate(whole.positions.len() - 3);
        let mut inverted: Surface = whole.clone();
        for triangle in inverted.positions.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
        let closed = |s: Surface| only(s).batches[0][0].closed;
        assert!(closed(whole));
        assert!(!closed(open));
        assert!(!closed(inverted));
    }

    #[test]
    fn full_detail_draws_every_triangle_in_order_from_shared_vertices() {
        let surface = ball(12, 1.0, [0.0; 3]);
        let fit = only(surface.clone());
        let range = fit.batches[0][0].levels[0].range.clone();
        let drawn: Vec<V3> = fit.indices[range.start as usize..range.end as usize]
            .iter()
            .map(|i| surface.positions[*i as usize])
            .collect();
        assert_eq!(drawn, surface.positions);
        let mut shared = fit.indices[..range.end as usize].to_vec();
        shared.sort_unstable();
        shared.dedup();
        assert!(shared.len() * 4 < surface.positions.len());
    }

    #[test]
    fn coarser_levels_have_fewer_triangles_and_are_picked_only_when_too_small_to_see() {
        let fit = only(ball(64, 1.0, [0.0; 3]));
        let ball = &fit.batches[0][0];
        assert!(ball.levels.len() > 2);
        for pair in ball.levels.windows(2) {
            assert!(pair[1].range.len() < pair[0].range.len());
            assert!(pair[1].error > pair[0].error);
        }
        assert_eq!(ball.level(1.0e6), 0);
        assert_eq!(ball.level(1.0e-3), ball.levels.len() - 1);
        for zoom in [1.0, 10.0, 100.0, 1000.0] {
            assert!(ball.levels[ball.level(zoom)].error * zoom <= PIXELS_OFF);
        }
    }
}
