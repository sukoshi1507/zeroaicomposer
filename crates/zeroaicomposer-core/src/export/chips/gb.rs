// SPDX-License-Identifier: MIT
//! The Game Boy: its frames, its SM83 player, the ROM and the GBS.

use super::*;

// ------------------------------------------------------------- Game Boy ----
pub(super) const GB_FPS: f32 = 59.7275;

/// Where the player sits in the ROM, and the load address of the GBS.
pub(super) const GB_ORIGIN: u16 = 0x0400;

pub(super) const GB_ROOM: usize = 0x8000 - GB_ORIGIN as usize;

/// The 11-bit frequency value; `base` is 131072 for the pulses, 65536 for the wave channel.
pub(super) fn gb_period(midi: u8, base: f32) -> u16 {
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
pub(super) fn gb_program(data: &[u8], calls: bool) -> Asm {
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

pub(super) fn gb_data(tune: &Tune, score: &Score) -> Result<Asm, String> {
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
pub(super) const GB_LOGO: [u8; 48] = [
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
