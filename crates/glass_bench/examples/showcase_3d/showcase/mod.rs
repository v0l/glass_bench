mod scenes;
mod screen;

use glass_bench::core::input::{Button, Event, Point, TouchPhase};
use glass_bench::core::nav::NavStack;
use glass_bench::widgets::{Align, Id, Look as UiLook, Query, Responses, Role, Space, Tree, Ui};
use glass_bench::{Painter, Rect, Renderer, Scale};
use glass_bench_3d::{
    Camera, Cut, Effects, Environment, EnvironmentLight, Light, Lighting, OUT_OF_MEMORY, Painted,
    RenderMode, Renderer3d, ShaderStage, Stage, StageContext, Style, Trace, Viewer, dot, guarded,
    rgb, sun_direction, to_linear, view,
};
pub use scenes::{Dial, Exhibit};
use scenes::{Finish, Sky};
use screen::Screen;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex, PoisonError};

const PANEL_DP: f32 = 580.0;
const NARROW_DP: f32 = 1270.0;
const DP: f32 = 0.55;
const SHEET_SHARE: f32 = 0.46;
const PER_ROW: usize = 3;
const TRACE: Trace = Trace {
    samples: 512,
    bounces: 5,
    per_frame: 2,
};
const CUT_NORMAL: [f32; 3] = [0.565, -0.825, 0.0];
const CUT_REACH: f32 = 1.75;
const DETAIL_STEP: f32 = 0.75;
const LEAST_DETAIL: f32 = 0.1;
const LOWEST_EYE: f32 = 0.12;
const STEEPEST: f32 = 1.5;

pub fn scale_for(w: f32, h: f32, density: f32) -> Scale {
    let factor = (DP * density).max(h / 2400.0);
    Scale {
        factor,
        width_dp: w / factor,
        height_dp: h / factor,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Switch {
    Reflections,
    Shadows,
    Occlusion,
    Bloom,
    Fog,
    Lens,
    Motion,
    PathTracing,
}

impl Switch {
    pub const ALL: [Switch; 8] = [
        Switch::Reflections,
        Switch::Shadows,
        Switch::Occlusion,
        Switch::Bloom,
        Switch::Fog,
        Switch::Lens,
        Switch::Motion,
        Switch::PathTracing,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Switch::Reflections => "Reflections",
            Switch::Shadows => "Shadows",
            Switch::Occlusion => "Ambient occlusion",
            Switch::Bloom => "Bloom",
            Switch::Fog => "Fog",
            Switch::Lens => "Lens and grain",
            Switch::Motion => "Motion",
            Switch::PathTracing => "Path tracing",
        }
    }

    pub fn id(self) -> Id {
        Id::new("switch").index(self as u32)
    }
}

pub fn exhibit_id(i: usize) -> Id {
    Id::new("exhibit").index(i as u32)
}

pub fn dial_id() -> Id {
    Id::new("dial")
}

pub fn view_id() -> Id {
    Id::new("view-mode")
}

pub fn hide_id() -> Id {
    Id::new("hide")
}

struct Switched {
    on: bool,
    depth: bool,
    stage: ShaderStage,
}

impl Stage for Switched {
    fn active(&self, _effects: &Effects) -> bool {
        self.on
    }

    fn needs_depth(&self) -> bool {
        self.depth
    }

    fn render(&mut self, context: &mut StageContext) {
        self.stage.render(context);
    }
}

type Shared = Arc<Mutex<Switched>>;

fn set(stage: &Shared, on: bool, params: &[[f32; 4]]) {
    let mut stage = stage.lock().unwrap_or_else(PoisonError::into_inner);
    stage.on = on;
    stage.stage.params_mut().copy_from_slice(params);
}

struct World {
    renderer: Renderer3d,
    screen: Screen,
    fog: Shared,
    lens: Shared,
}

impl World {
    fn new(r: &Renderer) -> World {
        let device = &r.gpu.device;
        let mut renderer = Renderer3d::new(&r.gpu.adapter, device, &r.gpu.queue);
        let fog =
            ShaderStage::new(device, "fog", include_str!("fog.wgsl"), &[[0.0; 4]; 2]).with_depth();
        let lens = ShaderStage::new(device, "lens", include_str!("lens.wgsl"), &[[0.0; 4]]);
        let fog = Arc::new(Mutex::new(Switched {
            on: false,
            depth: true,
            stage: fog,
        }));
        let lens = Arc::new(Mutex::new(Switched {
            on: false,
            depth: false,
            stage: lens,
        }));
        let stages = renderer.stages_mut();
        let before_bloom = stages.hdr.len().saturating_sub(1);
        stages.hdr.insert(before_bloom, Box::new(fog.clone()));
        stages.display.push(Box::new(lens.clone()));
        World {
            renderer,
            screen: Screen::new(device),
            fog,
            lens,
        }
    }
}

#[derive(Default)]
struct Hands {
    pointer: Point,
    turning: bool,
    sliding: bool,
    fingers: Vec<(u64, Point)>,
}

pub struct Showcase {
    pub exhibits: Vec<Exhibit>,
    pub scale: Scale,
    ui: Option<Ui>,
    nav: NavStack<u32>,
    world: Option<World>,
    studio: Arc<Environment>,
    dusk: Arc<Environment>,
    hands: Hands,
    size: [f32; 2],
    pub current: usize,
    pub on: [bool; Switch::ALL.len()],
    pub dial: f32,
    pub mode: usize,
    pub camera: Camera,
    pub panel: bool,
    pub time: f32,
    pub painted: Painted,
    pub refusal: Option<&'static str>,
    pub detail: f32,
    drawn_size: [f32; 2],
    frame_ms: f32,
}

fn dusk() -> Environment {
    let (w, h) = (512, 256);
    let toward = [(-0.9f32).cos() * 0.985, (-0.9f32).sin() * 0.985, 0.17];
    let pixels = (0..w * h).map(|i| {
        let (phi, theta) = (
            ((i % w) as f32 + 0.5) / w as f32 * TAU,
            ((i / w) as f32 + 0.5) / h as f32 * PI,
        );
        let d = [
            theta.sin() * phi.cos(),
            theta.sin() * phi.sin(),
            theta.cos(),
        ];
        let low = (-d[2].abs() * 6.0).exp();
        let sun = dot(d, toward).max(0.0);
        let glow = sun.powi(12) * 0.5 + sun.powi(900) * 24.0;
        let ground = if d[2] < 0.0 { 0.25 } else { 1.0 };
        let night = [0.035, 0.06, 0.15];
        let warm = [0.85, 0.32, 0.14];
        [0, 1, 2].map(|k| (night[k] + warm[k] * (low * (0.25 + 0.75 * sun) + glow)) * ground)
    });
    Environment::new(w, h, pixels.collect())
}

impl Showcase {
    pub fn new(scale: Scale) -> Showcase {
        let mut made = Showcase {
            exhibits: scenes::all(),
            scale,
            ui: Some(Ui::new(UiLook::cinema(), scale)),
            nav: NavStack::new(0),
            world: None,
            studio: Arc::new(Environment::studio()),
            dusk: Arc::new(dusk()),
            hands: Hands::default(),
            size: [1.0; 2],
            current: 0,
            on: [true; Switch::ALL.len()],
            dial: 0.0,
            mode: 0,
            camera: Camera::default(),
            panel: true,
            time: 0.0,
            painted: Painted::default(),
            refusal: None,
            detail: 1.0,
            drawn_size: [1.0; 2],
            frame_ms: 0.0,
        };
        made.set(Switch::PathTracing, false);
        made.open(0);
        made
    }

    pub fn open(&mut self, index: usize) {
        let exhibit = &self.exhibits[index];
        self.camera = exhibit.camera;
        self.dial = exhibit.dial_start;
        let fog = exhibit.fog;
        self.current = index;
        self.detail = 1.0;
        self.set(Switch::Fog, fog);
        self.set(Switch::PathTracing, false);
    }

    pub fn set(&mut self, switch: Switch, on: bool) {
        self.on[switch as usize] = on;
    }

    pub fn is_on(&self, switch: Switch) -> bool {
        self.on[switch as usize]
    }

    pub fn exhibit(&self) -> &Exhibit {
        &self.exhibits[self.current]
    }

    fn narrow(&self) -> bool {
        self.scale.width_dp < NARROW_DP
    }

    pub fn panel_rect(&self) -> Rect {
        let [w, h] = self.size;
        let px = |dp: f32| self.scale.px(dp);
        match (self.panel, self.narrow()) {
            (false, _) => Rect::new(w - px(210.0), 0.0, px(210.0), px(130.0)),
            (true, true) => Rect::new(0.0, h * (1.0 - SHEET_SHARE), w, h * SHEET_SHARE),
            (true, false) => Rect::new(w - px(PANEL_DP), 0.0, px(PANEL_DP), h),
        }
    }

    fn hour(&self) -> f32 {
        5.0 + self.dial * 15.5
    }

    fn lighting(&self) -> Lighting {
        if self.exhibit().dial == Dial::HourOfDay {
            return Lighting::outdoor(self.hour());
        }
        let turn = if self.exhibit().dial == Dial::LightAngle {
            self.dial
        } else {
            0.62
        };
        let key = Light {
            azimuth: turn * TAU,
            elevation: 0.72,
            intensity: 0.8,
            spread: 0.06,
            ..Light::KEY
        };
        let fill = Light {
            azimuth: turn * TAU + 2.4,
            elevation: 0.4,
            intensity: 0.08,
            ..Light::FILL
        };
        Lighting {
            key,
            fill,
            ambient: 0.12,
            follow: false,
            ..Lighting::STUDIO
        }
    }

    pub fn viewer(&self) -> Viewer<Finish> {
        let exhibit = self.exhibit();
        let lighting = self.lighting();
        let map = match exhibit.sky {
            Sky::Studio => Some(&self.studio),
            Sky::Dusk => Some(&self.dusk),
            Sky::None => None,
        };
        let environment = map.map(|map| EnvironmentLight {
            backdrop: exhibit.backdrop,
            strength: if exhibit.backdrop { 1.0 } else { 0.7 },
            ..EnvironmentLight::new(map.clone())
        });
        let night = 1.0 - (sun_direction(self.hour())[2] * 2.5).clamp(0.0, 1.0);
        let cut = Cut {
            normal: CUT_NORMAL,
            offset: (self.dial * 2.0 - 1.0) * CUT_REACH,
        };
        let background = if exhibit.dial == Dial::HourOfDay {
            lighting.sky
        } else {
            exhibit.background
        };
        let effects = Effects {
            bloom: if self.is_on(Switch::Bloom) {
                exhibit.bloom
            } else {
                0.0
            },
            shadows: self.is_on(Switch::Shadows),
            occlusion: self.is_on(Switch::Occlusion),
            reflections: self.is_on(Switch::Reflections),
            ..Effects::default()
        };
        Viewer::new(exhibit.scene.clone(), self.framed())
            .style(Style {
                background,
                lighting,
                ..Style::default()
            })
            .environment(environment)
            .effects(effects)
            .mode(RenderMode::ALL[self.mode])
            .looks((exhibit.motion)(self.time))
            .cut((exhibit.dial == Dial::CutDepth).then_some(cut))
            .globals([[self.time, night, 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]])
            .line_scale((self.scale.factor / DP * self.detail).max(1.0))
            .trace(self.is_on(Switch::PathTracing).then_some(TRACE))
    }

    fn framed(&self) -> Camera {
        let [w, h] = self.size;
        let covered = if self.panel {
            self.panel_rect()
        } else {
            Rect::new(0.0, 0.0, 0.0, 0.0)
        };
        let push = if self.narrow() {
            Point {
                x: 0.0,
                y: -covered.h * 0.5,
            }
        } else {
            Point {
                x: -covered.w * 0.5,
                y: 0.0,
            }
        };
        let scene = &self.exhibit().scene;
        let size = Point { x: w, y: h };
        let sway = Camera {
            yaw: self.camera.yaw + 0.35 * (self.time * 0.22).sin(),
            ..self.camera
        };
        let mut camera = sway.panned(scene, size, push);
        let lowest = scene.radius * LOWEST_EYE;
        let grounded = self.exhibit().dial != Dial::CutDepth;
        while grounded && view(scene, &camera, size).eye[2] < lowest && camera.pitch < STEEPEST {
            let pitch = (camera.pitch + 0.02).min(STEEPEST);
            camera = Camera { pitch, ..sway }.panned(scene, size, push);
        }
        camera
    }

    pub fn moving(&self) -> bool {
        self.is_on(Switch::Motion) && !self.is_on(Switch::PathTracing)
    }

    pub fn animating(&self) -> bool {
        let tracing = self.painted.target > 0 && !self.painted.settled();
        self.moving() || tracing || self.ui.as_ref().is_some_and(Ui::needs_redraw)
    }

    fn turn(&mut self, dx: f32, dy: f32) {
        let per = 3.2 / self.size[0].min(self.size[1]).max(1.0);
        self.camera.yaw -= dx * per;
        self.camera.pitch = (self.camera.pitch + dy * per).clamp(0.04, STEEPEST);
    }

    fn zoom(&mut self, factor: f32) {
        self.camera.zoom = (self.camera.zoom * factor).clamp(0.4, 6.0);
    }

    fn slide(&mut self, delta: Point) {
        let size = Point {
            x: self.size[0],
            y: self.size[1],
        };
        self.camera = self
            .camera
            .panned(&self.exhibits[self.current].scene, size, delta);
    }

    fn touch(&mut self, id: u64, phase: TouchPhase, at: Point) {
        let slot = self.hands.fingers.iter().position(|(f, _)| *f == id);
        match (phase, slot) {
            (TouchPhase::Started, None) if !self.panel_rect().contains(at.x, at.y) => {
                self.hands.fingers.push((id, at))
            }
            (TouchPhase::Moved, Some(i)) => {
                let before = self.hands.fingers.clone();
                self.hands.fingers[i].1 = at;
                if let [_, _, ..] = before[..] {
                    let gap = |f: &[(u64, Point)]| {
                        (f[0].1.x - f[1].1.x).hypot(f[0].1.y - f[1].1.y).max(1.0)
                    };
                    let factor = gap(&self.hands.fingers) / gap(&before);
                    self.zoom(factor);
                } else {
                    self.turn(at.x - before[i].1.x, at.y - before[i].1.y);
                }
            }
            (TouchPhase::Ended | TouchPhase::Cancelled, Some(i)) => {
                self.hands.fingers.remove(i);
            }
            _ => {}
        }
    }

    fn typed(&mut self, text: &str) {
        match text {
            "h" => self.panel = !self.panel,
            "t" => self.set(Switch::PathTracing, !self.is_on(Switch::PathTracing)),
            "m" => self.set(Switch::Motion, !self.is_on(Switch::Motion)),
            "v" => self.mode = (self.mode + 1) % RenderMode::ALL.len(),
            "r" => self.camera = self.exhibit().camera,
            _ => {
                let index = text.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
                if let Some(index) = index.filter(|i| *i < self.exhibits.len()) {
                    self.open(index);
                }
            }
        }
    }

    fn handle(&mut self, event: &Event) {
        match event {
            Event::PointerMoved(at) => {
                let delta = Point {
                    x: at.x - self.hands.pointer.x,
                    y: at.y - self.hands.pointer.y,
                };
                self.hands.pointer = *at;
                if self.hands.turning {
                    self.turn(delta.x, delta.y);
                } else if self.hands.sliding {
                    self.slide(delta);
                }
            }
            Event::PointerButton { button, down } => {
                let at = self.hands.pointer;
                let outside = *down && !self.panel_rect().contains(at.x, at.y);
                match button {
                    Button::Left => self.hands.turning = outside,
                    Button::Right | Button::Middle => self.hands.sliding = outside,
                    _ => {}
                }
            }
            Event::Wheel { dy, lines, .. } => {
                let at = self.hands.pointer;
                if !self.panel_rect().contains(at.x, at.y) {
                    self.zoom((dy * if *lines { 0.1 } else { 0.002 }).exp());
                }
            }
            Event::Touch { id, phase, at } => self.touch(*id, *phase, *at),
            Event::Text(text) => self.typed(text),
            _ => {}
        }
    }

    fn apply(&mut self, r: &Responses) {
        if let Some(i) = (0..self.exhibits.len()).find(|i| r.acted(exhibit_id(*i))) {
            self.open(i);
        }
        for switch in Switch::ALL {
            if r.changed(switch.id()) {
                self.set(switch, r.value(switch.id()) > 0.5);
            }
        }
        if r.changed(dial_id()) {
            self.dial = r.value(dial_id());
        }
        if r.acted(view_id()) {
            self.mode = (self.mode + 1) % RenderMode::ALL.len();
        }
        if r.acted(hide_id()) {
            self.panel = !self.panel;
        }
    }

    pub fn status(&self) -> String {
        if let Some(refusal) = self.refusal {
            return format!("Not here: {refusal}");
        }
        if self.painted.target > 0 {
            return format!(
                "Traced {} of {} samples",
                self.painted.samples, self.painted.target
            );
        }
        let triangles = self.exhibit().scene.triangles();
        if self.detail < 1.0 {
            let percent = self.detail * 100.0;
            return format!("GPU memory is short: 3D drawn at {percent:.0}% size");
        }
        match self.frame_ms {
            ms if ms > 0.0 => format!("{triangles} triangles, {:.0} fps", 1000.0 / ms),
            _ => format!("{triangles} triangles"),
        }
    }

    fn dial_label(&self) -> String {
        match self.exhibit().dial {
            Dial::LightAngle => format!("Light angle {:.0}°", self.dial * 360.0),
            Dial::HourOfDay => {
                format!(
                    "Time {:02}:{:02}",
                    self.hour() as u32,
                    (self.hour().fract() * 60.0) as u32
                )
            }
            Dial::CutDepth => "Cut position".to_string(),
        }
    }

    fn build(&mut self, t: &mut Tree, r: &Responses, _: &Query) {
        self.apply(r);
        let narrow = self.narrow();
        if narrow {
            t.col().align(Align::Stretch);
        } else {
            t.row().align(Align::Stretch);
        }
        t.spacer();
        if !self.panel {
            t.col().pad(Space::Md);
            t.button(hide_id(), "Show");
            t.end();
            t.end();
            return;
        }
        let height = self.scale.height_dp * SHEET_SHARE;
        let panel = t.panel().gap(Space::Sm).align(Align::Stretch);
        if narrow {
            panel.h(height)
        } else {
            panel.w(PANEL_DP)
        };
        t.scroll(Id::new("panel")).flex(1.0).align(Align::Stretch);
        t.col().gap(Space::Sm).align(Align::Stretch);
        t.row().align(Align::Center).gap(Space::Sm);
        t.label(self.exhibit().name).role(Role::Title).flex(1.0);
        t.button(hide_id(), "Hide");
        t.end();
        t.label(self.exhibit().note).role(Role::Hint).dim();
        t.label(&self.status()).role(Role::Caption).dim();
        for first in (0..self.exhibits.len()).step_by(PER_ROW) {
            t.row().gap(Space::Xs).align(Align::Stretch);
            for i in first..(first + PER_ROW).min(self.exhibits.len()) {
                t.button(exhibit_id(i), self.exhibits[i].name)
                    .selected(i == self.current)
                    .flex(1.0);
            }
            t.end();
        }
        t.label(&self.dial_label());
        t.slider(dial_id(), self.dial, 0.0, 1.0, 0.01);
        for switch in Switch::ALL {
            t.row().align(Align::Center);
            t.label(switch.name()).flex(1.0);
            t.toggle(switch.id(), self.is_on(switch));
            t.end();
        }
        t.button(
            view_id(),
            &format!("View: {}", RenderMode::ALL[self.mode].name()),
        );
        t.end();
        t.end();
        t.end();
        t.end();
    }

    fn paint_world(&mut self, r: &mut Renderer) {
        let area = |s: [f32; 2]| s[0] * s[1];
        if area(self.size) < area(self.drawn_size) {
            self.detail = 1.0;
        }
        self.drawn_size = self.size;
        while !self.world_fits(r) && self.detail * DETAIL_STEP >= LEAST_DETAIL {
            self.detail *= DETAIL_STEP;
        }
    }

    fn world_fits(&mut self, r: &mut Renderer) -> bool {
        let viewer = self.viewer();
        let lighting = self.lighting();
        let sky = rgb(lighting.sky).map(|c| to_linear(c) * lighting.exposure);
        let fog = self.exhibit().scene.radius;
        let fog_on = self.is_on(Switch::Fog);
        let lens_on = self.is_on(Switch::Lens);
        let grain = if self.moving() {
            (self.time * 60.0).floor() % 997.0
        } else {
            0.0
        };
        let traced = self.is_on(Switch::PathTracing) || self.mode == RenderMode::Traversal as usize;
        let world = self.world.get_or_insert_with(|| World::new(r));
        let untraceable = traced && !world.renderer.traces();
        let tinted = match self.exhibits[self.current].dial {
            Dial::HourOfDay => sky,
            _ => rgb(self.exhibits[self.current].background).map(to_linear),
        };
        set(
            &world.fog,
            fog_on,
            &[
                [tinted[0], tinted[1], tinted[2], 0.16 / fog],
                [fog * 2.0, 1.2 / fog, 0.0, 0.0],
            ],
        );
        set(&world.lens, lens_on, &[[grain, 0.0, 0.0, 0.0]]);
        let size = self.size.map(|v| (v * self.detail).max(1.0) as u32);
        let resized = !world.screen.fits(size);
        if resized {
            r.set_video(None);
            world.screen.target = None;
            world.renderer.release();
            let device = &r.gpu.device;
            match guarded(device, || world.screen.resize(device, size)) {
                Ok(layer) => r.set_video(Some(layer)),
                Err(e) => {
                    world.screen.target = None;
                    self.painted = Painted::default();
                    self.refusal = Some(e);
                    return false;
                }
            }
        }
        let Some(target) = &world.screen.target else {
            return false;
        };
        self.refusal = viewer
            .unsupported()
            .or(untraceable.then_some("this GPU cannot run the path tracer"));
        let drawn = match self.refusal {
            Some(_) => viewer.trace(None).mode(RenderMode::Shaded),
            None => viewer,
        };
        match world.renderer.render(&drawn, target, size) {
            Ok(painted) => self.painted = painted,
            Err(e) => {
                self.painted = Painted::default();
                self.refusal = Some(e);
            }
        }
        let window = self.size.map(|v| v.max(1.0) as u32);
        self.refusal != Some(OUT_OF_MEMORY)
            && (!resized || Screen::leaves_room(&r.gpu.device, window))
    }

    pub fn release(&mut self) {
        if let Some(world) = &mut self.world {
            world.renderer.release();
        }
    }

    #[allow(dead_code)]
    pub fn add_stage(&mut self, stage: Box<dyn Stage>) {
        if let Some(world) = &mut self.world {
            world.renderer.stages_mut().display.push(stage);
        }
    }

    pub fn frame(
        &mut self,
        r: &mut Renderer,
        events: &[Event],
        dt: f32,
        w: f32,
        h: f32,
    ) -> Painter {
        self.size = [w, h];
        for event in events {
            self.handle(event);
        }
        if self.moving() {
            self.time += dt;
        }
        let mut ui = self
            .ui
            .take()
            .unwrap_or_else(|| Ui::new(UiLook::cinema(), self.scale));
        ui.scale = self.scale;
        let mut nav = self.nav.clone();
        ui.frame(
            &mut nav,
            events,
            dt,
            r,
            &mut |t: &mut Tree, res: &Responses, q: &Query| self.build(t, res, q),
        );
        self.nav = nav;
        self.paint_world(r);
        let mut p = Painter::new(w, h);
        p.snapshot_backdrop();
        ui.paint(&mut p);
        self.ui = Some(ui);
        p
    }

    #[allow(dead_code)]
    pub fn controls(&self) -> Vec<glass_bench::core::control::Control> {
        self.ui.as_ref().map_or(Vec::new(), Ui::controls)
    }

    pub fn timed(&mut self, ms: f32) {
        self.frame_ms = if self.frame_ms > 0.0 {
            self.frame_ms * 0.95 + ms * 0.05
        } else {
            ms
        };
    }

    pub fn still(&mut self, r: &mut Renderer, w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
        let (fw, fh) = (w as f32, h as f32);
        let frames = if self.is_on(Switch::PathTracing) {
            TRACE.samples / TRACE.per_frame + 2
        } else {
            4
        };
        let mut p = self.frame(r, &[], 0.0, fw, fh);
        for _ in 1..frames {
            p = self.frame(r, &[], 1.0 / 60.0, fw, fh);
        }
        r.render(&p)?;
        Ok(r.read_rgba()?.2)
    }
}
