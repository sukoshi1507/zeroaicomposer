// SPDX-License-Identifier: MIT
//! Plays the pieces of the teacher (or of the network in Python) with the sounds of the app:
//! `cargo run --release --example pieces -- FOLDER [fm|chip|nes|gameboy|mastersystem|megadrive]` writes a `.wav` and
//! a `.mid` beside every `.piece` of the folder.

use std::path::{Path, PathBuf};

use zeroaicomposer_core::arrange::arrange;
use zeroaicomposer_core::export::midi;
use zeroaicomposer_core::music::{parse_chords, Timbre, Tune};
use zeroaicomposer_core::{song, sound};

fn read(text: &str) -> Option<Tune> {
    let field = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(' '));
    let number = |name: &str| field(name)?.trim().parse::<u16>().ok();
    let chords = parse_chords(field("chords")?)?;
    let melody: Vec<(Option<i8>, u8)> = field("notes")?
        .split_whitespace()
        .map(|n| {
            let (pitch, len) = n.split_once(':')?;
            Some((pitch.parse().ok(), len.parse().ok()?))
        })
        .collect::<Option<_>>()?;
    Some(song::written(number("style")? as u8, number("bpm")?, number("swing")? as u8, number("key")? as u8, &chords, &melody))
}

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().unwrap_or_else(|| "pieces".into()));
    let timbre = match args.next().as_deref() {
        Some("chip") => Timbre::Chip,
        Some("nes") => Timbre::Nes,
        Some("gameboy") => Timbre::GameBoy,
        Some("mastersystem") => Timbre::MasterSystem,
        Some("megadrive") => Timbre::MegaDrive,
        _ => Timbre::Fm,
    };
    let mut files: Vec<PathBuf> =
        std::fs::read_dir(&dir)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "piece")).collect();
    files.sort();
    for path in files {
        let Some(mut tune) = read(&std::fs::read_to_string(&path)?) else {
            eprintln!("{}: not a piece", path.display());
            continue;
        };
        tune.timbre = timbre;
        std::fs::write(path.with_extension("wav"), sound::wav(&sound::render(&tune, 3)))?;
        std::fs::write(path.with_extension("mid"), midi::write(&tune, &arrange(&tune)))?;
        println!("{}  {:.0} s", Path::new(path.file_name().unwrap_or_default()).display(), tune.seconds());
    }
    Ok(())
}
