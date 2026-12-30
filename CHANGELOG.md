# Changelog

## 0.3.0 - 2026-12-30

- `Sound::from_wav` and `Sound::from_samples`, to combine your own audio with other sounds
- `Sound::level`, to match its loudness to theirs
- `Sound::trim`, to keep a part of a sound
- `Sound::mix_at`, to start one sound partway through another

## 0.2.0 - 2026-12-30

- `transpose`, `stretch` and `brighten` on `Theme`, to adjust all its sounds together
- `stretch` and `brighten` on `Recipe`
- A [preview page](https://eleatools.github.io/earcon/) to hear and adjust the sounds in the browser

## 0.1.0 - 2026-12-30

First release.

- 23 events for status, interaction and activity
- Four themes: `soft`, `crisp`, `retro` and `hud`
- Recipes for custom sounds, built from sine, triangle, square and noise layers with glides, steps, pulses and a metallic ring
- `then`, `mix`, `repeat` and `pad` to combine sounds
- Output as samples or as a WAV file in memory
- A `preview` example that plays the sounds or exports them
