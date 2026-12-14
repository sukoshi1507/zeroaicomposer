// SPDX-License-Identifier: MIT
//! Playing a piece through `pw-cat` or `aplay`, and keeping it as WAV. The sound itself is made by [`crate::synth`].

use std::io::{self, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use zerostack_cardputer3d::synth::RATE as SYNTH_RATE;

pub use crate::synth::render;

use crate::music::Tune;

pub const RATE: u32 = SYNTH_RATE;
/// Samples of silence and echo that follow a piece.
pub const TAIL: usize = SYNTH_RATE as usize / 3;

type Last = (Tune, u8, Arc<Vec<i16>>);

/// [`render`], remembering the last piece: keeping what has just been heard costs nothing more.
pub fn made(tune: &Tune, volume: u8) -> Arc<Vec<i16>> {
    static LAST: Mutex<Option<Last>> = Mutex::new(None);
    if let Some((_, _, pcm)) = LAST.lock().ok().as_deref().and_then(Option::as_ref).filter(|l| l.0 == *tune && l.1 == volume) {
        return pcm.clone();
    }
    let pcm = Arc::new(render(tune, volume));
    if let Ok(mut last) = LAST.lock() {
        *last = Some((tune.clone(), volume, pcm.clone()));
    }
    pcm
}

/// A WAV file holding `pcm` (16-bit mono at [`RATE`]).
pub fn wav(pcm: &[i16]) -> Vec<u8> {
    let data = pcm.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.extend(pcm.iter().flat_map(|s| s.to_le_bytes()));
    out
}

/// Sends the sound to `out`: once, or over and over while `repeat` holds at the end of a turn. The last third of a
/// second of `pcm` is the tail of its echoes: when it starts again, the tail rings over the beginning.
fn feed(out: &mut impl Write, pcm: &[i16], repeat: &AtomicBool) -> io::Result<()> {
    let bytes = |p: &[i16]| p.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<u8>>();
    let body = pcm.len().saturating_sub(TAIL);
    let (first, tail) = pcm.split_at(body);
    out.write_all(&bytes(first))?;
    if body > tail.len() && repeat.load(Ordering::Relaxed) {
        let mut turn = first.to_vec();
        turn.iter_mut().zip(tail).for_each(|(a, b)| *a = a.saturating_add(*b));
        let turn = bytes(&turn);
        while repeat.load(Ordering::Relaxed) {
            out.write_all(&turn)?;
        }
    }
    out.write_all(&bytes(tail))
}

/// A sound being played; dropping it stops it. Without a player program it is silent.
pub struct Playing {
    child: Option<Child>,
    repeat: Arc<AtomicBool>,
}

impl Playing {
    pub fn start(pcm: Arc<Vec<i16>>, repeat: bool) -> Playing {
        let rate = RATE.to_string();
        Self::through(
            &[
                ("pw-cat", &["--playback", "--raw", "--rate", &rate, "--channels", "1", "--format", "s16", "-"]),
                ("aplay", &["-q", "-t", "raw", "-f", "S16_LE", "-r", &rate, "-c", "1", "-D", "default"]),
            ],
            pcm,
            repeat,
        )
    }

    /// With the first of `players` that can be started.
    fn through(players: &[(&str, &[&str])], pcm: Arc<Vec<i16>>, repeat: bool) -> Playing {
        let mut child = players
            .iter()
            .find_map(|(c, a)| Command::new(c).args(*a).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok());
        let repeat = Arc::new(AtomicBool::new(repeat));
        if let Some(mut stdin) = child.as_mut().and_then(|c| c.stdin.take()) {
            // closing the pipe afterwards ends the player; a killed player ends the thread
            let repeat = repeat.clone();
            std::thread::spawn(move || {
                let _ = feed(&mut stdin, &pcm, &repeat);
            });
        }
        Playing { child, repeat }
    }

    /// No player program could be started: nothing is heard.
    pub fn is_silent(&self) -> bool {
        self.child.is_none()
    }

    /// Whether to start again at the end.
    pub fn repeat(&self, on: bool) {
        self.repeat.store(on, Ordering::Relaxed);
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.repeat(false);
        if let Some(c) = self.child.as_mut() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::{Form, Note, Timbre, Tune};

    fn tune() -> Tune {
        let n = |midi, start| Note { midi, start, len: 4.0 };
        let notes = vec![n(Some(72), 0.0), n(None, 4.0), n(Some(79), 8.0)];
        Tune {
            title: "t".into(),
            key: None,
            bpm: 150,
            notes,
            style: 0,
            form: Form::Short,
            band: false,
            timbre: Timbre::Bontempi,
            chords: Vec::new(),
            swing: 50,
        }
    }

    #[test]
    fn notes_sound_rests_do_not_and_the_volume_sets_the_peak() {
        let t = tune();
        let loud = render(&t, 4);
        let peak = |p: &[i16]| p.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        assert!((23_000..=24_000).contains(&peak(&loud)));
        assert!((5_000..=6_000).contains(&peak(&render(&t, 1))));
        let at = |s: f32| (s * RATE as f32) as usize;
        assert!(peak(&loud[at(0.05)..at(0.3)]) > 5_000);
        // inside the rest, only the echo of the first note (0.3 s after it)
        assert!(peak(&loud[at(0.75)..at(0.8)]) < 500);
        assert!(render(&Tune { notes: vec![], ..t }, 3).is_empty());
    }

    /// Lets `turns` writes through, then stops the repeating.
    struct Sink<'a>(Vec<u8>, usize, &'a AtomicBool);

    impl Write for Sink<'_> {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.extend_from_slice(b);
            self.1 = self.1.saturating_sub(1);
            if self.1 == 0 {
                self.2.store(false, Ordering::Relaxed);
            }
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_loop_is_seamless_and_ends_with_the_tail() {
        let mut pcm = vec![10i16; TAIL * 3];
        pcm[TAIL * 2..].fill(3);
        let flag = AtomicBool::new(false);
        let mut once = Sink(Vec::new(), 99, &flag);
        feed(&mut once, &pcm, &flag).unwrap();
        assert_eq!(once.0.len(), pcm.len() * 2);
        flag.store(true, Ordering::Relaxed);
        let mut thrice = Sink(Vec::new(), 3, &flag);
        feed(&mut thrice, &pcm, &flag).unwrap();
        let got: Vec<i16> = thrice.0.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect();
        assert_eq!(got.len(), 3 * TAIL * 2 + TAIL);
        assert_eq!((got[0], got[TAIL * 2], got[TAIL * 4], got[got.len() - 1]), (10, 13, 13, 3));
    }

    #[test]
    fn the_last_sound_made_is_remembered() {
        let t = tune();
        let first = made(&t, 2);
        assert_eq!(*first, render(&t, 2));
        assert_eq!(*made(&t, 2), *first);
        assert_ne!(*made(&t, 4), *first);
    }

    #[test]
    fn without_a_player_program_it_is_silent_and_says_so() {
        let none = Playing::through(&[("/nonexistent/player", &[])], Arc::new(vec![1; 100]), false);
        assert!(none.is_silent());
        let next = Playing::through(&[("/nonexistent/player", &[]), ("true", &[])], Arc::new(vec![1; 100]), false);
        assert!(!next.is_silent());
    }

    #[test]
    fn the_wav_header_says_what_follows() {
        let w = wav(&[1, -1, 2]);
        assert_eq!((&w[..4], &w[8..16], w.len()), (&b"RIFF"[..], &b"WAVEfmt "[..], 50));
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 6);
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), RATE);
    }
}
