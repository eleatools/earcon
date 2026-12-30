use crate::{MAX_SAMPLE_RATE, MIN_SAMPLE_RATE, SAMPLE_RATE, Sound, synth};

/// The raw material of a [`Layer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    /// Pure and soft.
    Sine,
    /// Slightly brighter than a sine.
    Triangle,
    /// Bright and buzzy.
    Square,
    /// Noise centred on the layer's frequency. Good for ticks and swishes.
    Noise,
}

/// One tone or noise burst. Times are in milliseconds, frequencies in hertz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    pub(crate) wave: Wave,
    pub(crate) freq: f32,
    pub(crate) freq_end: f32,
    pub(crate) start: f32,
    pub(crate) attack: f32,
    pub(crate) hold: f32,
    pub(crate) decay: f32,
    pub(crate) gain: f32,
    pub(crate) steps: u32,
    pub(crate) pulse: f32,
    pub(crate) ring: (f32, f32),
}

impl Layer {
    /// A layer that starts at once and fades out over 100 ms.
    pub const fn new(wave: Wave, freq: f32) -> Self {
        Self {
            wave,
            freq,
            freq_end: freq,
            start: 0.0,
            attack: 2.0,
            hold: 0.0,
            decay: 100.0,
            gain: 1.0,
            steps: 0,
            pulse: 0.0,
            ring: (0.0, 0.0),
        }
    }

    /// Slides the pitch to `freq` over the layer's length.
    pub const fn glide(mut self, freq: f32) -> Self {
        self.freq_end = freq;
        self
    }

    /// Makes a [`glide`](Self::glide) move in this many separate notes instead of
    /// sliding smoothly.
    pub const fn steps(mut self, count: u32) -> Self {
        self.steps = count;
        self
    }

    /// Switches the layer on and off this many times per second. Around 30 to
    /// 100 gives a buzz.
    pub const fn pulse(mut self, hz: f32) -> Self {
        self.pulse = hz;
        self
    }

    /// Adds a metallic ring (FM synthesis) to a sine or triangle. `ratio` sets
    /// its colour, with fractions like 1.4 sounding more like metal. `depth`
    /// sets its strength, usually 0.3 to 3.
    pub const fn ring(mut self, ratio: f32, depth: f32) -> Self {
        self.ring = (ratio, depth);
        self
    }

    /// Delays the layer.
    pub const fn at(mut self, ms: f32) -> Self {
        self.start = ms;
        self
    }

    /// Fade-in time.
    pub const fn attack(mut self, ms: f32) -> Self {
        self.attack = ms;
        self
    }

    /// Time spent at full volume between the fade-in and fade-out.
    pub const fn hold(mut self, ms: f32) -> Self {
        self.hold = ms;
        self
    }

    /// Fade-out time.
    pub const fn decay(mut self, ms: f32) -> Self {
        self.decay = ms;
        self
    }

    /// Volume relative to the recipe's other layers.
    pub const fn gain(mut self, gain: f32) -> Self {
        self.gain = gain;
        self
    }
}

/// A sound described as a stack of [`Layer`]s.
///
/// ```
/// use earcon::{Event, Layer, Recipe, Theme, Wave};
///
/// let recipe = Recipe::new()
///     .layer(Layer::new(Wave::Sine, 440.0).decay(120.0))
///     .layer(Layer::new(Wave::Sine, 330.0).at(110.0).decay(200.0));
/// let theme = Theme::soft().with(Event::Error, recipe);
/// # theme.render(Event::Error);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    pub(crate) layers: Vec<Layer>,
    pub(crate) level: f32,
    pub(crate) brightness: f32,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            layers: Vec::new(),
            level: 1.0,
            brightness: 0.0,
        }
    }
}

impl Recipe {
    /// An empty, silent recipe.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a layer.
    #[must_use]
    pub fn layer(mut self, layer: Layer) -> Self {
        self.layers.push(layer);
        self
    }

    /// Loudness relative to other recipes, from 0 to 1. Rendering evens out
    /// loudness first, so equal levels sound about equally loud.
    #[must_use]
    pub fn level(mut self, level: f32) -> Self {
        self.level = level;
        self
    }

    /// Shifts every layer by the same musical interval. 100 cents is a semitone.
    #[must_use]
    pub fn transpose(mut self, cents: f32) -> Self {
        let ratio = 2.0_f32.powf(cents / 1200.0);
        for layer in &mut self.layers {
            layer.freq *= ratio;
            layer.freq_end *= ratio;
        }
        self
    }

    /// Makes the recipe longer or shorter: 2 doubles its length and 0.5 halves
    /// it. Pitch and pulse speed stay the same.
    #[must_use]
    pub fn stretch(mut self, factor: f32) -> Self {
        for layer in &mut self.layers {
            layer.start *= factor;
            layer.attack *= factor;
            layer.hold *= factor;
            layer.decay *= factor;
        }
        self
    }

    /// Brings out the high part of the sound (above 0) or the low part (below
    /// 0), from -1 to 1. Loudness stays about the same. Repeated calls add up.
    #[must_use]
    pub fn brighten(mut self, amount: f32) -> Self {
        self.brightness += amount;
        self
    }

    /// Renders at [`SAMPLE_RATE`].
    pub fn render(&self) -> Sound {
        self.render_at(SAMPLE_RATE)
    }

    /// Renders at a given sample rate, clamped to 8,000-192,000 Hz.
    /// Sounds are capped at 10 seconds.
    ///
    /// Tones close to or above half the sample rate are left out. Below
    /// 11,025 Hz this silences some sounds of [`Theme::hud`](crate::Theme::hud).
    ///
    /// Rendering takes longer with more and longer layers, and allocates
    /// memory. Render ahead of time, not inside a real-time audio callback.
    pub fn render_at(&self, sample_rate: u32) -> Sound {
        synth::render(self, sample_rate.clamp(MIN_SAMPLE_RATE, MAX_SAMPLE_RATE))
    }
}
