use crate::view::View;
use crate::world::{Demo, Intent, World};
use glasswork::core::control::Control;
use glasswork::core::input::{Button, Event, KeyName, Mods, Point, TouchPhase};
use glasswork::core::keymap::{KeyMap, Mode, PadButton};
use glasswork::core::nav::NavStack;
use glasswork::core::scale::TOUCH_SLOP_DP;
use glasswork::ui::components::touch_stick;
use glasswork::widgets::{Align, Id, Look, Query, Responses, Role, Space, Tree, Ui};
use glasswork::{Painter, Rect, Renderer, Scale, Skin};
use glasswork_game::controls::{Controls, TouchStick};
use glasswork_game::glam::Vec2;
use glasswork_game::level::Level;

const DESIGN_HEIGHT_DP: f32 = 720.0;
const DESIGN_WIDTH_DP: f32 = 390.0;
const PHONE_DP: f32 = 600.0;
const STICK_DP: f32 = 64.0;
const EDGE_DP: f32 = 24.0;
const DRAG_PER_DP: f32 = 0.006;
const TURN_PER_SECOND: f32 = 1.8;
const WHEEL_STEP: f32 = 1.1;
const LONGEST_FRAME: f32 = 0.1;
const MOUSE: u64 = u64::MAX;
const PAD: usize = 0;
const TOUCH: usize = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Left,
    Right,
    Forward,
    Back,
    TurnLeft,
    TurnRight,
    TiltUp,
    TiltDown,
    Act,
    Camera,
    Reset,
    Leave,
}

pub fn key_map() -> KeyMap<Action> {
    let keys = [
        (KeyName::Char('a'), Action::Left),
        (KeyName::Left, Action::Left),
        (KeyName::Char('d'), Action::Right),
        (KeyName::Right, Action::Right),
        (KeyName::Char('w'), Action::Forward),
        (KeyName::Up, Action::Forward),
        (KeyName::Char('s'), Action::Back),
        (KeyName::Down, Action::Back),
        (KeyName::Char('q'), Action::TurnLeft),
        (KeyName::Char('e'), Action::TurnRight),
        (KeyName::PageUp, Action::TiltUp),
        (KeyName::PageDown, Action::TiltDown),
        (KeyName::Space, Action::Act),
        (KeyName::Char('c'), Action::Camera),
        (KeyName::Char('r'), Action::Reset),
    ];
    let pad = [
        (PadButton::DpadLeft, Action::Left),
        (PadButton::DpadRight, Action::Right),
        (PadButton::DpadUp, Action::Forward),
        (PadButton::DpadDown, Action::Back),
        (PadButton::ShoulderLeft, Action::TurnLeft),
        (PadButton::ShoulderRight, Action::TurnRight),
        (PadButton::South, Action::Act),
        (PadButton::North, Action::Camera),
        (PadButton::Select, Action::Reset),
        (PadButton::East, Action::Leave),
    ];
    let map = keys
        .into_iter()
        .fold(KeyMap::new(), |m, (k, a)| m.bind(k, Mode::Any, a));
    pad.into_iter()
        .fold(map, |m, (b, a)| m.bind(b, Mode::Any, a))
}

pub fn pick_id(demo: Demo) -> Id {
    Id::new("demo").index(demo as u32)
}

pub fn leave_id() -> Id {
    Id::new("leave")
}

pub fn camera_id() -> Id {
    Id::new("camera")
}

pub fn reset_id() -> Id {
    Id::new("reset")
}

pub fn act_id() -> Id {
    Id::new("act")
}

pub fn scale_for(w: f32, h: f32, density: f32) -> Scale {
    Scale::fit_touch(w, h, DESIGN_HEIGHT_DP, DESIGN_WIDTH_DP, density)
}

struct Finger {
    id: u64,
    from: Point,
    at: Point,
    dragged: bool,
}

#[derive(Default)]
struct Asked {
    open: Option<Demo>,
    leave: bool,
    camera: bool,
    reset: bool,
    act: bool,
}

pub struct App {
    pub controls: Controls<Action>,
    pub stick: TouchStick,
    pub world: Option<World>,
    pub problem: Option<String>,
    levels: [Level; 3],
    ui: Ui,
    nav: NavStack<Option<Demo>>,
    view: Option<View>,
    fingers: Vec<Finger>,
    pressed_ui: Vec<u64>,
    cursor: Point,
    touched: bool,
    size: [f32; 2],
    density: f32,
}

impl App {
    pub fn new(levels: [Level; 3]) -> App {
        App {
            controls: Controls::new(key_map()),
            stick: TouchStick::new(Vec2::ZERO, 1.0),
            world: None,
            problem: None,
            levels,
            ui: Ui::new(Look::cinema(), scale_for(1280.0, 720.0, 1.0)),
            nav: NavStack::new(None),
            view: None,
            fingers: Vec::new(),
            pressed_ui: Vec::new(),
            cursor: Point { x: 0.0, y: 0.0 },
            touched: false,
            size: [1280.0, 720.0],
            density: 1.0,
        }
    }

    pub fn set_density(&mut self, density: f32) {
        self.density = density;
    }

    pub fn open(&mut self, demo: Demo) {
        while self.nav.depth() > 1 {
            self.nav.reset_to_root();
        }
        self.nav.push(Some(demo));
        self.enter(Some(demo));
    }

    pub fn demo(&self) -> Option<Demo> {
        *self.nav.current()
    }

    pub fn controls_shown(&self) -> Vec<Control> {
        self.ui.controls()
    }

    pub fn touch_controls(&self) -> bool {
        self.touched || self.ui.scale.width_dp < PHONE_DP
    }

    pub fn let_go(&mut self) {
        self.controls.clear();
        self.stick.release();
        self.fingers.clear();
        self.pressed_ui.clear();
    }

    fn enter(&mut self, demo: Option<Demo>) {
        self.let_go();
        self.world = demo.map(|d| {
            log::info!("open demo {}", d.key());
            World::new(d, self.levels[d as usize].clone())
        });
    }

    fn over_ui(&self, at: Point) -> bool {
        self.ui
            .controls()
            .iter()
            .any(|c| c.rect.contains(at.x, at.y))
    }

    fn finger_down(&mut self, id: u64, at: Point) -> bool {
        if self.over_ui(at) {
            self.pressed_ui.push(id);
            return true;
        }
        self.fingers.push(Finger {
            id,
            from: at,
            at,
            dragged: false,
        });
        false
    }

    fn finger_moved(&mut self, id: u64, at: Point) {
        let factor = self.ui.scale.factor;
        let Some(finger) = self.fingers.iter_mut().find(|f| f.id == id) else {
            return;
        };
        let (dx, dy) = (at.x - finger.at.x, at.y - finger.at.y);
        finger.at = at;
        let away = (at.x - finger.from.x).hypot(at.y - finger.from.y);
        finger.dragged |= away > TOUCH_SLOP_DP * factor;
        if finger.dragged
            && let Some(world) = &mut self.world
        {
            let per_px = DRAG_PER_DP / factor;
            world.look(-dx * per_px, dy * per_px);
        }
    }

    fn finger_up(&mut self, id: u64, tapped: bool) {
        let Some(index) = self.fingers.iter().position(|f| f.id == id) else {
            return;
        };
        let finger = self.fingers.remove(index);
        let [w, h] = self.size;
        if tapped
            && !finger.dragged
            && let Some(world) = &mut self.world
        {
            let uv = Vec2::new(finger.at.x / w, finger.at.y / h);
            world.point(uv, w / h);
        }
    }

    fn route(&mut self, event: &Event) -> bool {
        match event {
            Event::Key { key, down, .. } => {
                if matches!(key, KeyName::Escape) {
                    return true;
                }
                self.controls.set(*key, *down);
                false
            }
            Event::PointerMoved(at) => {
                self.cursor = *at;
                self.finger_moved(MOUSE, *at);
                true
            }
            Event::PointerButton {
                button: Button::Left,
                down: true,
            } => self.finger_down(MOUSE, self.cursor),
            Event::PointerButton {
                button: Button::Left,
                down: false,
            } => {
                self.finger_up(MOUSE, true);
                let ours = self.pressed_ui.contains(&MOUSE);
                self.pressed_ui.retain(|i| *i != MOUSE);
                ours
            }
            Event::Wheel { dy, .. } => {
                if let Some(world) = &mut self.world {
                    world.zoom_by(if *dy > 0.0 {
                        1.0 / WHEEL_STEP
                    } else {
                        WHEEL_STEP
                    });
                }
                false
            }
            Event::Touch { id, phase, at } => {
                self.touched = true;
                let at_vec = Vec2::new(at.x, at.y);
                if !self.over_ui(*at) || *phase != TouchPhase::Started {
                    let held = self.stick.touch(*id, *phase, at_vec);
                    if held {
                        return false;
                    }
                }
                match phase {
                    TouchPhase::Started => self.finger_down(*id, *at),
                    TouchPhase::Moved => {
                        self.finger_moved(*id, *at);
                        self.pressed_ui.contains(id)
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        self.finger_up(*id, *phase == TouchPhase::Ended);
                        let ours = self.pressed_ui.contains(id);
                        self.pressed_ui.retain(|i| i != id);
                        ours
                    }
                }
            }
            _ => true,
        }
    }

    fn place_stick(&mut self) {
        let radius = STICK_DP * self.ui.scale.factor;
        let edge = EDGE_DP * self.ui.scale.factor;
        let center = Vec2::new(edge + radius, self.size[1] - edge - radius);
        self.stick.place(center, radius);
    }

    fn pad_in_menu(action: Action) -> Option<KeyName> {
        Some(match action {
            Action::Forward => KeyName::Up,
            Action::Back => KeyName::Down,
            Action::Left => KeyName::Left,
            Action::Right => KeyName::Right,
            Action::Act => KeyName::Enter,
            _ => return None,
        })
    }

    fn press(key: KeyName) -> [Event; 2] {
        [true, false].map(|down| Event::Key {
            key,
            down,
            mods: Mods::default(),
            repeat: false,
        })
    }

    pub fn frame(
        &mut self,
        r: &mut Renderer,
        events: &[Event],
        dt: f32,
        w: f32,
        h: f32,
    ) -> Painter {
        let dt = dt.clamp(0.0, LONGEST_FRAME);
        self.size = [w.max(1.0), h.max(1.0)];
        self.ui.scale = scale_for(w, h, self.density);
        self.place_stick();
        let mut for_ui = Vec::new();
        let playing = self.world.is_some();
        for event in events {
            if !playing || self.route(event) {
                for_ui.push(event.clone());
            }
        }
        let mut asked = Asked::default();
        for action in self.controls.take_pressed() {
            match (action, playing) {
                (Action::Leave, _) => for_ui.extend(Self::press(KeyName::Escape)),
                (Action::Camera, true) => asked.camera = true,
                (Action::Reset, true) => asked.reset = true,
                (Action::Act, true) => asked.act = true,
                (action, false) => {
                    for_ui.extend(Self::pad_in_menu(action).into_iter().flat_map(Self::press));
                }
                _ => {}
            }
        }
        let was = self.demo();
        self.draw_ui(r, &for_ui, dt, &mut asked);
        if asked.leave {
            self.nav.reset_to_root();
        }
        if let Some(demo) = asked.open {
            self.nav.push(Some(demo));
        }
        let now = self.demo();
        if now != was || asked.reset {
            self.enter(now);
            self.draw_ui(r, &[], 0.0, &mut Asked::default());
        }
        self.advance(&asked, dt);
        self.paint(r)
    }

    fn advance(&mut self, asked: &Asked, dt: f32) {
        let Some(world) = &mut self.world else {
            return;
        };
        if asked.camera {
            world.next_rig();
            log::info!("camera {}", world.rig.name());
        }
        self.controls.stick(TOUCH, self.stick.value());
        let c = &self.controls;
        let turn = c.axis(Action::TurnRight, Action::TurnLeft);
        let tilt = c.axis(Action::TiltUp, Action::TiltDown);
        let walk = c.vector(Action::Left, Action::Right, Action::Back, Action::Forward);
        let intent = Intent {
            walk,
            turn: Vec2::new(turn, tilt) * TURN_PER_SECOND * dt,
            act: asked.act,
        };
        let [w, h] = self.size;
        world.step(intent, dt, w / h);
    }

    pub fn look_stick(&mut self, value: Vec2, dt: f32) {
        if let Some(world) = &mut self.world {
            let turn = value * TURN_PER_SECOND * dt.clamp(0.0, LONGEST_FRAME);
            world.look(-turn.x, -turn.y);
        }
    }

    pub fn pad_slot() -> usize {
        PAD
    }

    fn draw_ui(&mut self, r: &mut Renderer, events: &[Event], dt: f32, asked: &mut Asked) {
        let screen = *self.nav.current();
        let rig = self.world.as_ref().map(|w| w.rig.name()).unwrap_or("");
        let problem = self.problem.as_deref();
        let touch = self.touch_controls();
        let narrow = self.ui.scale.width_dp < PHONE_DP;
        let mut build = |t: &mut Tree, res: &Responses, _: &Query| {
            t.col().gap(Space::Md).pad(Space::Lg).align(Align::Stretch);
            match screen {
                None => menu(t, res, asked),
                Some(demo) => hud(t, res, asked, demo, rig, touch, narrow),
            }
            if let Some(problem) = problem {
                t.label(problem).role(Role::Hint);
            }
            t.end();
        };
        self.ui.frame(&mut self.nav, events, dt, r, &mut build);
    }

    fn paint(&mut self, r: &mut Renderer) -> Painter {
        let [w, h] = self.size;
        let view = self.view.get_or_insert_with(|| View::new(r));
        let mut p = Painter::new(w, h);
        match &self.world {
            Some(world) => {
                if let Err(e) = view.paint(r, world, [w as u32, h as u32]) {
                    if self.problem.as_deref() != Some(e) {
                        log::error!("3D not drawn: {e}");
                    }
                    self.problem = Some(e.to_string());
                }
            }
            None => {
                view.hide(r);
                p.fill(Rect::new(0.0, 0.0, w, h), 0.0, self.ui.look.theme.ink);
            }
        }
        p.snapshot_backdrop();
        self.ui.paint(&mut p);
        if self.world.is_some() && self.touch_controls() {
            let pushed = self.stick.value();
            let skin = Skin::new(self.ui.look.theme);
            touch_stick(
                &mut p,
                &skin,
                (self.stick.center.x, self.stick.center.y),
                self.stick.radius,
                (pushed.x, pushed.y),
            );
        }
        p
    }

    pub fn animating(&self) -> bool {
        self.world.is_some() || self.ui.needs_redraw()
    }
}

fn menu(t: &mut Tree, res: &Responses, asked: &mut Asked) {
    t.spacer();
    t.label("Games")
        .role(Role::Title)
        .align_self(Align::Center, Align::Center);
    for demo in Demo::ALL {
        if res.acted(pick_id(demo)) {
            asked.open = Some(demo);
        }
        t.button(pick_id(demo), demo.title())
            .align_self(Align::Center, Align::Center);
    }
    t.spacer();
}

fn hud(
    t: &mut Tree,
    res: &Responses,
    asked: &mut Asked,
    demo: Demo,
    rig: &str,
    touch: bool,
    narrow: bool,
) {
    asked.leave |= res.acted(leave_id());
    asked.camera |= res.acted(camera_id());
    asked.reset |= res.acted(reset_id());
    asked.act |= res.acted(act_id());
    t.row().gap(Space::Sm);
    t.button(leave_id(), "Menu");
    t.spacer();
    if !narrow {
        t.button(camera_id(), rig);
        t.button(reset_id(), "Reset");
    }
    t.end();
    if narrow {
        for (id, label) in [(camera_id(), rig), (reset_id(), "Reset")] {
            t.row();
            t.spacer();
            t.button(id, label);
            t.end();
        }
    }
    t.spacer();
    if let Some(label) = demo.action() {
        t.row();
        t.spacer();
        t.button(act_id(), label);
        t.end();
    }
    if !touch {
        let hint = match demo {
            Demo::Walk => "WASD walk, Space jump, C camera, drag to look, wheel zoom, Esc menu",
            Demo::Sandbox => "Click or Space to throw, drag to look, C camera, R reset, Esc menu",
            Demo::Map => "Click the ground or use WASD, C camera, wheel zoom, Esc menu",
        };
        t.label(hint).role(Role::Hint);
    }
}
