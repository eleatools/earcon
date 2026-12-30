//! The functions that `app.js` calls to render sounds.
//!
//! JavaScript reads results straight from WebAssembly memory: a function
//! returns a length, and a second one returns where the data starts. The data
//! stays valid until the next call that produces the same kind of data.

use std::cell::RefCell;

use earcon::{Event, Sound, Theme};

thread_local! {
    static NAMES: RefCell<String> = const { RefCell::new(String::new()) };
    static SOUND: RefCell<Option<Sound>> = const { RefCell::new(None) };
    static FILE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static CLIP: RefCell<(Vec<f32>, u32)> = const { RefCell::new((Vec::new(), 0)) };
    static WAV: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Lists the themes on one line and the events on the next, separated by
/// spaces. Returns the length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn list_names() -> usize {
    let events: Vec<_> = Event::ALL.iter().map(|event| event.name()).collect();
    let names = format!("{}\n{}", Theme::NAMES.join(" "), events.join(" "));
    let length = names.len();
    NAMES.set(names);
    length
}

/// Where the text from [`list_names`] starts.
#[unsafe(no_mangle)]
pub extern "C" fn names_start() -> *const u8 {
    NAMES.with_borrow(|names| names.as_ptr())
}

/// Renders an event from an adjusted theme. `theme` and `event` are positions in
/// the lists from [`list_names`].
fn event_sound(
    theme: usize,
    event: usize,
    cents: f32,
    pitch: f32,
    length: f32,
    brightness: f32,
) -> Option<Sound> {
    let theme: Theme = Theme::NAMES.get(theme)?.parse().ok()?;
    let theme = theme.transpose(pitch).stretch(length).brighten(brightness);
    let recipe = theme.recipe(*Event::ALL.get(event)?).clone();
    Some(recipe.transpose(cents).render())
}

/// Keeps a sound for [`samples_start`] and returns its number of samples.
fn store(sound: Option<Sound>) -> usize {
    let length = sound.as_ref().map_or(0, |sound| sound.samples().len());
    SOUND.set(sound);
    length
}

/// Renders an event from an adjusted theme, then shifts it in pitch by a further
/// `cents`. Returns the number of samples, or 0 when there is no such theme or
/// event.
#[unsafe(no_mangle)]
pub extern "C" fn render(
    theme: usize,
    event: usize,
    cents: f32,
    pitch: f32,
    length: f32,
    brightness: f32,
) -> usize {
    store(event_sound(theme, event, cents, pitch, length, brightness))
}

/// Where the samples from [`render`] start.
#[unsafe(no_mangle)]
pub extern "C" fn samples_start() -> *const f32 {
    SOUND.with_borrow(|sound| match sound {
        Some(sound) => sound.samples().as_ptr(),
        None => std::ptr::null(),
    })
}

/// Samples per second of the sound from [`samples_start`].
#[unsafe(no_mangle)]
pub extern "C" fn samples_rate() -> u32 {
    SOUND.with_borrow(|sound| sound.as_ref().map_or(0, Sound::sample_rate))
}

/// Samples per second of every event.
#[unsafe(no_mangle)]
pub extern "C" fn sample_rate() -> u32 {
    earcon::SAMPLE_RATE
}

/// Largest file that the page accepts, in bytes.
const MAX_FILE: usize = 5_000_000;
/// Most samples in a clip: 30 seconds at the highest rate that earcon reads.
const MAX_CLIP: usize = 30 * 192_000;

/// Makes room for a file of `length` bytes and returns where to write it.
#[unsafe(no_mangle)]
pub extern "C" fn file_start(length: usize) -> *mut u8 {
    FILE.with_borrow_mut(|file| {
        *file = vec![0; length.min(MAX_FILE)];
        file.as_mut_ptr()
    })
}

/// Reads the file from [`file_start`] as WAV. Returns the number of samples,
/// read like those of [`render`], or 0 when earcon cannot read it.
#[unsafe(no_mangle)]
pub extern "C" fn read_wav() -> usize {
    store(Sound::from_wav(&FILE.take()).ok())
}

/// Makes room for a clip of `length` samples at `rate` and returns where to
/// write it.
#[unsafe(no_mangle)]
pub extern "C" fn clip_start(length: usize, rate: u32) -> *mut f32 {
    CLIP.with_borrow_mut(|clip| {
        *clip = (vec![0.0; length.min(MAX_CLIP)], rate);
        clip.0.as_mut_ptr()
    })
}

/// Starts a mix with the whole clip. Returns the number of samples, read like
/// those of [`render`].
#[unsafe(no_mangle)]
pub extern "C" fn mix_start() -> usize {
    store(CLIP.with_borrow(|(samples, rate)| Sound::from_samples(samples.as_slice(), *rate).ok()))
}

/// Keeps the part of the mix between two times, in milliseconds.
#[unsafe(no_mangle)]
pub extern "C" fn mix_trim(from: f32, to: f32) -> usize {
    store(SOUND.take().map(|sound| sound.trim(from, to)))
}

/// Sets the loudness of the mix so far.
#[unsafe(no_mangle)]
pub extern "C" fn mix_level(level: f32) -> usize {
    store(SOUND.take().map(|sound| sound.level(level)))
}

/// Adds an event to the mix, played `times` times with `gap` milliseconds in
/// between.
///
/// `place` is 0 to start it `offset` milliseconds into the mix, 1 to put it
/// `offset` milliseconds after the mix and 2 to put it that long before.
#[allow(clippy::too_many_arguments)]
#[unsafe(no_mangle)]
pub extern "C" fn mix_event(
    place: u32,
    offset: f32,
    times: usize,
    gap: f32,
    theme: usize,
    event: usize,
    pitch: f32,
    length: f32,
    brightness: f32,
) -> usize {
    let Some(mix) = SOUND.take() else {
        return 0;
    };
    let Some(once) = event_sound(theme, event, 0.0, pitch, length, brightness) else {
        return store(Some(mix));
    };
    let event = once.pad(gap).repeat(times.saturating_sub(1)).then(&once);
    store(Some(match place {
        0 => mix.mix_at(&event, offset),
        1 => mix.pad(offset).then(&event),
        _ => event.pad(offset).then(&mix),
    }))
}

/// Encodes the last sound from [`render`] or the mix as a WAV file and
/// returns its length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn encode_wav() -> usize {
    let wav = SOUND.with_borrow(|sound| sound.as_ref().map(Sound::to_wav).unwrap_or_default());
    let length = wav.len();
    WAV.set(wav);
    length
}

/// Where the file from [`encode_wav`] starts.
#[unsafe(no_mangle)]
pub extern "C" fn wav_start() -> *const u8 {
    WAV.with_borrow(|wav| wav.as_ptr())
}
