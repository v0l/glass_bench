pub const LIVES: u32 = 3;
pub const THROWS: u32 = 10;
pub const START_SECONDS: f32 = 25.0;
pub const DELIVERY_SECONDS: f32 = 9.0;
pub const GEM_POINTS: u32 = 100;
pub const CUBE_POINTS: u32 = 50;
pub const SPARE_POINTS: u32 = 200;
pub const DELIVERY_POINTS: u32 = 250;
const SAFE_SECONDS: f32 = 1.5;
const SETTLE_SECONDS: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Playing,
    Won,
    Lost,
}

#[derive(Clone, Debug)]
pub struct Rules {
    pub outcome: Outcome,
    pub score: u32,
    pub done: u32,
    pub goal: u32,
    pub lives: u32,
    pub throws: u32,
    pub seconds: f32,
    safe: f32,
    idle: f32,
}

impl Rules {
    pub fn new(goal: u32) -> Rules {
        Rules {
            outcome: Outcome::Playing,
            score: 0,
            done: 0,
            goal,
            lives: LIVES,
            throws: THROWS,
            seconds: 0.0,
            safe: 0.0,
            idle: 0.0,
        }
    }

    pub fn playing(&self) -> bool {
        self.outcome == Outcome::Playing
    }

    pub fn safe(&self) -> bool {
        self.safe > 0.0
    }

    pub fn tick(&mut self, dt: f32) {
        self.safe = (self.safe - dt).max(0.0);
        self.idle += dt;
    }

    pub fn progress(&mut self, points: u32) {
        if !self.playing() {
            return;
        }
        self.done += 1;
        self.score += points;
        if self.done >= self.goal {
            self.score += self.lives.min(LIVES) * GEM_POINTS;
            self.outcome = Outcome::Won;
        }
    }

    pub fn hit(&mut self) -> bool {
        if !self.playing() || self.safe() {
            return false;
        }
        self.lives = self.lives.saturating_sub(1);
        self.safe = SAFE_SECONDS;
        if self.lives == 0 {
            self.outcome = Outcome::Lost;
        }
        true
    }

    pub fn throw(&mut self) -> bool {
        if !self.playing() || self.throws == 0 {
            return false;
        }
        self.throws -= 1;
        self.idle = 0.0;
        true
    }

    pub fn toppled(&mut self, total: u32) {
        if !self.playing() {
            return;
        }
        self.score += total.saturating_sub(self.done) * CUBE_POINTS;
        self.done = total.max(self.done);
        if self.done >= self.goal {
            self.score += self.throws * SPARE_POINTS;
            self.outcome = Outcome::Won;
        } else if self.throws == 0 && self.idle >= SETTLE_SECONDS {
            self.outcome = Outcome::Lost;
        }
    }

    pub fn run_down(&mut self, dt: f32) {
        if !self.playing() {
            return;
        }
        self.seconds -= dt;
        if self.seconds <= 0.0 {
            self.seconds = 0.0;
            self.outcome = Outcome::Lost;
        }
    }

    pub fn delivered(&mut self) {
        if !self.playing() {
            return;
        }
        self.done += 1;
        self.score += DELIVERY_POINTS + self.seconds as u32 * 10;
        self.seconds += DELIVERY_SECONDS;
        if self.done >= self.goal {
            self.outcome = Outcome::Won;
        }
    }
}
