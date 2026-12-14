// SPDX-License-Identifier: MIT
//! What each key does, screen by screen.

use super::*;

impl App {
    /// Changes the setting of the selected row by `dir` (-1 or 1).
    pub(super) fn change(&mut self, dir: i32) {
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

    pub(super) fn on_help_key(&mut self, key: Key, now: Instant) {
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

    pub(super) fn on_studio_key(&mut self, key: Key, now: Instant) {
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

    pub(super) fn on_player_key(&mut self, key: Key, now: Instant) {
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

    pub(super) fn on_library_key(&mut self, key: Key, now: Instant) {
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
