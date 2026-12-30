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

/// Renders an event from an adjusted theme, then shifts it in pitch by a further
/// `cents`. `theme` and `event` are positions in the lists from [`list_names`]. Returns the number of samples, or 0 when
/// there is no such theme or event.
#[unsafe(no_mangle)]
pub extern "C" fn render(
    theme: usize,
    event: usize,
    cents: f32,
    pitch: f32,
    length: f32,
    brightness: f32,
) -> usize {
    let theme = Theme::NAMES
        .get(theme)
        .and_then(|name| name.parse::<Theme>().ok());
    let (Some(theme), Some(&event)) = (theme, Event::ALL.get(event)) else {
        SOUND.set(None);
        return 0;
    };
    let theme = theme.transpose(pitch).stretch(length).brighten(brightness);
    let sound = theme.recipe(event).clone().transpose(cents).render();
    let length = sound.samples().len();
    SOUND.set(Some(sound));
    length
}

/// Where the samples from [`render`] start.
#[unsafe(no_mangle)]
pub extern "C" fn samples_start() -> *const f32 {
    SOUND.with_borrow(|sound| match sound {
        Some(sound) => sound.samples().as_ptr(),
        None => std::ptr::null(),
    })
}

/// Samples per second of every rendered sound.
#[unsafe(no_mangle)]
pub extern "C" fn sample_rate() -> u32 {
    earcon::SAMPLE_RATE
}
