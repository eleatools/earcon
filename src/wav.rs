//! Reads WAV files.
//!
//! Sizes in the file are only ever used after limiting them to the bytes that
//! are present, so a damaged or hostile file cannot cause a panic or a large
//! allocation.

use std::fmt;

use crate::{MAX_SAMPLE_RATE, MIN_SAMPLE_RATE, sound::MAX_COMBINED_SECONDS};

/// Why a [`Sound`](crate::Sound) could not be made from existing audio.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SoundError {
    /// The sample rate is outside 8,000-192,000 Hz.
    SampleRate(u32),
    /// The data is not a WAV file.
    NotWav,
    /// The WAV file is damaged: its format or audio data is missing or invalid.
    Damaged,
    /// The WAV file stores its audio in a way that is not supported, such as
    /// compressed.
    Encoding {
        /// The format number in the file. 1 is PCM and 3 is floating point.
        format: u16,
        /// Bits per sample.
        bits: u16,
    },
}

impl fmt::Display for SoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SampleRate(rate) => {
                write!(f, "sample rate of {rate} Hz is outside 8000-192000 Hz")
            }
            Self::NotWav => f.write_str("not a WAV file"),
            Self::Damaged => f.write_str("damaged WAV file"),
            Self::Encoding { format, bits } => {
                write!(f, "unsupported WAV encoding: format {format}, {bits} bits")
            }
        }
    }
}

impl std::error::Error for SoundError {}

const PCM: u16 = 1;
const FLOAT: u16 = 3;
/// The real format number follows later in the chunk.
const EXTENSIBLE: u16 = 0xFFFE;

struct Format {
    format: u16,
    channels: u16,
    sample_rate: u32,
    frame_len: u16,
    bits: u16,
}

/// Returns mono samples and the sample rate. Samples may be out of range.
pub(crate) fn read(bytes: &[u8]) -> Result<(Vec<f32>, u32), SoundError> {
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err(SoundError::NotWav);
    }
    let mut rest = &bytes[12..];
    let mut format = None;
    while let Some((header, after)) = rest.split_at_checked(8) {
        let size = u32_at(header, 4).ok_or(SoundError::Damaged)? as usize;
        // Files cut short, or written as a stream, claim more than they hold.
        let chunk = &after[..size.min(after.len())];
        match &header[..4] {
            b"fmt " => format = Some(read_format(chunk).ok_or(SoundError::Damaged)?),
            b"data" => return read_samples(chunk, &format.ok_or(SoundError::Damaged)?),
            _ => {}
        }
        // Chunks of odd length are followed by a padding byte.
        let next = size.saturating_add(size % 2).min(after.len());
        rest = &after[next..];
    }
    Err(SoundError::Damaged)
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn read_format(chunk: &[u8]) -> Option<Format> {
    let mut format = u16_at(chunk, 0)?;
    if format == EXTENSIBLE {
        format = u16_at(chunk, 24)?;
    }
    Some(Format {
        format,
        channels: u16_at(chunk, 2)?,
        sample_rate: u32_at(chunk, 4)?,
        frame_len: u16_at(chunk, 12)?,
        bits: u16_at(chunk, 14)?,
    })
}

fn read_samples(data: &[u8], format: &Format) -> Result<(Vec<f32>, u32), SoundError> {
    // Whole numbers are divided by their largest value, as `to_wav` multiplies.
    let decode: fn(&[u8]) -> f32 = match (format.format, format.bits) {
        (PCM, 8) => |b| (f32::from(b[0]) - 128.0) / 127.0,
        (PCM, 16) => |b| f32::from(i16::from_le_bytes([b[0], b[1]])) / f32::from(i16::MAX),
        // Read as the top three bytes of 32 bits, which keeps the sign.
        (PCM, 24) => |b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_607.0,
        (PCM, 32) => |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / i32::MAX as f32,
        (FLOAT, 32) => |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        (FLOAT, 64) => {
            |b| f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f32
        }
        (format, bits) => return Err(SoundError::Encoding { format, bits }),
    };
    let sample_len = usize::from(format.bits / 8);
    let frame_len = usize::from(format.frame_len);
    if format.channels == 0 || frame_len != sample_len * usize::from(format.channels) {
        return Err(SoundError::Damaged);
    }
    check_rate(format.sample_rate)?;
    let most = MAX_COMBINED_SECONDS * format.sample_rate as usize;
    let share = 1.0 / f32::from(format.channels);
    let samples = data
        .chunks_exact(frame_len)
        .take(most)
        .map(|frame| {
            frame
                .chunks_exact(sample_len)
                .map(|s| clean(decode(s)) * share)
                .sum()
        })
        .collect();
    Ok((samples, format.sample_rate))
}

pub(crate) fn check_rate(rate: u32) -> Result<(), SoundError> {
    if (MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&rate) {
        Ok(())
    } else {
        Err(SoundError::SampleRate(rate))
    }
}

/// Brings a sample into range. Anything that is not a number becomes silence.
pub(crate) fn clean(sample: f32) -> f32 {
    if sample.is_nan() {
        0.0
    } else {
        sample.clamp(-1.0, 1.0)
    }
}
