// SPDX-License-Identifier: MIT
//! Pieces of our network as `.piece` files, to listen to (`--example pieces`) and to compare with the teacher
//! (`training/compare.py`): `cargo run --release --example ours -- FOLDER [PER_STYLE] [TEMPERATURE] [chosen]`; with `chosen`, each is the best
//! of several, as the app keeps them.

use zeroaicomposer_core::choose;
use zeroaicomposer_core::music::{chords_text, ALL_STYLE_NAMES};
use zeroaicomposer_core::network::{compose, Order, STYLE_COUNT};

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| "ours".into()));
    let count: u32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(1);
    let temperature: f32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(0.95);
    let chosen = args.next().as_deref() == Some("chosen");
    std::fs::create_dir_all(&dir)?;
    for (style, name) in ALL_STYLE_NAMES.iter().enumerate().take(STYLE_COUNT) {
        for n in 1..=count {
            let seed = n * 7919 + style as u32;
            let order = Order { style, blend: None, temperature, seed, mode: None };
            let p = if chosen { choose::compose(&order) } else { compose(&order) };
            let notes: Vec<String> = p
                .sections
                .concat()
                .iter()
                .map(|(pitch, len)| format!("{}:{len}", pitch.map_or_else(|| "-".into(), |p| p.to_string())))
                .collect();
            let text = format!(
                "style {style}\nbpm {}\nswing {}\nkey {}\nchords {}\nnotes {}\n",
                p.bpm,
                p.swing,
                seed % 12,
                chords_text(&p.chords),
                notes.join(" ")
            );
            let file = format!("{style:02}_{}_{n}.piece", name.to_lowercase().replace('-', ""));
            std::fs::write(dir.join(file), text)?;
        }
    }
    Ok(())
}
