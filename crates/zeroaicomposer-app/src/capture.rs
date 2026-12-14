// SPDX-License-Identifier: MIT
//! `--png`: the app brought to a screen by the keys a person would press, and that screen written to a file.

use std::path::Path;
use std::time::{Duration, Instant};

use zeroaicomposer_ui::{screens, Canvas, Fonts, SCREEN_H, SCREEN_W};
use zerostack_platform::input::Key;
use zerostack_platform::screenshot;

use crate::app::{self, App, Audio};
use crate::cli::{Options, Shot};

/// Tells the app that the sound it asks for has started.
fn hear(app: &mut App, now: Instant) {
    if let Audio::Tune { id, .. } = app.audio() {
        app.audio_started(id, now);
    }
}

pub fn png(mut app: App, fonts: &Fonts, o: &Options, out: &Path, now: Instant) -> Result<(), String> {
    let after = |secs: f32| Duration::from_secs_f32(secs);
    // long enough for a melody to be written on the screen
    let written = now + Duration::from_secs(4);
    let mut at = now;
    match o.scene {
        Shot::Studio => {}
        Shot::Writing => {
            app.compose(now);
            at = now + Duration::from_millis(500);
        }
        Shot::Player => {
            app.compose(now);
            app.tick(written);
            hear(&mut app, written);
            if o.menu {
                app.on_key(Key::Char('e'), now);
            }
            at = written + after(o.at.unwrap_or(5.0));
            app.tick(at);
        }
        Shot::Surf => {
            app.compose(now);
            at = written;
            app.tick(at);
            app.on_key(Key::Char('g'), at);
            // without --at: the menu of the ride
            if let Some(secs) = o.at {
                app.on_key(Key::Enter, at);
                let start = at + app::READY;
                app.tick(start);
                hear(&mut app, start);
                at = start + after(secs);
                app.tick(at);
            }
        }
        Shot::Library => app.open_library(),
    }
    if let Some(t) = o.help_at {
        app.open_help(at, t);
    }
    let mut canvas = Canvas::new(SCREEN_W, SCREEN_H, 0);
    screens::render(&mut canvas, fonts, &app.view(at));
    screenshot::write_png(out, &canvas.to_rgba(), SCREEN_W as u32, SCREEN_H as u32)
}
