use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub count: usize,
    pub speed_min: f32,
    pub speed_max: f32,
    pub spread: f32,
    pub direction: Vec3,
    pub gravity: Vec3,
    pub life_min: f32,
    pub life_max: f32,
    pub size_start: f32,
    pub size_end: f32,
    pub colour_start: [f32; 3],
    pub colour_end: [f32; 3],
    pub kind: usize,
}

impl Default for Burst {
    fn default() -> Self {
        Self {
            count: 8,
            speed_min: 1.0,
            speed_max: 3.0,
            spread: std::f32::consts::FRAC_PI_3,
            direction: Vec3::Y,
            gravity: Vec3::new(0.0, -11.0, 0.0),
            life_min: 0.4,
            life_max: 0.7,
            size_start: 0.28,
            size_end: 0.05,
            colour_start: [1.0, 0.72, 0.12],
            colour_end: [1.0, 0.95, 0.8],
            kind: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub at: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub life: f32,
    pub gravity: Vec3,
    pub size_start: f32,
    pub size_end: f32,
    pub colour_start: [f32; 3],
    pub colour_end: [f32; 3],
    pub kind: usize,
}

impl Particle {
    pub fn fraction(&self) -> f32 {
        if self.life <= 0.0 {
            return 1.0;
        }
        (self.age / self.life).clamp(0.0, 1.0)
    }

    pub fn size(&self) -> f32 {
        self.size_start + (self.size_end - self.size_start) * self.fraction()
    }

    pub fn colour(&self) -> [f32; 3] {
        let t = self.fraction();
        self.colour_start
            .iter()
            .zip(self.colour_end.iter())
            .map(|(a, b)| a + (b - a) * t)
            .collect::<Vec<_>>()
            .try_into()
            .unwrap_or(self.colour_start)
    }
}

pub struct Emitter {
    state: u64,
    particles: Vec<Particle>,
}

impl Emitter {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed,
            particles: Vec::new(),
        }
    }

    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }

    pub fn clear(&mut self) {
        self.particles.clear();
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn between(&mut self, min: f32, max: f32) -> f32 {
        if max <= min {
            return min;
        }
        min + (max - min) * self.next_f32()
    }

    pub fn burst(&mut self, at: Vec3, burst: Burst) {
        let direction = burst.direction.normalize_or(Vec3::Y);
        let helper = if direction.abs().dot(Vec3::Y) > 0.9 {
            Vec3::X
        } else {
            Vec3::Y
        };
        let right = direction.cross(helper).normalize_or(Vec3::X);
        let up = direction.cross(right).normalize();
        for _ in 0..burst.count {
            let azimuth = self.next_f32() * std::f32::consts::TAU;
            let cos_spread = burst.spread.cos().clamp(-1.0, 1.0);
            let cos_offset = 1.0 - self.next_f32() * (1.0 - cos_spread);
            let sin_offset = (1.0 - cos_offset * cos_offset).max(0.0).sqrt();
            let dir =
                direction * cos_offset + (right * azimuth.cos() + up * azimuth.sin()) * sin_offset;
            let speed = self.between(burst.speed_min, burst.speed_max);
            let life = self.between(burst.life_min, burst.life_max).max(0.001);
            self.particles.push(Particle {
                at,
                velocity: dir * speed,
                age: 0.0,
                life,
                gravity: burst.gravity,
                size_start: burst.size_start,
                size_end: burst.size_end,
                colour_start: burst.colour_start,
                colour_end: burst.colour_end,
                kind: burst.kind,
            });
        }
    }

    pub fn step(&mut self, dt: f32) {
        if dt <= 0.0 || !dt.is_finite() {
            return;
        }
        for particle in &mut self.particles {
            particle.velocity += particle.gravity * dt;
            particle.at += particle.velocity * dt;
            particle.age += dt;
        }
        self.particles.retain(|p| p.age < p.life);
    }
}
