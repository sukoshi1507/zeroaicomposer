// SPDX-License-Identifier: MIT
//! Writes sample pieces (WAV and every export) into the folder given: `cargo run --release --example samples -- out`.

use std::path::PathBuf;

use zeroaicomposer_core::export::{self, Format};
use zeroaicomposer_core::music::{Form, Timbre, ALL_STYLE_NAMES};
use zeroaicomposer_core::settings::Settings;
use zeroaicomposer_core::{song, sound};

fn main() -> std::io::Result<()> {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "samples".into()));
    std::fs::create_dir_all(&dir)?;
    // one piece as each console plays it, with the files that hold it
    for (sound, sound_name) in
        [(Timbre::Nes, "nes"), (Timbre::GameBoy, "gameboy"), (Timbre::MasterSystem, "mastersystem"), (Timbre::MegaDrive, "megadrive")]
    {
        let s = Settings { style: 4, sound, ..Settings::default() };
        let t = song::compose(&s, 31337);
        let name = format!("console_{sound_name}");
        std::fs::write(dir.join(format!("{name}.wav")), sound::wav(&sound::render(&t, 3)))?;
        export::write(&dir, &name, &t, Format::All)?;
    }
    // a long piece of each style
    for (style, name) in ALL_STYLE_NAMES.iter().enumerate() {
        let t = song::compose(&Settings { style: style as u8, form: Form::Long, ..Settings::default() }, 2026 + style as u64 * 97);
        let name = format!("{style:02}_{}", name.replace('-', "").to_lowercase());
        std::fs::write(dir.join(format!("{name}.wav")), sound::wav(&sound::render(&t, 3)))?;
        export::write(&dir, &name, &t, Format::Midi)?;
        println!("{name}: {:.1} s", t.seconds());
    }
    // other forms, mixes and sounds: (name, style, second, form, band, sound)
    for (name, style, second, form, band, sound) in [
        ("short_solo_bontempi", 0, None, Form::Short, false, Timbre::Bontempi),
        ("long_bontempi", 3, None, Form::Long, true, Timbre::Bontempi),
        ("medium_chip", 0, None, Form::Medium, true, Timbre::Chip),
        ("mix_game_chiptune", 4, Some(0), Form::Long, true, Timbre::Fm),
    ] {
        let t = song::compose(&Settings { style, second, form, band, sound, ..Settings::default() }, 2026);
        std::fs::write(dir.join(format!("{name}.wav")), sound::wav(&sound::render(&t, 3)))?;
        export::write(&dir, name, &t, Format::All)?;
    }
    Ok(())
}
