//! Turns recipes into samples.

use std::f32::consts::TAU;

use crate::{Layer, Recipe, Sound, Wave};

/// Longest sound that a recipe can make.
pub(crate) const MAX_SECONDS: f32 = 10.0;
/// Fade-out, in seconds, of a sound cut off at the longest length.
const CUT_FADE: f32 = 0.005;
/// Highest frequency a layer can ask for, about the limit of hearing.
const MAX_FREQ: f32 = 20_000.0;
/// Shortest fade-in, in milliseconds. Anything shorter is an audible pop.
const MIN_ATTACK: f32 = 0.5;
const MIN_DECAY: f32 = 1.0;
const MAX_GAIN: f32 = 100.0;
const MAX_PULSE: f32 = 1_000.0;
const MAX_RING: f32 = 20.0;
/// Tones are silenced above this share of the Nyquist frequency.
const NYQUIST_MARGIN: f32 = 0.95;
/// Length, in seconds, of the stretch that loudness is measured over.
const LOUDNESS_WINDOW: f32 = 0.05;
/// Frequencies below this count less towards loudness.
const LOUDNESS_HIGH_PASS: f32 = 400.0;
/// Frequency, in hertz, that brightness tilts the sound around.
const TILT_PIVOT: f32 = 1_200.0;
/// Change in decibels on each side of the pivot at full brightness.
const TILT_RANGE: f32 = 12.0;
/// Loudness of a level 1.0 sound: RMS of its loudest window.
const TARGET_RMS: f32 = 0.16;
/// Short clicks hit this ceiling before they reach the target loudness.
const MAX_PEAK: f32 = 0.6;

pub(crate) fn render(recipe: &Recipe, sample_rate: u32) -> Sound {
    let rate = sample_rate as f32;
    let layers: Vec<Layer> = recipe.layers.iter().map(sanitize).collect();
    let seconds = layers
        .iter()
        .map(|l| (l.start + length(l)) / 1000.0)
        .fold(0.0, f32::max);
    let mut samples = vec![0.0; (seconds.min(MAX_SECONDS) * rate).ceil() as usize];

    for (index, layer) in layers.iter().enumerate() {
        add_layer(&mut samples, layer, rate, index as u32);
    }
    tilt(&mut samples, rate, finite(recipe.brightness, -1.0, 1.0));
    if seconds > MAX_SECONDS {
        fade_out(&mut samples, (CUT_FADE * rate) as usize);
    }
    normalize(&mut samples, rate, finite(recipe.level, 0.0, 1.0));
    Sound {
        samples,
        sample_rate,
    }
}

/// Bad numbers in a custom recipe must not produce NaN, panics or loud noise.
fn sanitize(layer: &Layer) -> Layer {
    let ms = |value| finite(value, 0.0, MAX_SECONDS * 1000.0);
    Layer {
        wave: layer.wave,
        freq: finite(layer.freq, 1.0, MAX_FREQ),
        freq_end: finite(layer.freq_end, 1.0, MAX_FREQ),
        start: ms(layer.start),
        attack: ms(layer.attack).max(MIN_ATTACK),
        hold: ms(layer.hold),
        decay: ms(layer.decay).max(MIN_DECAY),
        gain: finite(layer.gain, 0.0, MAX_GAIN),
        steps: layer.steps,
        pulse: finite(layer.pulse, 0.0, MAX_PULSE),
        ring: (
            finite(layer.ring.0, 0.0, MAX_RING),
            finite(layer.ring.1, 0.0, MAX_RING),
        ),
    }
}

pub(crate) fn finite(value: f32, min: f32, max: f32) -> f32 {
    if value.is_nan() {
        min.max(0.0)
    } else {
        value.clamp(min, max)
    }
}

fn length(layer: &Layer) -> f32 {
    layer.attack + layer.hold + layer.decay
}

fn add_layer(samples: &mut [f32], layer: &Layer, rate: f32, seed: u32) {
    let first = (layer.start / 1000.0 * rate) as usize;
    let count = (length(layer) / 1000.0 * rate) as usize;
    let nyquist = rate * 0.5;
    let mut phase = 0.0_f32;
    let mut ring_phase = 0.0_f32;
    let (ring_ratio, ring_depth) = layer.ring;
    let mut noise = Noise::new(seed);
    let glides = layer.freq != layer.freq_end;
    let rings = ring_ratio > 0.0 && ring_depth > 0.0;

    for (i, out) in samples.iter_mut().skip(first).take(count).enumerate() {
        let freq = if glides {
            let progress = staircase(i as f32 / count as f32, layer.steps);
            layer.freq * (layer.freq_end / layer.freq).powf(progress)
        } else {
            layer.freq
        };
        let step = freq / rate;
        let bent = if rings {
            // Limits the ring so that its overtones stay below Nyquist.
            let headroom = (nyquist / freq - 1.0) / ring_ratio.max(0.001) - 1.0;
            let bend = ring_depth.min(headroom.max(0.0)) * (ring_phase * TAU).sin() / TAU;
            (phase + bend).rem_euclid(1.0)
        } else {
            phase
        };
        let value = match layer.wave {
            // Tones above the Nyquist limit would fold back as wrong notes.
            _ if freq >= nyquist * NYQUIST_MARGIN => 0.0,
            Wave::Sine => (bent * TAU).sin(),
            Wave::Triangle => 1.0 - 4.0 * ((bent + 0.25).fract() - 0.5).abs(),
            Wave::Square => {
                let raw = if phase < 0.5 { 1.0 } else { -1.0 };
                raw + smooth_edge(phase, step) - smooth_edge((phase + 0.5).fract(), step)
            }
            Wave::Noise => noise.next(freq, rate),
        };
        phase = (phase + step).fract();
        ring_phase = (ring_phase + step * ring_ratio).fract();
        let seconds = i as f32 / rate;
        *out += value * layer.gain * envelope(layer, seconds * 1000.0) * gate(layer.pulse, seconds);
    }
}

/// Rounds progress (0 to 1) to one of `steps` evenly spaced values.
fn staircase(progress: f32, steps: u32) -> f32 {
    if steps < 2 {
        return progress;
    }
    let last = (steps - 1) as f32;
    (progress * steps as f32).floor().min(last) / last
}

/// On-off switching with softened edges, so that it doesn't click.
fn gate(hz: f32, seconds: f32) -> f32 {
    if hz == 0.0 {
        return 1.0;
    }
    ((seconds * hz).fract() * TAU)
        .cos()
        .mul_add(1.5, 0.5)
        .clamp(0.0, 1.0)
}

/// PolyBLEP: rounds off a square wave's jumps, which would otherwise alias.
fn smooth_edge(phase: f32, step: f32) -> f32 {
    if phase < step {
        let t = phase / step;
        2.0 * t - t * t - 1.0
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

fn envelope(layer: &Layer, ms: f32) -> f32 {
    // Ratio of a 60 dB fade, and its natural logarithm.
    const FLOOR: f32 = 0.001;
    const LN_FLOOR: f32 = -6.907_755_4;
    if ms < layer.attack {
        return ms / layer.attack;
    }
    if ms <= layer.attack + layer.hold {
        return 1.0;
    }
    let fade = ((ms - layer.attack - layer.hold) / layer.decay).clamp(0.0, 1.0);
    // Shifted so that it ends at exactly zero.
    ((fade * LN_FLOOR).exp() - FLOOR) / (1.0 - FLOOR)
}

/// White noise through a band-pass filter that can follow a glide.
struct Noise {
    state: u32,
    low: f32,
    band: f32,
    /// Frequency that `tuning` was worked out for.
    freq: f32,
    tuning: f32,
}

impl Noise {
    fn new(seed: u32) -> Self {
        Self {
            state: 0x9E37_79B9 ^ (seed + 1),
            low: 0.0,
            band: 0.0,
            freq: 0.0,
            tuning: 0.0,
        }
    }

    fn next(&mut self, freq: f32, rate: f32) -> f32 {
        const DAMPING: f32 = 0.8;
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        let white = self.state as f32 / u32::MAX as f32 * 2.0 - 1.0;

        // State-variable filter, trapezoidal form: stable at any frequency.
        if freq != self.freq {
            self.freq = freq;
            self.tuning = (std::f32::consts::PI * freq / rate).tan();
        }
        let g = self.tuning;
        let a1 = 1.0 / (1.0 + g * (g + DAMPING));
        let high = white - self.low;
        let band = a1 * (self.band + g * high);
        let low = self.low + g * band;
        self.band = 2.0 * band - self.band;
        self.low = 2.0 * low - self.low;
        band
    }
}

/// Splits the sound in two at the pivot, then raises one part and lowers the
/// other by the same amount.
fn tilt(samples: &mut [f32], rate: f32, amount: f32) {
    if amount == 0.0 {
        return;
    }
    let gain = 10.0_f32.powf(amount * TILT_RANGE / 20.0);
    let smoothing = 1.0 - (-TAU * TILT_PIVOT / rate).exp();
    let mut low = 0.0;
    for sample in samples {
        low += smoothing * (*sample - low);
        *sample = low / gain + (*sample - low) * gain;
    }
}

fn fade_out(samples: &mut [f32], count: usize) {
    for (i, sample) in samples.iter_mut().rev().take(count).enumerate() {
        *sample *= i as f32 / count as f32;
    }
}

/// Brings the sound to a common loudness, then applies its level.
pub(crate) fn normalize(samples: &mut [f32], rate: f32, level: f32) {
    let peak = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
    if peak < 1e-6 {
        return;
    }
    let gain = (TARGET_RMS / loudness(samples, rate)).min(MAX_PEAK / peak) * level;
    for sample in samples {
        *sample *= gain;
    }
}

/// RMS of the loudest window, after a gentle high-pass because ears (and
/// laptop speakers) are less sensitive to low notes.
pub(crate) fn loudness(samples: &[f32], rate: f32) -> f32 {
    let window = (rate * LOUDNESS_WINDOW) as usize;
    let smoothing = 1.0 - (-TAU * LOUDNESS_HIGH_PASS / rate).exp();
    let (mut low, mut sum, mut max) = (0.0_f32, 0.0_f64, 0.0_f64);
    let mut energy: Vec<f64> = Vec::with_capacity(samples.len());
    for (i, sample) in samples.iter().enumerate() {
        low += smoothing * (sample - low);
        energy.push(f64::from(sample - low).powi(2));
        sum += energy[i];
        if i >= window {
            sum -= energy[i - window];
        }
        max = max.max(sum);
    }
    ((max / window as f64) as f32).sqrt().max(1e-9)
}
