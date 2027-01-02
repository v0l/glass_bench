use crate::bot::Bot;
use crate::course::Course;
use crate::kit::{Assets, ICONS};
use crate::view::{HeroPlay, View};
use crate::world::{HEARTS, Happened, Intent, Outcome, World};
use anyhow::Result;
use glasswork::core::control::Control;
use glasswork::core::input::{Button, Event, KeyName, Mods, Point, TouchPhase};
use glasswork::core::keymap::{KeyMap, Mode, PadButton};
use glasswork::core::nav::NavStack;
use glasswork::render::{TextAlign, TextureId};
use glasswork::ui::components::touch_stick;
use glasswork::ui::look::Surface;
use glasswork::ui::parts::PartStyle;
use glasswork::widgets::{
    Align, Id, Look, Media, Query, Responses, Role, Space, Tree, Ui, replay_ops_with,
};
use glasswork::{Color, Painter, Rect, Renderer, Scale, Skin, TextStyle};
use glasswork_game::audio::{Audio, Sound};
use glasswork_game::controls::{Controls, TouchStick};
use glasswork_game::glam::Vec2;
use glasswork_game::store::Store;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const TITLE: &str = "Island Hop";
const DESIGN_HEIGHT_DP: f32 = 900.0;
const DESIGN_WIDTH_DP: f32 = 480.0;
const SMALLER: f32 = 0.8;
const PHONE_DP: f32 = 760.0;
const STICK_DP: f32 = 88.0;
const JUMP_DP: f32 = 72.0;
const EDGE_DP: f32 = 32.0;
const DRAG_PER_DP: f32 = 0.006;
const TURN_PER_SECOND: f32 = 2.4;
const LONGEST_FRAME: f32 = 0.1;
const NOTE_SECONDS: f32 = 1.4;
const HINT_SECONDS: f32 = 7.0;
const RESULT_AFTER: f32 = 1.3;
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
    Jump,
    Camera,
    Restart,
    Pause,
    Leave,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    Course(usize),
    Paused(usize),
}

impl Screen {
    pub fn course(self) -> Option<usize> {
        match self {
            Screen::Title => None,
            Screen::Course(i) | Screen::Paused(i) => Some(i),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Best {
    pub seconds: f32,
    pub stars: [bool; 3],
}

pub fn best_key(name: &str) -> String {
    format!("best:{name}")
}

pub fn unlocked_key() -> &'static str {
    "unlocked"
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
        (KeyName::Space, Action::Jump),
        (KeyName::Char('c'), Action::Camera),
        (KeyName::Char('r'), Action::Restart),
        (KeyName::Char('p'), Action::Pause),
        (KeyName::Escape, Action::Pause),
    ];
    let pad = [
        (PadButton::DpadLeft, Action::Left),
        (PadButton::DpadRight, Action::Right),
        (PadButton::DpadUp, Action::Forward),
        (PadButton::DpadDown, Action::Back),
        (PadButton::ShoulderLeft, Action::TurnLeft),
        (PadButton::ShoulderRight, Action::TurnRight),
        (PadButton::South, Action::Jump),
        (PadButton::North, Action::Camera),
        (PadButton::Select, Action::Restart),
        (PadButton::Start, Action::Pause),
        (PadButton::East, Action::Leave),
    ];
    let map = keys
        .into_iter()
        .fold(KeyMap::new(), |m, (k, a)| m.bind(k, Mode::Any, a));
    pad.into_iter()
        .fold(map, |m, (b, a)| m.bind(b, Mode::Any, a))
}

pub fn course_id(course: usize) -> Id {
    Id::new("course").index(course as u32)
}

pub fn pause_id() -> Id {
    Id::new("pause")
}

pub fn resume_id() -> Id {
    Id::new("resume")
}

pub fn restart_id() -> Id {
    Id::new("restart")
}

pub fn next_id() -> Id {
    Id::new("next")
}

pub fn camera_id() -> Id {
    Id::new("camera")
}

pub fn leave_id() -> Id {
    Id::new("leave")
}

pub fn scale_for(w: f32, h: f32, density: f32) -> Scale {
    Scale::fit_touch(w, h, DESIGN_HEIGHT_DP, DESIGN_WIDTH_DP, density * SMALLER)
}

pub fn time_text(seconds: f32) -> String {
    let tenths = (seconds.max(0.0) * 10.0) as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

fn look() -> Look {
    let mut look = Look::cinema();
    let dark = look.theme.ink.alpha(0.72);
    look.theme.parts.set(
        "plate",
        PartStyle {
            fill: Some(dark),
            radius: Some(24.0),
            ..PartStyle::default()
        },
    );
    let square = |side: f32| PartStyle {
        width: Some(side),
        height: Some(side),
        ..PartStyle::default()
    };
    look.theme.parts.set("icon", square(36.0));
    look.theme.parts.set("star", square(76.0));
    look
}

#[derive(Default)]
struct Icons(BTreeMap<&'static str, TextureId>);

impl Icons {
    fn clear(&mut self, r: &mut Renderer) {
        for texture in std::mem::take(&mut self.0).into_values() {
            r.remove_texture(texture);
        }
    }

    fn load(&mut self, r: &mut Renderer, assets: &Assets) -> Result<()> {
        for &(name, file) in ICONS {
            if !self.0.contains_key(name) {
                let (w, h, rgba) = assets.texture(file)?;
                self.0.insert(name, r.create_texture(w, h, &rgba));
            }
        }
        Ok(())
    }
}

impl Media for Icons {
    fn picture(&mut self, p: &mut Painter, source: &str, rect: Rect, _: f32, _: Color) {
        let (name, lit) = match source.strip_suffix("_off") {
            Some(name) => (name, false),
            None => (source, true),
        };
        if let Some(texture) = self.0.get(name) {
            let tint = if lit {
                Color::WHITE
            } else {
                Color::new(0.08, 0.1, 0.14, 0.55)
            };
            p.image(*texture, rect, 0.0, Rect::new(0.18, 0.18, 0.64, 0.64), tint);
        }
    }

    fn svg(&mut self, _: &mut Painter, _: &str, _: Rect, _: f32, _: Color) {}
}

struct Finger {
    id: u64,
    at: Point,
}

#[derive(Default)]
struct Asked {
    open: Option<usize>,
    pause: bool,
    resume: bool,
    restart: bool,
    camera: bool,
    leave: bool,
    jump: bool,
}

pub struct App {
    pub controls: Controls<Action>,
    pub world: World,
    pub audio: Audio,
    pub sounds: Vec<Sound>,
    pub music_started: bool,
    pub problem: Option<String>,
    pub best: Vec<Option<Best>>,
    store: Option<Store>,
    pub bot: Option<Bot>,
    courses: Vec<Course>,
    shown: usize,
    round: u64,
    stick: TouchStick,
    jump: TouchStick,
    ui: Ui,
    nav: NavStack<Screen>,
    view: Option<View>,
    view_failed: bool,
    assets: Option<Assets>,
    icons: Icons,
    note: Option<(String, f32)>,
    fingers: Vec<Finger>,
    pressed_ui: Vec<u64>,
    cursor: Point,
    touched: bool,
    size: [f32; 2],
    density: f32,
}

impl App {
    pub fn new(courses: Vec<Course>) -> Result<App> {
        Self::with_store(courses, None)
    }

    pub fn with_store(courses: Vec<Course>, store: Option<Store>) -> Result<App> {
        let mut best = vec![None; courses.len()];
        if let Some(store) = &store {
            for (i, course) in courses.iter().enumerate() {
                match store.get::<Best>(&best_key(&course.name)) {
                    Ok(Some(record)) => best[i] = Some(record),
                    Ok(None) => {}
                    Err(e) => {
                        log::warn!("could not load best for {}: {e}", course.name);
                    }
                }
            }
        }
        let first = courses
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no courses"))?;
        let mut world = World::new(first);
        world.showing = true;
        Ok(App {
            controls: Controls::new(key_map()),
            world,
            audio: Audio::new(),
            sounds: Vec::new(),
            music_started: false,
            problem: None,
            best,
            store,
            bot: None,
            courses,
            shown: 0,
            round: 0,
            stick: TouchStick::new(Vec2::ZERO, 1.0),
            jump: TouchStick::new(Vec2::ZERO, 1.0),
            ui: Ui::new(look(), scale_for(1280.0, 720.0, 1.0)),
            nav: NavStack::new(Screen::Title),
            view: None,
            view_failed: false,
            assets: None,
            icons: Icons::default(),
            note: None,
            fingers: Vec::new(),
            pressed_ui: Vec::new(),
            cursor: Point { x: 0.0, y: 0.0 },
            touched: false,
            size: [1280.0, 720.0],
            density: 1.0,
        })
    }

    pub fn set_density(&mut self, density: f32) {
        self.density = density;
    }

    pub fn hero_play(&self) -> HeroPlay {
        self.view.as_ref().map(View::hero).unwrap_or_default()
    }

    pub fn screen(&self) -> Screen {
        *self.nav.current()
    }

    pub fn unlocked(&self) -> usize {
        match &self.store {
            None => self.best.len(),
            Some(store) => store
                .get::<u32>(unlocked_key())
                .ok()
                .flatten()
                .map(|n| n as usize)
                .unwrap_or_else(|| {
                    self.best
                        .iter()
                        .position(|b| b.is_none())
                        .unwrap_or(self.best.len())
                })
                .max(1),
        }
    }

    pub fn open(&mut self, course: usize) {
        if course >= self.unlocked() {
            return;
        }
        self.nav.reset_to_root();
        self.nav.push(Screen::Course(course));
        self.enter(course, false);
        if !self.music_started {
            self.audio.start_music();
            self.music_started = true;
        }
    }

    pub fn play_by_itself(&mut self) {
        self.bot = Some(Bot::new(&self.world, true));
    }

    pub fn controls_shown(&self) -> Vec<Control> {
        self.ui.controls()
    }

    pub fn touch_controls(&self) -> bool {
        self.touched || self.narrow()
    }

    fn narrow(&self) -> bool {
        self.ui.scale.width_dp < PHONE_DP
    }

    fn playing(&self) -> bool {
        matches!(self.screen(), Screen::Course(_)) && self.world.playing()
    }

    pub fn let_go(&mut self) {
        self.controls.clear();
        self.stick.release();
        self.jump.release();
        self.fingers.clear();
        self.pressed_ui.clear();
    }

    fn enter(&mut self, course: usize, showing: bool) {
        self.let_go();
        self.shown = course;
        self.round += 1;
        self.note = None;
        self.world = World::new(self.courses[course].clone());
        self.world.showing = showing;
        if self.bot.is_some() {
            self.play_by_itself();
        }
        if !showing {
            log::info!("start course {} {}", course + 1, self.world.course.name);
        }
    }

    fn over_ui(&self, at: Point) -> bool {
        self.ui
            .controls()
            .iter()
            .any(|c| c.rect.contains(at.x, at.y))
    }

    fn finger_moved(&mut self, id: u64, at: Point) {
        let per_px = DRAG_PER_DP / self.ui.scale.factor;
        if let Some(finger) = self.fingers.iter_mut().find(|f| f.id == id) {
            let (dx, dy) = (at.x - finger.at.x, at.y - finger.at.y);
            finger.at = at;
            self.world.look(-dx * per_px, dy * per_px);
        }
    }

    fn finger_down(&mut self, id: u64, at: Point) -> bool {
        if self.over_ui(at) {
            self.pressed_ui.push(id);
            return true;
        }
        self.fingers.push(Finger { id, at });
        false
    }

    fn finger_up(&mut self, id: u64) -> bool {
        self.fingers.retain(|f| f.id != id);
        let ours = self.pressed_ui.contains(&id);
        self.pressed_ui.retain(|i| *i != id);
        ours
    }

    fn route(&mut self, event: &Event) -> bool {
        match event {
            Event::Key { key, down, .. } => {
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
                down,
            } => {
                if *down {
                    self.finger_down(MOUSE, self.cursor)
                } else {
                    self.finger_up(MOUSE)
                }
            }
            Event::Touch { id, phase, at } => self.touch(*id, *phase, *at),
            _ => true,
        }
    }

    fn touch(&mut self, id: u64, phase: TouchPhase, at: Point) -> bool {
        self.touched = true;
        let place = Vec2::new(at.x, at.y);
        if phase != TouchPhase::Started || !self.over_ui(at) {
            if self.jump.touch(id, phase, place) {
                let down = matches!(phase, TouchPhase::Started | TouchPhase::Moved);
                self.controls.set(PadButton::South, down);
                return false;
            }
            if self.stick.touch(id, phase, place) {
                return false;
            }
        }
        match phase {
            TouchPhase::Started => self.finger_down(id, at),
            TouchPhase::Moved => {
                self.finger_moved(id, at);
                self.pressed_ui.contains(&id)
            }
            TouchPhase::Ended | TouchPhase::Cancelled => self.finger_up(id),
        }
    }

    fn place_touch(&mut self) {
        let factor = self.ui.scale.factor;
        let [w, h] = self.size;
        let edge = EDGE_DP * factor;
        let stick = STICK_DP * factor;
        let jump = JUMP_DP * factor;
        self.stick
            .place(Vec2::new(edge + stick, h - edge - stick), stick);
        self.jump
            .place(Vec2::new(w - edge - jump, h - edge - stick), jump);
    }

    fn in_menu(action: Action) -> Option<KeyName> {
        Some(match action {
            Action::Forward => KeyName::Up,
            Action::Back => KeyName::Down,
            Action::Left => KeyName::Left,
            Action::Right => KeyName::Right,
            Action::Jump => KeyName::Enter,
            Action::Leave | Action::Pause => KeyName::Escape,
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
        self.place_touch();
        let playing = self.playing();
        let mut for_ui = Vec::new();
        for event in events {
            if let Event::Touch { .. } = event {
                self.touched = true;
            }
            if !playing || self.route(event) {
                for_ui.push(event.clone());
            }
        }
        let mut asked = Asked::default();
        for action in self.controls.take_pressed() {
            match action {
                Action::Jump if playing => asked.jump = true,
                Action::Camera if playing => asked.camera = true,
                Action::Restart if playing => asked.restart = true,
                Action::Pause if playing => asked.pause = true,
                _ if playing => {}
                action => {
                    for_ui.extend(Self::in_menu(action).into_iter().flat_map(Self::press));
                }
            }
        }
        let was = self.screen();
        self.draw_ui(r, &for_ui, dt, &mut asked);
        self.go(was, &asked, r);
        self.advance(&asked, dt);
        self.paint(r, dt)
    }

    fn go(&mut self, was: Screen, asked: &Asked, r: &mut Renderer) {
        if asked.leave {
            self.nav.reset_to_root();
        }
        if asked.resume {
            self.nav.pop();
        }
        if let (true, Screen::Course(course)) = (asked.pause, self.screen()) {
            self.nav.push(Screen::Paused(course));
            self.let_go();
        }
        if let Some(course) = asked.open.filter(|c| *c < self.unlocked()) {
            self.nav.reset_to_root();
            self.nav.push(Screen::Course(course));
        }
        if asked.restart {
            while matches!(self.screen(), Screen::Paused(_)) {
                self.nav.pop();
            }
        }
        if asked.camera {
            self.world.next_view();
            self.tell(self.world.view.name().to_string());
        }
        let now = self.screen();
        match now.course() {
            Some(course) if asked.restart || now.course() != was.course() => {
                self.enter(course, false);
            }
            None if was != Screen::Title => self.enter(self.shown, true),
            None => {
                let focus = self.ui.focus();
                let looked = (0..self.courses.len()).find(|i| focus == Some(course_id(*i)));
                if let Some(course) = looked.filter(|c| *c != self.shown) {
                    self.enter(course, true);
                }
            }
            _ => {}
        }
        if now != was || asked.restart {
            self.draw_ui(r, &[], 0.0, &mut Asked::default());
        }
    }

    fn tell(&mut self, note: String) {
        self.note = Some((note, NOTE_SECONDS));
    }

    fn advance(&mut self, asked: &Asked, dt: f32) {
        if matches!(self.screen(), Screen::Paused(_)) {
            return;
        }
        if let Some((_, left)) = &mut self.note {
            *left -= dt;
        }
        self.note = self.note.take().filter(|(_, left)| *left > 0.0);
        self.controls.stick(TOUCH, self.stick.value());
        let c = &self.controls;
        let [w, h] = self.size;
        let mut intent = match &mut self.bot {
            _ if self.world.showing => Intent::default(),
            Some(bot) => bot.intent(&self.world),
            None => Intent {
                walk: c.vector(Action::Left, Action::Right, Action::Back, Action::Forward),
                turn: Vec2::ZERO,
                jump: asked.jump,
                hold: c.held(Action::Jump),
            },
        };
        intent.turn = Vec2::new(
            c.axis(Action::TurnRight, Action::TurnLeft),
            c.axis(Action::TiltUp, Action::TiltDown),
        ) * TURN_PER_SECOND
            * dt;
        self.world.step(intent, dt, w / h);
        self.audio.tick(dt);
        if self.playing() && self.world.grounded() && self.world.pace() > 1.5 {
            self.sound(Sound::Rolling);
        }
        for event in std::mem::take(&mut self.world.happened) {
            self.happened(event);
        }
    }

    fn sound(&mut self, sound: Sound) {
        self.sounds.push(sound);
        self.audio.play(sound);
    }

    fn happened(&mut self, event: Happened) {
        let w = &self.world;
        if !w.showing && !matches!(event, Happened::Landed | Happened::Jumped) {
            log::info!(
                "{:.2} s {event:?} at {:.1} hearts {} coins {} jewels {}",
                w.clock,
                w.feet(),
                w.hearts,
                w.coins_taken(),
                w.jewels_taken()
            );
        }
        match event {
            Happened::Jumped => self.sound(Sound::Jump),
            Happened::Coin => self.sound(Sound::Pickup),
            Happened::Jewel => {
                let left = w.jewels.len() - w.jewels_taken();
                self.sound(Sound::Pickup);
                self.tell(match left {
                    0 => "Every jewel found!".into(),
                    left => format!("Jewel! {left} to go"),
                });
            }
            Happened::Fell if w.playing() => {
                self.sound(Sound::Hurt);
                self.tell("Splash!".into())
            }
            Happened::Checkpoint => {
                self.sound(Sound::Checkpoint);
                self.tell("Checkpoint!".into())
            }
            Happened::Bounced => self.sound(Sound::Bumper),
            Happened::Stomped => self.sound(Sound::Stomp),
            Happened::Hurt => self.sound(Sound::Hurt),
            Happened::Fell => self.sound(Sound::Hurt),
            Happened::Won => {
                let (seconds, stars) = (w.clock, w.stars());
                self.sound(Sound::Finish);
                self.controls.clear();
                let old = self.best[self.shown];
                self.best[self.shown] = Some(Best {
                    seconds: old.map_or(seconds, |b| b.seconds.min(seconds)),
                    stars: std::array::from_fn(|i| stars[i] || old.is_some_and(|b| b.stars[i])),
                });
                if let Some(store) = &mut self.store
                    && let Some(record) = self.best[self.shown]
                {
                    if let Err(e) = store.set(&best_key(&self.courses[self.shown].name), &record) {
                        log::error!(
                            "could not save best for {}: {e}",
                            self.courses[self.shown].name
                        );
                    }
                    let unlocked = self
                        .best
                        .iter()
                        .position(|b| b.is_none())
                        .unwrap_or(self.best.len())
                        .max(self.shown + 1)
                        .min(self.courses.len()) as u32;
                    if let Err(e) = store.set(unlocked_key(), &unlocked) {
                        log::error!("could not save unlock state: {e}");
                    }
                }
            }
            _ => {}
        }
    }

    pub fn look_stick(&mut self, value: Vec2, dt: f32) {
        if self.playing() {
            let turn = value * TURN_PER_SECOND * dt.clamp(0.0, LONGEST_FRAME);
            self.world.look(-turn.x, -turn.y);
        }
    }

    pub fn pad_slot() -> usize {
        PAD
    }

    fn draw_ui(&mut self, r: &mut Renderer, events: &[Event], dt: f32, asked: &mut Asked) {
        let screen = self.screen();
        let narrow = self.narrow();
        let touch = self.touch_controls();
        let world = &self.world;
        let courses = &self.courses;
        let best = &self.best;
        let note = self.note.as_ref().map(|(n, _)| n.as_str());
        let problem = self.problem.as_deref();
        let unlocked = self.unlocked();
        let mut build = |t: &mut Tree, res: &Responses, _: &Query| {
            asked.pause |= res.acted(pause_id());
            asked.resume |= res.acted(resume_id());
            asked.restart |= res.acted(restart_id());
            asked.camera |= res.acted(camera_id());
            asked.leave |= res.acted(leave_id());
            t.col().gap(Space::Sm).pad(Space::Md).align(Align::Stretch);
            match screen {
                Screen::Title => {
                    title(t, res, asked, courses, best, narrow, unlocked);
                }
                Screen::Paused(_) => paused(t),
                Screen::Course(course) if world.playing() => {
                    hud(t, world, narrow);
                    if let Some(note) = note {
                        banner(t, note);
                    } else if world.clock < HINT_SECONDS && course == 0 && !touch {
                        banner(t, "WASD to run. Space to jump, twice for a second jump.");
                    }
                    t.spacer();
                }
                Screen::Course(course) => {
                    if world.since_end > RESULT_AFTER {
                        let next = (course + 1 < courses.len()).then_some(course + 1);
                        if next.is_some() && res.acted(next_id()) {
                            asked.open = next;
                        }
                        result(t, world, best[course], next.is_some());
                    }
                }
            }
            if let Some(problem) = problem {
                t.label(problem).role(Role::Hint);
            }
            t.end();
        };
        self.ui.frame(&mut self.nav, events, dt, r, &mut build);
    }

    fn fail(&mut self, what: String) {
        if self.problem.as_deref() != Some(&what) {
            log::error!("{what}");
        }
        self.problem = Some(what);
    }

    pub fn use_assets(&mut self, assets: Assets) {
        self.assets = Some(assets);
    }

    fn reload(&mut self, r: &mut Renderer) {
        self.icons.clear(r);
        self.view_failed = false;
        let reloaded = match (&mut self.view, &self.assets) {
            (Some(view), Some(assets)) => view.reload(assets),
            _ => Ok(()),
        };
        if let Err(e) = reloaded {
            self.fail(format!("assets not reloaded: {e:#}"));
        }
    }

    fn paint(&mut self, r: &mut Renderer, dt: f32) -> Painter {
        let [w, h] = self.size;
        let mut p = Painter::new(w, h);
        if self.assets.as_mut().is_some_and(Assets::changed) {
            self.reload(r);
        }
        if self.assets.is_none() {
            match Assets::open(None) {
                Ok(assets) => self.assets = Some(assets),
                Err(e) => self.fail(format!("assets not opened: {e:#}")),
            }
        }
        if let Some(assets) = &self.assets
            && let Err(e) = self.icons.load(r, assets)
        {
            self.fail(format!("icons not loaded: {e:#}"));
        }
        if self.view.is_none()
            && !self.view_failed
            && let Some(assets) = &self.assets
        {
            match View::new(r, assets) {
                Ok(view) => self.view = Some(view),
                Err(e) => {
                    self.view_failed = true;
                    self.fail(format!("models not loaded: {e:#}"));
                }
            }
        }
        let still = matches!(self.screen(), Screen::Paused(_));
        let dt = if still { 0.0 } else { dt };
        let drawn = self
            .view
            .as_mut()
            .map(|v| v.paint(r, &self.world, self.round, dt, [w as u32, h as u32]));
        if let Some(Err(e)) = drawn {
            self.fail(format!("3D not drawn: {e}"));
        }
        p.snapshot_backdrop();
        self.ui.paint_ops();
        replay_ops_with(
            &self.ui.ops,
            &self.ui.ops_text,
            &mut p,
            self.ui.scale.factor,
            &mut self.icons,
        );
        if self.playing() && self.touch_controls() {
            self.paint_touch(&mut p);
        }
        p
    }

    fn paint_touch(&self, p: &mut Painter) {
        let skin = Skin::new(self.ui.look.theme);
        let pushed = self.stick.value();
        let spot = |s: &TouchStick| (s.center.x, s.center.y);
        touch_stick(
            p,
            &skin,
            spot(&self.stick),
            self.stick.radius,
            (pushed.x, pushed.y),
        );
        let (x, y) = spot(&self.jump);
        let r = self.jump.radius;
        let disc = Rect::new(x - r, y - r, r * 2.0, r * 2.0);
        let held = self.controls.held(Action::Jump);
        p.fill(disc, r, skin.paper(if held { 0.6 } else { 0.35 }));
        p.ring(disc, r, 2.0 * self.ui.scale.factor, skin.paper(0.8));
        let types = &skin.theme.type_scale;
        let size = types.button * self.ui.scale.factor * 0.8;
        let style = TextStyle::new(size, types.bold, skin.theme.ink)
            .width(disc.w)
            .align(TextAlign::Center);
        p.text(disc.x, y - size * types.line_height * 0.5, "Jump", style);
    }

    pub fn animating(&self) -> bool {
        !matches!(self.screen(), Screen::Paused(_)) || self.ui.needs_redraw()
    }
}

fn middle(b: glasswork::widgets::tree::B<'_>) {
    b.align_self(Align::Center, Align::Center);
}

fn stars(t: &mut Tree, lit: [bool; 3], part: &str) {
    t.row().gap(Space::Xs).align(Align::Center);
    for lit in lit {
        t.picture(part, Some(if lit { "star" } else { "star_off" }));
    }
    t.end();
}

fn title(
    t: &mut Tree,
    res: &Responses,
    asked: &mut Asked,
    courses: &[Course],
    best: &[Option<Best>],
    narrow: bool,
    unlocked: usize,
) {
    t.col()
        .part("plate")
        .pad_xy(Space::Lg, Space::Sm)
        .align_self(Align::Center, Align::Center);
    middle(t.label(TITLE).role(Role::Display));
    middle(t.label("Reach the star on every island").role(Role::Hint));
    t.end();
    t.spacer();
    if narrow {
        t.col().gap(Space::Sm).align(Align::Stretch);
    } else {
        t.row().gap(Space::Sm).align(Align::Stretch);
    }
    for (i, course) in courses.iter().enumerate() {
        if res.acted(course_id(i)) {
            asked.open = Some(i);
        }
        let done = best[i];
        let locked = i >= unlocked.max(1);
        let card = t.card(course_id(i)).gap(Space::Xs).part("plate");
        let card = if locked { card.disabled(true) } else { card };
        let card = if narrow { card } else { card.flex(1.0) };
        if i == 0 {
            card.default_focus();
        }
        let name = format!("{} {}", i + 1, course.name);
        let record = if locked {
            "Locked".to_string()
        } else {
            done.map_or("Not finished yet".to_string(), |b| {
                format!("Best {}", time_text(b.seconds))
            })
        };
        let lit = done.map_or([false; 3], |b| b.stars);
        if narrow {
            t.row().gap(Space::Sm).align(Align::Center);
            t.label(&name).flex(1.0);
            stars(t, lit, "icon");
            t.end();
        } else {
            t.label(&name);
            stars(t, lit, "icon");
            t.label(&record).role(Role::Hint).dim();
        }
        t.end();
    }
    t.end();
}

fn banner(t: &mut Tree, text: &str) {
    t.col()
        .part("plate")
        .pad_xy(Space::Md, Space::Sm)
        .align_self(Align::Center, Align::Center);
    t.label(text);
    t.end();
}

fn count(t: &mut Tree, icon: &str, have: usize, of: usize) {
    for i in 0..of {
        let source = if i < have {
            icon.to_string()
        } else {
            format!("{icon}_off")
        };
        t.picture("icon", Some(&source));
    }
}

fn hud(t: &mut Tree, world: &World, narrow: bool) {
    let coins = format!("{}/{}", world.coins_taken(), world.coins.len());
    let clock = time_text(world.clock);
    let plate = |t: &mut Tree| {
        t.col().part("plate").pad_xy(Space::Md, Space::Sm);
        t.row().gap(Space::Xs).align(Align::Center);
    };
    let shut = |t: &mut Tree| {
        t.end();
        t.end();
    };
    t.row().gap(Space::Sm).align(Align::Center);
    plate(t);
    count(t, "heart", world.hearts as usize, HEARTS as usize);
    shut(t);
    if !narrow {
        plate(t);
        count(t, "jewel", world.jewels_taken(), world.jewels.len());
        shut(t);
        plate(t);
        t.picture("icon", Some("coin"));
        t.label(&coins);
        shut(t);
        t.spacer();
        plate(t);
        t.label(&clock);
        shut(t);
        t.button(camera_id(), "Camera").surface(Surface::Panel);
    } else {
        t.spacer();
    }
    t.button(pause_id(), "Pause").surface(Surface::Panel);
    t.end();
    if narrow {
        t.row().gap(Space::Sm).align(Align::Center);
        plate(t);
        count(t, "jewel", world.jewels_taken(), world.jewels.len());
        t.picture("icon", Some("coin"));
        t.label(&coins);
        shut(t);
        t.spacer();
        plate(t);
        t.label(&clock);
        shut(t);
        t.end();
    }
}

fn dialog<'a>(t: &'a mut Tree, heading: &str) -> &'a mut Tree {
    t.spacer();
    t.col()
        .part("plate")
        .gap(Space::Sm)
        .pad(Space::Lg)
        .align(Align::Stretch)
        .align_self(Align::Center, Align::Center);
    middle(t.label(heading).role(Role::Title));
    t
}

fn paused(t: &mut Tree) {
    let t = dialog(t, "Paused");
    t.button(resume_id(), "Resume").default_focus();
    t.button(restart_id(), "Start again");
    t.button(camera_id(), "Change camera");
    t.button(leave_id(), "Choose a course");
    t.end();
    t.spacer();
}

fn result(t: &mut Tree, world: &World, best: Option<Best>, more: bool) {
    let won = world.outcome == Outcome::Won;
    let t = dialog(
        t,
        if won {
            "Course clear!"
        } else {
            "Out of hearts"
        },
    );
    if won {
        let got = world.stars();
        let [_, jewels, quick] = got;
        t.row()
            .gap(Space::Sm)
            .align_self(Align::Center, Align::Center);
        for lit in got {
            t.picture("star", Some(if lit { "star" } else { "star_off" }));
        }
        t.end();
        let time = format!("Time {}", time_text(world.clock));
        middle(t.label(&time));
        let record = best.map_or(world.clock, |b| b.seconds);
        let wanted = match (jewels, quick) {
            (true, true) => format!("Best {}", time_text(record)),
            (false, _) => format!("Find all {} jewels for another star", world.jewels.len()),
            (true, false) => format!("Beat {} for the last star", time_text(world.course.par)),
        };
        middle(t.label(&wanted).role(Role::Hint).dim());
        if more {
            t.button(next_id(), "Next course").default_focus();
        }
    }
    let again = t.button(restart_id(), if won { "Play again" } else { "Try again" });
    if !won || !more {
        again.default_focus();
    }
    t.button(leave_id(), "Choose a course");
    t.end();
    t.spacer();
}
