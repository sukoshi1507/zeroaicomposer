// SPDX-License-Identifier: MIT
//! A ride filmed away from the device, steered by itself: raw RGBA pictures (320x170, 30 a second) on the standard
//! output, the sound as a WAV file.
//!
//!   cargo run --release -p zeroaicomposer-ui --example surf_film -- STYLE FORM SEED SOUND.wav |
//!     ffmpeg -f rawvideo -pix_fmt rgba -s 320x170 -r 30 -i - -i SOUND.wav -vf scale=960:510:flags=neighbor \
//!     -pix_fmt yuv420p -shortest ride.mp4

use std::io::Write;
use zeroaicomposer_core::music::FORMS;
use zeroaicomposer_core::settings::Settings;
use zeroaicomposer_core::surf::{Level, Mark, Run, Thing, Track};
use zeroaicomposer_core::{song, sound};
use zeroaicomposer_ui::screens::{render, Phase, Screen, View};
use zeroaicomposer_ui::surf::{Road, Scene};
use zeroaicomposer_ui::{Canvas, Fonts, Lang, SCREEN_H, SCREEN_W};

const RATE: f32 = 30.0;
/// The pilot leaves for the next note this long before it, at the latest.
const AHEAD: f32 = 0.28;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [style, form, seed, wav] = args.as_slice() else { return Err("STYLE FORM(0-2) SEED SOUND.wav".into()) };
    let settings = Settings { style: style.parse()?, form: FORMS[form.parse::<usize>()? % FORMS.len()], ..Settings::default() };
    let tune = song::compose(&settings, seed.parse()?);
    std::fs::write(wav, sound::wav(&sound::made(&tune, 3)))?;
    let track = Track::from_tune(&tune, Level::Normal);
    let road = Road::new(&track);
    let mut run = Run::new(&track);
    let fonts = Fonts::load(Lang::Fr)?;
    let mut canvas = Canvas::new(SCREEN_W, SCREEN_H, 0);
    let notes: Vec<_> = track.items.iter().filter(|i| i.thing == Thing::Note).collect();
    let mut out = std::io::stdout().lock();
    for frame in 0..((track.length + 1.5) * RATE) as u32 {
        let secs = frame as f32 / RATE;
        run.advance(&track, secs);
        let next = notes.partition_point(|n| n.at < secs);
        if let Some(n) = notes.get(next).filter(|n| n.at - secs <= AHEAD) {
            if n.lane != run.lane {
                run.steer(&track, secs, if n.lane > run.lane { 1 } else { -1 });
            }
        }
        let phase = if secs < track.length + 0.3 { Phase::Playing { secs } } else { Phase::Done };
        let scene = Scene {
            title: &tune.title,
            track: &track,
            road: &road,
            run: &run,
            phase,
            menu: false,
            level: Level::Normal,
            auto: true,
            best: None,
            record: false,
            shift: None,
        };
        render(&mut canvas, &fonts, &View { lang: Lang::Fr, screen: Screen::Surf(scene), banner: None });
        out.write_all(&canvas.to_rgba())?;
    }
    eprintln!(
        "{} {} s, {} / {} notes; ribbons {}/{}, gates {}/{}, in flight {}/{}, corkscrews {}/{}",
        tune.title,
        tune.seconds().round(),
        run.picked,
        track.notes(),
        run.ribbons,
        track.ribbons(),
        run.gates,
        track.gates(),
        run.flown,
        track.flying(),
        run.rolls,
        track.series()
    );
    for i in track.items.iter().filter(|i| i.mark != Mark::Plain) {
        eprint!("{:.2} ", i.at);
    }
    Ok(())
}
