// SPDX-License-Identifier: MIT
//! ZeroAIComposer's own tune, "Gradient Dreams": 32 bars at 135 bpm for the help demo. Its lead is written note by note
//! by the app's network (fixed seeds, so it is the same every time) over the chords it was given; bass, arpeggios and
//! drums are added from the voices of `zerostack-cardputer3d`. No sample, no file.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use zeroaicomposer_core::arrange::Chord;
use zeroaicomposer_core::music::BAR;
use zeroaicomposer_core::network::{compose_sections, Order, HIDDEN};
use zerostack_cardputer3d::synth::{add_with_echo, finish, freq, hit, kick, pulse, triangle_bass, RATE};

pub const BPM: f32 = 135.0;
pub const BARS: usize = 32;
/// A sixteenth at 135 bpm, in samples: a whole number, so that the picture never drifts from the sound.
const STEP: usize = 2450;
pub const STEP_SECS: f32 = STEP as f32 / RATE as f32;
/// The tonic of the whole tune: A.
const KEY: u8 = 9;

/// The tonic as a MIDI note: A4.
const TONIC: i16 = 69;

/// One section of the tune: first bar, which bars of an eight-bar A' of the network are kept (the last ones resolve on
/// the tonic), and what the network is asked for. The seeds were picked so that every section is in a minor key.
struct Section {
    first: usize,
    bars: &'static [usize],
    style: usize,
    temperature: f32,
    seed: u32,
}

/// On the same bar lines as the scenes of the demo (4, 6, 6, 6, 6, 4): classical, chiptune, game, synthwave, phonk,
/// chiptune again.
const SECTIONS: [Section; 6] = [
    Section { first: 0, bars: &[0, 1, 2, 3], style: 2, temperature: 0.7, seed: SEEDS[0] },
    Section { first: 4, bars: &[0, 1, 2, 3, 6, 7], style: 0, temperature: 0.85, seed: SEEDS[1] },
    Section { first: 10, bars: &[0, 1, 2, 3, 6, 7], style: 4, temperature: 0.9, seed: SEEDS[2] },
    Section { first: 16, bars: &[0, 1, 2, 3, 6, 7], style: 8, temperature: 0.8, seed: SEEDS[3] },
    Section { first: 22, bars: &[0, 1, 2, 3, 6, 7], style: 5, temperature: 0.85, seed: SEEDS[4] },
    Section { first: 28, bars: &[0, 1, 6, 7], style: 0, temperature: 0.85, seed: SEEDS[1] },
];
const SEEDS: [u32; 5] = [2, 42, 60, 16, 7];

#[derive(Clone, Debug, PartialEq)]
pub struct LeadNote {
    /// In sixteenths from the start of the tune.
    pub start: usize,
    pub len: usize,
    pub midi: Option<u8>,
    /// The memory of the network just after it wrote this note, -127..127.
    pub neurons: [i8; HIDDEN],
}

pub struct Score {
    pub lead: Vec<LeadNote>,
    pub chords: [Chord; BARS],
}

/// The notes and chords of one section, moved to A.
fn write_section(s: &Section) -> (Vec<LeadNote>, Vec<Chord>) {
    // A' is the second section: A has to be written before it
    let piece = compose_sections(&Order { style: s.style, blend: None, temperature: s.temperature, seed: s.seed, mode: None }, 2);
    let mut at = 0;
    let mut notes = Vec::new();
    for (&(pitch, len), &neurons) in piece.sections[1].iter().zip(&piece.memory[1]) {
        let len = usize::from(len);
        if let Some(slot) = s.bars.iter().position(|b| *b == at / BAR) {
            let midi = pitch.map(|p| (TONIC + i16::from(p)) as u8);
            notes.push(LeadNote { start: (s.first + slot) * BAR + at % BAR, len, midi, neurons });
        }
        at += len;
    }
    let chords = s.bars.iter().map(|&b| Chord { root: (piece.chords[8 + b].root + KEY) % 12, ..piece.chords[8 + b] }).collect();
    (notes, chords)
}

pub fn score() -> &'static Score {
    static S: OnceLock<Score> = OnceLock::new();
    S.get_or_init(|| {
        let mut lead = Vec::new();
        let mut chords = [Chord::triad(KEY, true); BARS];
        for s in &SECTIONS {
            let (notes, under) = write_section(s);
            lead.extend(notes);
            chords[s.first..s.first + under.len()].copy_from_slice(&under);
        }
        Score { lead, chords }
    })
}

/// The note the network has most recently written at `t` seconds.
pub fn note_at(t: f32) -> Option<&'static LeadNote> {
    let step = (t.max(0.0) / STEP_SECS) as usize % (BARS * BAR);
    score().lead.iter().rev().find(|n| n.start <= step)
}

fn render() -> Vec<i16> {
    let s = score();
    let total = STEP * BAR * BARS;
    let (mut dry, mut lead, mut keys) = (vec![0.0f32; total], vec![0.0f32; total], vec![0.0f32; total]);
    let mut seed = 0x0a1c_0de5;
    for n in &s.lead {
        let Some(midi) = n.midi else { continue };
        let bar = n.start / BAR;
        let (duty, gain) = match bar {
            0..=3 => (0.5, 0.11),
            16..=21 => (0.5, 0.13),
            22..=27 => (0.32, 0.15), // the cowbell line
            _ => (0.25, 0.16),
        };
        let len = (n.len * STEP).saturating_sub(300);
        pulse(&mut lead, n.start * STEP, len, freq(midi as i8), duty, gain, 0.006);
        if (22..=27).contains(&bar) {
            // a fifth above, short: the clang of the bell
            pulse(&mut lead, n.start * STEP, len.min(STEP), freq(midi as i8 + 7), 0.5, 0.06, 0.0);
        }
    }
    for (bar, chord) in s.chords.iter().enumerate() {
        let start = bar * BAR * STEP;
        let intro = bar < 4;
        let breakdown = (16..22).contains(&bar);
        let full = !intro && !breakdown;
        let root = 33 + (chord.root + 3) % 12; // between A1 and G#2
                                               // the three lowest notes of the chord
        let mut tones = chord.tones().map(|pc| 57 + (pc + 3) % 12);
        let triad: [u8; 3] = std::array::from_fn(|_| tones.next().unwrap_or(57));
        if intro || breakdown || bar >= 28 {
            for (i, n) in triad.iter().enumerate() {
                pulse(&mut keys, start, STEP * BAR, freq(*n as i8) * (1.0 + i as f32 * 0.0014), 0.5, 0.028, 0.004);
            }
        }
        for step in 0..BAR {
            let at = start + step * STEP;
            // "weights" rippling: an arpeggio climbing through the chord
            let arp = if intro {
                bar >= 1 && step % 2 == 0
            } else if breakdown {
                step % 3 == 0
            } else {
                step % 4 != 0
            };
            if arp {
                let i = (step + bar * 2) % 6;
                let n = triad[i % 3] + 12 + if i >= 3 { 12 } else { 0 };
                pulse(&mut keys, at, STEP * 2 / 3, freq(n as i8), 0.125, 0.06, 0.0);
            }
            if full && matches!(step, 0 | 2 | 6 | 8 | 10 | 14) {
                let n = root + if matches!(step, 6 | 14) { 12 } else { 0 };
                triangle_bass(&mut dry, at, STEP * 2 - 200, freq(n as i8), 0.33);
            }
            if breakdown && step % 8 == 0 {
                triangle_bass(&mut dry, at, STEP * 7, freq(root as i8), 0.24);
            }
            let phonk = (22..28).contains(&bar);
            let beat = match () {
                _ if intro => bar >= 2 && step == 0,
                _ if breakdown => bar >= 18 && step % 8 == 0,
                _ if phonk => matches!(step, 0 | 3 | 8 | 11),
                _ => matches!(step, 0 | 4 | 8 | 12),
            };
            if beat {
                kick(&mut dry, at);
            }
            if full && (step == 4 || step == 12) {
                hit(&mut dry, at, 0.12, 0.23, false, 0.3, &mut seed);
            }
            if (full && step % 2 == 0) || (phonk && step >= 12) || (breakdown && step % 4 == 2) {
                hit(&mut dry, at, 0.03, if step % 4 == 2 { 0.12 } else { 0.06 }, true, 0.0, &mut seed);
            }
            // rolls into the first theme and into the cowbell part
            if (bar == 3 && step >= 12) || (bar == 21 && step >= 8) {
                hit(&mut dry, at, 0.08, 0.05 + 0.012 * step as f32, false, 0.2, &mut seed);
            }
            if step == 0 && matches!(bar, 4 | 10 | 22 | 28) {
                hit(&mut dry, at, 0.7, 0.18, true, 0.0, &mut seed);
            }
        }
    }
    let mut mix = dry;
    add_with_echo(&mut mix, &lead, &[(STEP * 3, 0.3), (STEP * 6, 0.13)]);
    add_with_echo(&mut mix, &keys, &[(STEP * 3, 0.45), (STEP * 5, 0.2)]);
    finish(&mix, 22_000.0)
}

/// The demo's tune, worked out once: it takes a moment on the device.
pub fn pcm() -> &'static [i16] {
    static T: OnceLock<Vec<i16>> = OnceLock::new();
    T.get_or_init(render)
}

/// Works the tune out on a background thread, so the help opens at once.
pub fn prewarm() {
    static ASKED: AtomicBool = AtomicBool::new(false);
    if !ASKED.swap(true, Ordering::Relaxed) {
        std::thread::spawn(|| {
            pcm();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::TIMELINE;

    #[test]
    fn the_tune_lasts_exactly_as_long_as_the_show() {
        let secs = pcm().len() as f32 / RATE as f32;
        assert!((secs - TIMELINE.length()).abs() < 0.001, "{secs} {}", TIMELINE.length());
        assert_eq!(TIMELINE.total_bars() as usize, BARS);
        for (s, start) in SECTIONS.iter().zip(TIMELINE.starts()) {
            assert!((s.first as f32 * 16.0 * STEP_SECS - start).abs() < 1e-3);
        }
    }

    #[test]
    fn the_network_writes_every_bar_of_the_lead_over_its_chords() {
        let s = score();
        for bar in 0..BARS {
            let notes: Vec<_> = s.lead.iter().filter(|n| n.start / BAR == bar).collect();
            assert_eq!(notes.iter().map(|n| n.len).sum::<usize>(), BAR, "bar {bar}");
            assert!(notes.iter().any(|n| n.midi.is_some()), "bar {bar} is silent");
            assert!(notes.iter().any(|n| n.midi.is_some_and(|m| s.chords[bar].holds(m))), "bar {bar}");
        }
        assert_eq!(s.lead.iter().rev().find_map(|n| n.midi).map(|m| m % 12), Some(KEY), "it ends on A");
        assert_eq!(note_at(0.0).map(|n| n.start), Some(0));
        assert!(note_at(10.0).is_some_and(|n| n.neurons.iter().any(|v| v.unsigned_abs() > 20)));
    }

    #[test]
    fn every_bar_sounds_and_the_loop_point_is_silent() {
        let t = pcm();
        for bar in 0..BARS {
            let chunk = &t[bar * BAR * STEP..(bar + 1) * BAR * STEP];
            assert!(chunk.iter().any(|s| s.unsigned_abs() > 800), "bar {bar}");
        }
        assert_eq!((t[0], t[t.len() - 1]), (0, 0));
    }
}
