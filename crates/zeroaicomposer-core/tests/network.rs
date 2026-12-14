// SPDX-License-Identifier: MIT
//! The Rust network against the same steps worked out by PyTorch in `training/export.py`.

use zeroaicomposer_core::music::BAR;
use zeroaicomposer_core::network::{compose, Brain, Order, INPUT_COUNT, PIECE_BARS, STYLE_COUNT};

#[test]
fn the_scores_are_those_of_pytorch() {
    let text = include_str!("network.txt");
    let mut checked = 0;
    for piece in text.split("piece\n").filter(|p| !p.is_empty()) {
        let mut brain = Brain::default();
        for (i, line) in piece.lines().enumerate() {
            let mut part = line.split('|');
            let ints: Vec<usize> = part.next().unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect();
            let mut floats = || part.next().unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect::<Vec<f32>>();
            let (pitch, length) = (floats(), floats());
            let inputs: [usize; INPUT_COUNT] = ints[..INPUT_COUNT].try_into().unwrap();
            let got = brain.listen(&inputs, &[(inputs[5], 1.0)]);
            let lengths = brain.lengths(ints[INPUT_COUNT]);
            for (got, want) in got.iter().zip(&pitch).chain(lengths.iter().zip(&length)) {
                assert!((got - want).abs() < 2e-2, "line {i}: {got} for {want}");
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 120);
}

#[test]
fn every_style_writes_whole_bars_repeats_a_and_comes_home() {
    for style in 0..STYLE_COUNT {
        for seed in 1..6 {
            let order = Order { style, blend: (seed == 5).then_some(((style + 3) % STYLE_COUNT, 0.4)), temperature: 1.0, seed, mode: None };
            let p = compose(&order);
            assert_eq!(p, compose(&order), "the same seed, the same piece");
            assert_eq!(p.chords.len(), PIECE_BARS);
            assert!((60..=200).contains(&p.bpm), "{}", p.bpm);
            for section in &p.sections {
                let mut at = 0;
                for &(_, len) in section {
                    assert!(at % BAR + usize::from(len) <= BAR, "a note crosses a bar line");
                    at += usize::from(len);
                }
                assert_eq!(at, 8 * BAR);
                assert!(section.iter().filter(|n| n.0.is_some()).count() >= 6, "style {style} seed {seed} is nearly silent");
            }
            let six = |s: usize| {
                let mut at = 0;
                p.sections[s]
                    .iter()
                    .copied()
                    .take_while(|n| {
                        at += usize::from(n.1);
                        at <= 6 * BAR
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(six(0), six(1));
            assert_eq!(six(0), six(3));
            for s in [1, 3] {
                assert_eq!(p.sections[s].iter().rev().find_map(|n| n.0).map(|n| n.rem_euclid(12)), Some(0));
            }
        }
    }
}
