use std::{borrow::Cow, time::Duration};

use crate::{
    SoundError,
    synth::{MAX_SECONDS, finite, normalize},
    wav,
};

/// Longest sound, in seconds, that combining can make. It bounds memory use and
/// keeps WAV files far below the format's 4 GB limit.
pub(crate) const MAX_COMBINED_SECONDS: usize = 600;

/// Fade where [`Sound::trim`] cuts, in seconds. Long enough to avoid a click, too
/// short to be heard as a fade.
const CUT_FADE: f32 = 0.003;

/// Rendered mono audio.
///
/// Sounds can be combined, whichever event or theme they come from:
///
/// ```
/// use earcon::{Event, Theme};
///
/// let start = Theme::hud().render(Event::Start);
/// let success = Theme::soft().render(Event::Success);
///
/// let sequence = start.pad(80.0).then(&success);
/// let together = start.mix(&success);
/// let three_times = success.pad(100.0).repeat(3);
/// ```
///
/// When two sounds have different sample rates, the result has the rate of the
/// first one. Combined sounds are cut off at 10 minutes.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub(crate) samples: Vec<f32>,
    pub(crate) sample_rate: u32,
}

impl Sound {
    /// Makes a sound from your own mono samples, to combine it with others.
    ///
    /// Samples outside -1 to 1 are limited to that range, and the sound is cut
    /// off at 10 minutes.
    ///
    /// # Errors
    ///
    /// When the sample rate is outside 8,000-192,000 Hz.
    pub fn from_samples(
        samples: impl Into<Vec<f32>>,
        sample_rate: u32,
    ) -> Result<Sound, SoundError> {
        wav::check_rate(sample_rate)?;
        let mut sound = Sound {
            samples: samples.into(),
            sample_rate,
        };
        sound.samples.truncate(sound.max_len());
        for sample in &mut sound.samples {
            *sample = wav::clean(*sample);
        }
        Ok(sound)
    }

    /// Reads a WAV file, for example one included with `include_bytes!`.
    ///
    /// It can hold 8, 16, 24 or 32-bit whole numbers, or 32 or 64-bit floating
    /// point. Channels are averaged into one. A file that was cut short gives
    /// the part that is there, and the sound is cut off at 10 minutes.
    ///
    /// ```
    /// use earcon::{Event, Sound, Theme};
    ///
    /// let file = Theme::retro().render(Event::Info).to_wav();
    ///
    /// let chime = Sound::from_wav(&file)?;
    /// let sound = chime.then(&Theme::soft().render(Event::Success));
    /// # assert!(!sound.samples().is_empty());
    /// # Ok::<(), earcon::SoundError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// When the data is not a WAV file, is damaged, or uses an encoding or
    /// sample rate that is not supported.
    pub fn from_wav(bytes: &[u8]) -> Result<Sound, SoundError> {
        let (samples, sample_rate) = wav::read(bytes)?;
        Self::from_samples(samples, sample_rate)
    }

    /// Mono samples between -1 and 1.
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// Samples per second.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Length of the sound.
    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.samples.len() as f64 / f64::from(self.sample_rate))
    }

    /// Sets the loudness, from 0 to 1, by the same rule as
    /// [`Recipe::level`](crate::Recipe::level). Use it to make your own audio
    /// about as loud as the sounds of a theme, which are mostly between 0.5 and
    /// 1.
    #[must_use]
    pub fn level(&self, level: f32) -> Sound {
        let mut samples = self.samples.clone();
        normalize(
            &mut samples,
            self.sample_rate as f32,
            finite(level, 0.0, 1.0),
        );
        Sound { samples, ..*self }
    }

    /// The part between two times, in milliseconds from the start. Use
    /// `f32::INFINITY` as the end to keep everything after `start_ms`.
    ///
    /// Where something is cut off, a 3 ms fade avoids a click.
    ///
    /// ```
    /// use earcon::{Event, Theme};
    ///
    /// let sound = Theme::soft().render(Event::Complete).trim(50.0, 250.0);
    /// assert_eq!(sound.duration().as_millis(), 200);
    /// ```
    #[must_use]
    pub fn trim(&self, start_ms: f32, end_ms: f32) -> Sound {
        let end = self.position(end_ms).min(self.samples.len());
        let start = self.position(start_ms).min(end);
        let mut samples = self.samples[start..end].to_vec();
        let fade = (CUT_FADE * self.sample_rate as f32).round();
        let gains = || (0..fade as usize).map(|i| i as f32 / fade);
        if start > 0 {
            for (sample, gain) in samples.iter_mut().zip(gains()) {
                *sample *= gain;
            }
        }
        if end < self.samples.len() {
            for (sample, gain) in samples.iter_mut().rev().zip(gains()) {
                *sample *= gain;
            }
        }
        Sound { samples, ..*self }
    }

    /// This sound followed by another.
    #[must_use]
    pub fn then(&self, next: &Sound) -> Sound {
        let next = next.resampled(self.sample_rate);
        let room = self.max_len().saturating_sub(self.samples.len());
        let samples = [&self.samples, &next[..next.len().min(room)]].concat();
        Sound { samples, ..*self }
    }

    /// Both sounds at once, starting together. The result is made quieter if it
    /// would otherwise clip.
    #[must_use]
    pub fn mix(&self, other: &Sound) -> Sound {
        self.mix_at(other, 0.0)
    }

    /// Both sounds at once, with the other one starting `ms` milliseconds into
    /// this one. The result is made quieter if it would otherwise clip.
    ///
    /// With [`pad`](Self::pad) and [`repeat`](Self::repeat), a short sound can
    /// play several times during a longer one:
    ///
    /// ```
    /// use earcon::{Event, Theme};
    ///
    /// let theme = Theme::soft();
    /// let long = theme.render(Event::Success).pad(5000.0);
    /// let click = theme.render(Event::Click);
    ///
    /// let sound = long.mix_at(&click.pad(500.0).repeat(3), 1000.0);
    /// # assert_eq!(sound.duration(), long.duration());
    /// ```
    #[must_use]
    pub fn mix_at(&self, other: &Sound, ms: f32) -> Sound {
        let other = other.resampled(self.sample_rate);
        let start = self.position(ms);
        let end = (start + other.len()).min(self.max_len());
        let mut samples = self.samples.clone();
        samples.resize(samples.len().max(end), 0.0);
        for (sample, added) in samples.iter_mut().skip(start).zip(other.iter()) {
            *sample += added;
        }
        let peak = samples.iter().fold(1.0_f32, |max, s| max.max(s.abs()));
        for sample in &mut samples {
            *sample /= peak;
        }
        Sound { samples, ..*self }
    }

    /// This sound played `count` times in a row. Zero gives an empty sound.
    /// Repeats that would pass 10 minutes are left out.
    #[must_use]
    pub fn repeat(&self, count: usize) -> Sound {
        let most = self.max_len() / self.samples.len().max(1);
        Sound {
            samples: self.samples.repeat(count.min(most)),
            ..*self
        }
    }

    /// Adds silence to the end, in milliseconds, up to 10 seconds. Use it to
    /// leave a gap before [`then`](Self::then) or between each
    /// [`repeat`](Self::repeat).
    #[must_use]
    pub fn pad(&self, ms: f32) -> Sound {
        let seconds = finite(ms / 1000.0, 0.0, MAX_SECONDS);
        let mut samples = self.samples.clone();
        let silence = (seconds * self.sample_rate as f32).round() as usize;
        samples.resize((samples.len() + silence).min(self.max_len()), 0.0);
        Sound { samples, ..*self }
    }

    /// The number of samples in `ms` milliseconds, up to the longest sound.
    fn position(&self, ms: f32) -> usize {
        let ms = f64::from(finite(ms, 0.0, MAX_COMBINED_SECONDS as f32 * 1000.0));
        (ms / 1000.0 * f64::from(self.sample_rate)).round() as usize
    }

    fn max_len(&self) -> usize {
        MAX_COMBINED_SECONDS * self.sample_rate as usize
    }

    /// The samples at another rate, by linear interpolation.
    fn resampled(&self, rate: u32) -> Cow<'_, [f32]> {
        if rate == self.sample_rate {
            return Cow::Borrowed(&self.samples);
        }
        let step = f64::from(self.sample_rate) / f64::from(rate);
        let count = (self.samples.len() as f64 / step).round() as usize;
        let at = |i: usize| self.samples.get(i).copied().unwrap_or(0.0);
        (0..count)
            .map(|i| {
                let position = i as f64 * step;
                let index = position as usize;
                let part = position.fract() as f32;
                at(index) * (1.0 - part) + at(index + 1) * part
            })
            .collect()
    }

    /// Encodes the sound as a 16-bit mono WAV file.
    pub fn to_wav(&self) -> Vec<u8> {
        let data_len = (self.samples.len() * 2) as u32;
        let mut wav = Vec::with_capacity(44 + data_len as usize);
        wav.extend(b"RIFF");
        wav.extend((36 + data_len).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes()); // PCM
        wav.extend(1_u16.to_le_bytes()); // mono
        wav.extend(self.sample_rate.to_le_bytes());
        wav.extend((self.sample_rate * 2).to_le_bytes()); // bytes per second
        wav.extend(2_u16.to_le_bytes()); // bytes per frame
        wav.extend(16_u16.to_le_bytes()); // bits per sample
        wav.extend(b"data");
        wav.extend(data_len.to_le_bytes());
        for sample in &self.samples {
            wav.extend(((sample * 32_767.0).round() as i16).to_le_bytes());
        }
        wav
    }
}
