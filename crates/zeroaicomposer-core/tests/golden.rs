// SPDX-License-Identifier: MIT
//! One piece, written by hand so that no change of the network touches it, in every export and on every console. A
//! change here is a change of what players, emulators and ears get: compare with the independent players
//! (`tools/verify/`), then copy the new values that the failure prints.

use zeroaicomposer_core::arrange::arrange;
use zeroaicomposer_core::emu;
use zeroaicomposer_core::export::{self, Format};
use zeroaicomposer_core::music::{Form, Note, Timbre, Tune};

fn piece() -> Tune {
    let mut at = 0.0;
    let notes = [(Some(72), 4), (Some(76), 2), (Some(79), 2), (None, 4), (Some(84), 4), (Some(83), 8), (Some(76), 8)]
        .into_iter()
        .cycle()
        .take(14)
        .map(|(midi, len)| {
            let n = Note { midi, start: at, len: len as f32 };
            at += len as f32;
            n
        })
        .collect();
    Tune {
        title: "Golden".into(),
        key: Some(0),
        bpm: 150,
        notes,
        style: 0,
        form: Form::Short,
        band: true,
        timbre: Timbre::Nes,
        chords: Vec::new(),
        swing: 50,
    }
}

/// FNV-1a.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

const EXPORTS: [(&str, usize, u64); 7] = [
    ("mid", 1558, 7_495_229_936_408_365_854),
    ("nes", 40976, 9_763_572_445_552_818_698),
    ("nsf", 2094, 12_867_929_980_181_082_588),
    ("gb", 32768, 8_433_019_125_093_964_880),
    ("gbs", 1658, 5_855_118_568_840_079_794),
    ("sms.vgm", 2083, 3_217_359_442_323_891_104),
    ("vgm", 3331, 18_383_179_092_841_788_639),
];

/// Peak and root mean square, in thousandths, of the first two seconds on each console.
const CONSOLES: [(Timbre, i32, i32); 4] =
    [(Timbre::Nes, 337, 71), (Timbre::GameBoy, 907, 217), (Timbre::MasterSystem, 680, 132), (Timbre::MegaDrive, 708, 182)];

#[test]
fn the_exports_are_byte_for_byte_what_they_were() {
    let dir = tempfile::tempdir().unwrap();
    let files = export::write(dir.path(), "golden", &piece(), Format::All).unwrap();
    let got: Vec<(&str, usize, u64)> = Format::All
        .extensions()
        .iter()
        .zip(files)
        .map(|(ext, path)| {
            let bytes = std::fs::read(path).unwrap();
            (*ext, bytes.len(), hash(&bytes))
        })
        .collect();
    assert_eq!(got, EXPORTS);
}

#[test]
fn the_consoles_sound_as_they_did() {
    let got: Vec<(Timbre, i32, i32)> = CONSOLES
        .iter()
        .map(|&(timbre, ..)| {
            let tune = Tune { timbre, ..piece() };
            let x = emu::render(&tune, &arrange(&tune), 2 * zeroaicomposer_core::sound::RATE as usize).unwrap();
            let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            let rms = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
            (timbre, (peak * 1000.0).round() as i32, (rms * 1000.0).round() as i32)
        })
        .collect();
    assert_eq!(got, CONSOLES);
}
