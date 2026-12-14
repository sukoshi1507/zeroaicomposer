// SPDX-License-Identifier: MIT
//! Tests of this module.

use super::gb::gb_period;
use super::nes::nes_period;
use super::*;
use crate::arrange::arrange;
use crate::settings::Settings;
use crate::song::compose;

/// Reads a stream back into frames.
fn read(data: &[u8]) -> (Frames, u32) {
    let (mut f, mut at, mut i) = (Frames::new(), 0, 0);
    loop {
        match data[i] {
            AGAIN => return (f, at),
            WAIT => at += u32::from(data[i + 1]),
            r => f.entry(at).or_default().push((r, data[i + 1])),
        }
        i += 2;
    }
}

#[test]
fn a_packed_stream_says_the_same_and_the_longest_pieces_are_shorter_for_it() {
    let t = compose(&Settings { form: crate::music::Form::Epic, style: 8, ..Settings::default() }, 8);
    let s = arrange(&t);
    for frames in [nes_frames(&t, &s, true), gb_frames(&t, &s)] {
        let data = stream(&frames);
        let small = packed(&data, 0x8123);
        assert!(small.len() * 3 < data.len() * 2, "{} of {}", small.len(), data.len());
        // what a player reads, following the calls
        let (mut unpacked, mut at) = (Vec::new(), 0);
        while small[at] != AGAIN {
            if small[at] == CALL {
                let from = usize::from(u16::from_le_bytes([small[at + 2], small[at + 3]]) - 0x8123);
                let run = &small[from..from + 2 * usize::from(small[at + 1])];
                assert!(run.chunks(2).all(|e| e[0] != CALL), "a call within a call");
                unpacked.extend_from_slice(run);
                at += 4;
            } else {
                unpacked.extend_from_slice(&small[at..at + 2]);
                at += 2;
            }
        }
        unpacked.push(AGAIN);
        assert_eq!(unpacked, data);
    }
}

#[test]
fn the_stream_says_every_write_at_its_frame_and_no_register_looks_like_a_command() {
    let t = compose(&Settings { form: crate::music::Form::Long, ..Settings::default() }, 8);
    let s = arrange(&t);
    for frames in [nes_frames(&t, &s, true), gb_frames(&t, &s)] {
        assert!(frames.values().flatten().all(|(r, _)| *r < CALL));
        let last = *frames.keys().last().unwrap();
        let (back, end) = read(&stream(&frames));
        assert_eq!(back, frames);
        assert_eq!(end, last + BREATH);
        // the frames cover the piece: seconds at 60 Hz
        assert!((last as f32 / 60.0 - t.seconds()).abs() < 1.0);
    }
}

#[test]
fn notes_have_the_right_periods() {
    // A4 = 440 Hz
    assert_eq!(nes_period(69, 16.0), 253);
    assert_eq!(nes_period(69, 32.0), 126);
    assert_eq!(gb_period(69, 131_072.0), 1750);
    assert_eq!((fold(20, 36, 108), fold(120, 36, 108)), (44, 108));
}

#[test]
fn the_headers_are_well_formed() {
    let t = compose(&Settings::default(), 8);
    let s = arrange(&t);
    let nes = nes_rom(&t, &s).unwrap();
    assert_eq!((&nes[..4], nes.len()), (&b"NES\x1a"[..], 16 + 0x8000 + 0x2000));
    let gb = gb_rom(&t, &s).unwrap();
    assert_eq!(gb.len(), 0x8000);
    assert_eq!(gb[0x14d], gb[0x134..=0x14c].iter().fold(0u8, |x, b| x.wrapping_sub(*b).wrapping_sub(1)));
    let nsf = nsf(&t, &s).unwrap();
    assert_eq!((&nsf[..5], u16::from_le_bytes([nsf[8], nsf[9]])), (&b"NESM\x1a"[..], 0x8000));
    let gbs = gbs(&t, &s).unwrap();
    assert_eq!((&gbs[..3], &gbs[0x70..]), (&b"GBS"[..], &gb[0x400..0x400 + gbs.len() - 0x70]));
}
