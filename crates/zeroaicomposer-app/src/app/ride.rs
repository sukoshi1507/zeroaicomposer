// SPDX-License-Identifier: MIT
//! The surf of a melody: its menu, its keys, and the best scores.

use super::*;

/// Steps of the shift of the picture against the sound, in milliseconds.
const SHIFT_STEP: i32 = 20;

pub(super) struct Ride {
    pub(super) track: Track,
    pub(super) road: Road,
    pub(super) run: Run,
    /// Before the start, while the level is picked.
    pub(super) menu: bool,
    /// Until the sound is asked for.
    pub(super) waiting: Option<Instant>,
    /// What names this ride among the kept scores, the best of them, and whether the ride that ended made it.
    pub(super) key: u64,
    pub(super) best: Option<u32>,
    pub(super) record: bool,
}

impl Ride {
    pub(super) fn new(tune: &Tune, level: Level, world: Option<Theme>, scores: Option<&std::path::Path>) -> Box<Ride> {
        let track = Track::in_world(tune, level, world.unwrap_or_else(|| Theme::of_style(tune.style)));
        let (road, run) = (Road::new(&track), Run::new(&track));
        let key = scores::ride(tune, level, track.theme);
        let best = scores.and_then(|path| scores::best(path, key));
        Box::new(Ride { track, road, run, menu: true, waiting: None, key, best, record: false })
    }
}

/// Seconds of the sound already heard, `since` it was sent; the picture of a ride is `shift` milliseconds later.
pub(super) fn heard(since: Instant, now: Instant, shift: i32) -> f32 {
    (now.duration_since(since).as_secs_f32() - LATENCY - shift as f32 / 1000.0).max(0.0)
}

impl App {
    /// A ride has reached the end: its score is kept if it is the best of its kind.
    pub(super) fn finish(&mut self) {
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
    pub(super) fn scores(&self) -> Option<PathBuf> {
        self.melodies.as_ref().map(|m| m.with_file_name("scores"))
    }

    /// Opens the surf of the melody of the player: the level is picked before it starts.
    pub(super) fn surf(&mut self) {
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
    pub(super) fn start_ride(&mut self, now: Instant) {
        let Mode::Player(p) = &mut self.mode else { return };
        let Some(r) = &mut p.ride else { return };
        r.run = Run::new(&r.track);
        (r.menu, r.record, r.waiting) = (false, false, Some(now));
        self.replay();
    }

    pub(super) fn on_surf_key(&mut self, key: Key, now: Instant) {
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
                // during a ride: the screen does not wait for the card
                self.stored("surf", &text, settings::write_soon);
            }
            (Key::Enter, _) => self.start_ride(now),
            (Key::Esc | Key::Char('g'), _) => {
                p.ride = None;
                p.step = Step::Done;
            }
            _ => {}
        }
    }
}
