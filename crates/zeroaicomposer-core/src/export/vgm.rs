// SPDX-License-Identifier: MIT
//! Sega register logs (VGM 1.50). Mega Drive: melody, accompaniment and bass on three FM channels of the YM2612, the
//! kick on a fourth, the other drums on the noise of the SN76489; the instruments follow [`crate::synth`]. Master
//! System: the SN76489 alone.

use std::collections::BTreeMap;

use crate::arrange::{Drum, Event, Score};
use crate::music::Tune;
use crate::synth::{instruments, Patch};

pub const YM_CLOCK: u32 = 7_670_453;
pub const SN_CLOCK: u32 = 3_579_545;
/// VGM counts in samples at this rate.
pub const RATE: f32 = 44_100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Write {
    /// Port (0 or 1), register, value.
    Ym(u8, u8, u8),
    Sn(u8),
}

/// Block and F-number of a note.
fn pitch(midi: u8) -> (u8, u16) {
    let f = 440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0);
    let mut block = 0;
    loop {
        let number = f * 144.0 * (1u32 << 20) as f32 / YM_CLOCK as f32 / 2f32.powi(i32::from(block) - 1);
        if number < 1300.0 || block == 7 {
            return (block, number.round().min(2047.0) as u16);
        }
        block += 1;
    }
}

/// Our two-operator instrument on the four operators, algorithm 4: two pairs side by side, a hair apart.
fn voice(out: &mut Vec<Write>, channel: u8, p: &Patch, level: u8) {
    let ratio = (p.ratio.round() as u8).clamp(0, 15); // 0 is one half
    let ratio = if p.ratio < 0.75 { 0 } else { ratio.max(1) };
    // louder modulator = lower attenuation
    let modulation = (52.0 - p.bite * 9.0).clamp(18.0, 60.0) as u8;
    let decay = (p.fall * 1.8).clamp(2.0, 18.0) as u8;
    let sustain = ((1.0 - p.sustain) * 9.0) as u8;
    let mod_decay = (p.mellow * 1.2).clamp(2.0, 20.0) as u8;
    let attack = if p.attack > 0.02 { 18 } else { 31 };
    // operator slots in register order: op1 (+0), op3 (+4), op2 (+8), op4 (+12); op1 -> op2, op3 -> op4
    for (slot, carrier, detune) in [(0u8, false, 1u8), (4, false, 5), (8, true, 1), (12, true, 5)] {
        let r = |base: u8| base + slot + channel;
        out.push(Write::Ym(0, r(0x30), detune << 4 | if carrier { 1 } else { ratio }));
        out.push(Write::Ym(0, r(0x40), if carrier { level } else { modulation }));
        out.push(Write::Ym(0, r(0x50), if carrier { attack } else { 31 }));
        out.push(Write::Ym(0, r(0x60), if carrier { decay } else { mod_decay }));
        out.push(Write::Ym(0, r(0x70), 0));
        out.push(Write::Ym(0, r(0x80), if carrier { sustain << 4 | 10 } else { 0x56 }));
        out.push(Write::Ym(0, r(0x90), 0));
    }
    out.push(Write::Ym(0, 0xb0 + channel, 0x2c)); // some feedback, algorithm 4
    out.push(Write::Ym(0, 0xb4 + channel, 0xc0)); // both sides
}

fn setup(tune: &Tune) -> Vec<Write> {
    let mut out = vec![Write::Ym(0, 0x22, 0), Write::Ym(0, 0x27, 0), Write::Ym(0, 0x2b, 0)];
    for key in [0, 1, 2, 4] {
        out.push(Write::Ym(0, 0x28, key)); // all keys up
    }
    let (lead, comp, bass) = instruments(tune.style);
    voice(&mut out, 0, &lead, 10);
    voice(&mut out, 1, &comp, 28);
    voice(&mut out, 2, &bass, 12);
    // the kick: the first channel of the second bank, a plain pair that drops
    for slot in [0u8, 4, 8, 12] {
        let carrier = slot >= 8;
        for (base, v) in [(0x30, 1), (0x40, if carrier { 6 } else { 40 }), (0x50, 31), (0x60, 14), (0x70, 0), (0x80, 0x9a), (0x90, 0)] {
            out.push(Write::Ym(1, base + slot, v));
        }
    }
    out.push(Write::Ym(1, 0xb0, 0x04));
    out.push(Write::Ym(1, 0xb4, 0xc0));
    out.extend([0x9f, 0xbf, 0xdf, 0xff].map(Write::Sn)); // the other generator silent
    out
}

fn note(channel: u8, e: &Event, at: &dyn Fn(u32) -> u32, log: &mut BTreeMap<(u32, u8), Vec<Write>>) {
    let (a, end) = (at(e.start), at(e.start + e.len));
    let (block, number) = pitch(e.midi);
    log.entry((a, 1)).or_default().extend([
        Write::Ym(0, 0xa4 + channel, block << 3 | (number >> 8) as u8),
        Write::Ym(0, 0xa0 + channel, number as u8),
        Write::Ym(0, 0x28, 0xf0 | channel),
    ]);
    // let go a little early, before whatever starts next
    let off = end.saturating_sub((RATE * 0.012) as u32).max(a + 1);
    log.entry((off, 0)).or_default().push(Write::Ym(0, 0x28, channel));
}

/// The drums: the noise of the SN76489, and the kick on an FM channel, or without one on a low noise.
fn drums(score: &Score, machine: Machine, at: &dyn Fn(u32) -> u32, log: &mut BTreeMap<(u32, u8), Vec<Write>>) {
    let tick = (RATE / 60.0) as u32;
    // noise: (sample) -> (mode, attenuation)
    let mut noise: BTreeMap<u32, (u8, u8)> = BTreeMap::new();
    for &(step, drum) in &score.drums {
        let a = at(step);
        if drum == Drum::Kick && machine == Machine::MegaDrive {
            for (i, midi) in [50u8, 43, 36, 31, 28].into_iter().enumerate() {
                let (block, number) = pitch(midi);
                let writes = log.entry((a + i as u32 * tick, 1)).or_default();
                writes.extend([Write::Ym(1, 0xa4, block << 3 | (number >> 8) as u8), Write::Ym(1, 0xa0, number as u8)]);
                if i == 0 {
                    writes.extend([Write::Ym(0, 0x28, 0x04), Write::Ym(0, 0x28, 0xf4)]);
                }
            }
            log.entry((a + 6 * tick, 0)).or_default().push(Write::Ym(0, 0x28, 0x04));
            continue;
        }
        let (mode, shape): (u8, &[u8]) = match drum {
            Drum::Snare => (0xe5, &[3, 5, 7, 9, 11, 13]),
            Drum::Crash => (0xe5, &[4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 11, 12, 13, 14]),
            Drum::Kick => (0xe6, &[1, 3, 6, 10]),
            _ => (0xe4, &[8, 12]),
        };
        // the louder drum of a step wins
        if noise.get(&a).is_some_and(|n| n.1 < shape[0]) {
            continue;
        }
        noise.retain(|&s, _| s < a);
        for (i, v) in shape.iter().chain(&[15]).enumerate() {
            noise.insert(a + i as u32 * tick, (mode, *v));
        }
    }
    let mut mode = 0;
    for (a, (m, attenuation)) in noise {
        let writes = log.entry((a, 1)).or_default();
        if m != mode {
            writes.push(Write::Sn(m));
            mode = m;
        }
        writes.push(Write::Sn(0xf0 | attenuation));
    }
}

fn wait(out: &mut Vec<u8>, mut samples: u32) {
    while samples > 0 {
        let n = samples.min(0xffff);
        out.push(0x61);
        out.extend((n as u16).to_le_bytes());
        samples -= n;
    }
}

fn command(out: &mut Vec<u8>, w: Write) {
    match w {
        Write::Ym(port, r, v) => out.extend([0x52 + port, r, v]),
        Write::Sn(v) => out.extend([0x50, v]),
    }
}

/// The GD3 tag: eleven UTF-16 strings.
fn tag(title: &str, system: &str) -> Vec<u8> {
    let fields = [title, "", "ZeroAIComposer", "", system, "", "ZeroAIComposer", "", "", "ZeroAIComposer", ""];
    let body: Vec<u8> = fields.iter().flat_map(|f| f.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)).collect();
    let mut out = b"Gd3 \0\x01\0\0".to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

/// Which machine a log is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Machine {
    MegaDrive,
    /// The SN76489 alone: three square voices and its noise.
    MasterSystem,
}

/// Every register write of a piece: first the setting up, then (sample at [`RATE`], write) from where it loops.
pub struct Log {
    pub setup: Vec<Write>,
    pub writes: Vec<(u32, Write)>,
    /// Length in samples.
    pub total: u32,
}

/// One tone of the SN76489: its pitch and attenuation (0 loudest, 15 off).
fn sn_note(channel: u8, e: &Event, attenuation: u8, at: &dyn Fn(u32) -> u32, log: &mut BTreeMap<(u32, u8), Vec<Write>>) {
    // 1023 is the lowest it can count: A2
    let mut midi = e.midi;
    while midi < 45 {
        midi += 12;
    }
    let f = 440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0);
    let n = (SN_CLOCK as f32 / (32.0 * f)).round().clamp(1.0, 1023.0) as u16;
    let (a, end) = (at(e.start), at(e.start + e.len));
    let latch = 0x80 | channel << 5;
    let volume = |v: u8| Write::Sn(latch | 0x10 | v);
    log.entry((a, 1)).or_default().extend([Write::Sn(latch | (n & 15) as u8), Write::Sn((n >> 4) as u8), volume(attenuation)]);
    let off = end.saturating_sub((RATE * 0.015) as u32).max(a + 1);
    // a little decay, as the games did by hand
    let soften = a + (RATE * 0.09) as u32;
    if soften < off {
        log.entry((soften, 1)).or_default().push(volume((attenuation + 2).min(14)));
    }
    log.entry((off, 0)).or_default().push(volume(15));
}

pub fn log(tune: &Tune, score: &Score, machine: Machine) -> Log {
    let per = tune.sixteenth_secs() * RATE;
    let at = |step: u32| (tune.swung(step as f32) * per).round() as u32;
    let mut log: BTreeMap<(u32, u8), Vec<Write>> = BTreeMap::new();
    for (channel, notes, attenuation) in [(0u8, &score.lead, 2u8), (1, &score.comp, 7), (2, &score.bass, 4)] {
        for e in notes {
            match machine {
                Machine::MegaDrive => note(channel, e, &at, &mut log),
                Machine::MasterSystem => sn_note(channel, e, attenuation, &at, &mut log),
            }
        }
    }
    drums(score, machine, &at, &mut log);
    let setup = match machine {
        Machine::MegaDrive => setup(tune),
        Machine::MasterSystem => [0x9f, 0xbf, 0xdf, 0xff].map(Write::Sn).to_vec(),
    };
    let writes: Vec<(u32, Write)> = log.into_iter().flat_map(|((s, _), w)| w.into_iter().map(move |w| (s, w))).collect();
    let total = at(score.steps).max(writes.last().map_or(0, |w| w.0)) + RATE as u32 / 2;
    Log { setup, writes, total }
}

pub fn write(tune: &Tune, score: &Score, machine: Machine) -> Vec<u8> {
    let Log { setup, writes, total } = log(tune, score, machine);
    let mut data = Vec::new();
    for w in setup {
        command(&mut data, w);
    }
    let loop_at = data.len();
    let mut now = 0;
    for (sample, w) in writes {
        wait(&mut data, sample - now);
        now = sample;
        command(&mut data, w);
    }
    wait(&mut data, total - now);
    data.push(0x66);

    const HEADER: usize = 0x40;
    let system = match machine {
        Machine::MegaDrive => "Sega Mega Drive",
        Machine::MasterSystem => "Sega Master System",
    };
    let gd3 = tag(&tune.title, system);
    let mut h = vec![0u8; HEADER];
    let mut set = |o: usize, v: u32| h[o..o + 4].copy_from_slice(&v.to_le_bytes());
    set(0x00, u32::from_le_bytes(*b"Vgm "));
    set(0x04, (HEADER + data.len() + gd3.len() - 4) as u32);
    set(0x08, 0x150);
    set(0x0c, SN_CLOCK);
    set(0x14, (HEADER + data.len() - 0x14) as u32);
    set(0x18, total);
    set(0x1c, (HEADER + loop_at - 0x1c) as u32);
    set(0x20, total);
    set(0x24, 60);
    set(0x28, 0x0010_0009); // noise feedback and shift register width
    if machine == Machine::MegaDrive {
        set(0x2c, YM_CLOCK);
    }
    set(0x34, (HEADER - 0x34) as u32);
    [h, data, gd3].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrange::arrange;
    use crate::settings::Settings;
    use crate::song::compose;

    #[test]
    fn the_f_numbers_give_back_the_pitch() {
        for midi in 24..108u8 {
            let (block, number) = pitch(midi);
            let f = f32::from(number) * YM_CLOCK as f32 / 144.0 / (1u32 << 20) as f32 * 2f32.powi(i32::from(block) - 1);
            let want = 440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0);
            assert!((f / want).log2().abs() * 1200.0 < 6.0, "{midi}: {f} {want}");
        }
    }

    #[test]
    fn the_log_is_well_formed_and_lasts_as_long_as_the_piece() {
        let t = compose(&Settings { form: crate::music::Form::Long, style: 5, ..Settings::default() }, 21);
        let v = write(&t, &arrange(&t), Machine::MegaDrive);
        let u32at = |o: usize| u32::from_le_bytes(v[o..o + 4].try_into().unwrap()) as usize;
        assert_eq!((&v[..4], u32at(4) + 4), (&b"Vgm "[..], v.len()));
        let (mut i, mut samples) = (0x40, 0usize);
        loop {
            match v[i] {
                0x50 => i += 2,
                0x52 | 0x53 => i += 3,
                0x61 => {
                    samples += usize::from(u16::from_le_bytes([v[i + 1], v[i + 2]]));
                    i += 3;
                }
                0x66 => break,
                other => panic!("command {other:#x} at {i}"),
            }
        }
        assert_eq!(samples, u32at(0x18));
        assert!((samples as f32 / RATE - t.seconds()).abs() < 1.0);
        assert_eq!(&v[0x14 + u32at(0x14)..][..4], b"Gd3 ");
        assert!(matches!(v[0x1c + u32at(0x1c)], 0x50 | 0x52 | 0x53 | 0x61), "the loop starts on a command");
    }
}
