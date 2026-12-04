// SPDX-License-Identifier: MIT
//! A piece in other formats: MIDI, Mega Drive and Master System register logs (VGM), and for the NES and the Game Boy
//! both a music file (`.nsf`, `.gbs`) and a ROM that plays it (`.nes`, `.gb`). The arrangement is the one the app plays; the sounds
//! are those of each machine.

mod asm;
pub mod chips;
pub mod midi;
pub mod vgm;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::arrange::arrange;
use crate::music::Tune;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Midi,
    MegaDrive,
    MasterSystem,
    Nes,
    GameBoy,
    All,
}

pub const FORMATS: [Format; 6] = [Format::Midi, Format::Nes, Format::GameBoy, Format::MasterSystem, Format::MegaDrive, Format::All];

impl Format {
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Format::Midi => &["mid"],
            Format::MegaDrive => &["vgm"],
            Format::MasterSystem => &["sms.vgm"],
            Format::Nes => &["nes", "nsf"],
            Format::GameBoy => &["gb", "gbs"],
            Format::All => &["mid", "nes", "nsf", "gb", "gbs", "sms.vgm", "vgm"],
        }
    }
}

/// `$XDG_DATA_HOME/zeroaicomposer/exports`, beside the melodies.
pub fn default_dir() -> Option<PathBuf> {
    crate::library::default_dir().map(|d| d.with_file_name("exports"))
}

fn bytes(tune: &Tune, extension: &str) -> Result<Vec<u8>, String> {
    let score = arrange(tune);
    Ok(match extension {
        "mid" => midi::write(tune, &score),
        "vgm" => vgm::write(tune, &score, vgm::Machine::MegaDrive),
        "sms.vgm" => vgm::write(tune, &score, vgm::Machine::MasterSystem),
        "nes" => chips::nes_rom(tune, &score)?,
        "nsf" => chips::nsf(tune, &score)?,
        "gb" => chips::gb_rom(tune, &score)?,
        "gbs" => chips::gbs(tune, &score)?,
        other => return Err(format!("unknown format {other}")),
    })
}

/// A path for `name.ext` that does not replace a file holding something else; the same content is written again.
fn target(dir: &Path, name: &str, ext: &str, content: &[u8]) -> io::Result<PathBuf> {
    for n in 1..1000 {
        let path = dir.join(if n == 1 { format!("{name}.{ext}") } else { format!("{name}_{n}.{ext}") });
        match fs::read(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(path),
            Ok(old) if old == content => return Ok(path),
            Ok(_) => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("too many exports of this name"))
}

/// Writes `tune` in `format` into `dir` as `name.*`; returns the files.
pub fn write(dir: &Path, name: &str, tune: &Tune, format: Format) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(dir)?;
    format
        .extensions()
        .iter()
        .map(|ext| {
            let content = bytes(tune, ext).map_err(io::Error::other)?;
            let path = target(dir, name, ext, &content)?;
            fs::write(&path, content)?;
            Ok(path)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use crate::song::compose;

    #[test]
    fn the_longest_pieces_of_every_style_fit_every_format() {
        for style in 0..16 {
            for random in [1u64, 77, 4242] {
                let mut t = compose(&Settings { style, form: crate::music::Form::Epic, boldness: 4, ..Settings::default() }, random);
                for band in [true, false] {
                    t.band = band;
                    for ext in Format::All.extensions() {
                        let b = bytes(&t, ext).unwrap_or_else(|e| panic!("style {style} {ext}: {e}"));
                        assert!(b.len() > 100);
                    }
                }
            }
        }
    }

    #[test]
    fn nothing_else_is_overwritten() {
        let tmp = tempfile::tempdir().unwrap();
        let t = compose(&Settings::default(), 3);
        let first = write(tmp.path(), "melody_001", &t, Format::Nes).unwrap();
        assert_eq!(first.len(), 2);
        assert_eq!(write(tmp.path(), "melody_001", &t, Format::Nes).unwrap(), first, "the same again");
        let other = compose(&Settings::default(), 4);
        let second = write(tmp.path(), "melody_001", &other, Format::Nes).unwrap();
        assert!(second[0].ends_with("melody_001_2.nes"), "{second:?}");
        assert_eq!(fs::read(&first[0]).unwrap(), bytes(&t, "nes").unwrap());
    }
}
