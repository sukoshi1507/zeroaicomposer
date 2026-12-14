// SPDX-License-Identifier: MIT
//! The app driven key by key, with a clock of its own.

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

/// Does what the main loop does with a melody to write.
fn write(a: &mut App, t: Instant) {
    let work = a.take_work().expect("nothing to write");
    a.work_done(work.run(), t);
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
    assert_eq!(a.view(t).banner, Some(("Preparing...", false)));
    assert!(a.keeps_awake(t + secs(90)) && a.due(t).is_some());
    a.on_key(Key::Left, t); // not while it is being written
    write(&mut a, t);
    assert!(a.take_work().is_none());
    a.on_key(Key::Left, t); // kept already: not twice
    assert!(a.take_work().is_none());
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
    write(&mut a, after);
    assert_eq!(a.view(after).banner, Some(("Exported: melody_001", false)));
    assert_eq!(std::fs::read_dir(dir.join("exports")).unwrap().count(), 7);
    assert_eq!(library::list(&dir.join("melodies")).len(), 1);
    a.on_key(Key::Char('e'), after);
    a.on_key(Key::Esc, after);
    assert!(matches!(a.view(after).screen, Screen::Player { menu: None, .. }));
    std::fs::remove_dir_all(dir).unwrap();
}

fn ride(app: &App, now: Instant) -> Scene<'_> {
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

#[test]
fn a_melody_changed_or_left_while_it_is_written_is_not_taken_for_the_one_kept() {
    let (dir, t) = (tmp("meanwhile"), Instant::now());
    let mut a = app(&dir, t);
    a.on_key(Key::Enter, t);
    let t = t + secs(4);
    a.tick(t);
    a.on_key(Key::Char('s'), t);
    let work = a.take_work().unwrap();
    a.on_key(Key::Char('t'), t); // another sound, while the first one is written
    a.work_done(work.run(), t);
    a.on_key(Key::Char('s'), t);
    write(&mut a, t);
    assert_eq!(a.view(t).banner, Some(("Saved: melody_002", false)));
    // the library opened meanwhile shows the melody once it is there, without moving the selection
    a.on_key(Key::Char('a'), t);
    a.on_key(Key::Char('s'), t);
    a.on_key(Key::Char('l'), t);
    a.on_key(Key::Down, t);
    write(&mut a, t);
    assert!(matches!(a.view(t).screen, Screen::Library { entries, selected: 2, .. } if entries.len() == 3));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_cannot_be_written_or_played_is_said() {
    let (dir, t) = (tmp("unwritable"), Instant::now());
    std::fs::create_dir_all(&dir).unwrap();
    // a file where the folder of the melodies should be
    std::fs::write(dir.join("melodies"), "").unwrap();
    let mut a = app(&dir, t);
    a.on_key(Key::Enter, t);
    let t = t + secs(4);
    a.tick(t);
    a.on_key(Key::Char('s'), t);
    write(&mut a, t);
    assert_eq!(a.view(t).banner, Some(("Could not save", true)));
    a.on_key(Key::Char('e'), t);
    a.on_key(Key::Enter, t);
    write(&mut a, t);
    assert!(matches!(a.view(t).banner, Some((_, true))));
    a.no_sound(t);
    assert_eq!(a.view(t).banner, Some(("No audio player found", true)));
    std::fs::remove_dir_all(dir).unwrap();
}
