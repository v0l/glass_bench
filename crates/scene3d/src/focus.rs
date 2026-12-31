use super::Effects;
use super::pass::PassTiming;
use super::stage::{ShaderStage, Stage, StageContext};

pub struct Focus {
    blur: ShaderStage,
}

impl Focus {
    pub fn new(device: &wgpu::Device) -> Focus {
        let source = concat!(include_str!("common.wgsl"), include_str!("focus.wgsl"));
        Focus {
            blur: ShaderStage::new(device, "scene3d focus", source, &[[0.0; 4]]).with_depth(),
        }
    }
}

impl Stage for Focus {
    fn label(&self) -> &'static str {
        "focus"
    }

    fn active(&self, effects: &Effects) -> bool {
        effects.aperture > 0.0
    }

    fn needs_depth(&self) -> bool {
        true
    }

    fn render(&mut self, context: &mut StageContext) {
        self.render_timed(context, PassTiming::OFF);
    }

    fn render_timed(&mut self, context: &mut StageContext, timing: PassTiming) {
        let Effects {
            aperture, focus, ..
        } = context.effects;
        self.blur.params_mut()[0] = [aperture, focus, 0.0, 0.0];
        self.blur.render_timed(context, timing);
    }
}
