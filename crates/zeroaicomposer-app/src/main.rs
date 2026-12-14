// SPDX-License-Identifier: MIT
//! ZeroAIComposer: a tiny neural network that writes new melodies on the CardputerZero. See [`cli::USAGE`].

mod app;
mod audio;
mod bench;
mod capture;
mod cli;
mod pacing;

use app::{App, Audio, Done, Work};
use audio::Playing;
use cli::{Command, Options};
use std::thread::JoinHandle;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use zeroaicomposer_core::{library, settings, sound};
use zeroaicomposer_ui::{screens, tune, Canvas, Fonts, Lang, SCREEN_H, SCREEN_W};
use zerostack_platform::input::{Hotplug, Key, KeyRouter, Keypad, Routed};
use zerostack_platform::{fb, gh0st, screenshot};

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

/// A melody being written on a thread of its own.
struct Writing {
    thread: JoinHandle<Done>,
}

impl Writing {
    fn start(work: Work) -> Writing {
        Writing { thread: std::thread::spawn(move || work.run()) }
    }

    /// Waits for it if it is not over, and tells the app what came of it.
    fn finish(self, app: &mut App, now: Instant) {
        match self.thread.join() {
            Ok(done) => app.work_done(done, now),
            // the panic has been printed by the thread
            Err(_) => app.work_failed(false, now),
        }
    }
}

fn start(o: &Options) {
    let env_lang = Lang::from_code(&std::env::var("LANG").unwrap_or_default());
    let now = Instant::now();
    let random: Box<dyn FnMut() -> u64> = match o.seed {
        Some(s) => Box::new(move || s),
        None => Box::new(random),
    };
    // a capture neither reads nor writes the user's settings
    let config = if o.png.is_some() { None } else { settings::config_dir() };
    let mut app = App::new(env_lang, library::default_dir(), config, random, now);
    app.exports = library::export_dir().or(app.exports);
    if let Some(style) = o.style {
        app.settings.style = style;
    }
    if let Some(form) = o.form {
        app.settings.form = form;
    }
    if let Some(lang) = o.lang {
        app.lang = lang;
    }
    let mut fonts = Fonts::load(app.lang).unwrap_or_else(|e| fail(&e));
    if o.bench {
        return bench::run(&fonts);
    }
    match &o.png {
        Some(out) => capture::png(app, &fonts, o, out, now).unwrap_or_else(|e| fail(&e)),
        None => run(app, &mut fonts),
    }
}

fn main() {
    match cli::parse(std::env::args().skip(1)) {
        Ok(Command::Help) => print!("{}", cli::USAGE),
        Ok(Command::Version) => println!("zeroaicomposer {}", env!("CARGO_PKG_VERSION")),
        Ok(Command::DemoWav(out)) => std::fs::write(out, sound::wav(tune::pcm())).unwrap_or_else(|e| fail(&e.to_string())),
        Ok(Command::Run(options)) => start(&options),
        Err(e) => fail(&format!("{e}\n\n{}", cli::USAGE)),
    }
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
    let mut hotplug = Hotplug::new("/dev/input", Instant::now());
    let mut canvas = Canvas::new(SCREEN_W, SCREEN_H, 0);
    let mut playing: Option<Playing> = None;
    let mut writing: Option<Writing> = None;
    let mut unheard = false;
    let mut pacing = pacing::Pacing::default();
    while !app.want_quit && !gh0st::quit_requested() {
        let now = Instant::now();
        match shell.follow(now, &mut keypads, &mut router, Keypad::discover) {
            Some(gh0st::Change::Pause) => app.suspend(),
            Some(gh0st::Change::Resume) => framebuffer.invalidate(),
            None => {}
        }
        if !shell.behind && hotplug.changed(now) {
            keypads = Keypad::discover();
            router = KeyRouter::default();
        }
        for kp in &mut keypads {
            for ev in kp.poll() {
                shell.touch(now);
                for r in router.on_event(ev, now) {
                    match r {
                        Routed::Down(Key::PrintScreen) => {
                            if let Err(e) = screenshot::save("zeroaicomposer", &canvas.to_rgba(), SCREEN_W as u32, SCREEN_H as u32) {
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
        if let Some(started) = audio::follow(&mut playing, &if shell.behind { Audio::Silence } else { app.audio() }) {
            app.audio_started(started.id, now);
            // once a run: the player is not going to appear
            if started.silent && !std::mem::replace(&mut unheard, true) {
                app.no_sound(now);
            }
        }
        if writing.is_none() {
            writing = app.take_work().map(Writing::start);
        }
        if let Some(done) = writing.take_if(|w| w.thread.is_finished()) {
            done.finish(&mut app, now);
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
                   // a melody asked for is written before leaving
    if let Some(w) = writing.take().or_else(|| app.take_work().map(Writing::start)) {
        w.finish(&mut app, Instant::now());
    }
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
