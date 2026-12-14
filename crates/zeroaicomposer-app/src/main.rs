// SPDX-License-Identifier: MIT
//! ZeroAIComposer: a tiny neural network that writes new melodies on the CardputerZero. //!
//!   zeroaicomposer [--png OUT.png [--scene studio|writing|player|library|surf [--menu] [--at SECONDS] [--style N] [--form N]] [--help-at SECONDS]]
//!                  [--lang fr|en|ja|zh] [--seed N] [--demo-wav OUT.wav] [--bench]
//!
//! `--png` renders one frame to a file and exits (no display, no keyboard). `--demo-wav` writes the tune of the help.

mod app;
mod fb;
mod gh0st;
mod pacing;

use app::{App, Audio};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zeroaicomposer_core::input::{Key, KeyRouter, Keypad, Routed};
use zeroaicomposer_core::music::FORMS;
use zeroaicomposer_core::surf::{Level, Run, Track};
use zeroaicomposer_core::{library, screenshot, settings, song, sound};
use zeroaicomposer_ui::scenery::Theme;
use zeroaicomposer_ui::surf::{Road, Scene};
use zeroaicomposer_ui::{demo, screens, tune, Canvas, Fonts, Lang, SCREEN_H, SCREEN_W};
use zerostack_cardputer3d::player::Player;

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn fail(msg: &str) -> ! {
    eprintln!("zeroaicomposer: {msg}");
    std::process::exit(1)
}

/// Random numbers for the seeds and the random key.
fn random() -> u64 {
    use std::io::Read;
    let mut b = [0u8; 8];
    match std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)) {
        Ok(()) => u64::from_ne_bytes(b),
        Err(_) => SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64),
    }
}

/// The sound now wanted, and where it is on its way to the speaker.
enum Playing {
    /// Being made, on a thread of its own so that the keys keep answering.
    Making(u32, Receiver<Arc<Vec<i16>>>),
    Tune(u32, sound::Playing), // held: dropping it stops it
    Demo(u32, #[allow(dead_code)] Player),
}

/// Makes, starts or stops the sound so that it matches what the app wants heard. Returns the id of a melody that has
/// just started.
fn follow_audio(playing: &mut Option<Playing>, wanted: Audio) -> Option<u32> {
    match wanted {
        Audio::Silence => *playing = None,
        Audio::Tune { id, tune, volume, repeat } => match playing {
            Some(Playing::Tune(i, p)) if *i == id => p.repeat(repeat),
            Some(Playing::Making(i, made)) if *i == id => match made.try_recv() {
                Err(TryRecvError::Empty) => {}
                // a thread that failed leaves silence, and the screen goes on
                result => {
                    *playing = Some(Playing::Tune(id, sound::Playing::start(result.unwrap_or_default(), repeat)));
                    return Some(id);
                }
            },
            _ => {
                *playing = None; // the old player goes first
                let (send, made) = channel();
                let tune = tune.clone();
                std::thread::spawn(move || {
                    let _ = send.send(sound::made(&tune, volume));
                });
                *playing = Some(Playing::Making(id, made));
            }
        },
        Audio::Demo { jumps, offset } => {
            if !matches!(playing, Some(Playing::Demo(j, _)) if *j == jumps) {
                *playing = None;
                *playing = Some(Playing::Demo(jumps, Player::lazy(tune::pcm, sound::RATE, offset)));
            }
        }
    }
    None
}

/// Time of the parts that matter on a small CPU.
fn bench(fonts: &Fonts) {
    let t = Instant::now();
    let samples = tune::pcm().len();
    println!("demo tune: {samples} samples in {:?}", t.elapsed());
    let t = Instant::now();
    for seed in 0..20u32 {
        let order = zeroaicomposer_core::network::Order { style: seed as usize % 16, blend: None, temperature: 0.95, seed, mode: None };
        std::hint::black_box(zeroaicomposer_core::network::compose(&order));
    }
    println!("composing: {:?} per piece of 32 bars", t.elapsed() / 20);
    let t = Instant::now();
    for seed in 0..10u64 {
        std::hint::black_box(song::compose(&settings::Settings { style: seed as u8, ..Default::default() }, seed));
    }
    println!("composing and choosing: {:?} per piece asked for", t.elapsed() / 10);
    let long = settings::Settings { form: zeroaicomposer_core::music::Form::Long, style: 4, ..Default::default() };
    for sound in zeroaicomposer_core::music::TIMBRES {
        let piece = song::compose(&settings::Settings { sound, ..long }, 5);
        let t = Instant::now();
        std::hint::black_box(sound::render(&piece, 3));
        println!("{} s, {:?}: made in {:?}", piece.seconds().round(), piece.timbre, t.elapsed());
    }
    // the longest piece in a slow style, from the order to the sound
    let t = Instant::now();
    let piece = song::compose(&settings::Settings { form: zeroaicomposer_core::music::Form::Epic, style: 13, ..long }, 5);
    let composed = t.elapsed();
    std::hint::black_box(sound::render(&piece, 3));
    println!("epic, {} s: composed in {composed:?}, made in {:?}", piece.seconds().round(), t.elapsed() - composed);
    let mut canvas = Canvas::new(SCREEN_W, SCREEN_H, 0);
    let tune = song::compose(&long, 5);
    let track = Track::from_tune(&tune, Level::Expert);
    for theme in [Theme::City, Theme::Canyon, Theme::Ocean, Theme::Space] {
        let mut track = track.clone();
        track.theme = theme;
        let road = Road::new(&track);
        let mut run = Run::new(&track);
        let t = Instant::now();
        for f in 0..100 {
            let secs = track.length * f as f32 / 100.0;
            run.advance(&track, secs);
            let scene = Scene {
                title: &tune.title,
                track: &track,
                road: &road,
                run: &run,
                phase: screens::Phase::Playing { secs },
                menu: false,
                level: Level::Expert,
                auto: true,
                best: None,
                record: false,
                shift: None,
            };
            screens::render(&mut canvas, fonts, &screens::View { lang: Lang::En, screen: screens::Screen::Surf(scene), banner: None });
            std::hint::black_box(canvas.to_rgb565());
        }
        println!("surf, {theme:?}: {:?} per frame", t.elapsed() / 100);
    }
    for (i, start) in demo::TIMELINE.starts().iter().enumerate() {
        let t = Instant::now();
        for f in 0..20 {
            demo::render(&mut canvas, fonts, Lang::En, start + 1.0 + f as f32 * 0.04);
        }
        println!("scene {i}: {:?} per frame", t.elapsed() / 20);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(out) = arg_value(&args, "--demo-wav") {
        std::fs::write(&out, sound::wav(tune::pcm())).unwrap_or_else(|e| fail(&e.to_string()));
        return;
    }
    let env_lang = Lang::from_code(&std::env::var("LANG").unwrap_or_default());
    let png = arg_value(&args, "--png");
    let now = Instant::now();
    let seed = arg_value(&args, "--seed").and_then(|s| s.parse::<u64>().ok());
    let random: Box<dyn FnMut() -> u64> = match seed {
        Some(s) => Box::new(move || s),
        None => Box::new(random),
    };
    // a capture neither reads nor writes the user's settings
    let config = if png.is_some() { None } else { settings::config_dir() };
    let mut app = App::new(env_lang, library::default_dir(), config, random, now);
    app.exports = library::export_dir().or(app.exports);
    if let Some(style) = arg_value(&args, "--style").and_then(|s| s.parse::<u8>().ok()) {
        app.settings.style = style % 16;
    }
    if let Some(&form) = arg_value(&args, "--form").and_then(|s| s.parse::<usize>().ok()).and_then(|i| FORMS.get(i)) {
        app.settings.form = form;
    }
    if let Some(l) = arg_value(&args, "--lang") {
        app.lang = Lang::from_code(&l);
    }
    let mut fonts = Fonts::load(app.lang).unwrap_or_else(|e| fail(&e));
    if args.iter().any(|a| a == "--bench") {
        return bench(&fonts);
    }

    if let Some(out) = png {
        let mut at = now;
        match arg_value(&args, "--scene").as_deref() {
            Some("writing") => {
                app.compose(now);
                at = now + Duration::from_millis(500);
            }
            Some("player") => {
                app.compose(now);
                app.tick(now + Duration::from_secs(4));
                if let Audio::Tune { id, .. } = app.audio() {
                    app.audio_started(id, now + Duration::from_secs(4));
                }
                if args.iter().any(|a| a == "--menu") {
                    app.on_key(Key::Char('e'), now);
                }
                at = now + Duration::from_secs_f32(4.0 + arg_value(&args, "--at").and_then(|s| s.parse().ok()).unwrap_or(5.0));
                app.tick(at);
            }
            Some("surf") => {
                app.compose(now);
                at = now + Duration::from_secs(4);
                app.tick(at);
                app.on_key(Key::Char('g'), at);
                // without --at: the menu of the ride
                if let Some(secs) = arg_value(&args, "--at").and_then(|s| s.parse().ok()) {
                    app.on_key(Key::Enter, at);
                    let start = at + app::READY;
                    app.tick(start);
                    if let Audio::Tune { id, .. } = app.audio() {
                        app.audio_started(id, start);
                    }
                    at = start + Duration::from_secs_f32(secs);
                    app.tick(at);
                }
            }
            Some("library") => app.open_library(),
            _ => {}
        }
        if let Some(t) = arg_value(&args, "--help-at").and_then(|s| s.parse().ok()) {
            app.open_help(at, t);
        }
        let mut canvas = Canvas::new(SCREEN_W, SCREEN_H, 0);
        screens::render(&mut canvas, &fonts, &app.view(at));
        screenshot::write_png(Path::new(&out), &canvas.to_rgba(), SCREEN_W as u32, SCREEN_H as u32).unwrap_or_else(|e| fail(&e));
        return;
    }
    run(app, &mut fonts);
}

fn run(mut app: App, fonts: &mut Fonts) {
    gh0st::catch_signals();
    // before anything that starts a program: the link's descriptor must not be inherited
    let mut shell = gh0st::Shell::new(Instant::now());
    let framebuffer = fb::Framebuffer::open(SCREEN_W as usize, SCREEN_H as usize).unwrap_or_else(|e| fail(&e));
    let mut keypads = Keypad::discover();
    if keypads.is_empty() {
        eprintln!("zeroaicomposer: no keyboard found in /dev/input (the screen still works)");
    }
    tune::prewarm();
    let mut router = KeyRouter::default();
    let mut canvas = Canvas::new(SCREEN_W, SCREEN_H, 0);
    let mut playing: Option<Playing> = None;
    let mut pacing = pacing::Pacing::default();
    while !app.want_quit && !gh0st::quit_requested() {
        let now = Instant::now();
        match shell.follow(now, &mut keypads, &mut router, Keypad::discover) {
            Some(gh0st::Change::Pause) => app.suspend(),
            Some(gh0st::Change::Resume) => framebuffer.invalidate(),
            None => {}
        }
        for kp in &mut keypads {
            for ev in kp.poll() {
                shell.touch(now);
                for r in router.on_event(ev, now) {
                    match r {
                        Routed::Down(Key::PrintScreen) => {
                            if let Err(e) = screenshot::save(&canvas.to_rgba(), SCREEN_W as u32, SCREEN_H as u32) {
                                eprintln!("zeroaicomposer: {e}");
                            }
                        }
                        Routed::Down(key) if !shell.behind => app.on_key(key, now),
                        _ => {}
                    }
                }
            }
        }
        app.tick(now);
        shell.link.awake(!shell.behind && app.keeps_awake(now));
        if let Some(id) = follow_audio(&mut playing, if shell.behind { Audio::Silence } else { app.audio() }) {
            app.audio_started(id, now);
        }
        if !fonts.serves(app.lang) {
            if let Ok(f) = Fonts::load(app.lang) {
                *fonts = f;
            }
        }
        if shell.frame(app.take_dirty(), now) {
            let start = Instant::now();
            screens::render(&mut canvas, fonts, &app.view(now));
            let drawn = Instant::now();
            if let Err(e) = framebuffer.present(&canvas) {
                eprintln!("zeroaicomposer: framebuffer: {e}");
            }
            if app.riding() {
                pacing.frame(start, drawn - start, drawn.elapsed());
            }
        }
        if !app.riding() {
            pacing.report();
        }
        let after = Instant::now();
        shell.sleep(keypads.iter().map(Keypad::fd), after, if shell.behind { None } else { app.due(after) });
    }
    drop(playing); // no player left behind
    pacing.report();
    app.shutdown();
    // leave a black screen rather than the last picture
    canvas.fill_rect(0, 0, SCREEN_W, SCREEN_H, 0);
    let _ = framebuffer.present(&canvas);
}

#[cfg(test)]
mod tests {
    /// The version is written in two files; they must agree.
    #[test]
    fn the_store_file_has_the_version_of_the_crate() {
        let store = include_str!("../../../app-builder.json");
        assert!(store.contains(&format!("\"version\": \"{}\"", env!("CARGO_PKG_VERSION"))));
    }
}
