//! The built-in sound sets.
//!
//! In every theme, open and close mirror each other, as do on and off. Success
//! and start rise in pitch, while error and cancel fall.

use std::str::FromStr;

use crate::{Event, Layer, Recipe, Sound, UnknownName, Wave, Wave::*};

/// A recipe for every [`Event`], in one consistent style.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    recipes: Vec<Recipe>, // indexed by `Event as usize`
}

impl Theme {
    /// Names accepted by [`str::parse`].
    pub const NAMES: &'static [&'static str] = &["soft", "crisp", "retro", "hud"];

    /// Round, chimey bells.
    pub fn soft() -> Self {
        Self::from_fn(soft)
    }

    /// Short, dry and minimal.
    pub fn crisp() -> Self {
        Self::from_fn(crisp)
    }

    /// Square-wave beeps.
    pub fn retro() -> Self {
        Self::from_fn(retro)
    }

    /// High, sharp blips and buzzes.
    pub fn hud() -> Self {
        Self::from_fn(hud)
    }

    /// Builds a theme from scratch.
    pub fn from_fn(recipe: impl FnMut(Event) -> Recipe) -> Self {
        Self {
            recipes: Event::ALL.iter().copied().map(recipe).collect(),
        }
    }

    /// Replaces the sound for one event.
    #[must_use]
    pub fn with(mut self, event: Event, recipe: Recipe) -> Self {
        self.recipes[event as usize] = recipe;
        self
    }

    /// Shifts every sound by the same interval, in cents. See
    /// [`Recipe::transpose`].
    ///
    /// This and the other adjustments change the recipes the theme holds at that
    /// moment, including your own:
    ///
    /// ```
    /// use earcon::{Event, Layer, Recipe, Theme, Wave};
    ///
    /// let mine = Recipe::new().layer(Layer::new(Wave::Sine, 440.0));
    /// let theme = Theme::soft()
    ///     .with(Event::Error, mine)
    ///     .transpose(-300.0)
    ///     .stretch(1.2)
    ///     .brighten(0.4);
    /// # theme.render(Event::Error);
    /// ```
    #[must_use]
    pub fn transpose(self, cents: f32) -> Self {
        self.map(|recipe| recipe.transpose(cents))
    }

    /// Makes every sound longer or shorter. See [`Recipe::stretch`].
    #[must_use]
    pub fn stretch(self, factor: f32) -> Self {
        self.map(|recipe| recipe.stretch(factor))
    }

    /// Makes every sound brighter or darker. See [`Recipe::brighten`].
    #[must_use]
    pub fn brighten(self, amount: f32) -> Self {
        self.map(|recipe| recipe.brighten(amount))
    }

    fn map(self, change: impl FnMut(Recipe) -> Recipe) -> Self {
        Self {
            recipes: self.recipes.into_iter().map(change).collect(),
        }
    }

    /// The recipe for an event, for example to tweak it.
    pub fn recipe(&self, event: Event) -> &Recipe {
        &self.recipes[event as usize]
    }

    /// Renders an event at [`SAMPLE_RATE`](crate::SAMPLE_RATE).
    pub fn render(&self, event: Event) -> Sound {
        self.recipe(event).render()
    }
}

impl FromStr for Theme {
    type Err = UnknownName;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "soft" => Ok(Self::soft()),
            "crisp" => Ok(Self::crisp()),
            "retro" => Ok(Self::retro()),
            "hud" => Ok(Self::hud()),
            _ => Err(UnknownName(s.to_owned())),
        }
    }
}

/// Frequency of a MIDI note. 69 is A4, 440 Hz; 12 steps is an octave.
fn hz(note: f32) -> f32 {
    440.0 * 2.0_f32.powf((note - 69.0) / 12.0)
}

/// Plays `(note, start_ms)` pairs with one instrument.
fn play<const N: usize>(notes: &[(f32, f32)], instrument: impl Fn(f32) -> [Layer; N]) -> Recipe {
    let mut recipe = Recipe::new();
    for &(note, start) in notes {
        for layer in instrument(hz(note)) {
            recipe = recipe.layer(layer.at(start));
        }
    }
    recipe
}

fn slide(wave: Wave, from: f32, to: f32) -> Layer {
    Layer::new(wave, hz(from)).glide(hz(to))
}

/// A mellow bell: a sine plus quieter overtones that die away sooner.
fn bell(decay: f32) -> impl Fn(f32) -> [Layer; 3] {
    move |f| {
        [
            Layer::new(Sine, f).attack(5.0).decay(decay),
            Layer::new(Sine, f * 2.0)
                .attack(4.0)
                .decay(decay * 0.6)
                .gain(0.22),
            Layer::new(Sine, f * 4.0)
                .attack(3.0)
                .decay(decay * 0.25)
                .gain(0.1),
        ]
    }
}

fn soft(event: Event) -> Recipe {
    match event {
        Event::Info => play(&[(79.0, 0.0)], bell(320.0)).level(0.75),
        Event::Success => {
            play(&[(72.0, 0.0), (76.0, 70.0), (79.0, 140.0)], bell(320.0)).level(0.85)
        }
        Event::Warning => play(&[(74.0, 0.0), (74.0, 150.0)], bell(240.0)).level(0.9),
        Event::Error => play(&[(67.0, 0.0), (63.0, 120.0)], bell(300.0)).level(0.95),
        Event::Danger => play(
            &[(75.0, 0.0), (69.0, 90.0), (75.0, 180.0), (69.0, 270.0)],
            bell(190.0),
        ),
        Event::Click => Recipe::new()
            .layer(slide(Sine, 84.0, 76.0).attack(1.5).decay(35.0))
            .level(0.5),
        Event::ToggleOn => play(&[(74.0, 0.0), (81.0, 55.0)], bell(110.0)).level(0.55),
        Event::ToggleOff => play(&[(81.0, 0.0), (74.0, 55.0)], bell(110.0)).level(0.55),
        Event::Open => swell(65.0, 77.0).level(0.6),
        Event::Close => swell(77.0, 65.0).level(0.6),
        Event::Select => play(&[(86.0, 0.0)], bell(80.0)).level(0.5),
        Event::Delete => Recipe::new()
            .layer(slide(Sine, 74.0, 57.0).attack(4.0).hold(30.0).decay(190.0))
            .layer(
                Layer::new(Noise, 1400.0)
                    .glide(400.0)
                    .attack(10.0)
                    .decay(160.0)
                    .gain(0.35),
            )
            .level(0.7),
        Event::Notification => play(&[(76.0, 0.0), (84.0, 110.0)], bell(380.0)).level(0.85),
        Event::Message => Recipe::new()
            .layer(slide(Sine, 72.0, 79.0).attack(4.0).decay(100.0))
            .layer(slide(Sine, 79.0, 86.0).at(85.0).attack(4.0).decay(170.0))
            .level(0.8),
        Event::Start => play(&[(67.0, 0.0), (74.0, 100.0)], bell(260.0)).level(0.75),
        Event::Denied => play(&[(62.0, 0.0), (62.0, 80.0)], bell(65.0)).level(0.6),
        Event::Send => Recipe::new()
            .layer(slide(Sine, 72.0, 89.0).attack(6.0).hold(30.0).decay(130.0))
            .layer(
                slide(Noise, 96.0, 113.0)
                    .attack(30.0)
                    .decay(120.0)
                    .gain(0.25),
            )
            .level(0.7),
        Event::Stop => play(&[(74.0, 0.0), (67.0, 100.0)], bell(260.0)).level(0.75),
        Event::Complete => play(
            &[(67.0, 0.0), (72.0, 65.0), (76.0, 130.0), (84.0, 195.0)],
            bell(400.0),
        )
        .level(0.9),
        Event::Cancel => play(&[(74.0, 0.0), (70.0, 80.0)], bell(130.0)).level(0.65),
        // One note, then two together. Disconnect plays two, then one lower note.
        Event::Connect => {
            play(&[(69.0, 0.0), (69.0, 100.0), (76.0, 100.0)], bell(260.0)).level(0.75)
        }
        Event::Disconnect => {
            play(&[(69.0, 0.0), (76.0, 0.0), (64.0, 110.0)], bell(260.0)).level(0.75)
        }
        Event::Reminder => {
            play(&[(81.0, 0.0), (77.0, 110.0), (81.0, 220.0)], bell(300.0)).level(0.9)
        }
    }
}

/// A slow-starting slide with quiet noise two octaves above it.
fn swell(from: f32, to: f32) -> Recipe {
    Recipe::new()
        .layer(slide(Sine, from, to).attack(30.0).hold(30.0).decay(140.0))
        .layer(
            slide(Noise, from + 24.0, to + 24.0)
                .attack(40.0)
                .decay(140.0)
                .gain(0.3),
        )
}

/// A dry tap: a triangle note with a tick of noise at the front.
fn tap(decay: f32) -> impl Fn(f32) -> [Layer; 2] {
    move |f| {
        [
            Layer::new(Triangle, f).attack(1.0).decay(decay),
            Layer::new(Noise, 4500.0).attack(0.5).decay(9.0).gain(0.6),
        ]
    }
}

fn crisp(event: Event) -> Recipe {
    match event {
        Event::Info => play(&[(84.0, 0.0)], tap(110.0)).level(0.7),
        Event::Success => play(&[(79.0, 0.0), (86.0, 70.0)], tap(120.0)).level(0.8),
        Event::Warning => play(&[(77.0, 0.0), (77.0, 100.0)], tap(90.0)).level(0.85),
        Event::Error => play(&[(66.0, 0.0), (60.0, 90.0)], tap(130.0)).level(0.95),
        Event::Danger => play(
            &[(78.0, 0.0), (72.0, 65.0), (78.0, 130.0), (72.0, 195.0)],
            tap(85.0),
        ),
        Event::Click => Recipe::new()
            .layer(Layer::new(Noise, 3200.0).attack(0.5).decay(12.0))
            .layer(
                Layer::new(Triangle, 1500.0)
                    .attack(0.5)
                    .decay(14.0)
                    .gain(0.5),
            )
            .level(0.6),
        Event::ToggleOn => play(&[(79.0, 0.0), (91.0, 45.0)], tap(35.0)).level(0.6),
        Event::ToggleOff => play(&[(91.0, 0.0), (79.0, 45.0)], tap(35.0)).level(0.6),
        Event::Open => swish(900.0, 3800.0).level(0.55),
        Event::Close => swish(3800.0, 900.0).level(0.55),
        Event::Select => play(&[(93.0, 0.0)], tap(30.0)).level(0.5),
        Event::Delete => Recipe::new()
            .layer(slide(Triangle, 76.0, 58.0).attack(1.0).decay(120.0))
            .layer(
                Layer::new(Noise, 2500.0)
                    .glide(700.0)
                    .attack(1.0)
                    .decay(90.0)
                    .gain(0.8),
            )
            .level(0.7),
        Event::Notification => play(&[(81.0, 0.0), (88.0, 90.0)], tap(200.0)).level(0.85),
        Event::Message => Recipe::new()
            .layer(slide(Triangle, 74.0, 86.0).attack(1.0).decay(80.0))
            .layer(slide(Triangle, 74.0, 86.0).at(80.0).attack(1.0).decay(80.0))
            .level(0.8),
        Event::Start => play(&[(72.0, 0.0), (79.0, 80.0)], tap(90.0)).level(0.7),
        Event::Denied => play(&[(58.0, 0.0), (58.0, 65.0)], tap(35.0)).level(0.6),
        Event::Send => Recipe::new()
            .layer(
                slide(Triangle, 77.0, 93.0)
                    .attack(1.0)
                    .hold(20.0)
                    .decay(70.0),
            )
            .layer(
                Layer::new(Noise, 2000.0)
                    .glide(6000.0)
                    .attack(15.0)
                    .decay(80.0)
                    .gain(0.5),
            )
            .level(0.7),
        Event::Stop => play(&[(79.0, 0.0), (72.0, 80.0)], tap(90.0)).level(0.7),
        Event::Complete => play(
            &[(79.0, 0.0), (83.0, 60.0), (86.0, 120.0), (91.0, 180.0)],
            tap(140.0),
        )
        .level(0.85),
        Event::Cancel => play(&[(76.0, 0.0), (71.0, 60.0)], tap(60.0)).level(0.65),
        Event::Connect => play(&[(74.0, 0.0), (74.0, 80.0), (81.0, 80.0)], tap(110.0)).level(0.7),
        Event::Disconnect => play(&[(74.0, 0.0), (81.0, 0.0), (69.0, 80.0)], tap(110.0)).level(0.7),
        Event::Reminder => play(
            &[(86.0, 0.0), (86.0, 80.0), (86.0, 240.0), (86.0, 320.0)],
            tap(70.0),
        )
        .level(0.85),
    }
}

fn swish(from: f32, to: f32) -> Recipe {
    Recipe::new().layer(
        Layer::new(Noise, from)
            .glide(to)
            .attack(25.0)
            .hold(15.0)
            .decay(90.0),
    )
}

/// A square note at full volume, then a quick cut.
fn beep(hold: f32) -> impl Fn(f32) -> [Layer; 1] {
    move |f| [Layer::new(Square, f).attack(1.0).hold(hold).decay(25.0)]
}

fn retro(event: Event) -> Recipe {
    match event {
        Event::Info => play(&[(76.0, 0.0)], beep(110.0)).level(0.7),
        Event::Success => play(
            &[(72.0, 0.0), (76.0, 60.0), (79.0, 120.0), (84.0, 180.0)],
            beep(45.0),
        )
        .level(0.8),
        Event::Warning => play(&[(74.0, 0.0), (74.0, 130.0)], beep(75.0)).level(0.85),
        Event::Error => play(&[(57.0, 0.0), (51.0, 130.0)], beep(110.0)).level(0.95),
        Event::Danger => Recipe::new()
            .layer(
                slide(Square, 69.0, 81.0)
                    .attack(1.0)
                    .hold(110.0)
                    .decay(15.0),
            )
            .layer(
                slide(Square, 69.0, 81.0)
                    .at(140.0)
                    .attack(1.0)
                    .hold(110.0)
                    .decay(15.0),
            )
            .layer(
                slide(Square, 69.0, 81.0)
                    .at(280.0)
                    .attack(1.0)
                    .hold(110.0)
                    .decay(15.0),
            ),
        Event::Click => Recipe::new()
            .layer(slide(Square, 79.0, 67.0).attack(0.5).hold(6.0).decay(14.0))
            .level(0.5),
        Event::ToggleOn => play(&[(72.0, 0.0), (84.0, 40.0)], beep(20.0)).level(0.55),
        Event::ToggleOff => play(&[(84.0, 0.0), (72.0, 40.0)], beep(20.0)).level(0.55),
        Event::Open => staircase([60.0, 64.0, 67.0, 72.0, 76.0]),
        Event::Close => staircase([76.0, 72.0, 67.0, 64.0, 60.0]),
        Event::Select => play(&[(88.0, 0.0)], beep(18.0)).level(0.5),
        Event::Delete => Recipe::new()
            .layer(slide(Square, 72.0, 45.0).attack(1.0).hold(90.0).decay(70.0))
            .layer(
                Layer::new(Noise, 1800.0)
                    .glide(500.0)
                    .attack(1.0)
                    .hold(60.0)
                    .decay(100.0)
                    .gain(0.8),
            )
            .level(0.7),
        // A short note, then a higher one that fades slowly.
        Event::Notification => Recipe::new()
            .layer(
                Layer::new(Square, hz(81.0))
                    .attack(1.0)
                    .hold(60.0)
                    .decay(15.0),
            )
            .layer(
                Layer::new(Square, hz(86.0))
                    .at(75.0)
                    .attack(1.0)
                    .hold(40.0)
                    .decay(260.0),
            )
            .level(0.8),
        Event::Message => play(&[(79.0, 0.0), (79.0, 60.0), (84.0, 120.0)], beep(30.0)).level(0.75),
        Event::Start => Recipe::new()
            .layer(
                slide(Square, 60.0, 84.0)
                    .attack(1.0)
                    .hold(170.0)
                    .decay(40.0),
            )
            .level(0.7),
        Event::Denied => play(&[(50.0, 0.0), (50.0, 70.0)], beep(25.0)).level(0.6),
        Event::Send => play(&[(79.0, 0.0), (86.0, 45.0), (91.0, 90.0)], beep(25.0)).level(0.7),
        Event::Stop => Recipe::new()
            .layer(
                slide(Square, 84.0, 60.0)
                    .attack(1.0)
                    .hold(170.0)
                    .decay(40.0),
            )
            .level(0.7),
        Event::Complete => play(
            &[
                (67.0, 0.0),
                (67.0, 60.0),
                (67.0, 120.0),
                (72.0, 180.0),
                (76.0, 240.0),
                (79.0, 300.0),
            ],
            beep(50.0),
        )
        .level(0.85),
        Event::Cancel => play(&[(70.0, 0.0), (64.0, 60.0)], beep(40.0)).level(0.65),
        Event::Connect => play(&[(64.0, 0.0), (71.0, 80.0), (76.0, 160.0)], beep(55.0)).level(0.7),
        Event::Disconnect => {
            play(&[(76.0, 0.0), (71.0, 80.0), (64.0, 160.0)], beep(55.0)).level(0.7)
        }
        Event::Reminder => play(
            &[(83.0, 0.0), (83.0, 70.0), (83.0, 210.0), (83.0, 280.0)],
            beep(35.0),
        )
        .level(0.8),
    }
}

fn staircase(notes: [f32; 5]) -> Recipe {
    let steps: Vec<_> = notes
        .iter()
        .enumerate()
        .map(|(i, &note)| (note, i as f32 * 28.0))
        .collect();
    play(&steps, |f| {
        [Layer::new(Square, f).attack(1.0).hold(18.0).decay(12.0)]
    })
    .level(0.55)
}

/// A sharp tick followed by a thin, glassy note with overtones at 1.5 and 3
/// times its pitch.
fn glass(decay: f32) -> impl Fn(f32) -> [Layer; 4] {
    move |f| {
        [
            Layer::new(Sine, f)
                .attack(1.5)
                .hold(decay * 0.2)
                .decay(decay),
            Layer::new(Sine, f * 1.5)
                .attack(1.0)
                .decay(decay * 0.6)
                .gain(0.3),
            Layer::new(Sine, f * 3.0)
                .attack(1.0)
                .decay(decay * 0.3)
                .gain(0.12),
            Layer::new(Noise, 7000.0).attack(0.5).decay(6.0).gain(0.7),
        ]
    }
}

/// A run of tiny notes from one pitch to another.
fn run(from: f32, to: f32, steps: u32, ms: f32) -> Layer {
    Layer::new(Sine, from)
        .glide(to)
        .steps(steps)
        .ring(2.0, 0.4)
        .attack(1.0)
        .hold(ms - 9.0)
        .decay(8.0)
}

/// One note switched on and off fast enough to buzz.
fn buzz(freq: f32, pulse: f32, ms: f32) -> Layer {
    Layer::new(Sine, freq)
        .pulse(pulse)
        .ring(1.5, 0.7)
        .attack(1.0)
        .hold(ms - 13.0)
        .decay(12.0)
}

/// Adds layers to a recipe, all delayed by the same time.
fn add(recipe: Recipe, at: f32, layers: impl IntoIterator<Item = Layer>) -> Recipe {
    layers
        .into_iter()
        .fold(recipe, |recipe, layer| recipe.layer(layer.at(at)))
}

/// Pitches are in hertz. Levels are lower than in the other themes, because ears
/// are most sensitive to this range.
fn hud(event: Event) -> Recipe {
    let new = Recipe::new;
    match event {
        Event::Info => add(new(), 0.0, glass(120.0)(3200.0)).level(0.5),
        Event::Success => {
            let recipe = add(new(), 0.0, [run(2300.0, 4100.0, 5, 85.0).gain(0.7)]);
            add(recipe, 95.0, glass(190.0)(4600.0)).level(0.55)
        }
        Event::Warning => {
            let recipe = add(new(), 0.0, [buzz(2500.0, 42.0, 90.0)]);
            add(recipe, 140.0, [buzz(2500.0, 42.0, 90.0)]).level(0.6)
        }
        Event::Error => {
            let recipe = add(new(), 0.0, [buzz(1350.0, 66.0, 95.0).ring(1.41, 2.2)]);
            add(recipe, 125.0, [buzz(950.0, 66.0, 150.0).ring(1.41, 2.2)]).level(0.75)
        }
        Event::Danger => [
            (0.0, 3500.0),
            (85.0, 2650.0),
            (170.0, 3500.0),
            (255.0, 2650.0),
            (340.0, 3500.0),
        ]
        .iter()
        .fold(new(), |recipe, &(at, freq)| {
            add(recipe, at, [buzz(freq, 90.0, 72.0).ring(1.5, 1.4)])
        })
        .level(0.75),
        Event::Click => new()
            .layer(Layer::new(Noise, 6500.0).attack(0.5).decay(7.0))
            .layer(Layer::new(Sine, 3900.0).attack(0.5).decay(18.0).gain(0.6))
            .level(0.4),
        Event::ToggleOn => add(
            add(new(), 0.0, glass(30.0)(2900.0)),
            45.0,
            glass(45.0)(4350.0),
        )
        .level(0.4),
        Event::ToggleOff => add(
            add(new(), 0.0, glass(30.0)(4350.0)),
            45.0,
            glass(45.0)(2900.0),
        )
        .level(0.4),
        Event::Open => unfold(1700.0, 5600.0).level(0.45),
        Event::Close => unfold(5600.0, 1700.0).level(0.45),
        Event::Select => add(new(), 0.0, glass(38.0)(5200.0)).level(0.35),
        Event::Delete => new()
            .layer(run(6400.0, 1000.0, 11, 170.0))
            .layer(
                Layer::new(Noise, 6000.0)
                    .glide(900.0)
                    .attack(2.0)
                    .decay(190.0)
                    .gain(0.6),
            )
            .level(0.55),
        // The same note four times, each quieter than the last.
        Event::Notification => [1.0, 0.55, 0.3, 0.16]
            .iter()
            .enumerate()
            .fold(new(), |recipe, (i, &echo)| {
                let note = glass(75.0)(3550.0).map(|layer| layer.gain(layer.gain * echo));
                add(recipe, i as f32 * 95.0, note)
            })
            .level(0.55),
        // Seven short notes at uneven pitches, then a longer one.
        Event::Message => {
            let notes = [3100.0, 4700.0, 2600.0, 3900.0, 5300.0, 2600.0, 4400.0]
                .iter()
                .enumerate()
                .map(|(i, &f)| run(f, f, 0, 14.0).at(i as f32 * 19.0).gain(0.7));
            let recipe = notes.fold(new(), Recipe::layer);
            add(recipe, 150.0, glass(130.0)(3900.0)).level(0.5)
        }
        // A rising buzz, then a steady note at its final pitch.
        Event::Start => {
            let recipe = add(new(), 0.0, [buzz(1400.0, 55.0, 190.0).glide(3300.0)]);
            add(recipe, 195.0, glass(100.0)(3300.0)).level(0.5)
        }
        Event::Denied => {
            let thud = buzz(900.0, 0.0, 45.0).ring(1.41, 1.2);
            add(add(new(), 0.0, [thud]), 70.0, [thud]).level(0.5)
        }
        // One clear note, then four short ones that rise and fade.
        Event::Send => {
            let recipe = add(new(), 0.0, glass(45.0)(3300.0));
            [(3900.0, 0.7), (4700.0, 0.5), (5600.0, 0.35), (6700.0, 0.2)]
                .iter()
                .enumerate()
                .fold(recipe, |recipe, (i, &(freq, gain))| {
                    add(
                        recipe,
                        50.0 + i as f32 * 24.0,
                        [run(freq, freq, 0, 18.0).gain(gain)],
                    )
                })
                .level(0.5)
        }
        // A short note, then a buzz that falls away from its pitch.
        Event::Stop => {
            let recipe = add(new(), 0.0, glass(60.0)(3300.0));
            add(recipe, 65.0, [buzz(3300.0, 55.0, 190.0).glide(1400.0)]).level(0.5)
        }
        Event::Complete => {
            let recipe = add(new(), 0.0, [run(1800.0, 3600.0, 5, 85.0).gain(0.7)]);
            let recipe = add(recipe, 95.0, [run(2700.0, 5400.0, 5, 85.0).gain(0.7)]);
            let recipe = add(recipe, 195.0, glass(260.0)(3600.0));
            add(
                recipe,
                195.0,
                [Layer::new(Sine, 5400.0).decay(240.0).gain(0.4)],
            )
            .level(0.6)
        }
        Event::Cancel => new()
            .layer(run(3900.0, 2000.0, 3, 90.0))
            .layer(Layer::new(Noise, 5000.0).attack(0.5).decay(7.0).gain(0.6))
            .level(0.45),
        // Two buzzes, then a steady note at the pitch of the first.
        Event::Connect => {
            let recipe = add(new(), 0.0, [buzz(2600.0, 48.0, 75.0)]);
            let recipe = add(recipe, 85.0, [buzz(3900.0, 48.0, 75.0)]);
            add(recipe, 170.0, glass(130.0)(2600.0)).level(0.5)
        }
        Event::Disconnect => {
            let recipe = add(new(), 0.0, glass(90.0)(3900.0));
            let recipe = add(recipe, 100.0, [buzz(2600.0, 48.0, 75.0)]);
            add(recipe, 185.0, [buzz(1750.0, 30.0, 110.0)]).level(0.5)
        }
        // Two pairs of buzzes.
        Event::Reminder => [0.0, 85.0, 260.0, 345.0]
            .iter()
            .fold(new(), |recipe, &at| {
                add(recipe, at, [buzz(4200.0, 62.0, 62.0)])
            })
            .level(0.55),
    }
}

/// A run of eight notes with quiet noise behind it.
fn unfold(from: f32, to: f32) -> Recipe {
    Recipe::new().layer(run(from, to, 8, 135.0)).layer(
        Layer::new(Noise, from * 1.6)
            .glide(to * 1.6)
            .attack(40.0)
            .hold(30.0)
            .decay(100.0)
            .gain(0.3),
    )
}
