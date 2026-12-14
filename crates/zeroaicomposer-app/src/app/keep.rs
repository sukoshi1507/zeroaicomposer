// SPDX-License-Identifier: MIT
//! Keeping and exporting a melody. Both may take seconds (the sound of a long piece has to be made, and written to a
//! slow card): the app only says what is to be written ([`App::take_work`]), the main loop writes it away from the
//! screen and the keys ([`Work::run`]) and hands back what came of it ([`App::work_done`]).

use std::io;

use zeroaicomposer_core::export::Format;

use super::*;

/// A melody to keep, and perhaps to export.
pub struct Work {
    tune: Tune,
    volume: u8,
    /// Its file name, when it is kept already.
    saved: Option<String>,
    melodies: Option<PathBuf>,
    export: Option<(Option<PathBuf>, Format)>,
}

/// What came of a [`Work`].
pub struct Done {
    tune: Tune,
    /// Under what name the melody is now kept.
    name: Option<String>,
    export: bool,
    error: Option<io::Error>,
}

fn no_home() -> io::Error {
    io::Error::other("no home folder")
}

impl Work {
    pub fn run(self) -> Done {
        let kept = match (self.saved, &self.melodies) {
            (Some(name), _) => Ok(name),
            (None, Some(dir)) => library::save(dir, &self.tune, self.volume),
            (None, None) => Err(no_home()),
        };
        let (name, mut error) = match kept {
            Ok(name) => (Some(name), None),
            Err(e) => (None, Some(e)),
        };
        if let (Some((dir, format)), Some(name)) = (&self.export, &name) {
            error = match dir {
                Some(dir) => export::write(dir, name, &self.tune, *format).err(),
                None => Some(no_home()),
            };
        }
        Done { export: self.export.is_some(), tune: self.tune, name, error }
    }
}

impl App {
    /// The melody to write, once.
    pub fn take_work(&mut self) -> Option<Work> {
        self.queued.take()
    }

    fn order(&mut self, export: Option<Format>, now: Instant) {
        if self.keeping {
            return;
        }
        let Mode::Player(p) = &self.mode else { return };
        if matches!(p.step, Step::Writing(_)) {
            return;
        }
        // kept already and nothing else to write: said at once
        if let (None, Some(name)) = (export, &p.saved) {
            let message = format!("{} {name}", tr(self.lang, Str::Saved));
            return self.say(message, false, now);
        }
        self.queued = Some(Work {
            tune: p.tune.clone(),
            volume: self.settings.volume,
            saved: p.saved.clone(),
            melodies: self.melodies.clone(),
            export: export.map(|format| (self.exports.clone(), format)),
        });
        self.keeping = true;
        self.banner = None;
    }

    pub(super) fn save(&mut self, now: Instant) {
        self.order(None, now);
    }

    /// Keeps the melody, then writes it in the format of line `choice` of the menu.
    pub(super) fn export(&mut self, choice: usize, now: Instant) {
        self.order(Some(FORMATS[choice % FORMATS.len()]), now);
    }

    pub fn work_done(&mut self, done: Done, now: Instant) {
        self.keeping = false;
        self.dirty = true;
        if let (Some(name), Mode::Player(p)) = (&done.name, &mut self.mode) {
            // only if it is still the melody on the screen, dressed as it was written
            if p.tune == done.tune {
                p.saved = Some(name.clone());
            }
        }
        if matches!(self.mode, Mode::Library) {
            // it was opened while the melody was being written: the same line stays selected
            let selected = self.shelf.entries.get(self.shelf.selected).map(|e| e.name.clone());
            self.shelf.entries = self.melodies.as_deref().map(library::list).unwrap_or_default();
            let found = self.shelf.entries.iter().position(|e| Some(&e.name) == selected.as_ref());
            self.shelf.selected = found.unwrap_or(0);
        }
        match (done.error, done.name) {
            (None, Some(name)) => {
                let said = if done.export { Str::Exported } else { Str::Saved };
                self.say(format!("{} {name}", tr(self.lang, said)), false, now);
            }
            (error, _) => {
                if let Some(e) = error {
                    eprintln!("zeroaicomposer: {e}");
                }
                self.work_failed(done.export, now);
            }
        }
    }

    /// The melody could not be written.
    pub fn work_failed(&mut self, export: bool, now: Instant) {
        self.keeping = false;
        self.say(tr(self.lang, if export { Str::ExportFailed } else { Str::SaveFailed }), true, now);
    }
}
