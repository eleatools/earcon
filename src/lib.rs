//! Short notification and UI sounds, synthesized from code.
//!
//! Your app names an [`Event`]; a [`Theme`] decides how it sounds. Hear them all
//! on the [preview page](https://eleatools.github.io/earcon/).
//!
//! ```
//! use earcon::{Event, Theme};
//!
//! let sound = Theme::soft().render(Event::Success);
//! let wav: Vec<u8> = sound.to_wav();
//! # assert!(!wav.is_empty());
//! ```
//!
//! The crate only makes sounds, as samples or WAV data. It has no dependencies
//! and opens no audio device, so it works with whatever plays audio in your app.

mod event;
mod recipe;
mod sound;
mod synth;
mod theme;
mod wav;

pub use event::{Event, UnknownName};
pub use recipe::{Layer, Recipe, Wave};
pub use sound::Sound;
pub use theme::Theme;
pub use wav::SoundError;

/// Sample rate used unless you ask for another one.
pub const SAMPLE_RATE: u32 = 48_000;

/// Lowest and highest sample rates that a sound can have.
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 192_000;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
