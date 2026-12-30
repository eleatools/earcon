//! Checks on the public API and on every built-in sound.

use earcon::{Event, Layer, Recipe, Sound, SoundError, Theme, Wave};

fn themes() -> impl Iterator<Item = (&'static str, Theme)> {
    Theme::NAMES
        .iter()
        .map(|name| (*name, name.parse().unwrap()))
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |max, s| s.abs().max(max))
}

#[test]
fn built_in_sounds_are_short_audible_and_clean() {
    for (name, theme) in themes() {
        for &event in Event::ALL {
            let sound = theme.render(event);
            let s = sound.samples();
            let ms = sound.duration().as_millis();
            let limit = if matches!(event, Event::Click | Event::Select) {
                90
            } else {
                650
            };
            assert!((10..=limit).contains(&ms), "{name}/{event} lasts {ms} ms");
            assert!(
                (0.05..=0.61).contains(&peak(s)),
                "{name}/{event} peaks at {}",
                peak(s)
            );
            // A jump at either end is heard as a pop.
            assert!(
                s[0].abs() < 0.02 && s[s.len() - 1].abs() < 0.02,
                "{name}/{event} pops"
            );
            let mean = s.iter().sum::<f32>() / s.len() as f32;
            assert!(
                mean.abs() < 0.02,
                "{name}/{event} has a DC offset of {mean}"
            );
        }
    }
}

#[test]
fn every_sound_is_different() {
    let all: Vec<_> = themes()
        .flat_map(|(name, theme)| Event::ALL.iter().map(move |&e| (name, e, theme.render(e))))
        .collect();
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert!(a.2 != b.2, "{}/{} equals {}/{}", a.0, a.1, b.0, b.1);
        }
    }
}

#[test]
fn rendering_is_repeatable() {
    assert_eq!(
        Theme::crisp().render(Event::Open),
        Theme::crisp().render(Event::Open)
    );
}

#[test]
fn names_round_trip() {
    for &event in Event::ALL {
        assert_eq!(event.name().parse(), Ok(event));
    }
    assert!("nope".parse::<Event>().is_err());
    assert!("nope".parse::<Theme>().is_err());
}

#[test]
fn an_override_changes_only_its_event() {
    let recipe = Recipe::new().layer(Layer::new(Wave::Sine, 500.0));
    let theme = Theme::soft().with(Event::Error, recipe.clone());
    assert_eq!(theme.recipe(Event::Error), &recipe);
    assert_eq!(theme.recipe(Event::Info), Theme::soft().recipe(Event::Info));
}

#[test]
fn tones_have_the_requested_pitch() {
    for wave in [Wave::Sine, Wave::Triangle, Wave::Square] {
        let sound = Recipe::new()
            .layer(Layer::new(wave, 1000.0).hold(990.0).decay(8.0))
            .render();
        let rising = sound
            .samples()
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count();
        assert!((995..=1003).contains(&rising), "{wave:?}: {rising} cycles");
    }
}

#[test]
fn bad_recipes_stay_harmless() {
    assert!(Recipe::new().render().samples().is_empty());
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 0.0, 1e30] {
        for wave in [Wave::Sine, Wave::Triangle, Wave::Square, Wave::Noise] {
            let layer = Layer::new(wave, bad)
                .glide(bad)
                .attack(bad)
                .hold(bad)
                .decay(bad)
                .gain(bad)
                .pulse(bad)
                .ring(bad, bad)
                .steps(u32::MAX);
            for rate in [0, 8_000, 48_000] {
                let sound = Recipe::new()
                    .layer(layer)
                    .layer(Layer::new(wave, 440.0))
                    .level(bad)
                    .render_at(rate);
                assert!(
                    sound.samples().iter().all(|s| s.abs() <= 0.61),
                    "{wave:?} with {bad}"
                );
                assert!(sound.duration().as_secs() <= 10);
            }
        }
    }
}

#[test]
fn wav_header_matches_the_data() {
    let sound = Theme::soft().render(Event::Info);
    let wav = sound.to_wav();
    let u32_at = |i: usize| u32::from_le_bytes(wav[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!(
        (&wav[..4], &wav[8..16], &wav[36..40]),
        (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..])
    );
    assert_eq!(u32_at(4), wav.len() - 8);
    assert_eq!(u32_at(24), 48_000);
    assert_eq!(u32_at(40), sound.samples().len() * 2);
    assert_eq!(wav.len(), 44 + sound.samples().len() * 2);
}

/// Upward zero crossings in part of a one-second sound.
fn cycles(samples: &[f32]) -> usize {
    samples
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .count()
}

#[test]
fn steps_hold_each_pitch() {
    let layer = Layer::new(Wave::Sine, 1000.0)
        .glide(4000.0)
        .steps(3)
        .hold(990.0)
        .decay(8.0);
    let sound = Recipe::new().layer(layer).render();
    // Three equal parts at 1000, 2000 and 4000 Hz, each measured for 0.25 s.
    for (start, expected) in [(2_000, 250), (18_000, 500), (34_000, 1000)] {
        let found = cycles(&sound.samples()[start..start + 12_000]);
        assert!(
            found.abs_diff(expected) <= 3,
            "{found} cycles, expected {expected}"
        );
    }
}

#[test]
fn pulse_switches_the_sound_off_and_on() {
    let layer = Layer::new(Wave::Sine, 2000.0)
        .pulse(50.0)
        .hold(990.0)
        .decay(8.0);
    let sound = Recipe::new().layer(layer).render();
    // One pulse lasts 960 samples: loud at its start, silent in its middle.
    let part = |from: usize| peak(&sound.samples()[from..from + 100]);
    assert!(part(9_600) > 0.1);
    assert!(part(9_600 + 430) < 0.001);
}

#[test]
fn ring_adds_overtones() {
    let plain = Layer::new(Wave::Sine, 1000.0);
    let render = |layer| Recipe::new().layer(layer).render();
    assert_ne!(render(plain), render(plain.ring(1.4, 1.0)));
    assert_eq!(render(plain), render(plain.ring(1.4, 0.0)));
}

#[test]
fn then_joins_sounds_end_to_end() {
    let (a, b) = (
        Theme::hud().render(Event::Start),
        Theme::soft().render(Event::Success),
    );
    let joined = a.then(&b);
    assert_eq!(joined.samples(), [a.samples(), b.samples()].concat());
}

#[test]
fn mix_adds_sounds_without_clipping() {
    let (a, b) = (
        Theme::soft().render(Event::Info),
        Theme::soft().render(Event::Complete),
    );
    let mixed = a.mix(&b);
    assert_eq!(mixed, b.mix(&a));
    assert_eq!(mixed.duration(), a.duration().max(b.duration()));
    assert_eq!(mixed.samples()[1000], a.samples()[1000] + b.samples()[1000]);

    let loud = Theme::crisp().render(Event::Danger);
    let stacked = loud.mix(&loud).mix(&loud);
    assert!((0.99..=1.0).contains(&peak(stacked.samples())));
}

#[test]
fn mix_at_starts_the_other_sound_later() {
    let theme = Theme::soft();
    let (a, b) = (theme.render(Event::Info), theme.render(Event::Click));
    let start = a.samples().len() / 2;
    let ms = start as f32 / a.sample_rate() as f32 * 1000.0;
    let mixed = a.mix_at(&b, ms);
    assert_eq!(mixed.samples()[..start], a.samples()[..start]);
    assert_eq!(
        mixed.samples()[start + 100],
        a.samples()[start + 100] + b.samples()[100]
    );

    // Starting after the end leaves silence in between.
    let gap = a.mix_at(&b, a.duration().as_secs_f32() * 1000.0 + 50.0);
    assert_eq!(gap, a.pad(50.0).then(&b));

    for bad in [-5.0, f32::NAN] {
        assert_eq!(a.mix_at(&b, bad), a.mix(&b));
    }
    for huge in [f32::MAX, f32::INFINITY, 599_990.0] {
        assert!(a.mix_at(&b, huge).duration().as_secs() <= 600);
    }
}

#[test]
fn trim_keeps_the_part_in_between() {
    let sound = Theme::soft().render(Event::Complete);
    let all = sound.samples();
    assert_eq!(sound.trim(0.0, f32::INFINITY), sound);
    assert_eq!(sound.trim(f32::NAN, f32::INFINITY), sound);

    // 48 samples per millisecond, faded only where something was cut off.
    let middle = sound.trim(50.0, 150.0);
    assert_eq!(middle.samples().len(), 4800);
    assert_eq!(middle.samples()[2400], all[2400 + 2400]);
    assert_eq!(middle.samples()[0], 0.0);
    assert_eq!(middle.samples()[4799], 0.0);
    let start = sound.trim(0.0, 100.0);
    assert_eq!(start.samples()[..4000], all[..4000]);
    let end = sound.trim(100.0, f32::INFINITY);
    assert_eq!(end.samples()[200..], all[5000..]);

    for (from, to) in [(200.0, 100.0), (1e9, 2e9), (0.0, -1.0), (0.0, f32::NAN)] {
        assert!(sound.trim(from, to).samples().is_empty());
    }
    let tiny = sound.trim(50.0, 51.0);
    assert_eq!(tiny.samples().len(), 48);
}

#[test]
fn repeat_and_pad_control_length() {
    let sound = Theme::retro().render(Event::Click);
    let padded = sound.pad(100.0);
    assert_eq!(padded.samples().len(), sound.samples().len() + 4_800);
    assert_eq!(padded.repeat(3), padded.then(&padded).then(&padded));
    assert!(sound.repeat(0).samples().is_empty());
    for bad in [f32::NAN, f32::NEG_INFINITY, -5.0] {
        assert_eq!(sound.pad(bad), sound);
    }
    assert!(sound.pad(f32::INFINITY).duration().as_secs() <= 10);
}

#[test]
fn combining_keeps_pitch_and_length_across_sample_rates() {
    let tone = Recipe::new().layer(Layer::new(Wave::Sine, 1000.0).hold(990.0).decay(8.0));
    let empty = Recipe::new().render_at(48_000);
    for rate in [22_050, 44_100, 96_000] {
        let converted = empty.then(&tone.render_at(rate));
        assert_eq!(converted.sample_rate(), 48_000);
        assert!(converted.samples().len().abs_diff(48_000) <= 5);
        assert!(cycles(converted.samples()).abs_diff(1000) <= 3);
    }
}

#[test]
fn combined_sounds_stop_at_ten_minutes() {
    let sound = Recipe::new()
        .layer(Layer::new(Wave::Sine, 440.0))
        .render_at(8_000);
    let longest = sound.repeat(usize::MAX);
    let seconds = longest.duration().as_secs_f64();
    assert!((599.0..=600.0).contains(&seconds), "{seconds} s");
    assert!(longest.then(&longest).pad(10_000.0).duration().as_secs() <= 600);
    assert!(longest.mix(&longest).duration().as_secs() <= 600);
    assert!(
        Recipe::new()
            .render()
            .repeat(usize::MAX)
            .samples()
            .is_empty()
    );
}

#[test]
fn a_sound_cut_at_ten_seconds_does_not_pop() {
    let layer = Layer::new(Wave::Sine, 440.0).hold(10_000.0).decay(10_000.0);
    let sound = Recipe::new().layer(layer).render_at(8_000);
    assert_eq!(sound.duration().as_secs(), 10);
    assert!(sound.samples().last().unwrap().abs() < 0.001);
}

/// Random recipes, including NaN, infinities and extreme values.
#[test]
fn random_recipes_render_safely() {
    let mut state = 0x2545_F491_u32;
    let mut random = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for _ in 0..300 {
        // Any bit pattern a quarter of the time, otherwise a plausible value.
        let mut value = |max: f32| match random() % 4 {
            0 => f32::from_bits(random()),
            _ => random() as f32 / u32::MAX as f32 * max,
        };
        let mut recipe = Recipe::new();
        for wave in [Wave::Sine, Wave::Triangle, Wave::Square, Wave::Noise] {
            let layer = Layer::new(wave, value(24_000.0))
                .glide(value(24_000.0))
                .steps(value(20.0) as u32)
                .pulse(value(200.0))
                .ring(value(5.0), value(8.0))
                .at(value(20.0).min(50.0))
                .attack(value(10.0).min(50.0))
                .hold(value(20.0).min(50.0))
                .decay(value(20.0).min(50.0))
                .gain(value(2.0));
            recipe = recipe.layer(layer);
        }
        let recipe = recipe
            .level(value(1.0))
            .transpose(value(2_400.0))
            .brighten(value(1.0));
        let sound = recipe.render_at(value(96_000.0) as u32);
        let combined = sound.pad(value(50.0).min(50.0)).then(&sound).mix(&sound);
        for sample in sound.samples().iter().chain(combined.samples()) {
            assert!(sample.abs() <= 1.0, "{sample} from {recipe:?}");
        }
    }
}

#[test]
fn adjustments_reach_every_sound_in_a_theme() {
    let mine = Recipe::new().layer(Layer::new(Wave::Sine, 500.0));
    let theme = Theme::hud().with(Event::Info, mine);
    let adjusted = theme.clone().transpose(-300.0).stretch(1.5).brighten(0.5);
    for &event in Event::ALL {
        let expected = theme
            .recipe(event)
            .clone()
            .transpose(-300.0)
            .stretch(1.5)
            .brighten(0.5);
        assert_eq!(adjusted.recipe(event), &expected);
        let ratio = adjusted.render(event).duration().as_secs_f64()
            / theme.render(event).duration().as_secs_f64();
        assert!(
            (1.49..=1.51).contains(&ratio),
            "{event} is {ratio} times as long"
        );
    }
}

#[test]
fn neutral_adjustments_change_nothing() {
    let theme = Theme::soft();
    assert_eq!(
        theme.clone().transpose(0.0).stretch(1.0).brighten(0.0),
        theme
    );
}

#[test]
fn brightness_shifts_the_balance_between_low_and_high() {
    let low = Layer::new(Wave::Sine, 300.0).hold(400.0);
    let high = Layer::new(Wave::Sine, 5_000.0).hold(400.0);
    // More high frequencies give more change from sample to sample.
    let sharpness = |amount| {
        let sound = Recipe::new()
            .layer(low)
            .layer(high)
            .brighten(amount)
            .render();
        let s = sound.samples();
        let change: f32 = s.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
        change / s.iter().map(|v| v * v).sum::<f32>()
    };
    let steps = [-5.0, -1.0, -0.5, 0.0, 0.5, 1.0, 5.0].map(sharpness);
    assert!(
        steps[1..6].windows(2).all(|w| w[1] > w[0] * 1.05),
        "{steps:?}"
    );
    // Values outside the range count as its ends.
    assert_eq!((steps[0], steps[6]), (steps[1], steps[5]));
}

#[test]
fn adjusted_themes_stay_audible_and_clean() {
    for (name, theme) in themes() {
        for (cents, factor, amount) in [
            (-1200.0, 0.5, -1.0),
            (1200.0, 0.5, 1.0),
            (-1200.0, 2.0, 1.0),
            (1200.0, 2.0, -1.0),
        ] {
            let theme = theme
                .clone()
                .transpose(cents)
                .stretch(factor)
                .brighten(amount);
            for &event in Event::ALL {
                let sound = theme.render(event);
                let s = sound.samples();
                assert!(
                    (0.03..=0.61).contains(&peak(s)),
                    "{name}/{event} peaks at {}",
                    peak(s)
                );
                assert!(
                    s[0].abs() < 0.05 && s[s.len() - 1].abs() < 0.02,
                    "{name}/{event} pops"
                );
            }
        }
    }
}

/// A WAV file with the given format fields and data.
fn wav(format: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
    let frame = channels.wrapping_mul(bits / 8);
    let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
    file.extend(format.to_le_bytes());
    file.extend(channels.to_le_bytes());
    file.extend(rate.to_le_bytes());
    file.extend(rate.wrapping_mul(u32::from(frame)).to_le_bytes());
    file.extend(frame.to_le_bytes());
    file.extend(bits.to_le_bytes());
    file.extend(b"data");
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(data);
    file
}

#[test]
fn from_wav_reads_what_to_wav_writes() {
    for (_, theme) in themes() {
        let file = theme.render(Event::Complete).to_wav();
        assert_eq!(Sound::from_wav(&file).unwrap().to_wav(), file);
    }
}

#[test]
fn from_wav_reads_every_supported_encoding() {
    let cases: [(u16, u16, Vec<u8>); 6] = [
        (1, 8, vec![255, 128, 1]),
        (
            1,
            16,
            [i16::MAX, 0, -i16::MAX]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        ),
        (1, 24, vec![0xFF, 0xFF, 0x7F, 0, 0, 0, 0x01, 0, 0x80]),
        (
            1,
            32,
            [i32::MAX, 0, -i32::MAX]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        ),
        (
            3,
            32,
            [1.0_f32, 0.0, -1.0]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        ),
        (
            3,
            64,
            [1.0_f64, 0.0, -1.0]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        ),
    ];
    for (format, bits, data) in cases {
        let sound = Sound::from_wav(&wav(format, 1, 44_100, bits, &data)).unwrap();
        assert_eq!(sound.sample_rate(), 44_100);
        assert_eq!(
            sound.samples(),
            [1.0, 0.0, -1.0],
            "format {format}, {bits} bits"
        );
    }
}

#[test]
fn from_wav_averages_channels_and_skips_other_chunks() {
    let stereo = wav(
        3,
        2,
        48_000,
        32,
        &[0.5_f32, 0.25, -1.0, 1.0].map(f32::to_le_bytes).concat(),
    );
    assert_eq!(Sound::from_wav(&stereo).unwrap().samples(), [0.375, 0.0]);

    // An unknown chunk of odd length, with its padding byte, before the format.
    let mut extra = stereo[..12].to_vec();
    extra.extend(b"LIST\x03\0\0\0abc\0");
    extra.extend(&stereo[12..]);
    assert_eq!(Sound::from_wav(&extra), Sound::from_wav(&stereo));
}

#[test]
fn from_wav_explains_what_is_wrong() {
    let good = wav(1, 1, 48_000, 16, &[0; 8]);
    assert_eq!(Sound::from_wav(b""), Err(SoundError::NotWav));
    assert_eq!(Sound::from_wav(b"ID3 an mp3 file"), Err(SoundError::NotWav));
    assert_eq!(Sound::from_wav(&good[..36]), Err(SoundError::Damaged));
    assert_eq!(
        Sound::from_wav(&wav(1, 0, 48_000, 16, &[0; 8])),
        Err(SoundError::Damaged)
    );
    assert_eq!(
        Sound::from_wav(&wav(1, 1, 0, 16, &[0; 8])),
        Err(SoundError::SampleRate(0))
    );
    let compressed = SoundError::Encoding { format: 2, bits: 4 };
    assert_eq!(
        Sound::from_wav(&wav(2, 1, 48_000, 4, &[0; 8])),
        Err(compressed)
    );
}

#[test]
fn from_wav_survives_damaged_files() {
    let good = wav(1, 2, 48_000, 24, &[7; 60]);
    let check = |file: &[u8]| {
        if let Ok(sound) = Sound::from_wav(file) {
            assert!(sound.samples().iter().all(|s| s.abs() <= 1.0));
            assert!(sound.samples().len() <= file.len());
        }
    };
    for end in 0..good.len() {
        check(&good[..end]);
    }
    for at in 0..good.len() {
        for value in [0, 1, 3, 0x7F, 0x80, 0xFE, 0xFF] {
            let mut file = good.clone();
            file[at] = value;
            check(&file);
            // The largest possible number, wherever a field may start.
            let end = (at + 4).min(file.len());
            file[at..end].fill(0xFF);
            check(&file);
        }
    }
}

#[test]
fn from_samples_accepts_only_safe_audio() {
    let odd = [0.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 3.0];
    let sound = Sound::from_samples(odd, 48_000).unwrap();
    assert_eq!(sound.samples(), [0.5, 0.0, 1.0, -1.0, 1.0]);
    for rate in [0, 7_999, 192_001, u32::MAX] {
        assert_eq!(
            Sound::from_samples(odd, rate),
            Err(SoundError::SampleRate(rate))
        );
    }
    let long = Sound::from_samples(vec![0.0; 8_000 * 601], 8_000).unwrap();
    assert_eq!(long.duration().as_secs(), 600);
}

#[test]
fn level_matches_the_loudness_of_recipes() {
    let tone = |gain: f32| {
        let samples: Vec<f32> = (0..24_000).map(|i| (i as f32 * 0.1).sin() * gain).collect();
        Sound::from_samples(samples, 48_000).unwrap()
    };
    // However loud the original, the result is the same.
    let (quiet, loud) = (tone(0.01).level(0.8), tone(1.0).level(0.8));
    assert!((peak(quiet.samples()) - peak(loud.samples())).abs() < 0.001);
    assert!((peak(tone(1.0).level(0.4).samples()) * 2.0 - peak(loud.samples())).abs() < 0.001);

    // A recipe's own level gives its own loudness back.
    let recipe = Recipe::new()
        .layer(Layer::new(Wave::Sine, 700.0))
        .level(0.6);
    let (rendered, releveled) = (
        recipe.render(),
        recipe.clone().level(1.0).render().level(0.6),
    );
    assert!((peak(rendered.samples()) - peak(releveled.samples())).abs() < 0.001);

    for bad in [f32::NAN, -1.0, 0.0] {
        assert_eq!(peak(loud.level(bad).samples()), 0.0);
    }
    assert_eq!(loud.level(f32::INFINITY), loud.level(1.0));
    assert_eq!(peak(tone(0.0).level(1.0).samples()), 0.0);
}
