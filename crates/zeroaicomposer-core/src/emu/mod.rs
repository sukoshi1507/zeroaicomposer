// SPDX-License-Identifier: MIT
//! The sound chips of four consoles, in software. Each is fed the very register writes that the exports hold, so what
//! the app plays is what the file or the ROM will play. They model what these pieces use, not whole machines.

mod gb;
mod nes;
mod sn;
mod ym;

use zerostack_cardputer3d::synth::RATE;

use crate::arrange::Score;
use crate::export::{chips, vgm};
use crate::music::{Timbre, Tune};

/// A first-order high-pass: the coupling capacitor every console has.
pub(crate) struct HighPass {
    k: f32,
    input: f32,
    output: f32,
}

impl HighPass {
    pub fn new(cutoff: f32, rate: f32) -> Self {
        let rc = 1.0 / (std::f32::consts::TAU * cutoff);
        Self { k: rc / (rc + 1.0 / rate), input: 0.0, output: 0.0 }
    }
    pub fn run(&mut self, x: f32) -> f32 {
        self.output = self.k * (self.output + x - self.input);
        self.input = x;
        self.output
    }
}

pub(crate) struct LowPass {
    k: f32,
    output: f32,
}

impl LowPass {
    pub fn new(cutoff: f32, rate: f32) -> Self {
        let rc = 1.0 / (std::f32::consts::TAU * cutoff);
        let dt = 1.0 / rate;
        Self { k: dt / (rc + dt), output: 0.0 }
    }
    pub fn run(&mut self, x: f32) -> f32 {
        self.output += self.k * (x - self.output);
        self.output
    }
}

/// `len` samples at [`RATE`] of the piece on the console its sound names; `None` for the sounds of the app itself.
pub fn render(tune: &Tune, score: &Score, len: usize) -> Option<Vec<f32>> {
    Some(match tune.timbre {
        Timbre::Nes => nes::render(&chips::nes_frames(tune, score, true), len),
        Timbre::GameBoy => gb::render(&chips::gb_frames(tune, score), len),
        Timbre::MasterSystem => sn::render(&vgm::log(tune, score, vgm::Machine::MasterSystem), len),
        Timbre::MegaDrive => ym::render(&vgm::log(tune, score, vgm::Machine::MegaDrive), len),
        Timbre::Bontempi | Timbre::Chip | Timbre::Fm => return None,
    })
}

/// Runs a chip that is written to frame by frame. `sample` gives the next output sample.
fn by_frames<C>(
    frames: &std::collections::BTreeMap<u32, Vec<(u8, u8)>>,
    fps: f32,
    len: usize,
    chip: &mut C,
    write: impl Fn(&mut C, u8, u8),
    sample: impl Fn(&mut C) -> f32,
) -> Vec<f32> {
    let mut pending = frames.iter().peekable();
    (0..len)
        .map(|i| {
            while let Some((_, writes)) = pending.next_if(|(f, _)| (**f as f32 * RATE as f32 / fps) as usize <= i) {
                for &(r, v) in writes {
                    write(chip, r, v);
                }
            }
            sample(chip)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use crate::song::compose;

    /// Strength of frequency `f` in `x`.
    pub(crate) fn power(x: &[f32], f: f32) -> f32 {
        let w = std::f32::consts::TAU * f / RATE as f32;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, s) in x.iter().enumerate() {
            re += s * (w * i as f32).cos();
            im += s * (w * i as f32).sin();
        }
        (re * re + im * im).sqrt() / x.len() as f32
    }

    #[test]
    fn every_console_plays_an_a_at_440_hertz() {
        use crate::arrange::{arrange, Event};
        let mut t = compose(&Settings { form: crate::music::Form::Short, band: false, ..Settings::default() }, 1);
        for timbre in [Timbre::Nes, Timbre::GameBoy, Timbre::MasterSystem, Timbre::MegaDrive] {
            t.timbre = timbre;
            let mut s = arrange(&t);
            s.lead = vec![Event { start: 0, len: 16, midi: 69 }];
            let x = render(&t, &s, RATE as usize / 2).unwrap();
            let x = &x[2000..];
            let a = power(x, 440.0);
            assert!(a > 0.005, "{timbre:?} {a}");
            for other in [415.3, 466.2, 330.0] {
                assert!(power(x, other) < a / 4.0, "{timbre:?}: {other} Hz {} against {a}", power(x, other));
            }
        }
    }

    #[test]
    fn a_console_is_silent_after_the_piece_and_never_runs_away() {
        for timbre in [Timbre::Nes, Timbre::GameBoy, Timbre::MasterSystem, Timbre::MegaDrive] {
            let mut t = compose(&Settings { form: crate::music::Form::Short, style: 5, ..Settings::default() }, 9);
            t.timbre = timbre;
            let s = crate::arrange::arrange(&t);
            let len = (t.seconds() * RATE as f32) as usize + RATE as usize;
            let x = render(&t, &s, len).unwrap();
            let loud = x[..len / 2].iter().fold(0.0f32, |m, v| m.max(v.abs()));
            let tail = x[len - 2000..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(loud.is_finite() && loud > 0.05 && loud < 4.0, "{timbre:?} {loud}");
            assert!(tail < loud / 20.0, "{timbre:?} tail {tail} of {loud}");
        }
    }
}
