// SPDX-License-Identifier: MIT
//! The NES's 2A03: two pulses, the 4-bit triangle, the noise shift register, their uneven mixer and the output
//! filters. Sweep, length counters and samples are not used by these pieces and not modelled.

use std::collections::BTreeMap;

use zerostack_cardputer3d::synth::RATE;

use super::{by_frames, HighPass, LowPass};

const CPU: f32 = 1_789_773.0;
const FPS: f32 = 60.0988;
const OVER: usize = 8;
const DUTY: [[u8; 8]; 4] = [[0, 1, 0, 0, 0, 0, 0, 0], [0, 1, 1, 0, 0, 0, 0, 0], [0, 1, 1, 1, 1, 0, 0, 0], [1, 0, 0, 1, 1, 1, 1, 1]];
const NOISE: [u16; 16] = [4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068];

#[derive(Default)]
struct Pulse {
    duty: usize,
    volume: u8,
    period: u16,
    clock: f32,
    step: usize,
}

impl Pulse {
    fn run(&mut self, cycles: f32) -> u8 {
        // the sequencer moves every 2 (period + 1) CPU cycles
        let every = 2.0 * (f32::from(self.period) + 1.0);
        self.clock += cycles;
        while self.clock >= every {
            self.clock -= every;
            self.step = (self.step + 1) % 8;
        }
        if self.period < 8 {
            0
        } else {
            DUTY[self.duty][self.step] * self.volume
        }
    }
}

struct Apu {
    pulse: [Pulse; 2],
    triangle_on: bool,
    triangle_period: u16,
    triangle_clock: f32,
    triangle_step: u8,
    noise_volume: u8,
    noise_period: u16,
    noise_short: bool,
    noise_clock: f32,
    shift: u16,
    high: HighPass,
    low: LowPass,
}

impl Apu {
    fn new() -> Self {
        let rate = RATE as f32;
        Self {
            pulse: Default::default(),
            triangle_on: false,
            triangle_period: 0,
            triangle_clock: 0.0,
            triangle_step: 0,
            noise_volume: 0,
            noise_period: NOISE[0],
            noise_short: false,
            noise_clock: 0.0,
            shift: 1,
            // the front-loading console also cuts under 440 Hz, which the emulators people know leave out
            high: HighPass::new(37.0, rate),
            low: LowPass::new(14_000.0, rate),
        }
    }

    fn write(&mut self, r: u8, v: u8) {
        match r {
            0x00 | 0x04 => {
                let p = &mut self.pulse[usize::from(r / 4)];
                p.duty = usize::from(v >> 6);
                p.volume = v & 15;
            }
            0x02 | 0x06 => {
                let p = &mut self.pulse[usize::from(r / 4)];
                p.period = p.period & 0x700 | u16::from(v);
            }
            0x03 | 0x07 => {
                let p = &mut self.pulse[usize::from(r / 4)];
                p.period = p.period & 0xff | u16::from(v & 7) << 8;
                p.step = 0;
            }
            // the linear counter: any value above zero lets the triangle run
            0x08 => self.triangle_on = v & 0x7f != 0,
            0x0a => self.triangle_period = self.triangle_period & 0x700 | u16::from(v),
            0x0b => self.triangle_period = self.triangle_period & 0xff | u16::from(v & 7) << 8,
            0x0c => self.noise_volume = v & 15,
            0x0e => {
                self.noise_period = NOISE[usize::from(v & 15)];
                self.noise_short = v & 0x80 != 0;
            }
            _ => {}
        }
    }

    fn sample(&mut self) -> f32 {
        let cycles = CPU / (RATE as usize * OVER) as f32;
        let mut sum = 0.0;
        for _ in 0..OVER {
            let pulses = self.pulse[0].run(cycles) + self.pulse[1].run(cycles);
            let every = f32::from(self.triangle_period) + 1.0;
            self.triangle_clock += cycles;
            while self.triangle_clock >= every {
                self.triangle_clock -= every;
                // stopped, it holds its level
                if self.triangle_on {
                    self.triangle_step = (self.triangle_step + 1) % 32;
                }
            }
            let t = self.triangle_step;
            let triangle = if t < 16 { 15 - t } else { t - 16 };
            self.noise_clock += cycles;
            while self.noise_clock >= f32::from(self.noise_period) {
                self.noise_clock -= f32::from(self.noise_period);
                let tap = if self.noise_short { 6 } else { 1 };
                let bit = (self.shift ^ self.shift >> tap) & 1;
                self.shift = self.shift >> 1 | bit << 14;
            }
            let noise = if self.shift & 1 == 0 { self.noise_volume } else { 0 };
            // the mixer of the console, which is not linear
            let p = if pulses == 0 { 0.0 } else { 95.88 / (8128.0 / f32::from(pulses) + 100.0) };
            let tn = f32::from(triangle) / 8227.0 + f32::from(noise) / 12241.0;
            sum += p + if tn == 0.0 { 0.0 } else { 159.79 / (1.0 / tn + 100.0) };
        }
        let x = sum / OVER as f32;
        let x = self.high.run(x);
        self.low.run(x)
    }
}

pub fn render(frames: &BTreeMap<u32, Vec<(u8, u8)>>, len: usize) -> Vec<f32> {
    by_frames(frames, FPS, len, &mut Apu::new(), Apu::write, Apu::sample)
}
