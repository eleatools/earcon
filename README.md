# earcon

[![Version on crates.io](https://img.shields.io/crates/v/earcon)](https://crates.io/crates/earcon) [![Documentation](https://img.shields.io/docsrs/earcon)](https://docs.rs/earcon)

Short notification and UI sounds for Rust apps, synthesized from code. No audio files and no dependencies.

**[Hear every sound in your browser](https://eleatools.github.io/earcon/)**

```sh
cargo add earcon
```

Or add it to `Cargo.toml` yourself:

```toml
[dependencies]
earcon = "0.2"
```

Your app names an event, and a theme decides how it sounds.

```rust
use earcon::{Event, Theme};

let sound = Theme::soft().render(Event::Success);
let samples: &[f32] = sound.samples(); // mono, 48 kHz
let wav: Vec<u8> = sound.to_wav();
```

## Play sounds

earcon makes the sounds and leaves playing them to your app, so that it works with any audio library. Every sound is available as samples or as a WAV file in memory. With [rodio](https://crates.io/crates/rodio), for example:

```rust,ignore
use std::num::NonZero;

use earcon::{Event, Theme};
use rodio::{DeviceSinkBuilder, buffer::SamplesBuffer};

// Keep the device alive for as long as sounds should play.
let device = DeviceSinkBuilder::open_default_sink()?;

let sound = Theme::soft().render(Event::Success);
let rate = NonZero::new(sound.sample_rate()).unwrap();
let mono = NonZero::new(1).unwrap();
device.mixer().add(SamplesBuffer::new(mono, rate, sound.samples()));
```

On a given machine and build, an event always renders to the same samples. Render the sounds an app needs once and reuse them, and do it outside any real-time audio callback.

## Themes

- `soft`: round, chimey bells
- `crisp`: short, dry and minimal
- `retro`: square-wave beeps
- `hud`: high, sharp blips and buzzes

## Events

- **Status:** `Info`, `Success`, `Warning`, `Error`, `Danger`
- **Interaction:** `Click`, `ToggleOn`, `ToggleOff`, `Open`, `Close`, `Select`, `Delete`, `Denied`
- **Activity:** `Notification`, `Message`, `Send`, `Start`, `Stop`, `Complete`, `Cancel`, `Connect`, `Disconnect`, `Reminder`

New events may be added, so a `match` on `Event` needs a fallback arm.

## Your own sounds

Stack layers into a recipe, then use it in a theme or render it directly. Times are in milliseconds.

```rust
use earcon::{Event, Layer, Recipe, Theme, Wave};

let recipe = Recipe::new()
    .layer(Layer::new(Wave::Sine, 660.0).decay(120.0))
    .layer(Layer::new(Wave::Sine, 440.0).at(100.0).decay(250.0));

let theme = Theme::soft().with(Event::Error, recipe);
```

A layer can also glide in `steps`, `pulse` on and off, or `ring` like metal.

Loudness is evened out when rendering. Use `Recipe::level` to make a sound quieter.

## Adjust a theme

Three controls change every sound in a theme together, your own recipes included, so that they keep matching:

```rust
use earcon::Theme;

let theme = Theme::soft()
    .transpose(-300.0) // pitch, in cents: 100 is a semitone
    .stretch(1.2)      // length: 1 leaves it as it is
    .brighten(0.4);    // from -1 (darker) to 1 (brighter)
```

A single recipe has the same three methods.

## Combine sounds

Rendered sounds can be joined, layered and repeated, even across themes. `pad` adds a gap, in milliseconds.

```rust
use earcon::{Event, Theme};

let start = Theme::hud().render(Event::Start);
let success = Theme::soft().render(Event::Success);

let sequence = start.pad(80.0).then(&success);
let together = start.mix(&success);
let overlapping = start.mix_at(&success, 100.0); // starts 100 ms in
let three_times = success.pad(100.0).repeat(3);
```

Your own audio can join in too, from a WAV file or from samples. `trim` keeps a part of it, in milliseconds, and `level` makes it about as loud as the other sounds:

```rust,ignore
use earcon::{Event, Sound, Theme};

let chime = Sound::from_wav(include_bytes!("chime.wav"))?;
let chime = chime.trim(200.0, 900.0).level(0.8);
let sound = chime.then(&Theme::soft().render(Event::Success));
```

A recipe can also be shifted in pitch, for example to make a tick that rises with a progress bar:

```rust
use earcon::{Event, Theme};

let progress = 0.4; // from 0 to 1
let octave = 1200.0; // in cents
let tick = Theme::crisp().recipe(Event::Select).clone().transpose(progress * octave).render();
```

## Preview

```sh
cargo run --example preview soft            # every sound in one theme
cargo run --example preview all success     # one event in every theme
cargo run --example preview -- --export wav # write WAV files
```

## More

- [Preview page](https://eleatools.github.io/earcon/): try the sounds in a small app, adjust them and copy the code
- [Documentation](https://docs.rs/earcon)
- [Changelog](https://github.com/eleatools/earcon/blob/main/CHANGELOG.md)
- [Security policy](https://github.com/eleatools/earcon/blob/main/SECURITY.md)

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
