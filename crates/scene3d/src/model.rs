use super::clip::Clip;
use super::rig::{Expression, Rig};
use super::{
    AlphaMode, EMPTY, Finish, Image, LevelChain, Material, Pbr, Scene, Surface, V3, add, grow,
    scale, sub,
};
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

const UNLIT: &str = "fn material(p: MaterialPoint) -> MaterialPoint {
    var out = p;
    out.emission = p.colour;
    out.colour = vec3<f32>(0.0);
    out.metallic = 0.0;
    return out;
}";

#[derive(Clone, Copy, Debug, Default)]
pub struct ModelMaterial {
    pub pbr: Pbr,
    pub unlit: bool,
    pub tinted: bool,
    pub finish: Finish,
    pub double_sided: bool,
}

impl ModelMaterial {
    fn key(&self) -> ([u32; 18], [u32; 4], [u32; 4]) {
        let p = &self.pbr;
        let (mode, cutoff) = match p.alpha {
            AlphaMode::Opaque => (0, 0.0),
            AlphaMode::Blend => (1, 0.0),
            AlphaMode::Mask { cutoff } => (2, cutoff),
        };
        let [u, v, across, down] = p.uv_transform;
        let [red, green, blue] = p.emission;
        let floats = [
            u,
            v,
            across,
            down,
            cutoff,
            p.base_alpha,
            p.roughness,
            p.metallic,
            p.specular,
            red,
            green,
            blue,
            p.occlusion_strength,
            p.transmission,
            p.ior,
            p.clearcoat,
            p.clearcoat_roughness,
            p.normal_scale,
        ];
        (
            floats.map(f32::to_bits),
            [
                mode,
                self.unlit as u32,
                self.tinted as u32,
                self.double_sided as u32,
            ],
            self.finish.packed().map(f32::to_bits),
        )
    }
}

impl PartialEq for ModelMaterial {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for ModelMaterial {}

impl Hash for ModelMaterial {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key().hash(state);
    }
}

impl Material for ModelMaterial {
    fn pbr(&self) -> Pbr {
        if self.unlit {
            Pbr {
                specular: 0.0,
                ..self.pbr
            }
        } else {
            self.pbr
        }
    }

    fn shader(&self) -> Option<&'static str> {
        self.unlit.then_some(UNLIT)
    }

    fn tints_texture(&self) -> bool {
        self.tinted
    }

    fn double_sided(&self) -> bool {
        self.double_sided
    }

    fn finish(&self) -> Finish {
        if self.unlit {
            Finish::Plain
        } else {
            self.finish
        }
    }
}

#[derive(Clone)]
pub struct Model {
    pub rig: Arc<Rig>,
    pub surfaces: Vec<Surface<ModelMaterial>>,
    pub materials: Vec<String>,
    pub images: Vec<Image>,
    pub clips: Vec<Arc<Clip>>,
    pub expressions: Vec<Expression>,
    pub bones: BTreeMap<String, usize>,
    pub notes: Vec<String>,
    pub levels: Vec<LevelChain>,
}

impl Model {
    pub fn clip(&self, name: &str) -> Option<&Arc<Clip>> {
        self.clips.iter().find(|c| c.name == name)
    }

    pub fn set_finish(&mut self, material: &str, finish: Finish) -> usize {
        let named = self.materials.iter().zip(&mut self.surfaces);
        let mut set = 0;
        for (_, surface) in named.filter(|(name, _)| name.contains(material)) {
            surface.material.finish = finish;
            set += 1;
        }
        set
    }

    pub fn expression(&self, name: &str) -> Option<&Expression> {
        self.expressions.iter().find(|e| e.name == name)
    }

    pub fn bounds(&self) -> (V3, V3) {
        let mut out = EMPTY;
        for p in self.surfaces.iter().flat_map(|s| &s.positions) {
            grow(&mut out, *p);
        }
        if out.0[0] > out.1[0] {
            ([0.0; 3], [0.0; 3])
        } else {
            out
        }
    }

    pub fn add_to<M>(
        &self,
        scene: &mut Scene<M>,
        group: usize,
        material: impl Fn(&ModelMaterial) -> M,
    ) -> usize {
        let first = scene.surfaces.len();
        let images = scene.images.len();
        let moved = |map: Option<usize>| map.map(|i| i + images);
        let (from, to) = (self.rig.up(), scene.up);
        let turned = |v: &V3| to.turned_from_z_up(from.to_z_up(*v));
        let leaning = |[x, y, z, side]: &[f32; 4]| {
            let [x, y, z] = turned(&[*x, *y, *z]);
            [x, y, z, *side]
        };
        scene.images.extend(self.images.iter().cloned());
        scene.levels.extend(self.levels.iter().map(|chain| {
            chain
                .iter()
                .map(|cut| super::LevelCut {
                    surfaces: cut.surfaces.iter().map(|s| s + first).collect(),
                    cut: cut.cut,
                })
                .collect()
        }));
        scene.surfaces.extend(self.surfaces.iter().map(|s| Surface {
            positions: s.positions.iter().map(turned).collect(),
            normals: s.normals.iter().map(turned).collect(),
            uvs: s.uvs.clone(),
            tangents: s.tangents.iter().map(leaning).collect(),
            colours: s.colours.clone(),
            colour: s.colour,
            texture: moved(s.texture),
            normal_map: moved(s.normal_map),
            metal_rough_map: moved(s.metal_rough_map),
            occlusion_map: moved(s.occlusion_map),
            emission_map: moved(s.emission_map),
            material: material(&s.material),
            group,
        }));
        first
    }

    pub fn scene(&self) -> Scene<ModelMaterial> {
        let (low, high) = self.bounds();
        let size = sub(high, low);
        let radius = 0.5 * super::dot(size, size).sqrt();
        let mut scene = Scene {
            centre: scale(add(low, high), 0.5),
            radius: if radius > 0.0 { radius } else { 1.0 },
            up: self.rig.up(),
            ..Default::default()
        };
        self.add_to(&mut scene, 0, |m| *m);
        scene
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn materials_that_differ_in_any_field_are_not_batched_together() {
        let base = ModelMaterial::default();
        let edits: [fn(&mut ModelMaterial); 20] = [
            |m| m.double_sided = true,
            |m| m.pbr.uv_transform[0] = 0.5,
            |m| m.pbr.uv_transform[3] = 0.5,
            |m| m.pbr.alpha = AlphaMode::Blend,
            |m| m.pbr.alpha = AlphaMode::Mask { cutoff: 0.5 },
            |m| m.pbr.base_alpha = 0.5,
            |m| m.pbr.roughness = 0.1,
            |m| m.pbr.metallic = 0.1,
            |m| m.pbr.specular = 0.1,
            |m| m.pbr.emission[2] = 0.1,
            |m| m.pbr.occlusion_strength = 0.1,
            |m| m.pbr.transmission = 0.1,
            |m| m.pbr.ior = 1.1,
            |m| m.pbr.clearcoat = 0.1,
            |m| m.pbr.clearcoat_roughness = 0.1,
            |m| m.pbr.normal_scale = 0.1,
            |m| m.unlit = true,
            |m| m.tinted = true,
            |m| m.finish = Finish::SKIN,
            |m| m.finish = Finish::HAIR,
        ];
        for edit in edits {
            let mut other = base;
            edit(&mut other);
            assert!(other != base, "{other:?}");
        }
    }
}
