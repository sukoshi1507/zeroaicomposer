// SPDX-License-Identifier: MIT
//! Everything of ZeroAIComposer that draws nothing: the network that writes the melodies,
//! the melodies and their files, the settings, the keyboard and the screenshots.

pub mod arrange;
pub mod choose;
pub mod colour;
pub mod conductor;
pub mod dice;
pub mod emu;
pub mod export;
pub mod input;
pub mod library;
pub mod music;
pub mod network;
// written by training/export.py, and left as it writes it
#[rustfmt::skip]
mod network_data;
pub mod scores;
pub mod screenshot;
pub mod settings;
pub mod song;
pub mod sound;
pub mod surf;
pub mod synth;
