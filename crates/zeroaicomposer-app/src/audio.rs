// SPDX-License-Identifier: MIT
//! Making what the app wants heard come out of the speaker.

use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use zeroaicomposer_core::sound;
use zeroaicomposer_ui::tune;
use zerostack_cardputer3d::player::Player;

use crate::app::Audio;

/// The sound now wanted, and where it is on its way to the speaker.
pub enum Playing {
    /// Being made, on a thread of its own so that the keys keep answering.
    Making(u32, Receiver<Arc<Vec<i16>>>),
    Tune(u32, sound::Playing), // held: dropping it stops it
    Demo(u32, #[allow(dead_code)] Player),
}

/// A melody that has just started.
pub struct Started {
    pub id: u32,
    /// No program could be found to play it.
    pub silent: bool,
}

/// Makes, starts or stops the sound so that it matches what the app wants heard.
pub fn follow(playing: &mut Option<Playing>, wanted: &Audio) -> Option<Started> {
    match *wanted {
        Audio::Silence => *playing = None,
        Audio::Tune { id, tune, volume, repeat } => match playing {
            Some(Playing::Tune(i, p)) if *i == id => p.repeat(repeat),
            Some(Playing::Making(i, made)) if *i == id => match made.try_recv() {
                Err(TryRecvError::Empty) => {}
                // a thread that failed leaves silence, and the screen goes on
                result => {
                    let started = sound::Playing::start(result.unwrap_or_default(), repeat);
                    let silent = started.is_silent();
                    *playing = Some(Playing::Tune(id, started));
                    return Some(Started { id, silent });
                }
            },
            _ => {
                *playing = None; // the old player goes first
                let (send, made) = channel();
                let tune = tune.clone();
                std::thread::spawn(move || {
                    let _ = send.send(sound::made(&tune, volume));
                });
                *playing = Some(Playing::Making(id, made));
            }
        },
        Audio::Demo { jumps, offset } => {
            if !matches!(playing, Some(Playing::Demo(j, _)) if *j == jumps) {
                *playing = None;
                *playing = Some(Playing::Demo(jumps, Player::lazy(tune::pcm, sound::RATE, offset)));
            }
        }
    }
    None
}
