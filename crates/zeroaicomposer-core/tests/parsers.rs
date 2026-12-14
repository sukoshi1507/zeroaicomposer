// SPDX-License-Identifier: MIT
//! The library and the settings read files of the user's: cut short, flipped or made up, they are refused or read, and
//! never bring the app down. Nor does a piece that is accepted with strange values in it.

use zeroaicomposer_core::arrange::arrange;
use zeroaicomposer_core::dice::Dice;
use zeroaicomposer_core::export::{self, midi, Format};
use zeroaicomposer_core::music::{parse_chords, read_fmf, Form, Tune};
use zeroaicomposer_core::settings::Settings;
use zeroaicomposer_core::song::compose;
use zeroaicomposer_core::{emu, scores};

/// Bytes a mistake or a hostile hand would put in a file.
const ODD: &[u8] = b"\0\x01\x7f\x80\xff :-\n#.,9eE+";

/// What must still work on any piece the app accepts.
fn use_it(tune: &Tune) {
    let dir = tempfile::tempdir().unwrap();
    let score = arrange(tune);
    assert!(midi::read(&midi::write(tune, &score)).is_some() || tune.notes.len() > 1500, "written and not read back: {tune:?}");
    // a piece too large for a cartridge is refused with a message, not with a panic
    let _ = export::write(dir.path(), "x", tune, Format::All);
    let _ = emu::render(tune, &score, 2000);
}

fn damaged(whole: &[u8], dice: &mut Dice) -> Vec<u8> {
    let mut bytes = whole.to_vec();
    for _ in 0..=dice.below(4) {
        if bytes.is_empty() {
            break;
        }
        let at = dice.below(bytes.len());
        match dice.below(5) {
            0 => bytes.truncate(at),
            1 => bytes[at] ^= 1 << dice.below(8),
            2 => bytes[at] = ODD[dice.below(ODD.len())],
            3 => bytes.insert(at, ODD[dice.below(ODD.len())]),
            _ => {
                let end = (at + dice.below(40)).min(bytes.len());
                bytes.drain(at..end);
            }
        }
    }
    bytes
}

#[test]
fn damaged_midi_files() {
    let tune = compose(&Settings { form: Form::Medium, ..Settings::default() }, 11);
    let whole = midi::write(&tune, &arrange(&tune));
    for cut in 0..whole.len().min(700) {
        let _ = midi::read(&whole[..cut]);
    }
    let mut dice = Dice::new(1);
    let mut used = 0;
    for _ in 0..20_000 {
        // mostly in the piece itself, which comes first
        let mut bytes = whole.clone();
        let head = damaged(&bytes[..500], &mut dice);
        bytes.splice(..500, head);
        if let Some(read) = midi::read(&bytes) {
            if used < 60 && read != tune {
                use_it(&read);
                used += 1;
            }
        }
    }
    assert!(used > 0, "the damage never got past the reader");
}

#[test]
fn damaged_files_of_earlier_versions() {
    let whole = "Filetype: Flipper Music Format\nVersion: 0\nBPM: 90\nDuration: 4\nOctave: 5\nNotes: 8C5, 8P, 2G#5., 32a\n\
                 # Title: Lo-fi\n# Sound: megadrive\n# Band: yes\n# Swing: 60\n# Chords: 0:3 5:1\n";
    let mut dice = Dice::new(2);
    let mut used = 0;
    for _ in 0..20_000 {
        let bytes = damaged(whole.as_bytes(), &mut dice);
        if let Some(tune) = read_fmf(&String::from_utf8_lossy(&bytes), "x") {
            if used < 60 {
                use_it(&tune);
                used += 1;
            }
        }
    }
}

#[test]
fn the_extremes_an_old_file_can_hold() {
    for notes in ["128C0", "1B10......", "C", "128P", &"1C10,".repeat(2048), &"128B0,".repeat(2048)] {
        for bpm in ["0", "20", "400", "99999999999"] {
            let text = format!("Filetype: Flipper Music Format\nBPM: {bpm}\nNotes: {notes}\n# Band: yes\n# Sound: nes\n");
            if let Some(tune) = read_fmf(&text, "x") {
                let score = arrange(&tune);
                let _ = midi::write(&tune, &score);
                let dir = tempfile::tempdir().unwrap();
                let _ = export::write(dir.path(), "x", &tune, Format::All);
            }
        }
    }
}

#[test]
fn damaged_settings_chords_and_scores() {
    let settings = Settings { style: 5, second: Some(12), key: Some(11), ..Settings::default() }.serialise();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("scores");
    let mut dice = Dice::new(3);
    for _ in 0..3_000 {
        let text = String::from_utf8_lossy(&damaged(settings.as_bytes(), &mut dice)).into_owned();
        let read = Settings::parse(&text);
        assert_eq!(Settings::parse(&read.serialise()), read, "{text:?}");
        let _ = parse_chords(&String::from_utf8_lossy(&damaged(b"0:1 11:0 4:2", &mut dice)));
    }
    for _ in 0..200 {
        std::fs::write(&file, damaged(b"00000000000000ff 12\nzz 3\n", &mut dice)).unwrap();
        let _ = scores::best(&file, 255);
        scores::keep(&file, 1, 5).unwrap();
    }
}
