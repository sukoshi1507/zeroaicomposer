// SPDX-License-Identifier: MIT
//! Application state and keys. It starts no process: it says what should be heard ([`App::audio`]) and the main loop
//! plays it, so the tests drive it with a clock of their own.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use zeroaicomposer_core::export::{self, FORMATS};
use zeroaicomposer_core::input::Key;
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
/// Steps and limit of the shift of the picture against the sound, in milliseconds.
const SHIFT_STEP: i32 = 20;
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

struct Ride {
    track: Track,
    road: Road,
    run: Run,
    /// Before the start, while the level is picked.
    menu: bool,
    /// Until the sound is asked for.
    waiting: Option<Instant>,
    /// What names this ride among the kept scores, the best of them, and whether the ride that ended made it.
    key: u64,
    best: Option<u32>,
    record: bool,
}

impl Ride {
    fn new(tune: &Tune, level: Level, world: Option<Theme>, scores: Option<&std::path::Path>) -> Box<Ride> {
        let track = Track::in_world(tune, level, world.unwrap_or_else(|| Theme::of_style(tune.style)));
        let (road, run) = (Road::new(&track), Run::new(&track));
        let key = scores::ride(tune, level, track.theme);
        let best = scores.and_then(|path| scores::best(path, key));
        Box::new(Ride { track, road, run, menu: true, waiting: None, key, best, record: false })
    }
}

/// Seconds of the sound already heard, `since` it was sent; the picture of a ride is `shift` milliseconds later.
fn heard(since: Instant, now: Instant, shift: i32) -> f32 {
    (now.duration_since(since).as_secs_f32() - LATENCY - shift as f32 / 1000.0).max(0.0)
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
        matches!(&self.mode, Mode::Player(p) if !matches!(p.step, Step::Done))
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

    /// A ride has reached the end: its score is kept if it is the best of its kind.
    fn finish(&mut self) {
        // a capture, which has no settings, keeps nothing
        let path = self.config.as_ref().and(self.scores());
        let Mode::Player(Playback { ride: Some(r), .. }) = &mut self.mode else { return };
        r.run.advance(&r.track, r.track.length + 1.0);
        let Some(path) = path else { return };
        match scores::keep(&path, r.key, r.run.score) {
            Ok(true) => (r.best, r.record) = (Some(r.run.score), true),
            Ok(false) => {}
            Err(e) => eprintln!("zeroaicomposer: the score could not be saved: {e}"),
        }
    }

    /// Where the best scores are kept: beside the melodies.
    fn scores(&self) -> Option<PathBuf> {
        self.melodies.as_ref().map(|m| m.with_file_name("scores"))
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
        let moving = self.help.is_some() || matches!(&self.mode, Mode::Player(p) if !matches!(p.step, Step::Done));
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
        if let Some(Err(e)) = self.config.as_ref().map(|d| settings::write(&d.join(name), text)) {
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

    /// Keeps the melody of the player if it is not yet; its name.
    fn keep(&mut self) -> Option<std::io::Result<String>> {
        let Mode::Player(p) = &mut self.mode else { return None };
        if matches!(p.step, Step::Writing(_)) {
            return None;
        }
        let result = match (&p.saved, &self.melodies) {
            (Some(name), _) => Ok(name.clone()),
            (None, Some(dir)) => library::save(dir, &p.tune, self.settings.volume),
            (None, None) => Err(std::io::Error::other("no home folder")),
        };
        if let Ok(name) = &result {
            p.saved = Some(name.clone());
        }
        Some(result)
    }

    fn save(&mut self, now: Instant) {
        match self.keep() {
            Some(Ok(name)) => self.say(format!("{} {name}", tr(self.lang, Str::Saved)), false, now),
            Some(Err(e)) => {
                eprintln!("zeroaicomposer: {e}");
                self.say(tr(self.lang, Str::SaveFailed), true, now);
            }
            None => {}
        }
    }

    /// Keeps the melody, then writes it in the format of line `choice` of the menu.
    fn export(&mut self, choice: usize, now: Instant) {
        let Some(kept) = self.keep() else { return };
        let result = kept.and_then(|name| {
            let (Mode::Player(p), Some(dir)) = (&self.mode, &self.exports) else { return Err(std::io::Error::other("no home folder")) };
            export::write(dir, &name, &p.tune, FORMATS[choice % FORMATS.len()])?;
            Ok(name)
        });
        match result {
            Ok(name) => self.say(format!("{} {name}", tr(self.lang, Str::Exported)), false, now),
            Err(e) => {
                eprintln!("zeroaicomposer: {e}");
                self.say(tr(self.lang, Str::ExportFailed), true, now);
            }
        }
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

    /// Opens the surf of the melody of the player: the level is picked before it starts.
    fn surf(&mut self) {
        let scores = self.scores();
        let (level, world) = (self.level, self.world);
        let Mode::Player(p) = &mut self.mode else { return };
        if matches!(p.step, Step::Writing(_)) {
            return;
        }
        p.ride = Some(Ride::new(&p.tune, level, world, scores.as_deref()));
        p.step = Step::Done;
        self.banner = None;
    }

    /// Starts the ride from the top, after a moment to get ready.
    fn start_ride(&mut self, now: Instant) {
        let Mode::Player(p) = &mut self.mode else { return };
        let Some(r) = &mut p.ride else { return };
        r.run = Run::new(&r.track);
        (r.menu, r.record, r.waiting) = (false, false, Some(now));
        self.replay();
    }

    fn on_surf_key(&mut self, key: Key, now: Instant) {
        let Mode::Player(p) = &mut self.mode else { return };
        let Some(r) = &mut p.ride else { return };
        let over = matches!(p.step, Step::Done);
        match (key, &p.step) {
            (Key::Left, Step::Playing(since)) => r.run.steer(&r.track, heard(*since, now, self.shift), -1),
            (Key::Right, Step::Playing(since)) => r.run.steer(&r.track, heard(*since, now, self.shift), 1),
            // before the start the sides pick the level; after the end they lead back there
            (Key::Left | Key::Right, _) if over => {
                if r.menu {
                    self.level = self.level.turned(if key == Key::Left { -1 } else { 1 });
                    let text = (self.level as usize).to_string();
                    self.store("surf_level", &text);
                }
                self.surf();
            }
            // before the start, up and down pick the world: the one of the style, or any of the four
            (Key::Up | Key::Down, _) if r.menu => {
                let all = THEMES.len() as i32 + 1;
                let now_at = self.world.map_or(0, |w| w as i32 + 1);
                let next = (now_at + if key == Key::Down { 1 } else { -1 }).rem_euclid(all);
                self.world = usize::try_from(next - 1).ok().and_then(|i| THEMES.get(i).copied());
                let text = self.world.map_or_else(|| "auto".to_owned(), |w| (w as usize).to_string());
                self.store("surf_world", &text);
                self.surf();
            }
            // up: the picture was ahead of the sound, it comes later
            (Key::Up | Key::Down, _) => {
                let side = if key == Key::Up { SHIFT_STEP } else { -SHIFT_STEP };
                self.shift = (self.shift + side).clamp(-SHIFT_MOST, SHIFT_MOST);
                self.shifted = Some(now);
                let text = self.shift.to_string();
                self.store("surf", &text);
            }
            (Key::Enter, _) => self.start_ride(now),
            (Key::Esc | Key::Char('g'), _) => {
                p.ride = None;
                p.step = Step::Done;
            }
            _ => {}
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

    /// Changes the setting of the selected row by `dir` (-1 or 1).
    fn change(&mut self, dir: i32) {
        self.settings.turn(ROWS[self.row], dir);
    }

    pub fn on_key(&mut self, key: Key, now: Instant) {
        self.dirty = true;
        // letters in either case; Z C F X are the arrows without the Fn key
        let key = match key {
            Key::Char(c) => match c.to_ascii_lowercase() {
                'z' => Key::Left,
                'c' => Key::Right,
                'f' => Key::Up,
                'x' => Key::Down,
                c => Key::Char(c),
            },
            k => k,
        };
        if self.help.is_some() {
            return self.on_help_key(key, now);
        }
        match key {
            Key::Help | Key::Char('h') => return self.open_help(now, 0.0),
            Key::F2 => {
                self.lang = self.lang.next();
                self.banner = None;
                let code = self.lang.code();
                return self.store("lang", code);
            }
            _ => {}
        }
        match &self.mode {
            Mode::Studio => self.on_studio_key(key, now),
            Mode::Player(_) => self.on_player_key(key, now),
            Mode::Library => self.on_library_key(key, now),
        }
    }

    fn on_help_key(&mut self, key: Key, now: Instant) {
        let Some(t) = self.help_time(now) else { return };
        let dir = match key {
            Key::Right => 1,
            Key::Left => -1,
            Key::Esc | Key::Help | Key::Char('h') => {
                self.help = None;
                return;
            }
            Key::Char('m') => {
                self.muted = !self.muted;
                // the sound comes back in step with the picture
                if let Some(h) = self.help.as_mut() {
                    h.offset = t;
                    h.since = now;
                    h.jumps += 1;
                }
                return;
            }
            _ => return,
        };
        if let Some(h) = self.help.as_mut() {
            h.offset = TIMELINE.jump(t, dir);
            h.since = now;
            h.jumps += 1;
        }
    }

    fn on_studio_key(&mut self, key: Key, now: Instant) {
        match key {
            Key::Esc => self.want_quit = true,
            Key::Up => self.row = self.row.saturating_sub(1),
            Key::Down => self.row = (self.row + 1).min(ROWS.len() - 1),
            Key::Left => self.change(-1),
            Key::Right => self.change(1),
            Key::Enter => self.compose(now),
            Key::Char('l') => self.open_library(),
            _ => {}
        }
    }

    fn on_player_key(&mut self, key: Key, now: Instant) {
        let Mode::Player(p) = &mut self.mode else { return };
        if p.ride.is_some() {
            return self.on_surf_key(key, now);
        }
        if let Some(line) = p.menu {
            let n = FORMATS.len();
            match key {
                Key::Up => p.menu = Some((line + n - 1) % n),
                Key::Down => p.menu = Some((line + 1) % n),
                Key::Enter => {
                    p.menu = None;
                    self.export(line, now);
                }
                Key::Esc | Key::Char('e') => p.menu = None,
                _ => {}
            }
            return;
        }
        match key {
            Key::Enter => self.compose(now),
            Key::Right | Key::Char('r') => self.replay(),
            Key::Left | Key::Char('s') => self.save(now),
            Key::Char('e') if !matches!(p.step, Step::Writing(_)) => p.menu = Some(0),
            Key::Up => self.redress(-1, false),
            Key::Down | Key::Char('t') => self.redress(1, false),
            Key::Char('a') => self.redress(0, true),
            Key::Char('o') => {
                // a piece that has ended starts again; one that loops and is told to stop ends its turn
                let on = !self.settings.repeat;
                if let (false, Step::Playing(since)) = (on, &mut p.step) {
                    let turns = (now.duration_since(*since).as_secs_f32() / p.tune.seconds().max(0.1)).floor();
                    *since += Duration::from_secs_f32(turns * p.tune.seconds().max(0.1));
                }
                self.settings.repeat = on;
                if on && matches!(p.step, Step::Done) {
                    self.replay();
                }
            }
            Key::Char('g') => self.surf(),
            Key::Char('l') => self.open_library(),
            Key::Esc => {
                if p.from_library {
                    self.open_library();
                } else {
                    self.mode = Mode::Studio;
                    self.banner = None;
                }
            }
            _ => {}
        }
    }

    fn on_library_key(&mut self, key: Key, now: Instant) {
        let count = self.shelf.entries.len();
        if self.shelf.confirm {
            match key {
                Key::Enter | Key::Char('y') | Key::Char('o') => {
                    self.shelf.confirm = false;
                    let Some(result) = self.shelf.entries.get(self.shelf.selected).map(library::delete) else { return };
                    self.open_library();
                    match result {
                        Ok(()) => self.say(tr(self.lang, Str::Deleted), false, now),
                        Err(e) => {
                            eprintln!("zeroaicomposer: {e}");
                            self.say(tr(self.lang, Str::DeleteFailed), true, now);
                        }
                    }
                }
                Key::Esc | Key::Char('n') => self.shelf.confirm = false,
                _ => {}
            }
            return;
        }
        match key {
            Key::Esc | Key::Char('l') => {
                self.mode = Mode::Studio;
                self.banner = None;
            }
            Key::Up => self.shelf.selected = self.shelf.selected.saturating_sub(1),
            Key::Down => self.shelf.selected = (self.shelf.selected + 1).min(count.saturating_sub(1)),
            Key::Char('d') | Key::Delete | Key::Backspace if count > 0 => self.shelf.confirm = true,
            Key::Enter => {
                if let Some(e) = self.shelf.entries.get(self.shelf.selected) {
                    self.plays += 1;
                    self.mode = Mode::Player(Playback {
                        tune: e.tune.clone(),
                        step: Step::Preparing,
                        id: self.plays,
                        saved: Some(e.name.clone()),
                        from_library: true,
                        menu: None,
                        ride: None,
                    });
                    self.banner = None;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroaicomposer_core::music::{Form, Timbre};

    fn app(dir: &std::path::Path, now: Instant) -> App {
        let mut n = 0u64;
        let random = Box::new(move || {
            n += 0x1_0000_0007;
            n
        });
        App::new(Lang::En, Some(dir.join("melodies")), Some(dir.join("config")), random, now)
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("zeroaicomposer-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn phase(app: &App, now: Instant) -> Phase {
        match app.view(now).screen {
            Screen::Player { phase, .. } => phase,
            _ => panic!("not in the player"),
        }
    }

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn compose_writes_then_plays_then_rests_and_replays() {
        let (dir, t) = (tmp("play"), Instant::now());
        let mut a = app(&dir, t);
        a.on_key(Key::Enter, t);
        assert!(matches!(phase(&a, t), Phase::Writing { shown: 0 }));
        assert!(matches!(a.audio(), Audio::Silence) && a.keeps_awake(t));
        a.on_key(Key::Char('r'), t); // not while it writes
        a.on_key(Key::Char('s'), t);
        assert!(matches!(phase(&a, t), Phase::Writing { .. }) && a.view(t).banner.is_none());
        let t1 = t + secs(4); // the writing is over
        a.tick(t1);
        assert!(matches!(phase(&a, t1), Phase::Preparing));
        let Audio::Tune { id, tune, volume, repeat } = a.audio() else { panic!("silent") };
        assert_eq!((tune.length(), volume, repeat), (256.0, 3, false));
        a.audio_started(id, t1);
        assert!(matches!(phase(&a, t1), Phase::Playing { .. }));
        let t2 = t1 + secs(90);
        a.tick(t2);
        assert!(matches!(phase(&a, t2), Phase::Done) && matches!(a.audio(), Audio::Silence) && !a.keeps_awake(t2));
        a.on_key(Key::Right, t2);
        assert!(matches!(a.audio(), Audio::Tune { id: again, .. } if again != id));
        a.suspend(); // another app comes in front
        assert!(matches!(a.audio(), Audio::Silence));
        a.on_key(Key::Esc, t2);
        assert!(matches!(a.view(t2).screen, Screen::Studio { .. }) && !a.want_quit);
        a.on_key(Key::Esc, t2);
        assert!(a.want_quit);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_once_then_play_it_from_the_library_and_delete_it() {
        let (dir, t) = (tmp("library"), Instant::now());
        let mut a = app(&dir, t);
        a.on_key(Key::Enter, t);
        let t = t + secs(4);
        a.tick(t);
        a.on_key(Key::Char('S'), t);
        a.on_key(Key::Left, t); // kept already: not twice
        assert_eq!(a.view(t).banner, Some(("Saved: melody_001", false)));
        assert_eq!(library::list(&dir.join("melodies")).len(), 1);
        a.on_key(Key::Char('l'), t);
        a.on_key(Key::Enter, t);
        assert!(matches!(a.audio(), Audio::Tune { tune, .. } if tune.band && tune.length() == 256.0));
        a.on_key(Key::Esc, t); // back where it came from
        assert!(matches!(a.view(t).screen, Screen::Library { .. }));
        a.on_key(Key::Char('d'), t);
        a.on_key(Key::Char('n'), t);
        assert_eq!(library::list(&dir.join("melodies")).len(), 1);
        a.on_key(Key::Delete, t);
        a.on_key(Key::Enter, t);
        assert!(matches!(a.view(t).screen, Screen::Library { entries, confirm: false, .. } if entries.is_empty()));
        a.on_key(Key::Enter, t); // nothing to play: no crash
        a.on_key(Key::Char('d'), t);
        a.on_key(Key::Esc, t);
        assert!(matches!(a.view(t).screen, Screen::Studio { .. }));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_same_melody_can_be_dressed_looped_and_exported() {
        let (dir, t) = (tmp("dress"), Instant::now());
        let mut a = app(&dir, t);
        a.on_key(Key::Enter, t);
        a.on_key(Key::Char('t'), t); // not while it writes
        a.on_key(Key::Char('e'), t);
        let t = t + secs(4);
        a.tick(t);
        let Audio::Tune { id, tune, .. } = a.audio() else { panic!("silent") };
        let (notes, sound) = (tune.notes.clone(), tune.timbre);
        a.on_key(Key::Char('t'), t);
        let Audio::Tune { id: next, tune, .. } = a.audio() else { panic!("silent") };
        assert!(next != id && tune.timbre != sound && tune.notes == notes);
        a.on_key(Key::Char('a'), t);
        assert!(matches!(a.audio(), Audio::Tune { tune, .. } if !tune.band && tune.notes == notes));
        assert!(!a.settings.band);
        a.audio_started(id, t); // the old sound is of no interest any more
        assert!(matches!(phase(&a, t), Phase::Preparing));
        a.audio_started(next + 1, t);
        a.on_key(Key::Char('o'), t);
        let late = t + secs(500);
        a.tick(late);
        assert!(matches!(phase(&a, late), Phase::Playing { secs } if secs < 40.0), "looping");
        assert!(matches!(a.audio(), Audio::Tune { repeat: true, .. }));
        a.on_key(Key::Char('o'), late);
        let after = late + secs(60);
        a.tick(after);
        assert!(matches!(phase(&a, after), Phase::Done));
        a.on_key(Key::Char('e'), after);
        a.on_key(Key::Up, after); // round to the last line: everything
        a.on_key(Key::Enter, after);
        assert_eq!(a.view(after).banner, Some(("Exported: melody_001", false)));
        assert_eq!(std::fs::read_dir(dir.join("exports")).unwrap().count(), 7);
        assert_eq!(library::list(&dir.join("melodies")).len(), 1);
        a.on_key(Key::Char('e'), after);
        a.on_key(Key::Esc, after);
        assert!(matches!(a.view(after).screen, Screen::Player { menu: None, .. }));
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn ride<'a>(app: &'a App, now: Instant) -> Scene<'a> {
        match app.view(now).screen {
            Screen::Surf(scene) => scene,
            _ => panic!("not surfing"),
        }
    }

    /// Starts the ride whose menu is open; the instant its sound begins.
    fn go(a: &mut App, t: Instant) -> Instant {
        a.on_key(Key::Enter, t);
        assert!(matches!(a.audio(), Audio::Silence), "a moment to get ready");
        let t = t + READY;
        a.tick(t);
        let Audio::Tune { id, repeat: false, .. } = a.audio() else { panic!("a ride is heard once") };
        a.audio_started(id, t);
        t
    }

    #[test]
    fn a_melody_can_be_surfed_to_the_end_and_left() {
        let (dir, t) = (tmp("surf"), Instant::now());
        let mut a = app(&dir, t);
        a.on_key(Key::Enter, t);
        a.on_key(Key::Char('g'), t); // not while it writes
        let t = t + secs(4);
        a.tick(t);
        a.settings.repeat = true;
        a.on_key(Key::Char('G'), t);
        let s = ride(&a, t);
        assert!(s.menu && s.level == Level::Normal && s.best.is_none());
        let notes = s.track.notes();
        assert!(matches!(a.audio(), Audio::Silence) && !a.keeps_awake(t) && a.due(t).is_none(), "the menu waits quietly");
        a.on_key(Key::Right, t);
        assert!(ride(&a, t).level == Level::Expert && ride(&a, t).track.notes() >= notes);
        a.on_key(Key::Right, t);
        a.on_key(Key::Char('z'), t);
        assert_eq!(app(&dir, t).level, Level::Normal, "kept");
        // up and down go through the worlds, after the one of the style
        let own = ride(&a, t).road.theme;
        assert!(ride(&a, t).auto);
        let mut seen = Vec::new();
        for _ in 0..THEMES.len() {
            a.on_key(Key::Down, t);
            let s = ride(&a, t);
            assert!(s.menu && !s.auto && s.shift.is_none() && s.track.theme == s.road.theme);
            seen.push(s.road.theme);
        }
        assert_eq!(seen, THEMES);
        a.on_key(Key::Up, t);
        assert_eq!(app(&dir, t).world, Some(Theme::Ocean), "kept");
        a.on_key(Key::Down, t);
        a.on_key(Key::Down, t);
        let s = ride(&a, t);
        assert!(s.auto && s.road.theme == own && app(&dir, t).world.is_none());
        let t = go(&mut a, t);
        a.on_key(Key::Char('z'), t + secs(1));
        assert_eq!(ride(&a, t).run.lane, 0);
        a.on_key(Key::Char('c'), t + secs(1));
        a.on_key(Key::Right, t + secs(1));
        assert_eq!(ride(&a, t).run.lane, 2);
        assert!(a.riding() && a.due(t + secs(1)).is_some());
        for _ in 0..2 {
            a.on_key(Key::Char('f'), t + secs(1));
        }
        let s = ride(&a, t + secs(1));
        assert!(s.shift == Some(40) && matches!(s.phase, Phase::Playing { secs } if secs < 0.87));
        a.on_key(Key::Down, t + secs(1));
        assert!(ride(&a, t + secs(9)).shift.is_none());
        assert_eq!(app(&dir, t).shift, 20, "kept");
        let end = t + secs(90);
        a.tick(end);
        let s = ride(&a, end);
        assert!(!s.menu && s.record && s.run.picked > 0 && s.best == Some(s.run.score) && matches!(s.phase, Phase::Done));
        let first = s.run.score;
        assert!(matches!(a.audio(), Audio::Silence) && !a.keeps_awake(end));
        // once more, without moving: no better
        let again = go(&mut a, end);
        assert_eq!(ride(&a, again).run.score, 0);
        let end = again + secs(90);
        a.tick(end);
        let s = ride(&a, end);
        assert_eq!(s.record, s.run.score > first);
        // back to the menu, where the best is shown
        a.on_key(Key::Left, end);
        let s = ride(&a, end);
        assert!(s.menu && s.level == Level::Normal && s.best >= Some(first));
        a.on_key(Key::Esc, end);
        assert!(matches!(a.view(end).screen, Screen::Player { phase: Phase::Done, .. }) && !a.want_quit);
        a.on_key(Key::Char('g'), end);
        a.suspend(); // another app in front: the ride is over
        assert!(matches!(a.view(end).screen, Screen::Player { .. }));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_settings_and_the_language_are_kept() {
        let (dir, t) = (tmp("settings"), Instant::now());
        let mut a = app(&dir, t);
        a.on_key(Key::Char('z'), t); // style: back from Chiptune to Celtic
        for _ in 1..ROWS.len() {
            a.on_key(Key::Char('x'), t);
            a.on_key(Key::Right, t); // every row one step; the share has nothing to share before the second style
        }
        let s = a.settings;
        assert_eq!((s.style, s.second, s.share, s.boldness), (15, Some(0), 40, 3));
        assert_eq!((s.form, s.band, s.sound, s.key, s.volume), (Form::Long, false, Timbre::Nes, Some(0), 4));
        a.on_key(Key::Left, t);
        a.on_key(Key::F2, t);
        a.shutdown();
        let b = app(&dir, t);
        assert_eq!((b.settings, b.lang), (a.settings, Lang::Ja));
        assert_eq!(b.settings.volume, 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_help_stops_the_melody_jumps_mutes_and_lets_the_screen_sleep_in_the_end() {
        let (dir, t) = (tmp("help"), Instant::now());
        let mut a = app(&dir, t);
        a.on_key(Key::Enter, t);
        a.on_key(Key::Char('h'), t);
        assert!(matches!(a.audio(), Audio::Demo { jumps: 0, .. }) && a.keeps_awake(t));
        a.on_key(Key::Right, t);
        assert!(matches!(a.audio(), Audio::Demo { jumps: 1, offset } if offset == TIMELINE.starts()[1]));
        a.on_key(Key::Char('m'), t);
        assert!(matches!(a.audio(), Audio::Silence));
        a.take_dirty();
        a.tick(t + FRAME);
        assert!(a.take_dirty(), "the demo moves");
        assert!(!a.keeps_awake(t + secs(600)), "left open, it lets the screen go dark");
        a.on_key(Key::Esc, t);
        assert!(matches!(phase(&a, t), Phase::Done) && !a.want_quit);
        let _ = std::fs::remove_dir_all(dir);
    }
}
