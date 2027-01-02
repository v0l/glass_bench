use rodio::mixer::Mixer;
use rodio::source::Source;
use rodio::{DeviceSinkBuilder, Player};
use std::time::Duration;

pub const SAMPLE_RATE: u32 = 8000;
pub const CHANNELS: u16 = 1;
const MUSIC_SECONDS: f32 = 8.0;
const STEP_SECONDS: f32 = 0.25;
const NOTES: [f32; 8] = [262.0, 294.0, 330.0, 392.0, 440.0, 392.0, 330.0, 294.0];
const TEMPO: f32 = 1.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Sound {
    Rolling,
    Jump,
    Pickup,
    Bumper,
    Finish,
    Hurt,
    Checkpoint,
    Stomp,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Track {
    Music,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Triggered {
    pub sound: Sound,
    pub at: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TriggeredTrack {
    pub track: Track,
    pub at: f32,
}

fn envelope(phase: usize, length: usize) -> f32 {
    if length == 0 {
        return 0.0;
    }
    let t = phase as f32 / length as f32;
    let attack = (t / 0.08).min(1.0);
    let release = ((1.0 - t) / 0.12).min(1.0);
    attack.min(release)
}

fn chord(freqs: &[f32], seconds: f32, volume: f32) -> Vec<f32> {
    let length = (SAMPLE_RATE as f32 * seconds) as usize;
    (0..length)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let sum: f32 = freqs
                .iter()
                .map(|freq| (2.0 * std::f32::consts::PI * freq * t).sin())
                .sum();
            sum / freqs.len() as f32 * volume * envelope(i, length)
        })
        .collect()
}

fn noise(seconds: f32, volume: f32, seed: u64) -> Vec<f32> {
    let length = (SAMPLE_RATE as f32 * seconds) as usize;
    let mut state = seed.wrapping_mul(0x9E3779B97F4A7C15).max(1);
    (0..length)
        .map(|i| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let sample = (state as f32 / u64::MAX as f32) * 2.0 - 1.0;
            sample * volume * envelope(i, length)
        })
        .collect()
}

fn sweep(from: f32, to: f32, seconds: f32, volume: f32) -> Vec<f32> {
    let length = (SAMPLE_RATE as f32 * seconds) as usize;
    let mut phase = 0.0;
    (0..length)
        .map(|i| {
            let t = i as f32 / length as f32;
            let freq = from + (to - from) * t;
            phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
            phase.sin() * volume * envelope(i, length)
        })
        .collect()
}

pub fn samples_for(sound: Sound) -> Vec<f32> {
    match sound {
        Sound::Rolling => noise(0.22, 0.5, 11),
        Sound::Jump => sweep(280.0, 520.0, 0.28, 0.6),
        Sound::Pickup => chord(&[660.0, 880.0], 0.18, 0.55),
        Sound::Bumper => sweep(520.0, 180.0, 0.22, 0.6),
        Sound::Finish => chord(&[523.0, 659.0, 784.0], 0.55, 0.55),
        Sound::Hurt => sweep(220.0, 110.0, 0.3, 0.6),
        Sound::Checkpoint => chord(&[440.0, 554.0], 0.25, 0.55),
        Sound::Stomp => noise(0.15, 0.5, 23),
    }
}

fn music_samples() -> Vec<f32> {
    let steps = (MUSIC_SECONDS / STEP_SECONDS) as usize;
    let mut out = Vec::with_capacity((SAMPLE_RATE as f32 * MUSIC_SECONDS) as usize);
    for step in 0..steps {
        let note = NOTES[step % NOTES.len()];
        let harmony = note * 0.5;
        let mut segment = chord(&[note, harmony], STEP_SECONDS * TEMPO, 0.35);
        out.append(&mut segment);
    }
    out
}

pub struct VecSource {
    samples: std::vec::IntoIter<f32>,
    total: usize,
}

impl VecSource {
    pub fn new(samples: Vec<f32>) -> VecSource {
        let total = samples.len();
        VecSource {
            samples: samples.into_iter(),
            total,
        }
    }
}

impl Iterator for VecSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        self.samples.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.samples.size_hint()
    }
}

impl Source for VecSource {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.samples.len())
    }

    fn channels(&self) -> rodio::ChannelCount {
        std::num::NonZero::new(CHANNELS).unwrap()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        std::num::NonZero::new(SAMPLE_RATE).unwrap()
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(
            self.total as f32 / SAMPLE_RATE as f32,
        ))
    }
}

pub struct Audio {
    sink: Option<(Mixer, MixerSink)>,
    music: Option<Player>,
    pub effect_volume: f32,
    pub music_volume: f32,
    pub triggered: Vec<Triggered>,
    pub tracks_started: Vec<TriggeredTrack>,
    pub live: bool,
    pub at: f32,
}

struct MixerSink(rodio::MixerDeviceSink);

impl Drop for MixerSink {
    fn drop(&mut self) {
        let _ = self.0.mixer();
    }
}

impl Audio {
    pub fn new() -> Audio {
        let mut audio = Audio {
            sink: None,
            music: None,
            effect_volume: 0.8,
            music_volume: 0.5,
            triggered: Vec::new(),
            tracks_started: Vec::new(),
            live: false,
            at: 0.0,
        };
        audio.try_open();
        audio
    }

    fn try_open(&mut self) {
        match DeviceSinkBuilder::open_default_sink() {
            Ok(mut handle) => {
                handle.log_on_drop(false);
                let mixer = handle.mixer().clone();
                self.sink = Some((mixer, MixerSink(handle)));
                self.live = true;
            }
            Err(e) => log::warn!("no audio device, playing silent: {e}"),
        }
    }

    pub fn try_open_again(&mut self) {
        if !self.live {
            self.try_open();
        }
    }

    pub fn play(&mut self, sound: Sound) {
        self.triggered.push(Triggered { sound, at: self.at });
        if let Some((mixer, _)) = &self.sink {
            let player = Player::connect_new(mixer);
            player.set_volume(self.effect_volume);
            player.append(VecSource::new(samples_for(sound)));
            player.play();
        }
    }

    pub fn start_music(&mut self) {
        self.tracks_started.push(TriggeredTrack {
            track: Track::Music,
            at: self.at,
        });
        if let Some((mixer, _)) = &self.sink {
            if self.music.is_none() {
                let player = Player::connect_new(mixer);
                player.set_volume(self.music_volume);
                player.append(VecSource::new(music_samples()).repeat_infinite());
                player.play();
                self.music = Some(player);
            } else if let Some(player) = &self.music {
                player.play();
            }
        }
    }

    pub fn stop_music(&mut self) {
        if let Some(player) = &self.music {
            player.pause();
        }
    }

    pub fn set_effect_volume(&mut self, volume: f32) {
        self.effect_volume = volume.clamp(0.0, 1.0);
    }

    pub fn set_music_volume(&mut self, volume: f32) {
        self.music_volume = volume.clamp(0.0, 1.0);
        if let Some(player) = &self.music {
            player.set_volume(self.music_volume);
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.at += dt.max(0.0);
    }

    pub fn drain_triggered(&mut self) -> Vec<Triggered> {
        std::mem::take(&mut self.triggered)
    }
}

impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SilentSource {
    pub samples: Vec<f32>,
    pub rate: u32,
    pub channels: u16,
}

impl SilentSource {
    pub fn from_samples(samples: Vec<f32>) -> SilentSource {
        SilentSource {
            samples,
            rate: SAMPLE_RATE,
            channels: CHANNELS,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_has_samples_and_stays_in_range() {
        for sound in [
            Sound::Rolling,
            Sound::Jump,
            Sound::Pickup,
            Sound::Bumper,
            Sound::Finish,
            Sound::Hurt,
            Sound::Checkpoint,
            Sound::Stomp,
        ] {
            let samples = samples_for(sound);
            assert!(!samples.is_empty(), "{sound:?}");
            assert!(
                samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0),
                "{sound:?}"
            );
        }
    }

    #[test]
    fn music_loop_is_the_right_length() {
        let samples = music_samples();
        assert_eq!(samples.len(), (SAMPLE_RATE as f32 * MUSIC_SECONDS) as usize);
        assert!(samples.iter().all(|s| s.abs() <= 1.0));
    }

    #[test]
    fn silent_audio_records_triggers_without_a_device() {
        let mut audio = Audio::new();
        audio.live = false;
        audio.sink = None;
        audio.play(Sound::Jump);
        audio.start_music();
        assert_eq!(audio.triggered.len(), 1);
        assert_eq!(audio.triggered[0].sound, Sound::Jump);
        assert_eq!(audio.tracks_started.len(), 1);
        assert_eq!(audio.drain_triggered().len(), 1);
        assert!(audio.triggered.is_empty());
    }

    #[test]
    fn volumes_clamp() {
        let mut audio = Audio::new();
        audio.live = false;
        audio.sink = None;
        audio.set_effect_volume(1.5);
        audio.set_music_volume(-0.5);
        assert_eq!(audio.effect_volume, 1.0);
        assert_eq!(audio.music_volume, 0.0);
    }

    #[test]
    fn silent_source_reports_rate_and_channels() {
        let source = SilentSource::from_samples(vec![0.0, 0.5]);
        assert_eq!(source.rate, SAMPLE_RATE);
        assert_eq!(source.channels, CHANNELS);
    }
}
