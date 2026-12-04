// SPDX-License-Identifier: MIT
//! What gives each style its own colour: the room it plays in (echoes in time with the music), an arpeggio that
//! ripples where the band thins out or gives everything, a second voice on the last theme, the voice of its pads and
//! its drums. Consoles have no voice to spare for any of this.

use zerostack_cardputer3d::synth::{freq, hit, kick, noise, RATE};

use crate::conductor::{temper, Mood, Temper};
use crate::synth::{patch, Patch};

/// Repeats as (sixteenths late, level).
pub type Taps = &'static [(f32, f32)];

/// The echoes of (the melody, the accompaniment).
pub fn room(style: u8) -> (Taps, Taps) {
    match style % 16 {
        // dotted eighths
        0 | 4 | 8 | 9 => (&[(3.0, 0.28), (6.0, 0.12)], &[(3.0, 0.34), (5.0, 0.15)]),
        // phonk: dry and close
        5 => (&[(3.0, 0.2), (6.0, 0.08)], &[(2.0, 0.2)]),
        // a hall
        2 => (&[(1.5, 0.16), (3.5, 0.1), (6.0, 0.06)], &[(1.5, 0.16), (3.5, 0.1), (6.0, 0.06)]),
        3 | 15 => (&[(2.0, 0.18), (4.0, 0.08)], &[(2.0, 0.14)]),
        // a small club
        7 | 11 => (&[(1.0, 0.14), (3.0, 0.06)], &[(1.0, 0.12)]),
        // dub: the skank answers itself
        10 => (&[(6.0, 0.28), (12.0, 0.11)], &[(3.0, 0.45), (6.0, 0.25), (9.0, 0.12)]),
        6 | 13 => (&[(3.0, 0.24), (6.0, 0.1)], &[(4.0, 0.2)]),
        _ => (&[(2.0, 0.14)], &[(1.0, 0.1)]),
    }
}

/// Whether the arpeggio sounds on this sixteenth. `within` is the bar of the section.
pub fn ripples(style: u8, mood: Mood, within: usize, step: u32) -> bool {
    // chiptune, classical, folk, game, synthwave, techno, lo-fi, celtic
    if !matches!(style % 16, 0 | 2 | 3 | 4 | 8 | 9 | 13 | 15) {
        return false;
    }
    match mood {
        Mood::Air => within >= 1 && step.is_multiple_of(2),
        Mood::Break => step.is_multiple_of(3),
        Mood::Peak if temper(style) == Temper::Electric => !step.is_multiple_of(4),
        Mood::Peak => step % 4 == 2,
        _ => false,
    }
}

/// The interval of the second voice that joins the melody in the last theme.
pub fn shine(style: u8) -> Option<i8> {
    match style % 16 {
        0 | 4 | 8 => Some(12),
        // the clang of the cowbell, a fifth above
        5 => Some(7),
        // the drone of the pipes, an octave below
        15 => Some(-12),
        _ => None,
    }
}

const SOFT: Patch = patch(1.0, 0.9, 0.55, 1.2, 0.18, 0.4, 0.9, 0.003);
const STRINGS: Patch = patch(1.0, 0.6, 0.5, 0.8, 0.30, 0.3, 0.95, 0.007);
const ORGAN: Patch = patch(2.0, 1.0, 0.9, 2.0, 0.020, 0.3, 0.95, 0.010);
const PIANO: Patch = patch(1.0, 1.2, 0.3, 3.0, 0.020, 1.2, 0.45, 0.003);

/// The voice of the chords held under the band, with FM.
pub fn pad(style: u8) -> Patch {
    match style % 16 {
        2 | 3 | 11 | 15 => STRINGS,
        1 | 10 | 12 | 14 => ORGAN,
        6 | 7 | 13 => PIANO,
        _ => SOFT,
    }
}

/// A short tone that dies away, from `from` Hz down to `to`.
fn thump(out: &mut [f32], at: usize, secs: f32, from: f32, to: f32, gain: f32) {
    let mut phase = 0.0f32;
    for i in 0..(secs * RATE as f32) as usize {
        let Some(s) = out.get_mut(at + i) else { break };
        let t = i as f32 / RATE as f32;
        phase = (phase + (to + (from - to) * (-t * 28.0).exp()) / RATE as f32).fract();
        *s += (phase * std::f32::consts::TAU).sin() * gain * (-t * 4.0 / secs).exp() * (i as f32 / 20.0).min(1.0);
    }
}

pub fn bass_drum(out: &mut [f32], at: usize, style: u8) {
    match style % 16 {
        // long and low
        5 => {
            kick(out, at);
            thump(out, at, 0.38, 150.0, 46.0, 0.75);
        }
        6 => thump(out, at, 0.3, 130.0, 50.0, 0.8),
        9 => {
            kick(out, at);
            kick(out, at);
        }
        // felt more than heard
        7 | 11 => thump(out, at, 0.12, 110.0, 55.0, 0.45),
        _ => kick(out, at),
    }
}

/// The back beat: claps, a rim click, brushes or the plain snare.
pub fn back_beat(out: &mut [f32], at: usize, style: u8, gain: f32, body: f32, seed: &mut u32) {
    match style % 16 {
        // several hands, never quite together
        5 | 8 | 9 => {
            for late in [0, RATE as usize / 100, RATE as usize / 48] {
                hit(out, at + late, 0.02, gain * 0.8, false, 0.0, seed);
            }
            hit(out, at + RATE as usize / 32, 0.14, gain * 0.7, false, 0.0, seed);
        }
        // the stick on the rim
        10 | 11 => {
            thump(out, at, 0.035, 820.0, 790.0, gain * 1.3);
            hit(out, at, 0.012, gain * 0.7, true, 0.0, seed);
        }
        // brushes
        7 | 13 => hit(out, at, 0.17, gain * 0.55, true, 0.1, seed),
        _ => hit(out, at, 0.12, gain, false, body, seed),
    }
}

pub fn cymbal(out: &mut [f32], at: usize, style: u8, gain: f32, seed: &mut u32) {
    if style % 16 == 7 {
        // a ride, with the ping of the bell
        hit(out, at, 0.2, gain * 0.7, true, 0.0, seed);
        thump(out, at, 0.16, 3100.0, 3100.0, gain * 0.18);
    } else {
        hit(out, at, 0.03, gain, true, 0.0, seed);
    }
}

/// The dust on an old record, under lo-fi.
pub fn crackle(out: &mut [f32], style: u8) {
    if style % 16 != 13 {
        return;
    }
    let mut seed = 0x0dd_ba11;
    let end = out.len().saturating_sub(crate::sound::TAIL);
    for s in out.iter_mut().take(end) {
        let n = noise(&mut seed);
        *s += n * 0.004;
        // now and then a click
        if n > 0.9993 {
            *s += noise(&mut seed) * 0.12;
        }
    }
}

/// Adds `voice` to `mix` with its echoes, `per` samples to the sixteenth. Nothing wraps to the start.
pub fn echo(mix: &mut [f32], voice: &[f32], taps: &[(f32, f32)], per: f32) {
    for (m, v) in mix.iter_mut().zip(voice) {
        *m += v;
    }
    for &(steps, level) in taps {
        let late = (steps * per) as usize;
        for (m, v) in mix.iter_mut().skip(late).zip(voice) {
            *m += v * level;
        }
    }
}

/// The frequency of a note of the second voice, kept inside what can be played.
pub fn pitch(midi: u8) -> f32 {
    freq(midi.min(127) as i8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_echo_falls_in_time_however_slow_the_piece_and_never_wraps() {
        let mut voice = vec![0.0; 40_000];
        voice[100] = 1.0;
        voice[39_000] = 1.0;
        let mut mix = vec![0.0; 40_000];
        // six sixteenths of 3307 samples (100 bpm): more than the third of a second the old echo could hold
        echo(&mut mix, &voice, &[(6.0, 0.5)], 3307.0);
        assert_eq!((mix[100], mix[100 + 19_842]), (1.0, 0.5));
        assert_eq!(mix.iter().filter(|s| **s != 0.0).count(), 3);
    }

    #[test]
    fn every_style_has_drums_that_sound_and_only_lo_fi_crackles() {
        for style in 0..16 {
            let mut seed = 7;
            for which in 0..3 {
                let mut out = vec![0.0; 12_000];
                match which {
                    0 => bass_drum(&mut out, 0, style),
                    1 => back_beat(&mut out, 0, style, 0.2, 0.3, &mut seed),
                    _ => cymbal(&mut out, 0, style, 0.1, &mut seed),
                }
                assert!(out.iter().any(|s| s.abs() > 0.02) && out.iter().all(|s| s.abs() < 3.0), "style {style} {which}");
            }
            let mut out = vec![0.0; 30_000];
            crackle(&mut out, style);
            assert_eq!(out.iter().any(|s| *s != 0.0), style == 13);
        }
    }
}
