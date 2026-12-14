// SPDX-License-Identifier: MIT
//! The three sounds made here: a little reed organ, an old console, and two-operator FM.

use std::f32::consts::TAU;
use std::sync::OnceLock;

use zerostack_cardputer3d::synth::{freq, hit, pulse, triangle_bass, RATE};

use crate::arrange::{arrange, Drum, Event, Score};
use crate::colour;
use crate::emu;
use crate::music::{Timbre, Tune, STRAIGHT};

/// Silence between two notes of the melody, in seconds.
const GAP: f32 = 0.012;
/// The longest sound made from a file: five minutes.
const MAX_SAMPLES: usize = RATE as usize * 300;

/// An FM instrument: one sine bends the phase of another.
#[derive(Debug, Clone, Copy)]
pub struct Patch {
    /// Modulator frequency over the carrier's.
    pub ratio: f32,
    /// Depth of the modulation at the start of a note, and where it settles.
    pub bite: f32,
    pub body: f32,
    /// How fast the depth settles, per second.
    pub mellow: f32,
    pub attack: f32,
    /// How fast the volume falls, per second, and the level it keeps.
    pub fall: f32,
    pub sustain: f32,
    pub vibrato: f32,
}

#[allow(clippy::too_many_arguments)] // a row of the table of instruments
pub(crate) const fn patch(ratio: f32, bite: f32, body: f32, mellow: f32, attack: f32, fall: f32, sustain: f32, vibrato: f32) -> Patch {
    Patch { ratio, bite, body, mellow, attack, fall, sustain, vibrato }
}

/// The lead instrument of each style.
pub const LEADS: [Patch; 16] = [
    patch(2.0, 2.2, 1.1, 8.0, 0.004, 5.0, 0.55, 0.004),  // chiptune: bright
    patch(1.0, 2.0, 1.5, 4.0, 0.025, 2.0, 0.75, 0.012),  // blues: harmonica
    patch(3.0, 1.4, 0.35, 6.0, 0.006, 3.5, 0.35, 0.003), // classical: reed
    patch(1.0, 0.9, 0.5, 5.0, 0.040, 1.5, 0.80, 0.009),  // folk: flute
    patch(1.0, 0.4, 2.4, 14.0, 0.030, 2.5, 0.70, 0.006), // game: brass
    patch(1.48, 3.0, 1.2, 12.0, 0.001, 9.0, 0.12, 0.0),  // phonk: cowbell
    patch(1.0, 1.8, 0.25, 7.0, 0.004, 3.0, 0.30, 0.002), // hip-hop: electric piano
    patch(4.0, 1.2, 0.15, 5.0, 0.002, 3.2, 0.20, 0.005), // jazz: vibraphone
    patch(1.0, 1.6, 1.2, 2.0, 0.020, 1.2, 0.80, 0.007),  // synthwave: wide lead
    patch(2.0, 4.0, 0.8, 18.0, 0.001, 7.0, 0.30, 0.0),   // techno: acid pluck
    patch(1.0, 1.2, 0.6, 6.0, 0.012, 2.5, 0.60, 0.006),  // reggae: melodica
    patch(3.0, 0.8, 0.2, 9.0, 0.008, 4.0, 0.30, 0.004),  // bossa: soft guitar
    patch(1.0, 2.8, 0.9, 10.0, 0.003, 5.0, 0.45, 0.0),   // funk: clav
    patch(1.0, 1.1, 0.15, 4.0, 0.006, 2.2, 0.28, 0.006), // lo-fi: tired electric piano
    patch(1.0, 3.4, 2.6, 5.0, 0.004, 1.0, 0.85, 0.008),  // rock: overdrive
    patch(2.0, 1.3, 0.9, 7.0, 0.015, 2.0, 0.75, 0.014),  // celtic: pipe
];
pub const COMP: Patch = patch(1.0, 1.3, 0.2, 9.0, 0.003, 7.0, 0.15, 0.0);
pub const PLUCK: Patch = patch(3.0, 1.8, 0.3, 14.0, 0.002, 8.0, 0.08, 0.0);
pub const BASS: Patch = patch(1.0, 3.2, 0.7, 11.0, 0.004, 3.0, 0.60, 0.0);
pub const DEEP: Patch = patch(0.5, 2.6, 1.1, 5.0, 0.006, 1.5, 0.75, 0.0);
/// The instruments of a style: lead, accompaniment, bass.
pub fn instruments(style: u8) -> (Patch, Patch, Patch) {
    let s = usize::from(style) % LEADS.len();
    let comp = if matches!(s, 2 | 3 | 11 | 15) { PLUCK } else { COMP };
    (LEADS[s], comp, if matches!(s, 5 | 9 | 10) { DEEP } else { BASS })
}

fn sine(phase: f32) -> f32 {
    const N: usize = 4096;
    static TABLE: OnceLock<[f32; N]> = OnceLock::new();
    let t = TABLE.get_or_init(|| std::array::from_fn(|i| (i as f32 / N as f32 * TAU).sin()));
    t[(phase.rem_euclid(1.0) * N as f32) as usize % N]
}

/// Adds one FM note to `out`.
pub fn fm_note(out: &mut [f32], at: usize, len: usize, f: f32, p: &Patch, gain: f32) {
    let (mut carrier, mut modulator) = (0.0f32, 0.0f32);
    let dt = 1.0 / RATE as f32;
    // the envelopes are worked out every 32 samples
    let (mut depth, mut level, mut wobble) = (0.0, 0.0, 0.0);
    for i in 0..len {
        let Some(s) = out.get_mut(at + i) else { break };
        if i % 32 == 0 {
            let t = i as f32 * dt;
            depth = (p.body + (p.bite - p.body) * (-t * p.mellow).exp()) / TAU;
            level = p.sustain + (1.0 - p.sustain) * (-t * p.fall).exp();
            wobble = if t > 0.15 { sine(t * 5.5) * p.vibrato } else { 0.0 };
        }
        let step = f * (1.0 + wobble) * dt;
        carrier = (carrier + step).fract();
        modulator = (modulator + step * p.ratio).fract();
        let attack = (i as f32 * dt / p.attack).min(1.0);
        let release = ((len - i) as f32 * dt / 0.025).min(1.0);
        *s += sine(carrier + sine(modulator) * depth) * level * attack * release * gain;
    }
}

struct Mix {
    /// Samples per sixteenth.
    per: f32,
    swing: u8,
    total: usize,
    dry: Vec<f32>,
    lead: Vec<f32>,
    keys: Vec<f32>,
    pads: Vec<f32>,
    sparks: Vec<f32>,
}

impl Mix {
    /// The sample where sixteenth `at` falls, swing included.
    fn at(&self, at: f32) -> usize {
        (crate::music::swung(at, self.swing) * self.per) as usize
    }

    /// Samples from sixteenth `start` for `len` of them.
    fn long(&self, start: f32, len: f32) -> usize {
        if self.swing == STRAIGHT {
            // so rounded since 0.1.0
            (len * self.per) as usize
        } else {
            self.at(start + len) - self.at(start)
        }
    }

    fn span(&self, e: &Event, gap: f32) -> (usize, usize) {
        let at = self.at(e.start as f32);
        let len = self.long(e.start as f32, e.len as f32).saturating_sub((gap * RATE as f32) as usize).max(32);
        (at, len.min(self.total.saturating_sub(at)))
    }
}

fn drums(mix: &mut Mix, score: &Score, timbre: Timbre, style: u8) {
    let mut seed = 0x5eed_0001;
    let soft = if matches!(style, 3 | 7 | 11 | 13 | 15) { 0.55 } else { 1.0 };
    for &(step, drum) in &score.drums {
        let at = mix.at(step as f32);
        match drum {
            Drum::Kick => colour::bass_drum(&mut mix.dry, at, style),
            Drum::Snare => {
                colour::back_beat(&mut mix.dry, at, style, 0.22 * soft, if timbre == Timbre::Fm { 0.5 } else { 0.25 }, &mut seed)
            }
            Drum::Hat => colour::cymbal(&mut mix.dry, at, style, if step % 4 == 2 { 0.11 } else { 0.06 } * soft, &mut seed),
            Drum::Crash => hit(&mut mix.dry, at, 0.7, 0.16 * soft, true, 0.0, &mut seed),
        }
    }
}

/// Adds one note of a toy reed organ: a few harmonics, held as long as the key is, with the wobble of its fan.
fn reed(out: &mut [f32], at: usize, len: usize, f: f32, harmonics: &[f32], gain: f32) {
    let whole: f32 = harmonics.iter().sum();
    let mut phase = 0.0f32;
    let dt = 1.0 / RATE as f32;
    let mut wobble = 0.0;
    for i in 0..len {
        let Some(s) = out.get_mut(at + i) else { break };
        let t = i as f32 * dt;
        if i % 32 == 0 {
            wobble = sine((at + i) as f32 * dt * 6.2) * 0.004;
        }
        phase = (phase + f * (1.0 + wobble) * dt).fract();
        let wave: f32 = harmonics.iter().enumerate().map(|(n, level)| level * sine(phase * (n + 1) as f32)).sum();
        let attack = (t / 0.015).min(1.0);
        let release = ((len - i) as f32 * dt / 0.03).min(1.0);
        *s += wave / whole * attack * release * gain;
    }
}

fn bontempi(mix: &mut Mix, tune: &Tune, score: &Score) {
    // the melody from the notes themselves: files may hold notes shorter than the grid
    for n in &tune.notes {
        let Some(midi) = n.midi else { continue };
        let at = mix.at(n.start);
        if at >= mix.total {
            break;
        }
        let long = mix.long(n.start, n.len).saturating_sub((GAP * RATE as f32) as usize).max(32);
        reed(&mut mix.lead, at, long.min(mix.total - at), freq(midi.min(127) as i8), &[1.0, 0.6, 0.45, 0.2, 0.25, 0.1], 1.1);
    }
    // the chord buttons and the bass of the left hand
    for e in &score.comp {
        let (at, len) = mix.span(e, GAP);
        reed(&mut mix.keys, at, len, freq(e.midi as i8), &[1.0, 0.35, 0.3], 0.3);
    }
    for e in &score.bass {
        let (at, len) = mix.span(e, GAP);
        reed(&mut mix.dry, at, len, freq(e.midi as i8), &[1.0, 0.7, 0.2], 0.65);
    }
}

fn chip(mix: &mut Mix, tune: &Tune, score: &Score) {
    let duty = [0.25, 0.5, 0.5, 0.5, 0.25, 0.32, 0.5, 0.125, 0.5, 0.125, 0.25, 0.5, 0.125, 0.5, 0.25, 0.25][usize::from(tune.style) % 16];
    for e in &score.lead {
        let (at, len) = mix.span(e, GAP);
        pulse(&mut mix.lead, at, len, freq(e.midi as i8), duty, 0.8, 0.008);
    }
    for e in &score.comp {
        let (at, len) = mix.span(e, 0.02);
        pulse(&mut mix.keys, at, len, freq(e.midi as i8), 0.125, 0.4, 0.0);
    }
    for e in &score.bass {
        let (at, len) = mix.span(e, 0.01);
        triangle_bass(&mut mix.dry, at, len, freq(e.midi as i8), 1.0);
    }
}

fn fm(mix: &mut Mix, tune: &Tune, score: &Score) {
    let (lead, comp, bass) = instruments(tune.style);
    for e in &score.lead {
        let (at, len) = mix.span(e, GAP);
        let f = freq(e.midi as i8);
        // two voices a hair apart: wider than one
        fm_note(&mut mix.lead, at, len, f, &lead, 0.55);
        fm_note(&mut mix.lead, at, len, f * 1.004, &lead, 0.3);
    }
    for e in &score.comp {
        let (at, len) = mix.span(e, 0.01);
        // the notes ring on past their grid
        let len = (len + (mix.per * 1.5) as usize).min(mix.total.saturating_sub(at));
        fm_note(&mut mix.keys, at, len, freq(e.midi as i8), &comp, 0.28);
    }
    for e in &score.bass {
        let (at, len) = mix.span(e, 0.01);
        fm_note(&mut mix.dry, at, len, freq(e.midi as i8), &bass, 0.62);
    }
}

/// The chords held under the band, in the voice of the chosen sound.
fn pads(mix: &mut Mix, timbre: Timbre, style: u8, score: &Score) {
    let voice = colour::pad(style);
    for e in &score.pads {
        let (at, len) = mix.span(e, 0.0);
        let f = freq(e.midi as i8);
        match timbre {
            Timbre::Bontempi => reed(&mut mix.pads, at, len, f, &[1.0, 0.25, 0.15], 0.14),
            Timbre::Chip => {
                pulse(&mut mix.pads, at, len, f * 0.998, 0.5, 0.07, 0.003);
                pulse(&mut mix.pads, at, len, f * 1.003, 0.5, 0.07, 0.004);
            }
            _ => {
                fm_note(&mut mix.pads, at, len, f * 0.997, &voice, 0.085);
                fm_note(&mut mix.pads, at, len, f * 1.004, &voice, 0.085);
            }
        }
    }
}

/// The arpeggio and the second voice of the melody, in the voice of the chosen sound.
fn sparkle(mix: &mut Mix, timbre: Timbre, style: u8, score: &Score) {
    let (lead, ..) = instruments(style);
    for e in &score.sparks {
        let (at, len) = mix.span(e, 0.02);
        let f = colour::pitch(e.midi);
        match timbre {
            Timbre::Bontempi => reed(&mut mix.sparks, at, len, f, &[1.0, 0.2], 0.11),
            Timbre::Chip => pulse(&mut mix.sparks, at, len, f, 0.125, 0.17, 0.0),
            _ => fm_note(&mut mix.sparks, at, len, f, &PLUCK, 0.13),
        }
    }
    for e in &score.shine {
        let (at, len) = mix.span(e, GAP);
        let f = colour::pitch(e.midi);
        match timbre {
            Timbre::Bontempi => reed(&mut mix.lead, at, len, f, &[1.0, 0.3], 0.3),
            Timbre::Chip => pulse(&mut mix.lead, at, len, f, 0.5, 0.2, 0.004),
            _ => fm_note(&mut mix.lead, at, len, f, &lead, 0.17),
        }
    }
}

/// The pads dip on each kick and come back: the breathing of synthwave and techno.
fn pump(mix: &mut Mix, score: &Score) {
    let long = (mix.per * 3.0) as usize;
    for &(step, _) in score.drums.iter().filter(|d| d.1 == Drum::Kick) {
        let at = mix.at(step as f32);
        for (i, s) in mix.pads.iter_mut().skip(at).take(long).enumerate() {
            *s *= 0.25 + 0.75 * (i as f32 / long as f32);
        }
    }
}

/// Noise that swells and brightens up to the next downbeat.
fn risers(mix: &mut Mix, score: &Score) {
    let mut seed: u32 = 0x1c0f_fee5;
    for &(start, len) in &score.risers {
        let at = mix.at(start as f32);
        let n = mix.long(start as f32, len as f32).min(mix.total.saturating_sub(at));
        let mut last = 0.0;
        for (i, s) in mix.dry.iter_mut().skip(at).take(n).enumerate() {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = (seed >> 16) as f32 / 32768.0 - 1.0;
            let along = i as f32 / n as f32;
            // from the whole noise to only its edges
            *s += (noise - last * along) * 0.085 * along * along;
            last = noise;
        }
    }
}

/// Renders `tune` at `volume` 1..=4, with its band and sound: 16-bit mono at [`RATE`].
pub fn render(tune: &Tune, volume: u8) -> Vec<i16> {
    let per = tune.sixteenth_secs() * RATE as f32;
    let total = ((tune.length() * per) as usize).min(MAX_SAMPLES);
    if total == 0 {
        return Vec::new();
    }
    // a tail for the echo of the last note
    let len = total + crate::sound::TAIL;
    let mut mix = Mix {
        per,
        swing: tune.swing,
        total,
        dry: vec![0.0; len],
        lead: vec![0.0; len],
        keys: vec![0.0; len],
        pads: vec![0.0; len],
        sparks: vec![0.0; len],
    };
    let mut score = arrange(tune);
    score.drums.retain(|d| ((tune.swung(d.0 as f32) * per) as usize) < total);
    // a console plays its own registers, without the effects of this app
    if let Some(out) = emu::render(tune, &score, len) {
        return normalise(&out, volume);
    }
    match tune.timbre {
        Timbre::Bontempi => bontempi(&mut mix, tune, &score),
        Timbre::Chip => chip(&mut mix, tune, &score),
        _ => fm(&mut mix, tune, &score),
    }
    drums(&mut mix, &score, tune.timbre, tune.style);
    pads(&mut mix, tune.timbre, tune.style, &score);
    sparkle(&mut mix, tune.timbre, tune.style, &score);
    if matches!(tune.style, 8 | 9) {
        pump(&mut mix, &score);
    }
    risers(&mut mix, &score);
    // each style in its room; the toy organ has none. The silent tail keeps what rings on out of a loop's first note
    let mut out = std::mem::take(&mut mix.dry);
    let bare = tune.timbre == Timbre::Bontempi;
    let (melody, keys) = if bare { (&[][..], &[][..]) } else { colour::room(tune.style) };
    colour::echo(&mut out, &mix.lead, melody, per);
    colour::echo(&mut out, &mix.keys, keys, per);
    if !score.sparks.is_empty() {
        colour::echo(&mut out, &mix.sparks, if bare { &[] } else { &[(3.0, 0.45), (5.0, 0.2)] }, per);
    }
    if !score.pads.is_empty() {
        colour::echo(&mut out, &mix.pads, &[(6.0, 0.3), (11.0, 0.18)], per);
    }
    if !bare {
        colour::crackle(&mut out, tune.style);
    }
    // what is still ringing at the very end fades out
    let fade = RATE as usize / 20;
    for (i, s) in out.iter_mut().rev().take(fade).enumerate() {
        *s *= i as f32 / fade as f32;
    }
    normalise(&out, volume)
}

fn normalise(out: &[f32], volume: u8) -> Vec<i16> {
    let peak = 6000.0 * f32::from(volume.clamp(1, 4));
    let max = out.iter().fold(0.001f32, |m, s| m.max(s.abs()));
    out.iter().map(|s| (s / max * peak) as i16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use crate::song::compose;

    #[test]
    fn every_style_and_sound_makes_its_own_normalised_audio() {
        for style in 0..16 {
            let mut t = compose(&Settings { style: style % 8, form: crate::music::Form::Short, ..Settings::default() }, 11);
            t.style = style;
            let mut seen: Vec<Vec<i16>> = Vec::new();
            for timbre in crate::music::TIMBRES {
                for band in [false, true] {
                    t.timbre = timbre;
                    t.band = band;
                    let p = render(&t, 4);
                    assert!((p.len() as f32 / RATE as f32 - t.seconds() - 1.0 / 3.0).abs() < 0.01);
                    assert!((23_000..=24_000).contains(&p.iter().map(|s| s.unsigned_abs()).max().unwrap()));
                    assert!(!seen.contains(&p), "style {style} {timbre:?} {band}");
                    seen.push(p);
                }
            }
        }
    }

    #[test]
    fn an_fm_note_starts_softly_and_ends_in_silence() {
        let mut out = vec![0.0; 4000];
        fm_note(&mut out, 0, 4000, 440.0, &LEADS[7], 1.0);
        assert!(out[0].abs() < 0.05 && out[3999].abs() < 0.05);
        assert!(out.iter().any(|s| s.abs() > 0.5) && out.iter().all(|s| s.abs() <= 1.0));
    }
}
