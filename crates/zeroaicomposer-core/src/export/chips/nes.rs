// SPDX-License-Identifier: MIT
//! The NES: its frames, its 6502 player, the ROM and the NSF.

use super::*;

// ------------------------------------------------------------------ NES ----
pub(super) const NES_CPU: f32 = 1_789_773.0;

pub(super) const NES_FPS: f32 = 60.0988;

pub(super) fn nes_period(midi: u8, divider: f32) -> u16 {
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
pub(super) const NES_ROOM: usize = 0x8000 - 6;

/// The 6502 player at $8000 followed by the stream; the assembler gives the entry points.
pub(super) fn nes_program(data: &[u8], calls: bool) -> Asm {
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

pub(super) fn nes_data(tune: &Tune, score: &Score) -> Result<Asm, String> {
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
