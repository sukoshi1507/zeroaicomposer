// SPDX-License-Identifier: MIT
//! The saved melodies: `melody_NNN.mid` with a `melody_NNN.wav` beside it, in one folder of the user's home. The `.fmf`
//! files that versions up to 0.3.0 saved are still listed.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::arrange::arrange;
use crate::export::midi;
use crate::music::{read_fmf, Tune};
use crate::sound;

/// A melody file larger than this is not one of ours, and is not read.
const MAX_BYTES: u64 = 64 * 1024;

/// `$XDG_DATA_HOME/zeroaicomposer/melodies`, or the same under `~/.local/share`.
pub fn default_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("zeroaicomposer/melodies"))
}

/// Where the exports go, among the user's music: `~/Music/ZeroAIComposer`.
pub fn export_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute()).map(|h| h.join("Music/ZeroAIComposer"))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// File name without extension.
    pub name: String,
    pub path: PathBuf,
    pub tune: Tune,
}

fn is(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|x| x.eq_ignore_ascii_case(extension))
}

fn load(path: &Path) -> Option<Entry> {
    let name = path.file_stem()?.to_string_lossy().into_owned();
    // a pipe or a device with this extension must not block the app
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path).ok()?.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    let tune = if is(path, "mid") { midi::read(&bytes)? } else { read_fmf(std::str::from_utf8(&bytes).ok()?, &name)? };
    Some(Entry { name, path: path.to_owned(), tune })
}

/// The readable melodies of `dir`, newest name first.
pub fn list(dir: &Path) -> Vec<Entry> {
    let Ok(rd) = fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Entry> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| is(p, "mid") || is(p, "fmf"))
        .filter_map(|p| load(&p))
        .collect();
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

/// Writes the melody under the first free number, never over an existing file; returns its name.
pub fn save(dir: &Path, tune: &Tune, volume: u8) -> io::Result<String> {
    fs::create_dir_all(dir)?;
    for n in 1..1000 {
        let name = format!("melody_{n:03}");
        let wav = dir.join(format!("{name}.wav"));
        if wav.exists() || dir.join(format!("{name}.fmf")).exists() {
            continue;
        }
        let mid = dir.join(format!("{name}.mid"));
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&mid) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let written = file
            .write_all(&midi::write(tune, &arrange(tune)))
            .and_then(|()| fs::write(&wav, sound::wav(&sound::made(tune, volume))));
        if let Err(e) = written {
            // a full disk: leave no half melody behind
            let _ = fs::remove_file(&mid);
            let _ = fs::remove_file(&wav);
            return Err(e);
        }
        return Ok(name);
    }
    Err(io::Error::other("999 melodies: delete some"))
}

/// Removes the melody and its WAV.
pub fn delete(entry: &Entry) -> io::Result<()> {
    fs::remove_file(&entry.path)?;
    match fs::remove_file(entry.path.with_extension("wav")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use crate::song::compose;

    #[test]
    fn save_list_delete() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("a/b");
        assert!(list(&dir).is_empty());
        let tune = compose(&Settings { style: 3, ..Settings::default() }, 7);
        assert_eq!(save(&dir, &tune, 3).unwrap(), "melody_001");
        assert_eq!(save(&dir, &tune, 3).unwrap(), "melody_002");
        assert!(dir.join("melody_001.wav").metadata().unwrap().len() > 44);
        fs::write(dir.join("junk.mid"), "nonsense").unwrap();
        fs::write(dir.join("huge.mid"), vec![b'a'; MAX_BYTES as usize + 10]).unwrap();
        let all = list(&dir);
        assert_eq!(all.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["melody_002", "melody_001"]);
        assert_eq!(all[0].tune, tune);
        delete(&all[1]).unwrap();
        assert!(!dir.join("melody_001.wav").exists() && !dir.join("melody_001.mid").exists());
        // the freed number is used again
        assert_eq!(save(&dir, &tune, 3).unwrap(), "melody_001");
    }

    #[test]
    fn melodies_of_earlier_versions_are_still_listed_and_their_names_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let old = "Filetype: Flipper Music Format\nVersion: 0\nBPM: 90\nDuration: 4\nOctave: 5\nNotes: 8C5, 8P, 2G5\n# Title: Lo-fi\n# Sound: fm\n# Swing: 60\n# Chords: 0:3\n";
        fs::write(tmp.path().join("melody_001.fmf"), old).unwrap();
        let tune = compose(&Settings::default(), 1);
        assert_eq!(save(tmp.path(), &tune, 1).unwrap(), "melody_002");
        let all = list(tmp.path());
        assert_eq!((all[1].tune.title.as_str(), all[1].tune.swing, all[1].tune.notes.len()), ("Lo-fi", 60, 3));
        delete(&all[1]).unwrap();
        assert_eq!(list(tmp.path()).len(), 1);
    }

    #[test]
    fn a_leftover_wav_is_not_overwritten() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("melody_001.wav"), "mine").unwrap();
        let tune = compose(&Settings::default(), 1);
        assert_eq!(save(tmp.path(), &tune, 1).unwrap(), "melody_002");
        assert_eq!(fs::read_to_string(tmp.path().join("melody_001.wav")).unwrap(), "mine");
    }
}
