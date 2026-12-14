// SPDX-License-Identifier: MIT
//! NES and Game Boy. The piece becomes a list of sound register writes, frame by frame, and a player of a few dozen
//! bytes (6502 or SM83, assembled here) replays it and loops: as a music file (NSF, GBS) or inside a 32 KB ROM.
//!
//! Stream: `register value` pairs, `FE n` ends the frame and waits `n` frames, `FF` starts again.

use std::collections::{BTreeMap, HashMap};

use super::asm::Asm;
use crate::arrange::{Drum, Event, Score};
use crate::music::{swung, Tune};

/// The pulse width of each style's melody, as the register wants it.
const LEAD_DUTY: [u8; 16] = [1, 2, 2, 2, 1, 1, 2, 0, 2, 0, 1, 2, 0, 2, 1, 1];
/// `CALL count low high`: play `count` entries found at that address, then go on. Only in packed streams.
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

fn stream(frames: &Frames) -> Vec<u8> {
    let mut out = Vec::new();
    let mut now = 0;
    for (&at, writes) in frames {
        let mut wait = at - now;
        while wait > 0 {
            let w = wait.min(255);
            out.extend([WAIT, w as u8]);
            wait -= w;
        }
        now = at;
        for &(r, v) in writes {
            out.extend([r, v]);
        }
    }
    out.extend([WAIT, BREATH as u8, AGAIN]);
    out
}

/// The shortest repeat worth a call, the longest one a call can say, and how far back candidates are tried.
const SHORTEST: usize = 3;
const LONGEST: usize = 254;
const TRIES: usize = 512;

/// A stream with what comes back said once: a run of entries heard before is replaced by a call to it. `base` is the
/// address of the first byte. A call only ever reaches entries written out in full, so the players need no stack.
fn packed(data: &[u8], base: u16) -> Vec<u8> {
    let (pairs, odd) = data.as_chunks::<2>();
    // the entries of the result, two bytes each; a call takes two of them and is not written out in full
    let mut out: Vec<([u8; 2], bool)> = Vec::new();
    let mut seen: HashMap<[[u8; 2]; SHORTEST], Vec<usize>> = HashMap::new();
    let mut i = 0;
    while i < pairs.len() {
        let (mut long, mut from) = (0, 0);
        if let Some(at) = pairs.get(i..i + SHORTEST).and_then(|k| seen.get(k)) {
            for &j in at.iter().rev().take(TRIES) {
                let n = out[j..].iter().zip(&pairs[i..]).take(LONGEST).take_while(|(o, p)| o.1 && o.0 == **p).count();
                if n > long {
                    (long, from) = (n, j);
                }
            }
        }
        if long >= SHORTEST {
            let address = (base + 2 * from as u16).to_le_bytes();
            out.extend([([CALL, long as u8], false), (address, false)]);
            i += long;
            continue;
        }
        out.push((pairs[i], true));
        i += 1;
        if let Some(start) = out.len().checked_sub(SHORTEST) {
            if out[start..].iter().all(|o| o.1) {
                seen.entry(std::array::from_fn(|k| out[start + k].0)).or_default().push(start);
            }
        }
    }
    let mut bytes: Vec<u8> = out.iter().flat_map(|o| o.0).collect();
    // the odd byte at the end: start again
    bytes.extend(odd);
    bytes
}

// ------------------------------------------------------------------ NES ----

const NES_CPU: f32 = 1_789_773.0;
const NES_FPS: f32 = 60.0988;

fn nes_period(midi: u8, divider: f32) -> u16 {
    (NES_CPU / (divider * hertz(midi)) - 1.0).round().clamp(8.0, 2047.0) as u16
}

/// APU writes (register = low byte of $40xx). `shaped` adds volume steps to the pulses; it costs room.
pub fn nes_frames(tune: &Tune, score: &Score, shaped: bool) -> Frames {
    let clock = Clock { per: tune.sixteenth_secs() * NES_FPS, swing: tune.swing };
    let mut f: Frames = BTreeMap::new();
    let mut put = |at: u32, r: u8, v: u8| f.entry(at).or_default().push((r, v));
    for (r, v) in [(0x15, 0x0f), (0x00, 0x30), (0x01, 0x08), (0x04, 0x30), (0x05, 0x08), (0x08, 0x80), (0x0c, 0x30)] {
        put(0, r, v);
    }
    let lead_duty = LEAD_DUTY[usize::from(tune.style) % LEAD_DUTY.len()];
    for (base, duty, volume, notes) in [(0x00u8, lead_duty, 11u8, &score.lead), (0x04, 0, 5, &score.comp)] {
        let head = duty << 6 | 0x30;
        for e in notes {
            let (a, b) = clock.span(e);
            let period = nes_period(fold(e.midi, 36, 108), 16.0);
            put(a, base, head | volume);
            put(a, base + 2, period as u8);
            put(a, base + 3, (period >> 8) as u8);
            if shaped {
                for (after, less) in [(4, 2), (11, 4)] {
                    if a + after < b {
                        put(a + after, base, head | volume.saturating_sub(less).max(1));
                    }
                }
            }
            put(b, base, head);
        }
    }
    for e in &score.bass {
        let (a, b) = clock.span(e);
        let period = nes_period(fold(e.midi, 28, 96), 32.0);
        put(a, 0x08, 0xff);
        put(a, 0x0a, period as u8);
        put(a, 0x0b, (period >> 8) as u8);
        put(b, 0x08, 0x80);
    }
    // the noise channel: (period, volume per frame)
    let mut noise: BTreeMap<u32, (u8, u8, bool)> = BTreeMap::new();
    for (step, drum) in loudest(&score.drums) {
        let (period, shape): (u8, &[u8]) = match drum {
            Drum::Kick => (0x0e, &[12, 10, 7, 4, 0]),
            Drum::Snare => (0x06, &[10, 8, 6, 4, 3, 2, 0]),
            Drum::Hat => (0x01, &[5, 2, 0]),
            Drum::Crash => (0x04, &[9, 9, 8, 8, 7, 7, 6, 6, 5, 5, 4, 4, 3, 3, 2, 2, 1, 1, 0]),
        };
        let a = clock.at(step);
        noise.retain(|&at, _| at < a); // a new hit cuts the one before
        for (i, v) in shape.iter().enumerate() {
            noise.insert(a + i as u32, (period, *v, i == 0));
        }
    }
    for (at, (period, volume, first)) in noise {
        put(at, 0x0c, 0x30 | volume);
        if first {
            put(at, 0x0e, period);
            put(at, 0x0f, 0x08);
        }
    }
    let end = clock.at(score.steps);
    for (r, v) in [(0x00, 0x30), (0x04, 0x30), (0x08, 0x80), (0x0c, 0x30)] {
        put(end, r, v);
    }
    f
}

/// Room for the player and the data in a 32 KB program ROM, less the vectors.
const NES_ROOM: usize = 0x8000 - 6;

/// The 6502 player at $8000 followed by the stream; the assembler gives the entry points.
fn nes_program(data: &[u8], calls: bool) -> Asm {
    // zero page: $00/$01 position in the stream, $02 frames left to wait; with calls, $03 entries left of the one
    // under way (one more than that) and $04/$05 where to go back
    let mut a = Asm::new(0x8000);
    a.label("init");
    a.low(0xa9, "data"); // LDA #<data
    a.op(&[0x85, 0x00]); // STA $00
    a.high(0xa9, "data");
    a.op(&[0x85, 0x01]);
    if calls {
        a.op(&[0xa9, 0x00, 0x85, 0x03]); // LDA #0; STA $03
    }
    a.op(&[0xa9, 0x00, 0x85, 0x02, 0x60]); // LDA #0; STA $02; RTS
    a.label("play");
    a.op(&[0xa5, 0x02]); // LDA $02
    a.rel(0xf0, "read"); // BEQ
    a.op(&[0xc6, 0x02, 0x60]); // DEC $02; RTS
    a.label("read");
    if calls {
        a.op(&[0xa5, 0x03]); // LDA $03
        a.rel(0xf0, "entry"); // BEQ
        a.op(&[0xc6, 0x03]); // DEC $03
        a.rel(0xd0, "entry"); // BNE
        a.op(&[0xa5, 0x04, 0x85, 0x00, 0xa5, 0x05, 0x85, 0x01]); // position = return
        a.label("entry");
    }
    a.abs(0x20, "fetch"); // JSR
    a.op(&[0xc9, WAIT]); // CMP #
    a.rel(0xf0, "wait");
    a.op(&[0xc9, AGAIN]);
    a.rel(0xf0, "again");
    if calls {
        a.op(&[0xc9, CALL]);
        a.rel(0xf0, "call");
    }
    a.op(&[0xaa]); // TAX
    a.abs(0x20, "fetch");
    a.op(&[0x9d, 0x00, 0x40]); // STA $4000,X
    a.abs(0x4c, "read"); // JMP
    a.label("wait");
    a.abs(0x20, "fetch");
    a.op(&[0x38, 0xe9, 0x01, 0x85, 0x02, 0x60]); // SEC; SBC #1; STA $02; RTS
    a.label("again");
    a.abs(0x4c, "init");
    if calls {
        a.label("call");
        a.abs(0x20, "fetch");
        a.op(&[0x18, 0x69, 0x01, 0x85, 0x03]); // CLC; ADC #1; STA $03
        a.abs(0x20, "fetch");
        a.op(&[0x48]); // PHA
        a.abs(0x20, "fetch");
        a.op(&[0x48]);
        a.op(&[0xa5, 0x00, 0x85, 0x04, 0xa5, 0x01, 0x85, 0x05]); // return = position
        a.op(&[0x68, 0x85, 0x01, 0x68, 0x85, 0x00]); // PLA; STA $01; PLA; STA $00
        a.abs(0x4c, "read");
    }
    a.label("fetch");
    a.op(&[0xa0, 0x00, 0xb1, 0x00, 0xe6, 0x00]); // LDY #0; LDA ($00),Y; INC $00
    a.rel(0xd0, "same"); // BNE
    a.op(&[0xe6, 0x01]); // INC $01
    a.label("same");
    a.op(&[0xc9, 0x00, 0x60]); // CMP #0; RTS
                               // the cartridge only: start up, a plain colour on screen, one frame of music per vertical blank
    a.label("reset");
    a.op(&[0x78, 0xd8, 0xa2, 0xff, 0x9a]); // SEI; CLD; LDX #$FF; TXS
    a.op(&[0xa9, 0x00, 0x8d, 0x00, 0x20, 0x8d, 0x01, 0x20]); // PPU off
    a.op(&[0xa9, 0x40, 0x8d, 0x17, 0x40]); // no frame interrupt
    a.op(&[0x2c, 0x02, 0x20]); // BIT $2002
    a.label("blank1");
    a.op(&[0x2c, 0x02, 0x20]);
    a.rel(0x10, "blank1"); // BPL
    a.label("blank2");
    a.op(&[0x2c, 0x02, 0x20]);
    a.rel(0x10, "blank2");
    a.op(&[0xa9, 0x3f, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20]); // palette address
    a.op(&[0xa9, 0x14, 0x8d, 0x07, 0x20]); // background: pink
    a.op(&[0xa9, 0x3f, 0x8d, 0x06, 0x20, 0xa9, 0x00, 0x8d, 0x06, 0x20]); // and stay on it
    a.abs(0x20, "init");
    a.op(&[0xa9, 0x80, 0x8d, 0x00, 0x20]); // interrupt on vertical blank
    a.label("idle");
    a.abs(0x4c, "idle");
    a.label("nmi");
    a.abs(0x20, "play");
    a.label("irq");
    a.op(&[0x40]); // RTI
    a.label("data");
    a.op(data);
    a.resolve();
    a
}

fn nes_data(tune: &Tune, score: &Score) -> Result<Asm, String> {
    // as written if it fits; else packed, and as a last resort without the fine shaping
    for (shaped, calls) in [(true, false), (true, true), (false, true)] {
        let data = stream(&nes_frames(tune, score, shaped));
        let a = if calls { nes_program(&packed(&data, nes_program(&[], true).address("data")), true) } else { nes_program(&data, false) };
        if a.code.len() <= NES_ROOM {
            return Ok(a);
        }
    }
    Err("piece too long for a 32 KB NES program".into())
}

/// An iNES cartridge: mapper 0, 32 KB program, 8 KB of blank graphics.
pub fn nes_rom(tune: &Tune, score: &Score) -> Result<Vec<u8>, String> {
    let a = nes_data(tune, score)?;
    let mut prg = a.code.clone();
    prg.resize(NES_ROOM, 0xff);
    for label in ["nmi", "reset", "irq"] {
        prg.extend(a.address(label).to_le_bytes());
    }
    let mut out = b"NES\x1a\x02\x01\0\0\0\0\0\0\0\0\0\0".to_vec();
    out.extend(prg);
    out.resize(out.len() + 0x2000, 0);
    Ok(out)
}

/// 32 bytes of header text, always ending in a zero.
fn field(text: &str) -> [u8; 32] {
    let mut f = [0u8; 32];
    for (d, c) in f.iter_mut().take(31).zip(text.chars()) {
        *d = if c.is_ascii() && !c.is_control() { c as u8 } else { b'?' };
    }
    f
}

pub fn nsf(tune: &Tune, score: &Score) -> Result<Vec<u8>, String> {
    let a = nes_data(tune, score)?;
    let mut out = b"NESM\x1a\x01\x01\x01".to_vec();
    out.extend(0x8000u16.to_le_bytes()); // load
    out.extend(a.address("init").to_le_bytes());
    out.extend(a.address("play").to_le_bytes());
    out.extend(field(&tune.title));
    out.extend(field("ZeroAIComposer"));
    out.extend(field(""));
    out.extend(16639u16.to_le_bytes()); // NTSC: microseconds per frame
    out.extend([0; 8]); // no bank switching
    out.extend(19997u16.to_le_bytes()); // PAL
    out.extend([0; 6]);
    debug_assert_eq!(out.len(), 0x80);
    out.extend(&a.code);
    Ok(out)
}

// ------------------------------------------------------------- Game Boy ----

const GB_FPS: f32 = 59.7275;
/// Where the player sits in the ROM, and the load address of the GBS.
const GB_ORIGIN: u16 = 0x0400;
const GB_ROOM: usize = 0x8000 - GB_ORIGIN as usize;

/// The 11-bit frequency value; `base` is 131072 for the pulses, 65536 for the wave channel.
fn gb_period(midi: u8, base: f32) -> u16 {
    (2048.0 - base / hertz(midi)).round().clamp(0.0, 2047.0) as u16
}

/// Sound writes (register = low byte of $FFxx).
pub fn gb_frames(tune: &Tune, score: &Score) -> Frames {
    let clock = Clock { per: tune.sixteenth_secs() * GB_FPS, swing: tune.swing };
    let mut f: Frames = BTreeMap::new();
    let mut put = |at: u32, r: u8, v: u8| f.entry(at).or_default().push((r, v));
    for (r, v) in
        [(0x26, 0x80), (0x25, 0xff), (0x24, 0x77), (0x10, 0x00), (0x12, 0x00), (0x17, 0x00), (0x21, 0x00), (0x1a, 0x00), (0x1c, 0x00)]
    {
        put(0, r, v);
    }
    // a triangle in the wave memory, for the bass
    for (i, v) in [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32, 0x10].into_iter().enumerate() {
        put(0, 0x30 + i as u8, v);
    }
    let lead_duty = LEAD_DUTY[usize::from(tune.style) % LEAD_DUTY.len()];
    // (first register, duty, envelope, notes)
    for (base, duty, envelope, notes) in [(0x11u8, lead_duty, 0xc7u8, &score.lead), (0x16, 0, 0x73, &score.comp)] {
        for e in notes {
            let (a, b) = clock.span(e);
            let period = gb_period(fold(e.midi, 36, 108), 131_072.0);
            put(a, base, duty << 6);
            put(a, base + 1, envelope);
            put(a, base + 2, period as u8);
            put(a, base + 3, 0x80 | (period >> 8) as u8);
            put(b, base + 1, 0x00);
        }
    }
    for e in &score.bass {
        let (a, b) = clock.span(e);
        let period = gb_period(fold(e.midi, 24, 96), 65_536.0);
        for (r, v) in [(0x1a, 0x00), (0x1a, 0x80), (0x1c, 0x20), (0x1d, period as u8), (0x1e, 0x80 | (period >> 8) as u8)] {
            put(a, r, v);
        }
        put(b, 0x1c, 0x00);
    }
    for (step, drum) in loudest(&score.drums) {
        // (envelope, clock): the hardware lets them fade
        let (envelope, poly) = match drum {
            Drum::Kick => (0xe1, 0x70),
            Drum::Snare => (0xb2, 0x44),
            Drum::Hat => (0x61, 0x11),
            Drum::Crash => (0xa5, 0x33),
        };
        let a = clock.at(step);
        for (r, v) in [(0x20, 0x00), (0x21, envelope), (0x22, poly), (0x23, 0x80)] {
            put(a, r, v);
        }
    }
    let end = clock.at(score.steps);
    for r in [0x12, 0x17, 0x1c, 0x21] {
        put(end, r, 0x00);
    }
    f
}

/// The SM83 player at [`GB_ORIGIN`] followed by the stream.
fn gb_program(data: &[u8], calls: bool) -> Asm {
    // work RAM: $C000/$C001 position in the stream, $C002 frames left to wait; with calls, $C003 entries left of the
    // one under way (one more than that) and $C004/$C005 where to go back
    let mut a = Asm::new(GB_ORIGIN);
    a.label("init");
    a.low(0x3e, "data"); // LD A,<data
    a.op(&[0xea, 0x00, 0xc0]); // LD ($C000),A
    a.high(0x3e, "data");
    a.op(&[0xea, 0x01, 0xc0]);
    a.op(&[0xaf, 0xea, 0x02, 0xc0]); // XOR A; LD ($C002),A
    if calls {
        a.op(&[0xea, 0x03, 0xc0]); // LD ($C003),A
    }
    a.op(&[0x3e, 0x80, 0xe0, 0x26, 0xc9]); // sound on; RET
    a.label("play");
    a.op(&[0xfa, 0x02, 0xc0, 0xb7]); // LD A,($C002); OR A
    a.rel(0x28, "read"); // JR Z
    a.op(&[0x3d, 0xea, 0x02, 0xc0, 0xc9]); // DEC A; LD ($C002),A; RET
    a.label("read");
    a.op(&[0xfa, 0x00, 0xc0, 0x6f, 0xfa, 0x01, 0xc0, 0x67]); // HL = position
    a.label("next");
    if calls {
        a.op(&[0xfa, 0x03, 0xc0, 0xb7]); // LD A,($C003); OR A
        a.rel(0x28, "entry"); // JR Z
        a.op(&[0x3d, 0xea, 0x03, 0xc0]); // DEC A; LD ($C003),A
        a.rel(0x20, "entry"); // JR NZ
        a.op(&[0xfa, 0x04, 0xc0, 0x6f, 0xfa, 0x05, 0xc0, 0x67]); // HL = return
        a.label("entry");
    }
    a.op(&[0x2a, 0xfe, WAIT]); // LD A,(HL+); CP
    a.rel(0x28, "wait");
    a.op(&[0xfe, AGAIN]);
    a.rel(0x28, "again");
    if calls {
        a.op(&[0xfe, CALL]);
        a.rel(0x28, "call");
    }
    a.op(&[0x4f, 0x2a, 0xe2]); // LD C,A; LD A,(HL+); LD ($FF00+C),A
    a.rel(0x18, "next"); // JR
    a.label("wait");
    a.op(&[0x2a, 0x3d, 0xea, 0x02, 0xc0]); // LD A,(HL+); DEC A; LD ($C002),A
    a.op(&[0x7d, 0xea, 0x00, 0xc0, 0x7c, 0xea, 0x01, 0xc0, 0xc9]); // keep HL; RET
    a.label("again");
    a.abs(0xc3, "init"); // JP
    if calls {
        a.label("call");
        a.op(&[0x2a, 0x3c, 0xea, 0x03, 0xc0]); // LD A,(HL+); INC A; LD ($C003),A
        a.op(&[0x2a, 0x4f, 0x2a, 0x47]); // BC = where to
        a.op(&[0x7d, 0xea, 0x04, 0xc0, 0x7c, 0xea, 0x05, 0xc0]); // return = HL
        a.op(&[0x69, 0x60]); // HL = BC
        a.rel(0x18, "next");
    }
    // the cartridge only: one frame of music each time the screen reaches the vertical blank
    a.label("start");
    a.op(&[0xf3, 0x31, 0xfe, 0xff]); // DI; LD SP,$FFFE
    a.op(&[0x3e, 0xff, 0xe0, 0x47]); // a plain screen
    a.abs(0xcd, "init"); // CALL
    a.label("frame");
    a.op(&[0xf0, 0x44, 0xfe, 0x90]); // LDH A,(LY); CP 144
    a.rel(0x20, "frame"); // JR NZ
    a.abs(0xcd, "play");
    a.label("leave");
    a.op(&[0xf0, 0x44, 0xfe, 0x90]);
    a.rel(0x28, "leave");
    a.rel(0x18, "frame");
    a.label("data");
    a.op(data);
    a.resolve();
    a
}

fn gb_data(tune: &Tune, score: &Score) -> Result<Asm, String> {
    let data = stream(&gb_frames(tune, score));
    // as written if it fits, else packed. Checked before assembling: the assembler works with 16-bit addresses.
    let fits = |bytes: usize| bytes <= GB_ROOM - 128;
    if fits(data.len()) {
        return Ok(gb_program(&data, false));
    }
    let data = packed(&data, gb_program(&[], true).address("data"));
    if !fits(data.len()) {
        return Err("piece too long for a 32 KB Game Boy ROM".into());
    }
    Ok(gb_program(&data, true))
}

/// The bitmap every Game Boy cartridge carries at $104: the console refuses to start without it.
const GB_LOGO: [u8; 48] = [
    0xce, 0xed, 0x66, 0x66, 0xcc, 0x0d, 0x00, 0x0b, 0x03, 0x73, 0x00, 0x83, 0x00, 0x0c, 0x00, 0x0d, 0x00, 0x08, 0x11, 0x1f, 0x88, 0x89,
    0x00, 0x0e, 0xdc, 0xcc, 0x6e, 0xe6, 0xdd, 0xdd, 0xd9, 0x99, 0xbb, 0xbb, 0x67, 0x63, 0x6e, 0x0e, 0xec, 0xcc, 0xdd, 0xdc, 0x99, 0x9f,
    0xbb, 0xb9, 0x33, 0x3e,
];

/// A 32 KB cartridge without a memory controller.
pub fn gb_rom(tune: &Tune, score: &Score) -> Result<Vec<u8>, String> {
    let a = gb_data(tune, score)?;
    let mut rom = vec![0u8; 0x8000];
    let start = a.address("start").to_le_bytes();
    rom[0x100..0x104].copy_from_slice(&[0x00, 0xc3, start[0], start[1]]); // NOP; JP start
    rom[0x104..0x134].copy_from_slice(&GB_LOGO);
    rom[0x134..0x13f].copy_from_slice(b"ZEROAICOMPO");
    rom[0x14a] = 0x01; // not for Japan only
    rom[usize::from(GB_ORIGIN)..usize::from(GB_ORIGIN) + a.code.len()].copy_from_slice(&a.code);
    rom[0x14d] = rom[0x134..=0x14c].iter().fold(0u8, |x, b| x.wrapping_sub(*b).wrapping_sub(1));
    let sum = rom.iter().fold(0u16, |x, b| x.wrapping_add(u16::from(*b)));
    rom[0x14e..0x150].copy_from_slice(&sum.to_be_bytes());
    Ok(rom)
}

pub fn gbs(tune: &Tune, score: &Score) -> Result<Vec<u8>, String> {
    let a = gb_data(tune, score)?;
    let mut out = b"GBS\x01\x01\x01".to_vec();
    out.extend(GB_ORIGIN.to_le_bytes()); // load
    out.extend(a.address("init").to_le_bytes());
    out.extend(a.address("play").to_le_bytes());
    out.extend(0xfffeu16.to_le_bytes()); // stack
    out.extend([0, 0]); // no timer: once per vertical blank
    out.extend(field(&tune.title));
    out.extend(field("ZeroAIComposer"));
    out.extend(field(""));
    debug_assert_eq!(out.len(), 0x70);
    out.extend(&a.code);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrange::arrange;
    use crate::settings::Settings;
    use crate::song::compose;

    /// Reads a stream back into frames.
    fn read(data: &[u8]) -> (Frames, u32) {
        let (mut f, mut at, mut i) = (Frames::new(), 0, 0);
        loop {
            match data[i] {
                AGAIN => return (f, at),
                WAIT => at += u32::from(data[i + 1]),
                r => f.entry(at).or_default().push((r, data[i + 1])),
            }
            i += 2;
        }
    }

    #[test]
    fn a_packed_stream_says_the_same_and_the_longest_pieces_are_shorter_for_it() {
        let t = compose(&Settings { form: crate::music::Form::Epic, style: 8, ..Settings::default() }, 8);
        let s = arrange(&t);
        for frames in [nes_frames(&t, &s, true), gb_frames(&t, &s)] {
            let data = stream(&frames);
            let small = packed(&data, 0x8123);
            assert!(small.len() * 3 < data.len() * 2, "{} of {}", small.len(), data.len());
            // what a player reads, following the calls
            let (mut unpacked, mut at) = (Vec::new(), 0);
            while small[at] != AGAIN {
                if small[at] == CALL {
                    let from = usize::from(u16::from_le_bytes([small[at + 2], small[at + 3]]) - 0x8123);
                    let run = &small[from..from + 2 * usize::from(small[at + 1])];
                    assert!(run.chunks(2).all(|e| e[0] != CALL), "a call within a call");
                    unpacked.extend_from_slice(run);
                    at += 4;
                } else {
                    unpacked.extend_from_slice(&small[at..at + 2]);
                    at += 2;
                }
            }
            unpacked.push(AGAIN);
            assert_eq!(unpacked, data);
        }
    }

    #[test]
    fn the_stream_says_every_write_at_its_frame_and_no_register_looks_like_a_command() {
        let t = compose(&Settings { form: crate::music::Form::Long, ..Settings::default() }, 8);
        let s = arrange(&t);
        for frames in [nes_frames(&t, &s, true), gb_frames(&t, &s)] {
            assert!(frames.values().flatten().all(|(r, _)| *r < CALL));
            let last = *frames.keys().last().unwrap();
            let (back, end) = read(&stream(&frames));
            assert_eq!(back, frames);
            assert_eq!(end, last + BREATH);
            // the frames cover the piece: seconds at 60 Hz
            assert!((last as f32 / 60.0 - t.seconds()).abs() < 1.0);
        }
    }

    #[test]
    fn notes_have_the_right_periods() {
        // A4 = 440 Hz
        assert_eq!(nes_period(69, 16.0), 253);
        assert_eq!(nes_period(69, 32.0), 126);
        assert_eq!(gb_period(69, 131_072.0), 1750);
        assert_eq!((fold(20, 36, 108), fold(120, 36, 108)), (44, 108));
    }

    #[test]
    fn the_headers_are_well_formed() {
        let t = compose(&Settings::default(), 8);
        let s = arrange(&t);
        let nes = nes_rom(&t, &s).unwrap();
        assert_eq!((&nes[..4], nes.len()), (&b"NES\x1a"[..], 16 + 0x8000 + 0x2000));
        let gb = gb_rom(&t, &s).unwrap();
        assert_eq!(gb.len(), 0x8000);
        assert_eq!(gb[0x14d], gb[0x134..=0x14c].iter().fold(0u8, |x, b| x.wrapping_sub(*b).wrapping_sub(1)));
        let nsf = nsf(&t, &s).unwrap();
        assert_eq!((&nsf[..5], u16::from_le_bytes([nsf[8], nsf[9]])), (&b"NESM\x1a"[..], 0x8000));
        let gbs = gbs(&t, &s).unwrap();
        assert_eq!((&gbs[..3], &gbs[0x70..]), (&b"GBS"[..], &gb[0x400..0x400 + gbs.len() - 0x70]));
    }
}
