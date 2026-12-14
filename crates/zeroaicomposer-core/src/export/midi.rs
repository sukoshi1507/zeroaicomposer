// SPDX-License-Identifier: MIT
//! Standard MIDI file, type 1: tempo, melody, accompaniment, bass and drums (channel 10). A text event at its start
//! holds the piece itself, so that the app opens its own files exactly as they were; this is how melodies are saved.

use crate::arrange::{Drum, Event, Score};
use crate::music::{chords_text, parse_chords, Note, Tune, ALL_STYLE_NAMES, FORMS, MAX_NOTES, STRAIGHT, TIMBRES};

const PER_QUARTER: u16 = 480;
const PER_SIXTEENTH: u32 = PER_QUARTER as u32 / 4;
/// General MIDI programs per style: melody, accompaniment, bass.
const PROGRAMS: [[u8; 3]; 16] = [
    [80, 81, 38],
    [22, 4, 32],
    [71, 6, 42],
    [73, 24, 32],
    [61, 81, 38],
    [112, 89, 39],
    [4, 89, 33],
    [11, 0, 32],
    [81, 90, 38],
    [87, 81, 39],
    [22, 27, 33],
    [24, 24, 32],
    [7, 28, 36],
    [4, 4, 33],
    [29, 30, 34],
    [75, 25, 32],
];

/// A variable-length quantity.
fn vlq(out: &mut Vec<u8>, v: u32) {
    let mut started = false;
    for shift in [21, 14, 7, 0] {
        let part = (v >> shift) as u8 & 0x7f;
        if started || part != 0 || shift == 0 {
            out.push(part | if shift == 0 { 0 } else { 0x80 });
            started = true;
        }
    }
}

/// A track chunk from events at absolute times; ties are kept in the order given, ends first.
fn track(mut events: Vec<(u32, u8, Vec<u8>)>) -> Vec<u8> {
    events.sort_by_key(|e| (e.0, e.1));
    let mut body = Vec::new();
    let mut now = 0;
    for (at, _, message) in events {
        vlq(&mut body, at - now);
        body.extend(message);
        now = at;
    }
    body.extend([0, 0xff, 0x2f, 0]);
    let mut out = b"MTrk".to_vec();
    out.extend((body.len() as u32).to_be_bytes());
    out.extend(body);
    out
}

fn name(text: &str) -> (u32, u8, Vec<u8>) {
    let text = &text.as_bytes()[..text.len().min(100)];
    let mut m = vec![0xff, 0x03, text.len() as u8];
    m.extend(text);
    (0, 0, m)
}

/// First line of the text event that holds a piece.
const MAGIC: &str = "ZeroAIComposer piece 1\n";

/// The piece as lines of `name value`. Notes follow each other: `pitch:sixteenths`, `-` for a rest.
fn describe(t: &Tune) -> String {
    let notes: Vec<String> =
        t.notes.iter().map(|n| format!("{}:{}", n.midi.map_or_else(|| "-".into(), |m| m.to_string()), n.len)).collect();
    format!(
        "{MAGIC}title {}\nkey {}\nbpm {}\nstyle {}\nform {}\nband {}\nsound {}\nswing {}\nchords {}\nnotes {}\n",
        t.title.replace(char::is_control, " "),
        t.key.map_or_else(|| "-".into(), |k| k.to_string()),
        t.bpm,
        t.style,
        t.form as u8,
        u8::from(t.band),
        t.timbre as u8,
        t.swing,
        chords_text(&t.chords),
        notes.join(" ")
    )
}

/// Reads back what [`describe`] wrote; anything out of range refuses the piece.
fn understand(text: &str) -> Option<Tune> {
    let text = text.strip_prefix(MAGIC)?;
    let field = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(' '));
    let number = |name: &str| field(name)?.parse::<u16>().ok();
    let mut at = 0.0;
    let mut notes = Vec::new();
    for word in field("notes")?.split_whitespace() {
        let (pitch, len) = word.split_once(':')?;
        let midi = if pitch == "-" { None } else { Some(pitch.parse::<u8>().ok().filter(|m| *m < 128)?) };
        let len = len.parse::<f32>().ok().filter(|l| *l > 0.0 && *l <= 64.0)?;
        if notes.len() >= MAX_NOTES {
            return None;
        }
        notes.push(Note { midi, start: at, len });
        at += len;
    }
    if notes.is_empty() {
        return None;
    }
    let chords = parse_chords(field("chords")?)?;
    Some(Tune {
        title: field("title")?.chars().filter(|c| !c.is_control()).take(32).collect(),
        key: field("key")?.parse::<u8>().ok().filter(|k| *k < 12),
        bpm: number("bpm").filter(|b| (20..=400).contains(b))?,
        notes,
        style: number("style").filter(|s| usize::from(*s) < ALL_STYLE_NAMES.len())? as u8,
        form: *FORMS.get(usize::from(number("form")?))?,
        band: number("band")? != 0,
        timbre: *TIMBRES.get(usize::from(number("sound")?))?,
        swing: number("swing").filter(|s| (u16::from(STRAIGHT)..=75).contains(s))? as u8,
        chords: if chords.len() <= MAX_NOTES { chords } else { return None },
    })
}

/// Reads a variable-length quantity from the front of `data`.
fn take_vlq(data: &mut &[u8]) -> Option<usize> {
    let mut v = 0;
    for _ in 0..4 {
        let (&byte, rest) = data.split_first()?;
        *data = rest;
        v = v << 7 | usize::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// The text event holding a piece among those that open a track.
fn piece_in(mut track: &[u8]) -> Option<Tune> {
    loop {
        take_vlq(&mut track)?;
        let [0xff, kind, rest @ ..] = track else { return None };
        let kind = *kind;
        track = rest;
        let len = take_vlq(&mut track)?;
        let (data, rest) = track.split_at_checked(len)?;
        track = rest;
        if kind == 0x01 {
            if let Some(tune) = std::str::from_utf8(data).ok().and_then(understand) {
                return Some(tune);
            }
        }
    }
}

/// The piece of a MIDI file this app wrote; `None` for any other file.
pub fn read(file: &[u8]) -> Option<Tune> {
    let mut chunks = file.strip_prefix(b"MThd")?;
    chunks = chunks.get(4 + usize::try_from(u32::from_be_bytes(chunks.get(..4)?.try_into().ok()?)).ok()?..)?;
    while chunks.len() >= 8 {
        let len = usize::try_from(u32::from_be_bytes(chunks[4..8].try_into().ok()?)).ok()?;
        let (body, rest) = chunks[8..].split_at_checked(len)?;
        if &chunks[..4] == b"MTrk" {
            if let Some(tune) = piece_in(body) {
                return Some(tune);
            }
        }
        chunks = rest;
    }
    None
}

fn part(label: &str, channel: u8, program: u8, velocity: u8, notes: &[Event], at: &dyn Fn(u32) -> u32) -> Vec<u8> {
    let mut events = vec![name(label), (0, 1, vec![0xc0 | channel, program])];
    for e in notes {
        events.push((at(e.start), 3, vec![0x90 | channel, e.midi.min(127), velocity]));
        events.push((at(e.start + e.len), 2, vec![0x80 | channel, e.midi.min(127), 0]));
    }
    track(events)
}

/// Notes of two parts on one channel: a key cannot be struck again while it is down, so the earlier note is cut short
/// where the same pitch comes back, and two that start together are one.
fn apart<'a>(notes: impl Iterator<Item = &'a Event>) -> Vec<Event> {
    let mut all: Vec<Event> = notes.copied().collect();
    all.sort_by_key(|e| (e.midi, e.start, std::cmp::Reverse(e.len)));
    all.dedup_by_key(|e| (e.midi, e.start));
    for i in 1..all.len() {
        if all[i - 1].midi == all[i].midi {
            all[i - 1].len = all[i - 1].len.min(all[i].start - all[i - 1].start);
        }
    }
    all.sort_by_key(|e| e.start);
    all
}

pub fn write(tune: &Tune, score: &Score) -> Vec<u8> {
    let tempo = 60_000_000 / u32::from(tune.bpm.max(1));
    let t = tempo.to_be_bytes();
    let piece = describe(tune);
    let mut text = vec![0xff, 0x01];
    vlq(&mut text, piece.len() as u32);
    text.extend(piece.as_bytes());
    let mut tracks = vec![track(vec![
        name(&tune.title),
        (0, 1, text),
        (0, 1, vec![0xff, 0x51, 3, t[1], t[2], t[3]]),
        (0, 1, vec![0xff, 0x58, 4, 4, 2, 24, 8]),
    ])];
    let at = |step: u32| (tune.swung(step as f32) * PER_SIXTEENTH as f32).round() as u32;
    let programs = PROGRAMS[usize::from(tune.style) % PROGRAMS.len()];
    tracks.push(part("Melody", 0, programs[0], 100, &score.lead, &at));
    if tune.band {
        tracks.push(part("Chords", 1, programs[1], 62, &score.comp, &at));
        tracks.push(part("Bass", 2, programs[2], 88, &score.bass, &at));
        if !score.pads.is_empty() {
            // program 89: a warm pad
            tracks.push(part("Pad", 3, 89, 48, &score.pads, &at));
        }
        if !score.sparks.is_empty() || !score.shine.is_empty() {
            // program 88: a bright, bell-like voice
            tracks.push(part("Sparkle", 4, 88, 58, &apart(score.sparks.iter().chain(&score.shine)), &at));
        }
        if !score.drums.is_empty() {
            let mut events = vec![name("Drums")];
            for &(step, drum) in &score.drums {
                let (note, velocity) = match drum {
                    Drum::Kick => (36, 110),
                    Drum::Snare => (38, 96),
                    Drum::Hat => (42, 64),
                    Drum::Crash => (49, 90),
                };
                events.push((at(step), 3, vec![0x99, note, velocity]));
                events.push((at(step) + PER_SIXTEENTH / 2, 2, vec![0x89, note, 0]));
            }
            tracks.push(track(events));
        }
    }
    let mut out = b"MThd\0\0\0\x06\0\x01".to_vec();
    out.extend((tracks.len() as u16).to_be_bytes());
    out.extend(PER_QUARTER.to_be_bytes());
    out.extend(tracks.concat());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrange::arrange;
    use crate::settings::Settings;
    use crate::song::compose;

    #[test]
    fn no_track_strikes_a_key_that_is_still_down() {
        for style in 0..16 {
            let settings = crate::settings::Settings { style, form: crate::music::Form::Long, ..Default::default() };
            for seed in [1, 2026, 31337] {
                let t = crate::song::compose(&settings, seed);
                let score = crate::arrange::arrange(&t);
                let both = apart(score.sparks.iter().chain(&score.shine));
                for (i, a) in both.iter().enumerate() {
                    assert!(
                        a.len > 0 && both[i + 1..].iter().all(|b| b.midi != a.midi || b.start >= a.start + a.len),
                        "style {style} {a:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_piece_is_read_back_from_its_file() {
        for style in 0..16 {
            for form in FORMS {
                let t = compose(
                    &Settings { style, form, sound: TIMBRES[usize::from(style) % 7], ..Settings::default() },
                    41 + u64::from(style),
                );
                assert_eq!(read(&write(&t, &arrange(&t))), Some(t));
            }
        }
    }

    #[test]
    fn other_files_and_damaged_ones_are_refused() {
        let t = compose(&Settings::default(), 1);
        let whole = write(&t, &arrange(&t));
        for cut in [0, 3, 8, 14, 20, 40, 200] {
            assert_eq!(read(&whole[..cut]), None, "{cut}");
        }
        assert_eq!(read(b"MThd\xff\xff\xff\xff"), None);
        assert_eq!(read(b"MThd\0\0\0\x06\0\x01\0\x01\x01\xe0MTrk\0\0\0\x04\0\xff\x2f\0"), None);
        for (from, to) in [("bpm ", "bpm 9999"), ("notes ", "notes 200:1 "), ("style ", "style 99")] {
            assert_eq!(understand(&describe(&t).replacen(from, to, 1)), None, "{to}");
        }
    }

    #[test]
    fn variable_length_quantities() {
        for (v, want) in [
            (0u32, vec![0u8]),
            (127, vec![127]),
            (128, vec![0x81, 0]),
            (480, vec![0x83, 0x60]),
            (0x0fff_ffff, vec![0xff, 0xff, 0xff, 0x7f]),
        ] {
            let mut o = Vec::new();
            vlq(&mut o, v);
            assert_eq!(o, want, "{v}");
        }
    }
}
