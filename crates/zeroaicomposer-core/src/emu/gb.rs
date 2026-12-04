// SPDX-License-Identifier: MIT
//! The Game Boy's sound: two squares with hardware envelopes, 32 samples of wave memory, the noise, and the capacitor
//! behind them. Sweep and length counters are not used by these pieces and not modelled.

use std::collections::BTreeMap;

use zerostack_cardputer3d::synth::RATE;

use super::{by_frames, HighPass};

const FPS: f32 = 59.7275;
const OVER: usize = 8;
const DUTY: [[u8; 8]; 4] = [[0, 0, 0, 0, 0, 0, 0, 1], [1, 0, 0, 0, 0, 0, 0, 1], [1, 0, 0, 0, 0, 1, 1, 1], [0, 1, 1, 1, 1, 1, 1, 0]];

#[derive(Default)]
struct Envelope {
    register: u8,
    volume: u8,
    clock: f32,
    on: bool,
}

impl Envelope {
    fn write(&mut self, v: u8) {
        self.register = v;
        // with the top five bits clear the converter is off
        if v & 0xf8 == 0 {
            self.on = false;
        }
    }
    fn trigger(&mut self) {
        self.volume = self.register >> 4;
        self.clock = 0.0;
        self.on = self.register & 0xf8 != 0;
    }
    /// One output sample later.
    fn run(&mut self) {
        let pace = self.register & 7;
        if pace == 0 {
            return;
        }
        self.clock += 64.0 / RATE as f32;
        while self.clock >= f32::from(pace) {
            self.clock -= f32::from(pace);
            if self.register & 8 != 0 {
                self.volume = (self.volume + 1).min(15);
            } else {
                self.volume = self.volume.saturating_sub(1);
            }
        }
    }
    /// A digital value through the converter: -1..1, or nothing when off.
    fn analog(&self, digital: u8) -> f32 {
        if self.on {
            f32::from(digital) / 7.5 - 1.0
        } else {
            0.0
        }
    }
}

#[derive(Default)]
struct Square {
    duty: usize,
    period: u16,
    phase: f32,
    envelope: Envelope,
}

struct Chip {
    square: [Square; 2],
    wave: [u8; 32],
    wave_on: bool,
    wave_level: u8,
    wave_period: u16,
    wave_phase: f32,
    wave_playing: bool,
    noise: Envelope,
    poly: u8,
    shift: u16,
    noise_clock: f32,
    high: HighPass,
}

impl Chip {
    fn new() -> Self {
        Self {
            square: Default::default(),
            wave: [0; 32],
            wave_on: false,
            wave_level: 0,
            wave_period: 0,
            wave_phase: 0.0,
            wave_playing: false,
            noise: Envelope::default(),
            poly: 0,
            shift: 0x7fff,
            noise_clock: 0.0,
            high: HighPass::new(28.0, RATE as f32),
        }
    }

    fn write(&mut self, r: u8, v: u8) {
        let low = |p: u16| p & 0x700 | u16::from(v);
        let high = |p: u16| p & 0xff | u16::from(v & 7) << 8;
        match r {
            0x11 | 0x16 => self.square[usize::from(r == 0x16)].duty = usize::from(v >> 6),
            0x12 | 0x17 => self.square[usize::from(r == 0x17)].envelope.write(v),
            0x13 | 0x18 => {
                let s = &mut self.square[usize::from(r == 0x18)];
                s.period = low(s.period);
            }
            0x14 | 0x19 => {
                let s = &mut self.square[usize::from(r == 0x19)];
                s.period = high(s.period);
                if v & 0x80 != 0 {
                    s.envelope.trigger();
                }
            }
            0x1a => {
                self.wave_on = v & 0x80 != 0;
                self.wave_playing &= self.wave_on;
            }
            0x1c => self.wave_level = v >> 5 & 3,
            0x1d => self.wave_period = low(self.wave_period),
            0x1e => {
                self.wave_period = high(self.wave_period);
                if v & 0x80 != 0 {
                    self.wave_playing = self.wave_on;
                    self.wave_phase = 0.0;
                }
            }
            0x21 => self.noise.write(v),
            0x22 => self.poly = v,
            0x23 if v & 0x80 != 0 => {
                self.noise.trigger();
                self.shift = 0x7fff;
            }
            0x30..=0x3f => {
                let i = usize::from(r - 0x30) * 2;
                self.wave[i] = v >> 4;
                self.wave[i + 1] = v & 15;
            }
            _ => {}
        }
    }

    fn sample(&mut self) -> f32 {
        let step = 1.0 / (RATE as usize * OVER) as f32;
        let mut sum = 0.0;
        for _ in 0..OVER {
            for s in &mut self.square {
                s.phase = (s.phase + 131_072.0 / f32::from(2048 - s.period) * step).fract();
                sum += s.envelope.analog(DUTY[s.duty][(s.phase * 8.0) as usize % 8] * s.envelope.volume);
            }
            if self.wave_playing {
                self.wave_phase = (self.wave_phase + 65_536.0 / f32::from(2048 - self.wave_period) * step).fract();
                let w = self.wave[(self.wave_phase * 32.0) as usize % 32];
                let w = if self.wave_level == 0 { 0 } else { w >> (self.wave_level - 1) };
                sum += f32::from(w) / 7.5 - 1.0;
            }
            let divisor = if self.poly & 7 == 0 { 0.5 } else { f32::from(self.poly & 7) };
            self.noise_clock += 262_144.0 / divisor / f32::from(1u16 << (self.poly >> 4).min(13)) * step;
            while self.noise_clock >= 1.0 {
                self.noise_clock -= 1.0;
                let bit = (self.shift ^ self.shift >> 1) & 1;
                self.shift = self.shift >> 1 | bit << 14;
                if self.poly & 8 != 0 {
                    self.shift = self.shift & !0x40 | bit << 6;
                }
            }
            sum += self.noise.analog(if self.shift & 1 == 0 { self.noise.volume } else { 0 });
        }
        for s in &mut self.square {
            s.envelope.run();
        }
        self.noise.run();
        self.high.run(sum / (OVER * 4) as f32)
    }
}

pub fn render(frames: &BTreeMap<u32, Vec<(u8, u8)>>, len: usize) -> Vec<f32> {
    by_frames(frames, FPS, len, &mut Chip::new(), Chip::write, Chip::sample)
}
