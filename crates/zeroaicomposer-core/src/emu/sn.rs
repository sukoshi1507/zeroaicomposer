// SPDX-License-Identifier: MIT
//! The SN76489 of the Master System (and, beside the FM chip, of the Mega Drive): three squares and a noise.

use zerostack_cardputer3d::synth::RATE;

use super::HighPass;
use crate::export::vgm::{self, Log, Write, SN_CLOCK};

/// The chip's own step rate.
pub(crate) const STEP: f32 = SN_CLOCK as f32 / 16.0;

pub(crate) struct Psg {
    period: [u16; 3],
    attenuation: [u8; 4],
    count: [u16; 4],
    level: [bool; 4],
    noise: u8,
    shift: u16,
    latched: u8,
    /// Loudness of each attenuation: 2 dB a step, the last is silence.
    volumes: [f32; 16],
}

impl Psg {
    pub fn new() -> Self {
        let volumes = std::array::from_fn(|i| if i < 15 { 10f32.powf(-0.1 * i as f32) } else { 0.0 });
        Self { period: [0; 3], attenuation: [15; 4], count: [0; 4], level: [false; 4], noise: 0, shift: 0x8000, latched: 0, volumes }
    }

    pub fn write(&mut self, v: u8) {
        if v & 0x80 != 0 {
            self.latched = v >> 4 & 7;
        }
        let channel = usize::from(self.latched >> 1);
        if self.latched & 1 != 0 {
            self.attenuation[channel] = v & 15;
        } else if channel == 3 {
            self.noise = v & 7;
            self.shift = 0x8000;
        } else if v & 0x80 != 0 {
            self.period[channel] = self.period[channel] & 0x3f0 | u16::from(v & 15);
        } else {
            self.period[channel] = self.period[channel] & 15 | u16::from(v & 0x3f) << 4;
        }
    }

    /// One step of the chip: the four outputs added, -4..4.
    pub fn step(&mut self) -> f32 {
        let mut out = 0.0;
        for c in 0..4 {
            self.count[c] = self.count[c].saturating_sub(1);
            if self.count[c] == 0 {
                self.count[c] = if c < 3 {
                    self.period[c].max(1)
                } else if self.noise & 3 == 3 {
                    self.period[2].max(1)
                } else {
                    0x10 << (self.noise & 3)
                };
                self.level[c] = !self.level[c];
                if c == 3 && self.level[3] {
                    // white noise taps bits 0 and 3; the other mode just rotates
                    let bit = if self.noise & 4 != 0 { (self.shift ^ self.shift >> 3) & 1 } else { self.shift & 1 };
                    self.shift = self.shift >> 1 | bit << 15;
                }
            }
            let high = if c < 3 { self.level[c] } else { self.shift & 1 != 0 };
            let v = self.volumes[usize::from(self.attenuation[c])];
            out += if high { v } else { -v };
        }
        out
    }
}

/// Averages a chip running at `rate` down to [`RATE`], applying the writes of `log` on time.
pub(crate) fn resample<C>(
    log: &Log,
    rate: f32,
    len: usize,
    chip: &mut C,
    write: impl Fn(&mut C, Write),
    mut step: impl FnMut(&mut C) -> f32,
) -> Vec<f32> {
    for &w in &log.setup {
        write(chip, w);
    }
    let mut pending = log.writes.iter().peekable();
    let per = rate / RATE as f32;
    let (mut done, mut last) = (0u64, 0.0);
    (0..len)
        .map(|i| {
            let now = (i as f32 / RATE as f32 * vgm::RATE) as u32;
            while let Some(&(_, w)) = pending.next_if(|(s, _)| *s <= now) {
                write(chip, w);
            }
            let until = (f64::from(per) * (i + 1) as f64) as u64;
            let (mut sum, mut n) = (0.0, 0);
            while done < until {
                sum += step(chip);
                done += 1;
                n += 1;
            }
            if n > 0 {
                last = sum / n as f32;
            }
            last
        })
        .collect()
}

pub fn render(log: &Log, len: usize) -> Vec<f32> {
    let mut high = HighPass::new(40.0, RATE as f32);
    let mut out = resample(
        log,
        STEP,
        len,
        &mut Psg::new(),
        |p, w| {
            if let Write::Sn(v) = w {
                p.write(v);
            }
        },
        |p| p.step() * 0.25,
    );
    out.iter_mut().for_each(|s| *s = high.run(*s));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latch_and_data_bytes_set_a_period() {
        let mut p = Psg::new();
        for v in [0x80 | 0x0e, 0x0f, 0x90] {
            p.write(v);
        }
        assert_eq!((p.period[0], p.attenuation[0]), (254, 0));
    }
}
