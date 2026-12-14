// SPDX-License-Identifier: MIT
//! Application state and keys. It starts no process: it says what should be heard ([`App::audio`]) and the main loop
//! plays it, so the tests drive it with a clock of their own.

mod keep;
mod keys;
mod ride;
#[cfg(test)]
mod tests;

pub use keep::{Done, Work};
use ride::{heard, Ride};

use std::path::PathBuf;
use std::time::{Duration, Instant};

use zeroaicomposer_core::export::{self, FORMATS};
use zeroaicomposer_core::library::{self, Entry};
use zeroaicomposer_core::music::{Tune, TIMBRES};
use zeroaicomposer_core::scores;
use zeroaicomposer_core::settings::{self, Settings, ROWS};
use zeroaicomposer_core::song;
use zeroaicomposer_core::surf::{Level, Run, Theme, Track, LEVELS, THEMES};
use zeroaicomposer_ui::demo::TIMELINE;
use zeroaicomposer_ui::i18n::{tr, Lang, Str};
use zeroaicomposer_ui::screens::{Phase, Screen, View};
use zeroaicomposer_ui::surf::{Road, Scene};
use zerostack_platform::input::Key;

pub const BANNER: Duration = Duration::from_millis(1800);
/// About 25 pictures a second while something moves.
pub const FRAME: Duration = Duration::from_millis(40);
/// The notes of a new piece appear one after the other, all of them within this time.
const REVEAL: Duration = Duration::from_millis(1600);
/// The longest one of them takes, so that a short piece does not drag.
const REVEAL_NOTE: Duration = Duration::from_millis(30);
/// The sound reaches the speaker a little after it is sent.
const LATENCY: f32 = 0.1;
/// Left for the echo of the last note.
const TAIL: f32 = 0.45;
/// A demo left open stops keeping the screen on after this many turns.
const AWAKE_TURNS: f32 = 2.0;
/// The road is shown this long between the choice of the level and the start.
pub const READY: Duration = Duration::from_millis(1500);
/// A ride moves at 30 pictures a second.
const RIDE_FRAME: Duration = Duration::from_millis(33);
/// Limit of the shift of the picture against the sound, in milliseconds.
const SHIFT_MOST: i32 = 400;
/// The shift stays written this long.
const SHIFT_SHOWN: Duration = Duration::from_millis(1500);

enum Step {
    Writing(Instant),
    /// Waiting for the sound to be made.
    Preparing,
    Playing(Instant),
    Done,
}

struct Playback {
    tune: Tune,
    step: Step,
    /// Changes each time the sound has to start again.
    id: u32,
    /// Its file name, once it is kept.
    saved: Option<String>,
    from_library: bool,
    /// The line of the export menu, when it is open.
    menu: Option<usize>,
    /// The piece is being surfed.
    ride: Option<Box<Ride>>,
}

impl Playback {
    /// Time each note takes to appear.
    fn pen(&self) -> Duration {
        REVEAL_NOTE.min(REVEAL / self.tune.notes.len().max(1) as u32)
    }
}

struct Shelf {
    entries: Vec<Entry>,
    selected: usize,
    confirm: bool,
}

enum Mode {
    Studio,
    Player(Playback),
    Library,
}

struct Help {
    since: Instant,
    offset: f32,
    jumps: u32,
}

/// What should be coming out of the speaker.
pub enum Audio<'a> {
    Silence,
    /// A melody: once, or again and again while `repeat`. A new `id` starts it from the top; the main loop answers
    /// with [`App::audio_started`].
    Tune {
        id: u32,
        tune: &'a Tune,
        volume: u8,
        repeat: bool,
    },
    /// The tune of the demo, looping, from `offset` seconds.
    Demo {
        jumps: u32,
        offset: f32,
    },
}

pub struct App {
    pub lang: Lang,
    pub settings: Settings,
    row: usize,
    mode: Mode,
    shelf: Shelf,
    help: Option<Help>,
    /// How much later than usual the picture of a ride is, in milliseconds, and when that was last set.
    shift: i32,
    shifted: Option<Instant>,
    level: Level,
    /// The world of the surf, when one is picked rather than left to the style.
    world: Option<Theme>,
    pub muted: bool,
    banner: Option<(String, bool, Instant)>,
    /// Where the melodies are kept.
    melodies: Option<PathBuf>,
    /// Where the exports go.
    pub exports: Option<PathBuf>,
    /// Where the settings and the language are kept.
    config: Option<PathBuf>,
    random: Box<dyn FnMut() -> u64>,
    plays: u32,
    frame: Instant,
    /// A melody to be written, until the main loop takes it.
    queued: Option<Work>,
    /// One is being written: no other is started meanwhile.
    keeping: bool,
    dirty: bool,
    pub want_quit: bool,
}

impl App {
    pub fn new(lang: Lang, melodies: Option<PathBuf>, config: Option<PathBuf>, random: Box<dyn FnMut() -> u64>, now: Instant) -> Self {
        let read = |name: &str| config.as_ref().and_then(|d| std::fs::read_to_string(d.join(name)).ok());
        let settings = read("settings").map_or_else(Settings::default, |t| Settings::parse(&t));
        let lang = read("lang").map_or(lang, |t| Lang::from_code(t.trim()));
        Self {
            lang,
            settings,
            row: 0,
            mode: Mode::Studio,
            shelf: Shelf { entries: Vec::new(), selected: 0, confirm: false },
            help: None,
            shift: read("surf").and_then(|t| t.trim().parse().ok()).map_or(0, |ms: i32| ms.clamp(-SHIFT_MOST, SHIFT_MOST)),
            shifted: None,
            world: read("surf_world").and_then(|t| t.trim().parse::<usize>().ok()).and_then(|i| THEMES.get(i).copied()),
            level: read("surf_level").and_then(|t| t.trim().parse::<usize>().ok()).and_then(|i| LEVELS.get(i).copied()).unwrap_or_default(),
            muted: false,
            banner: None,
            exports: melodies.as_ref().map(|m| m.with_file_name("exports")),
            melodies,
            config,
            random,
            plays: 0,
            frame: now,
            queued: None,
            keeping: false,
            dirty: true,
            want_quit: false,
        }
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    fn phase(&self, p: &Playback, now: Instant) -> Phase {
        match p.step {
            Step::Writing(since) => Phase::Writing {
                shown: ((now.duration_since(since).as_micros() / p.pen().as_micros().max(1)) as usize).min(p.tune.notes.len()),
            },
            Step::Preparing => Phase::Preparing,
            Step::Playing(since) => {
                let secs = heard(since, now, if p.ride.is_some() { self.shift } else { 0 });
                Phase::Playing { secs: if self.settings.repeat && p.ride.is_none() { secs % p.tune.seconds().max(0.1) } else { secs } }
            }
            Step::Done => Phase::Done,
        }
    }

    pub fn view(&self, now: Instant) -> View<'_> {
        let screen = match (&self.help, &self.mode) {
            (Some(_), _) => Screen::Help { t: self.help_time(now).unwrap_or(0.0) },
            (None, Mode::Studio) => Screen::Studio { settings: &self.settings, row: self.row },
            (None, Mode::Player(p @ Playback { ride: Some(r), .. })) => {
                let shift = self.shifted.filter(|at| now.duration_since(*at) < SHIFT_SHOWN).map(|_| self.shift);
                Screen::Surf(Scene {
                    title: &p.tune.title,
                    track: &r.track,
                    road: &r.road,
                    run: &r.run,
                    phase: self.phase(p, now),
                    menu: r.menu,
                    level: self.level,
                    auto: self.world.is_none(),
                    best: r.best,
                    record: r.record,
                    shift,
                })
            }
            (None, Mode::Player(p)) => {
                Screen::Player { tune: &p.tune, phase: self.phase(p, now), repeat: self.settings.repeat, menu: p.menu }
            }
            (None, Mode::Library) => {
                Screen::Library { entries: &self.shelf.entries, selected: self.shelf.selected, confirm: self.shelf.confirm }
            }
        };
        let banner = self.banner.as_ref().filter(|b| now.duration_since(b.2) < BANNER).map(|b| (b.0.as_str(), b.1));
        // for as long as a melody is being written, and nothing else is to be said
        let banner = banner.or_else(|| self.keeping.then(|| (tr(self.lang, Str::Preparing), false)));
        View { lang: self.lang, screen, banner }
    }

    pub fn audio(&self) -> Audio<'_> {
        if let Some(h) = &self.help {
            return if self.muted {
                Audio::Silence
            } else {
                Audio::Demo { jumps: h.jumps, offset: h.offset.rem_euclid(TIMELINE.length()) }
            };
        }
        match &self.mode {
            Mode::Player(p)
                if matches!(p.step, Step::Preparing | Step::Playing(_)) && !p.ride.as_ref().is_some_and(|r| r.waiting.is_some()) =>
            {
                Audio::Tune { id: p.id, tune: &p.tune, volume: self.settings.volume, repeat: self.settings.repeat && p.ride.is_none() }
            }
            _ => Audio::Silence,
        }
    }

    /// The screen must stay on: notes are being written or played, or the demo is showing (for a while).
    pub fn keeps_awake(&self, now: Instant) -> bool {
        if let Some(h) = &self.help {
            return now.duration_since(h.since).as_secs_f32() < AWAKE_TURNS * TIMELINE.length();
        }
        self.keeping || matches!(&self.mode, Mode::Player(p) if !matches!(p.step, Step::Done))
    }

    /// Another app is in front: the music stops.
    pub fn suspend(&mut self) {
        if let Mode::Player(p) = &mut self.mode {
            p.step = Step::Done;
            p.ride = None;
        }
    }

    /// The sound of `id` is on its way to the speaker: the clock starts now.
    pub fn audio_started(&mut self, id: u32, now: Instant) {
        if let Mode::Player(p) = &mut self.mode {
            if p.id == id && matches!(p.step, Step::Preparing) {
                p.step = Step::Playing(now);
                self.dirty = true;
            }
        }
    }

    /// No program could be found to play the melody: the picture goes on without it, and says why.
    pub fn no_sound(&mut self, now: Instant) {
        self.say(tr(self.lang, Str::NoSound), true, now);
    }

    pub fn tick(&mut self, now: Instant) {
        let mut moving = self.help.is_some();
        let mut ended = false;
        if let Mode::Player(p) = &mut self.mode {
            match p.step {
                Step::Writing(since) => {
                    moving = true;
                    if now.duration_since(since) >= p.pen() * (p.tune.notes.len() as u32 + 1) {
                        self.plays += 1;
                        p.id = self.plays;
                        p.step = Step::Preparing;
                        self.dirty = true;
                    }
                }
                Step::Preparing => {
                    moving = true;
                    if let Some(r) = &mut p.ride {
                        if r.waiting.is_some_and(|since| now.duration_since(since) >= READY) {
                            r.waiting = None;
                        }
                    }
                }
                Step::Playing(since) => {
                    moving = true;
                    if let Some(r) = &mut p.ride {
                        r.run.advance(&r.track, heard(since, now, self.shift));
                    }
                    if (p.ride.is_some() || !self.settings.repeat)
                        && now.duration_since(since).as_secs_f32() >= p.tune.seconds() + LATENCY + TAIL
                    {
                        p.step = Step::Done;
                        self.dirty = true;
                        ended = true;
                    }
                }
                Step::Done => {}
            }
        }
        if ended {
            self.finish();
        }
        if moving && now.duration_since(self.frame) >= self.period() {
            self.frame = now;
            self.dirty = true;
        }
        if self.banner.as_ref().is_some_and(|b| now.duration_since(b.2) >= BANNER) {
            self.banner = None;
            self.dirty = true;
        }
    }

    fn period(&self) -> Duration {
        match &self.mode {
            Mode::Player(Playback { ride: Some(_), .. }) if self.help.is_none() => RIDE_FRAME,
            _ => FRAME,
        }
    }

    /// How long until the next picture is due, while something moves: the main loop must not oversleep it.
    pub fn due(&self, now: Instant) -> Option<Duration> {
        let moving = self.help.is_some() || self.keeping || matches!(&self.mode, Mode::Player(p) if !matches!(p.step, Step::Done));
        moving.then(|| self.period().saturating_sub(now.duration_since(self.frame)))
    }

    /// A ride is under way, sound and all.
    pub fn riding(&self) -> bool {
        self.help.is_none() && matches!(&self.mode, Mode::Player(Playback { ride: Some(_), step: Step::Playing(_), .. }))
    }

    pub fn open_help(&mut self, now: Instant, offset: f32) {
        self.suspend();
        self.help = Some(Help { since: now, offset, jumps: 0 });
        self.dirty = true;
    }

    /// Seconds into the demo, when it is open.
    pub fn help_time(&self, now: Instant) -> Option<f32> {
        self.help.as_ref().map(|h| h.offset + now.duration_since(h.since).as_secs_f32())
    }

    fn say(&mut self, msg: impl Into<String>, error: bool, now: Instant) {
        self.banner = Some((msg.into(), error, now));
        self.dirty = true;
    }

    fn store(&mut self, name: &str, text: &str) {
        self.stored(name, text, settings::write);
    }

    fn stored(&mut self, name: &str, text: &str, write: fn(&std::path::Path, &str) -> std::io::Result<()>) {
        if let Some(Err(e)) = self.config.as_ref().map(|d| write(&d.join(name), text)) {
            eprintln!("zeroaicomposer: {name} could not be saved: {e}");
        }
    }

    /// Called when leaving, however the app is told to.
    pub fn shutdown(&mut self) {
        let s = self.settings.serialise();
        self.store("settings", &s);
    }

    pub fn compose(&mut self, now: Instant) {
        let s = self.settings.serialise();
        self.store("settings", &s);
        let tune = song::compose(&self.settings, (self.random)());
        self.plays += 1;
        self.mode = Mode::Player(Playback {
            tune,
            step: Step::Writing(now),
            id: self.plays,
            saved: None,
            from_library: false,
            menu: None,
            ride: None,
        });
        self.banner = None;
        self.dirty = true;
    }

    pub fn open_library(&mut self) {
        self.shelf.entries = self.melodies.as_deref().map(library::list).unwrap_or_default();
        self.shelf.selected = self.shelf.selected.min(self.shelf.entries.len().saturating_sub(1));
        self.shelf.confirm = false;
        self.mode = Mode::Library;
        self.banner = None;
        self.dirty = true;
    }

    /// Plays the melody of the player from the top.
    fn replay(&mut self) {
        let Mode::Player(p) = &mut self.mode else { return };
        if !matches!(p.step, Step::Writing(_)) {
            self.plays += 1;
            p.id = self.plays;
            p.step = Step::Preparing;
        }
    }

    /// The same melody, dressed otherwise: another sound, or with and without the band.
    fn redress(&mut self, sound: i32, band: bool) {
        let Mode::Player(p) = &mut self.mode else { return };
        if matches!(p.step, Step::Writing(_)) {
            return;
        }
        let n = TIMBRES.len() as i32;
        p.tune.timbre = TIMBRES[(p.tune.timbre as i32 + sound).rem_euclid(n) as usize];
        p.tune.band ^= band;
        // kept as it was before: keeping it again makes another file
        p.saved = None;
        self.settings.sound = p.tune.timbre;
        self.settings.band = p.tune.band;
        self.replay();
    }
}
