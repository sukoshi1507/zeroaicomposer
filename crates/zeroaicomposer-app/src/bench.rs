// SPDX-License-Identifier: MIT
//! `--bench`: the time of the parts that matter on a small processor.

use std::time::Instant;

use zeroaicomposer_core::export::{self, Format};
use zeroaicomposer_core::music::Tune;
use zeroaicomposer_core::surf::{Level, Run, Track};
use zeroaicomposer_core::{library, settings, song, sound};
use zeroaicomposer_ui::scenery::Theme;
use zeroaicomposer_ui::surf::{Road, Scene};
use zeroaicomposer_ui::{demo, screens, tune, Canvas, Fonts, Lang, SCREEN_H, SCREEN_W};

/// Time of the parts that matter on a small CPU.
pub fn run(fonts: &Fonts) {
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
    println!("epic, {} s: composed in {composed:?}, made in {:?}", piece.seconds().round(), t.elapsed().saturating_sub(composed));
    files(&piece);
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

/// What is written when a melody is kept or exported, and what reading a full shelf costs.
fn files(piece: &Tune) {
    let dir = std::env::temp_dir().join(format!("zeroaicomposer-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let t = Instant::now();
    // the sound is made again: the last one made was not through the memory that `save` uses
    let saved = library::save(&dir, piece, 3);
    println!("keeping that piece: {:?} ({saved:?})", t.elapsed());
    let t = Instant::now();
    let exported = export::write(&dir, "bench", piece, Format::All).map(|files| files.len());
    println!("exporting it in every format: {:?} ({exported:?})", t.elapsed());
    if let Ok(mid) = std::fs::read(dir.join("melody_001.mid")) {
        for n in 2..=200 {
            let _ = std::fs::write(dir.join(format!("melody_{n:03}.mid")), &mid);
        }
        let t = Instant::now();
        let listed = library::list(&dir).len();
        println!("listing {listed} melodies: {:?}", t.elapsed());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
