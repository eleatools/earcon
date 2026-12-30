//! Listen to the built-in sounds, or export them as WAV files.
//!
//! Plays through a program your system already has.

use std::{
    env,
    error::Error,
    fs,
    io::{self, Write},
    path::Path,
    process::Command,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use earcon::{Event, Theme};

const USAGE: &str = "usage:
  preview <theme|all> [event]...   play sounds (every event if none is given)
  preview --export <dir>           write every sound to <dir>/<theme>/<event>.wav
  preview --list                   list themes and events";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--list"] => {
            println!("themes: {}", Theme::NAMES.join(", "));
            println!(
                "events: {}",
                Event::ALL
                    .iter()
                    .map(|e| e.name())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        ["--export", dir] => export(Path::new(dir))?,
        [theme, ref events @ ..] if !theme.starts_with('-') => {
            let themes = if theme == "all" {
                Theme::NAMES
            } else {
                &[theme]
            };
            let events = if events.is_empty() {
                Event::ALL.to_vec()
            } else {
                events
                    .iter()
                    .map(|e| e.parse())
                    .collect::<Result<Vec<Event>, _>>()?
            };
            // Grouped by event, so that `all` compares themes side by side.
            for event in events {
                for name in themes {
                    println!("{event:<14}{name}");
                    play(&name.parse::<Theme>()?.render(event).to_wav())?;
                    thread::sleep(Duration::from_millis(250));
                }
            }
        }
        _ => println!("{USAGE}"),
    }
    Ok(())
}

fn export(dir: &Path) -> Result<(), Box<dyn Error>> {
    for name in Theme::NAMES {
        let theme: Theme = name.parse()?;
        fs::create_dir_all(dir.join(name))?;
        for &event in Event::ALL {
            fs::write(
                dir.join(name).join(format!("{event}.wav")),
                theme.render(event).to_wav(),
            )?;
        }
    }
    println!(
        "wrote {} files to {}",
        Theme::NAMES.len() * Event::ALL.len(),
        dir.display()
    );
    Ok(())
}

fn play(wav: &[u8]) -> io::Result<()> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let name = format!("earcon-preview-{}-{nanos}.wav", std::process::id());
    let path = env::temp_dir().join(name);
    // The temp folder may be shared: never write to a file or link that is
    // already there.
    fs::File::create_new(&path)?.write_all(wav)?;
    let result = play_file(&path);
    fs::remove_file(&path)?;
    result
}

fn play_file(path: &Path) -> io::Result<()> {
    if cfg!(windows) {
        let script = format!(
            "(New-Object Media.SoundPlayer '{}').PlaySync()",
            // A quote is escaped in PowerShell by doubling it.
            path.display().to_string().replace('\'', "''")
        );
        return check(
            Command::new("powershell")
                .args(["-NoProfile", "-Command", &script])
                .status()?,
        );
    }
    for program in ["pw-play", "paplay", "aplay", "afplay"] {
        match Command::new(program).arg(path).status() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            result => return check(result?),
        }
    }
    Err(io::Error::other(
        "found none of pw-play, paplay, aplay or afplay",
    ))
}

fn check(status: std::process::ExitStatus) -> io::Result<()> {
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("player failed: {status}")))
    }
}
