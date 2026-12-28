use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::layer_run::{
    Anchor, KeyboardInteractivity, Layer, LayerOptions, Margins, Options, Target, Zone,
};

pub const USAGE: &str = "[bar|overlay] [--each | --output NAME] [--margin N] [--bleed N] [--software] [--seconds S] [--repeat N [--prepare]]";

#[derive(Default)]
pub struct Args {
    pub overlay: bool,
    pub json: bool,
    pub repeat: Option<u32>,
    pub prepare: bool,
    target: Target,
    margin: i32,
    bleed: i32,
    software: bool,
    seconds: Option<f32>,
}

impl Args {
    pub fn parse(mut argv: impl Iterator<Item = String>) -> Option<Args> {
        let mut a = Args::default();
        while let Some(arg) = argv.next() {
            match arg.as_str() {
                "bar" => a.overlay = false,
                "overlay" => a.overlay = true,
                "--json" => a.json = true,
                "--prepare" => a.prepare = true,
                "--repeat" => a.repeat = Some(argv.next()?.parse().ok()?),
                "--each" => a.target = Target::Each,
                "--output" => a.target = Target::Named(argv.next()?),
                "--margin" => a.margin = argv.next()?.parse().ok()?,
                "--bleed" => a.bleed = argv.next()?.parse().ok()?,
                "--software" => a.software = true,
                "--seconds" => a.seconds = Some(argv.next()?.parse().ok()?),
                _ => return None,
            }
        }
        Some(a)
    }

    pub fn layer(&self) -> LayerOptions {
        self.panel().with_bleed(Margins {
            top: self.bleed,
            right: self.bleed,
            bottom: self.bleed,
            left: self.bleed,
        })
    }

    fn panel(&self) -> LayerOptions {
        let touch = MIN_TOUCH_DP as u32;
        let margins = Margins {
            top: self.margin,
            right: self.margin,
            bottom: self.margin,
            left: self.margin,
        };
        if self.overlay {
            LayerOptions {
                layer: Layer::Overlay,
                size: (touch * 12, touch * 6),
                margins,
                keyboard: KeyboardInteractivity::Exclusive,
                target: self.target.clone(),
                ..LayerOptions::default()
            }
        } else {
            LayerOptions {
                anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
                size: (0, touch * 3 / 2),
                margins,
                zone: Zone::Own,
                keyboard: KeyboardInteractivity::OnDemand,
                target: self.target.clone(),
                ..LayerOptions::default()
            }
        }
    }

    pub fn options(&self, title: &str) -> Options {
        Options {
            title: title.into(),
            software: self.software,
            max_seconds: self.seconds,
            ..Options::default()
        }
    }
}
