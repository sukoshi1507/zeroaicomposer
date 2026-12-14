// SPDX-License-Identifier: MIT
//! The Mega Drive: the YM2612's six channels of four operators (phase, envelope generator, feedback, the eight
//! algorithms and its coarse 9-bit output) with the SN76489 beside it. The LFO, SSG envelopes, the special third
//! channel and the sample channel are not used by these pieces and not modelled.

use std::ops::Range;
use std::sync::OnceLock;

use zerostack_cardputer3d::synth::RATE;

use super::sn::{resample, Psg, STEP as PSG_STEP};
use super::{HighPass, LowPass};
use crate::export::vgm::{Log, Write, YM_CLOCK};

const RATE_YM: f32 = YM_CLOCK as f32 / 144.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy)]
struct Operator {
    multiple: u8,
    detune: u8,
    level: u8,
    scale: u8,
    attack: u8,
    decay: u8,
    second: u8,
    sustain: u8,
    release: u8,
    stage: Stage,
    /// 0 (full) ..1023 (silent), 0.094 dB a step.
    attenuation: u16,
    /// 20 bits.
    phase: u32,
}

const OFF: Operator = Operator {
    multiple: 0,
    detune: 0,
    level: 127,
    scale: 0,
    attack: 0,
    decay: 0,
    second: 0,
    sustain: 0,
    release: 15,
    stage: Stage::Release,
    attenuation: 1023,
    phase: 0,
};

#[derive(Clone, Copy)]
struct Channel {
    /// In the order of the signal: operators 1, 2, 3, 4.
    op: [Operator; 4],
    number: u16,
    block: u8,
    high: u8,
    algorithm: u8,
    feedback: u8,
    memory: [f32; 2],
}

const CHANNEL: Channel = Channel { op: [OFF; 4], number: 0, block: 0, high: 0, algorithm: 0, feedback: 0, memory: [0.0; 2] };

struct Fm {
    channel: [Channel; 6],
    samples: u32,
    envelope_clock: u32,
}

impl Operator {
    /// The envelope rate 0..63 from a register rate and the pitch.
    fn rate(&self, r: u8, keycode: u8) -> u8 {
        if r == 0 {
            0
        } else {
            (2 * r + (keycode >> (3 - self.scale))).min(63)
        }
    }

    fn envelope(&mut self, clock: u32, keycode: u8) {
        if self.stage == Stage::Decay && self.attenuation >= if self.sustain == 15 { 0x3e0 } else { u16::from(self.sustain) << 5 } {
            self.stage = Stage::Sustain;
        }
        let rate = match self.stage {
            Stage::Attack => self.rate(self.attack, keycode),
            Stage::Decay => self.rate(self.decay, keycode),
            Stage::Sustain => self.rate(self.second, keycode),
            Stage::Release => self.rate(self.release * 2 + 1, keycode),
        };
        if rate < 2 {
            return;
        }
        let shift = 11u8.saturating_sub(rate >> 2);
        if clock & ((1 << shift) - 1) != 0 {
            return;
        }
        // eight updates share out the fraction of the rate
        const PATTERN: [[u16; 8]; 4] =
            [[0, 1, 0, 1, 0, 1, 0, 1], [0, 1, 0, 1, 1, 1, 0, 1], [0, 1, 1, 1, 0, 1, 1, 1], [0, 1, 1, 1, 1, 1, 1, 1]];
        let turn = (clock >> shift) as usize & 7;
        let bit = PATTERN[usize::from(rate & 3)][turn];
        let add = if rate < 48 {
            bit
        } else if rate >= 60 {
            8
        } else {
            (1 + bit) << ((rate >> 2) - 12)
        };
        if self.stage == Stage::Attack {
            let a = i32::from(self.attenuation);
            self.attenuation = (a + ((!a * i32::from(add)) >> 4)).max(0) as u16;
            if self.attenuation == 0 {
                self.stage = Stage::Decay;
            }
        } else {
            self.attenuation = (self.attenuation + add).min(1023);
        }
    }

    fn key(&mut self, on: bool, keycode: u8) {
        if on && self.stage == Stage::Release {
            self.phase = 0;
            self.stage = Stage::Attack;
            if self.rate(self.attack, keycode) >= 62 {
                self.attenuation = 0;
                self.stage = Stage::Decay;
            }
        } else if !on {
            self.stage = Stage::Release;
        }
    }

    /// Output -1..1 with the phase pushed by `modulation` cycles.
    fn output(&self, modulation: f32, tables: &Tables) -> f32 {
        let total = usize::from(self.attenuation) + (usize::from(self.level) << 3);
        if total >= 1023 {
            return 0.0;
        }
        let at = ((self.phase >> 10) as i32).wrapping_add((modulation * 1024.0) as i32) & 1023;
        tables.sine[at as usize] * tables.volume[total]
    }
}

struct Tables {
    sine: [f32; 1024],
    volume: [f32; 1024],
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| Tables {
        sine: std::array::from_fn(|i| ((i as f32 + 0.5) / 1024.0 * std::f32::consts::TAU).sin()),
        volume: std::array::from_fn(|i| 10f32.powf(-(i as f32) * 96.0 / 1024.0 / 20.0)),
    })
}

impl Channel {
    fn keycode(&self) -> u8 {
        let f11 = self.number >> 10 & 1;
        let low = if f11 != 0 { u16::from(self.number & 0x380 != 0) } else { u16::from(self.number & 0x380 == 0x380) };
        self.block << 2 | ((f11 << 1 | low) as u8)
    }

    /// Nothing to hear until a key goes down again.
    fn silent(&self) -> bool {
        self.op.iter().all(|o| o.stage == Stage::Release && o.attenuation >= 1023)
    }

    fn sample(&mut self, envelope: Option<u32>, tables: &Tables) -> f32 {
        if self.silent() {
            return 0.0;
        }
        let keycode = self.keycode();
        let base = u32::from(self.number) << self.block >> 1;
        for o in &mut self.op {
            if let Some(clock) = envelope {
                o.envelope(clock, keycode);
            }
            // detune: a few steps up or down, more for higher notes
            let d = u32::from(o.detune & 3) * (1 + u32::from(keycode) / 8);
            let detuned = if o.detune & 4 != 0 { base.saturating_sub(d) } else { base + d };
            let step = if o.multiple == 0 { detuned >> 1 } else { detuned * u32::from(o.multiple) };
            o.phase = (o.phase + step) & 0xf_ffff;
        }
        // a full scale modulator moves the phase by four cycles
        const DEPTH: f32 = 4.0;
        // 2 to the power of (feedback - 6), halved for the two samples it averages
        let own = if self.feedback == 0 { 0.0 } else { (self.memory[0] + self.memory[1]) * (1u32 << self.feedback) as f32 / 128.0 };
        let [a, b, c, d] = &self.op;
        let one = a.output(own, tables);
        self.memory = [one, self.memory[0]];
        let m = |x: f32| x * DEPTH;
        let out = match self.algorithm {
            0 => {
                let two = b.output(m(one), tables);
                d.output(m(c.output(m(two), tables)), tables)
            }
            1 => {
                let two = b.output(0.0, tables);
                d.output(m(c.output(m(one + two), tables)), tables)
            }
            2 => {
                let three = c.output(m(b.output(0.0, tables)), tables);
                d.output(m(one + three), tables)
            }
            3 => {
                let two = b.output(m(one), tables);
                d.output(m(two + c.output(0.0, tables)), tables)
            }
            4 => b.output(m(one), tables) + d.output(m(c.output(0.0, tables)), tables),
            5 => b.output(m(one), tables) + c.output(m(one), tables) + d.output(m(one), tables),
            6 => b.output(m(one), tables) + c.output(0.0, tables) + d.output(0.0, tables),
            _ => one + b.output(0.0, tables) + c.output(0.0, tables) + d.output(0.0, tables),
        };
        // nine bits leave the chip
        // (rounding down by hand: the library call is slow)
        let x = out.clamp(-1.0, 1.0) * 255.0;
        let whole = x as i32;
        (whole - i32::from(x < whole as f32)) as f32 * (1.0 / 255.0)
    }
}

impl Fm {
    fn new() -> Self {
        Self { channel: [CHANNEL; 6], samples: 0, envelope_clock: 0 }
    }

    fn write(&mut self, port: u8, r: u8, v: u8) {
        if r == 0x28 {
            let c = usize::from(v & 3) + if v & 4 != 0 { 3 } else { 0 };
            if v & 3 < 3 {
                let ch = &mut self.channel[c];
                let keycode = ch.keycode();
                for (i, o) in ch.op.iter_mut().enumerate() {
                    o.key(v & (0x10 << i) != 0, keycode);
                }
            }
            return;
        }
        if r < 0x30 || r & 3 == 3 {
            return;
        }
        let ch = &mut self.channel[usize::from(port) * 3 + usize::from(r & 3)];
        // register slots come in the order operator 1, 3, 2, 4
        let o = &mut ch.op[[0, 2, 1, 3][usize::from(r >> 2 & 3)]];
        match r & 0xf0 {
            0x30 => (o.detune, o.multiple) = (v >> 4 & 7, v & 15),
            0x40 => o.level = v & 127,
            0x50 => (o.scale, o.attack) = (v >> 6, v & 31),
            0x60 => o.decay = v & 31,
            0x70 => o.second = v & 31,
            0x80 => (o.sustain, o.release) = (v >> 4, v & 15),
            0xa0 if r & 0x0c == 4 => ch.high = v & 0x3f,
            0xa0 if r & 0x0c == 0 => (ch.block, ch.number) = (ch.high >> 3, u16::from(ch.high & 7) << 8 | u16::from(v)),
            0xb0 if r & 0x0c == 0 => (ch.feedback, ch.algorithm) = (v >> 3 & 7, v & 7),
            _ => {}
        }
    }

    /// The sum of the channels in `heard`.
    fn step(&mut self, heard: Range<usize>) -> f32 {
        self.samples += 1;
        // the envelopes move every third sample
        let envelope = (self.samples.is_multiple_of(3)).then(|| {
            self.envelope_clock += 1;
            self.envelope_clock
        });
        let tables = tables();
        self.channel[heard].iter_mut().map(|c| c.sample(envelope, tables)).sum()
    }
}

/// The FM channels in `heard`, added up.
fn channels(log: &Log, len: usize, heard: Range<usize>) -> Vec<f32> {
    resample(
        log,
        RATE_YM,
        len,
        &mut Fm::new(),
        |f, w| {
            if let Write::Ym(port, r, v) = w {
                f.write(port, r, v);
            }
        },
        |f| f.step(heard.clone()),
    )
}

pub fn render(log: &Log, len: usize) -> Vec<f32> {
    // the channels do not touch each other: the four cores of the device share them out
    let (fm, psg) = std::thread::scope(|s| {
        let parts = [0..1, 1..2, 2..3, 3..6].map(|heard| s.spawn(move || channels(log, len, heard)));
        let psg = resample(
            log,
            PSG_STEP,
            len,
            &mut Psg::new(),
            |p, w| {
                if let Write::Sn(v) = w {
                    p.write(v);
                }
            },
            Psg::step,
        );
        let mut fm = vec![0.0; len];
        for (i, part) in parts.into_iter().enumerate() {
            // the panic itself has been printed by its thread: what it costs is said too
            let part = part.join().unwrap_or_else(|_| {
                eprintln!("zeroaicomposer: FM channel group {i} failed and is silent");
                Vec::new()
            });
            fm.iter_mut().zip(part).for_each(|(a, b)| *a += b);
        }
        (fm, psg)
    });
    // the console's output stage softens the top
    let mut low = LowPass::new(7_000.0, RATE as f32);
    let mut high = HighPass::new(30.0, RATE as f32);
    fm.iter().zip(&psg).map(|(f, p)| high.run(low.run(f * 0.28 + p * 0.07))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_rises_and_falls_back_to_silence() {
        let mut fm = Fm::new();
        for (r, v) in [(0xb0, 0x07), (0x30, 0x01), (0x40, 0), (0x50, 31), (0x80, 0x0f), (0xa4, 0x22), (0xa0, 0x69)] {
            fm.write(0, r, v);
        }
        fm.write(0, 0x28, 0xf0);
        let on: f32 = (0..2000).map(|_| fm.step(0..6).abs()).fold(0.0, f32::max);
        fm.write(0, 0x28, 0x00);
        (0..20_000).for_each(|_| {
            fm.step(0..6);
        });
        let off: f32 = (0..200).map(|_| fm.step(0..6).abs()).fold(0.0, f32::max);
        assert!(on > 0.9 && off < 0.01, "{on} {off}");
    }
}
