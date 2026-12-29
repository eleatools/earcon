use std::time::Duration;

/// Rendered mono audio.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub(crate) samples: Vec<f32>,
    pub(crate) sample_rate: u32,
}

impl Sound {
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
