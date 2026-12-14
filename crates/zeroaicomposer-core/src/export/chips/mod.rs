// SPDX-License-Identifier: MIT
//! NES and Game Boy. The piece becomes a list of sound register writes, frame by frame, and a player of a few dozen
//! bytes (6502 or SM83, assembled here) replays it and loops: as a music file (NSF, GBS) or inside a 32 KB ROM.
//!
//! Stream: `register value` pairs, `FE n` ends the frame and waits `n` frames, `FF` starts again.

mod gb;
mod nes;
mod pack;
#[cfg(test)]
mod tests;

pub use gb::{gb_frames, gb_rom, gbs};
pub use nes::{nes_frames, nes_rom, nsf};
use pack::{packed, stream};

use std::collections::{BTreeMap, HashMap};

use super::asm::Asm;
use crate::arrange::{Drum, Event, Score};
use crate::music::{swung, Tune};

/// `CALL count low high`: play `count` entries found at that address, then go on. Only in packed streams.
/// The pulse width of each style's melody, as the register wants it.
const LEAD_DUTY: [u8; 16] = [1, 2, 2, 2, 1, 1, 2, 0, 2, 0, 1, 2, 0, 2, 1, 1];
const CALL: u8 = 0xfd;

const WAIT: u8 = 0xfe;

const AGAIN: u8 = 0xff;

/// Frames of silence before the piece starts again.
const BREATH: u32 = 30;

type Frames = BTreeMap<u32, Vec<(u8, u8)>>;

struct Clock {
    /// Frames per sixteenth.
    per: f32,
    swing: u8,
}

impl Clock {
    fn at(&self, step: u32) -> u32 {
        (swung(step as f32, self.swing) * self.per).round() as u32
    }
    /// First frame of a note, and the frame it is let go: a frame early, so that repeated notes are heard.
    fn span(&self, e: &Event) -> (u32, u32) {
        let a = self.at(e.start);
        (a, self.at(e.start + e.len).saturating_sub(1).max(a + 1))
    }
}

/// Octaves up or down until `midi` is in the range.
fn fold(mut midi: u8, low: u8, high: u8) -> u8 {
    while midi < low {
        midi += 12;
    }
    while midi > high {
        midi -= 12;
    }
    midi
}

fn hertz(midi: u8) -> f32 {
    440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0)
}

/// One drum per step: the one that matters most.
fn loudest(drums: &[(u32, Drum)]) -> BTreeMap<u32, Drum> {
    let rank = |d: Drum| match d {
        Drum::Crash => 3,
        Drum::Snare => 2,
        Drum::Kick => 1,
        Drum::Hat => 0,
    };
    let mut out: BTreeMap<u32, Drum> = BTreeMap::new();
    for &(s, d) in drums {
        let e = out.entry(s).or_insert(d);
        if rank(d) > rank(*e) {
            *e = d;
        }
    }
    out
}

/// 32 bytes of header text, always ending in a zero.
fn field(text: &str) -> [u8; 32] {
    let mut f = [0u8; 32];
    for (d, c) in f.iter_mut().take(31).zip(text.chars()) {
        *d = if c.is_ascii() && !c.is_control() { c as u8 } else { b'?' };
    }
    f
}
