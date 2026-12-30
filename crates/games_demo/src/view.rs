use crate::world::{RigKind, World};
use glasswork::Renderer;
use glasswork::render::TextureLayers;
use glasswork_3d::{
    Camera, Environment, EnvironmentLight, Material, Pbr, Renderer3d, Scene, Surface, Vantage,
    Viewer,
};
use glasswork_game::glam::{Quat, Vec3};
use std::sync::Arc;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Matte;

impl Material for Matte {
    fn pbr(&self) -> Pbr {
        Pbr {
            roughness: 0.55,
            ..Pbr::default()
        }
    }
}

fn cuboid(centre: Vec3, rotation: Quat, half: Vec3, colour: [f32; 3]) -> Surface<Matte> {
    let axes = [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z];
    let axes = axes.map(|a| (rotation * a).to_array());
    Surface::cuboid(centre.to_array(), axes, colour, Matte)
}

fn scene(world: &World) -> Scene<Matte> {
    let mut surfaces = Vec::new();
    for solid in world.solids.iter().chain(&world.moving) {
        if let Some(pose) = world.physics.pose(solid.body) {
            let (at, turned) = (pose.translation, pose.rotation);
            surfaces.push(cuboid(at, turned, solid.half, solid.colour));
        }
    }
    let feet = world.player();
    let turned = Quat::from_rotation_y(world.facing());
    if world.demo != crate::world::Demo::Sandbox && world.rig != RigKind::FirstPerson {
        let body = feet + Vec3::Y * 0.7;
        let nose = feet + Vec3::Y * 1.45 + turned * Vec3::NEG_Z * 0.3;
        surfaces.push(cuboid(
            body,
            turned,
            Vec3::new(0.35, 0.7, 0.25),
            [0.2, 0.75, 0.9],
        ));
        surfaces.push(cuboid(
            feet + Vec3::Y * 1.55,
            turned,
            Vec3::splat(0.22),
            [0.95, 0.8, 0.65],
        ));
        surfaces.push(cuboid(nose, turned, Vec3::splat(0.08), [0.1, 0.1, 0.12]));
    }
    if let Some(to) = world.destination {
        surfaces.push(cuboid(
            to + Vec3::Y * 0.05,
            Quat::IDENTITY,
            Vec3::new(0.4, 0.05, 0.4),
            [1.0, 0.9, 0.1],
        ));
    }
    let (width, depth) = world.level.size();
    Scene {
        surfaces,
        radius: width.max(depth),
        ..Default::default()
    }
}

pub struct View {
    renderer: Renderer3d,
    layers: TextureLayers,
    light: EnvironmentLight,
    target: Option<([u32; 2], wgpu::TextureView)>,
    shown: bool,
}

impl View {
    pub fn new(r: &Renderer) -> View {
        View {
            renderer: Renderer3d::new(&r.gpu.adapter, &r.gpu.device, &r.gpu.queue),
            layers: TextureLayers::new(&r.gpu.device),
            light: EnvironmentLight {
                backdrop: false,
                ..EnvironmentLight::new(Arc::new(Environment::studio()))
            },
            target: None,
            shown: false,
        }
    }

    pub fn hide(&mut self, r: &mut Renderer) {
        if self.shown {
            r.set_video(None);
            self.shown = false;
        }
    }

    pub fn paint(
        &mut self,
        r: &mut Renderer,
        world: &World,
        size: [u32; 2],
    ) -> Result<(), &'static str> {
        let fits = self.target.as_ref().is_some_and(|(s, _)| *s == size);
        if !fits {
            self.hide(r);
            let target = r
                .gpu
                .device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("games demo"),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: glasswork_3d::FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default());
            self.target = Some((size, target));
        }
        let Some((_, target)) = &self.target else {
            return Ok(());
        };
        let shot = world.shot;
        let vantage = Vantage {
            eye: shot.eye.to_array(),
            target: shot.target.to_array(),
            up: shot.up.to_array(),
            fov_y: shot.fov_y,
            near: 0.1,
            far: 200.0,
        };
        let viewer = Viewer::new(Arc::new(scene(world)), Camera::default())
            .vantage(Some(vantage))
            .environment(Some(self.light.clone()));
        self.renderer.render(&viewer, target, size)?;
        if !self.shown {
            r.set_video(Some(Arc::new(self.layers.layer(&r.gpu.device, target))));
            self.shown = true;
        }
        Ok(())
    }
}
