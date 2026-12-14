// SPDX-License-Identifier: MIT
//! Tests of this module.

use super::*;
use crate::music::{Form, FORMS};
use crate::settings::Settings;
use crate::song::compose;

/// Rides to the lane of each note as soon as the one before is behind.
fn perfect(track: &Track) -> Run {
    let mut run = Run::new(track);
    let mut free = 0.0;
    for n in track.items.iter().filter(|i| i.thing == Thing::Note) {
        while run.lane != n.lane {
            run.steer(track, free, if n.lane > run.lane { 1 } else { -1 });
        }
        run.advance(track, n.at);
        free = n.at + n.hold + 0.01;
    }
    run.advance(track, track.length + 1.0);
    run
}

#[test]
fn every_note_can_be_picked_up_without_touching_a_block() {
    let mut blocks = 0;
    for style in 0..16 {
        for (form, level) in FORMS.into_iter().flat_map(|f| LEVELS.map(|l| (f, l))) {
            let tune = compose(&Settings { style, form, ..Settings::default() }, 11);
            let track = Track::from_tune(&tune, level);
            assert!(track.notes() > 0 && !track.beats.is_empty(), "style {style}");
            assert!(track.items.windows(2).all(|w| w[0].at <= w[1].at));
            assert!(track.items.iter().all(|i| i.lane < LANES && i.at < track.length));
            let run = perfect(&track);
            assert_eq!((run.picked as usize, run.crashes, run.share(&track)), (track.notes(), 0, 100), "style {style} {form:?}");
            assert_eq!(run.best_chain as usize, track.notes());
            assert_eq!(
                (run.gates as usize, run.flown as usize, run.rolls as usize, run.ribbons as usize),
                (track.gates(), track.flying(), track.series(), track.ribbons()),
                "style {style} {form:?}"
            );
            blocks += track.items.len() - track.notes();
        }
    }
    assert!(blocks > 100, "only {blocks} blocks in all");
}

#[test]
fn a_harder_level_brings_more_notes_and_more_blocks() {
    let tune = compose(&Settings { style: 0, form: Form::Long, ..Settings::default() }, 5);
    let [easy, normal, expert] = LEVELS.map(|l| Track::from_tune(&tune, l));
    let blocks = |t: &Track| t.items.len() - t.notes();
    assert!(easy.notes() < normal.notes() && normal.notes() < expert.notes());
    assert!(
        blocks(&easy) < blocks(&normal) && blocks(&normal) < blocks(&expert),
        "{} {} {}",
        blocks(&easy),
        blocks(&normal),
        blocks(&expert)
    );
    for (track, level) in [(&easy, Level::Easy), (&expert, Level::Expert)] {
        let notes: Vec<f32> = track.items.iter().filter(|i| i.thing == Thing::Note).map(|i| i.at).collect();
        assert!(notes.windows(2).all(|w| w[1] - w[0] >= level.gap() - 1e-3));
    }
    assert_eq!((Level::Easy.turned(-1), Level::Easy.turned(1), Level::Expert.turned(1)), (Level::Easy, Level::Normal, Level::Expert));
    // eight notes in a row raise the multiplier
    let mut run = Run::new(&normal);
    run.chain = 7;
    let first = *normal.items.iter().find(|i| i.thing == Thing::Note).unwrap();
    run.lane = first.lane;
    run.advance(&normal, first.at);
    assert_eq!((run.multiplier(), run.boosted_at), (2, Some(first.at)));
}

#[test]
fn the_road_runs_faster_when_loud_and_leaves_time_between_notes() {
    let tune = compose(&Settings { style: 8, form: Form::Long, ..Settings::default() }, 3);
    let track = Track::from_tune(&tune, Level::Normal);
    let bar = BAR as f32 * tune.sixteenth_secs();
    // the introduction against the last theme
    let (calm, loud) = (1.5 * bar, 32.0 * bar);
    assert!(track.energy(calm) < 0.45 && track.energy(loud) > 0.7);
    for t in [0.0, calm, loud, tune.seconds() + 2.0] {
        assert!((track.time_at(track.distance(t)) - t).abs() < 0.02, "{t}");
    }
    let notes: Vec<f32> = track.items.iter().filter(|i| i.thing == Thing::Note).map(|i| i.at).collect();
    assert!(notes.windows(2).all(|w| w[1] - w[0] >= Level::Normal.gap() - 1e-3));
    assert!(track.distance(loud + 1.0) - track.distance(loud) > 1.4 * (track.distance(calm + 1.0) - track.distance(calm)));
    assert!(track.distance(-1.0) < 0.0 && track.distance(track.length + 9.0) > track.distance(track.length + 8.0));
}

#[test]
fn a_late_move_still_counts_and_a_block_costs() {
    let note = |at, lane| Item { at, lane, thing: Thing::Note, hold: 0.0, mark: Mark::Plain };
    let track = Track::new(
        Theme::City,
        5.0,
        vec![0.5; 50],
        vec![note(1.0, 1), note(2.0, 2), note(3.0, 0), Item { at: 3.0, lane: 2, thing: Thing::Block, hold: 0.0, mark: Mark::Plain }],
        vec![],
        vec![],
    );
    let mut run = Run::new(&track);
    run.advance(&track, 1.02);
    assert_eq!((run.picked, run.score), (1, 10));
    run.advance(&track, 2.02); // not there yet
    run.steer(&track, 2.09, 1);
    assert_eq!((run.picked, run.chain), (2, 2));
    run.advance(&track, 3.2); // stayed on the right: into the block, past the note
    assert_eq!((run.crashes, run.chain, run.best_chain, run.score, run.picked), (1, 0, 2, 0, 2));
    run.steer(&track, 3.3, 1); // already against the edge
    assert_eq!(run.lane, 2);
}

#[test]
fn a_ribbon_pays_while_it_is_held_and_leaving_it_loses_the_rest() {
    let ribbon = |at, hold| Item { at, lane: 1, thing: Thing::Note, hold, mark: Mark::Plain };
    let track = Track::new(Theme::Ocean, 9.0, vec![0.5; 90], vec![ribbon(1.0, 1.0), ribbon(3.0, 1.0), ribbon(5.0, 1.0)], vec![], vec![]);
    let mut run = Run::new(&track);
    for f in 0..=60 {
        run.advance(&track, f as f32 / 30.0);
    }
    // the note, then five payments
    assert_eq!((run.score, run.ribbons, run.holding), (10 + 5 * HELD, 1, None));
    run.advance(&track, 3.0);
    run.steer(&track, 3.5, 1);
    run.advance(&track, 4.5);
    assert_eq!((run.score, run.ribbons, run.chain), (40 + 2 * HELD, 1, 2));
    // back in time, and gone a moment before the end
    run.steer(&track, 4.6, -1);
    run.advance(&track, 5.0);
    run.steer(&track, 5.95, -1);
    assert_eq!((run.ribbons, run.holding), (2, None));
}

#[test]
fn the_water_has_ribbons_and_a_long_piece_goes_through_its_stages() {
    let mut ribbons = 0;
    for style in 0..16 {
        let tune = compose(&Settings { style, form: Form::Long, ..Settings::default() }, 11);
        let track = Track::from_tune(&tune, Level::Normal);
        if track.theme.ribbons() {
            assert!(track.ribbons() > 0, "style {style}");
            ribbons += track.ribbons();
        } else {
            assert_eq!(track.ribbons(), 0);
        }
        let end = |i: &Item| i.at + i.hold;
        let notes: Vec<&Item> = track.items.iter().filter(|i| i.thing == Thing::Note).collect();
        assert!(notes.windows(2).all(|w| w[0].hold == 0.0 || w[1].at - end(w[0]) >= MOVE - 1e-3));
        let order: Vec<Stage> = track.stages.iter().map(|s| s.1).collect();
        assert_eq!(
            order,
            [Stage::Open, Stage::Cruise, Stage::Lift, Stage::Tunnel, Stage::Climb, Stage::Final, Stage::Finish],
            "style {style}"
        );
        assert_eq!(track.stage(0.0).0, Stage::Open);
        assert_eq!(track.stage(track.length + 1.0).0, Stage::Finish);
    }
    assert!(ribbons >= 40, "only {ribbons} ribbons in four pieces");
}

#[test]
fn the_ship_crosses_the_lanes_without_a_jolt() {
    let track = Track::new(Theme::City, 5.0, vec![0.5; 50], vec![], vec![], vec![]);
    let mut run = Run::new(&track);
    assert_eq!(run.across(0.0).0.round(), 1.0);
    let mut before = 1.0;
    let mut far: f32 = 0.0;
    for f in 0..60 {
        let secs = 1.0 + f as f32 / 30.0;
        // right, then back across before it has arrived
        if f == 1 {
            run.steer(&track, secs, 1);
        }
        if f == 3 || f == 6 {
            run.steer(&track, secs, -1);
        }
        let at = run.across(secs).0;
        far = far.max((at - before).abs());
        assert!((-0.15..=2.15).contains(&at), "{at}");
        before = at;
    }
    assert!(far < 0.4, "a step of {far} lane between two pictures");
    assert!(before.abs() < 0.01 && run.lane == 0);
}

#[test]
fn each_world_has_a_gesture_of_its_own() {
    for style in 0..16 {
        let tune = compose(&Settings { style, form: Form::Long, ..Settings::default() }, 11);
        for theme in THEMES {
            let [easy, _, expert] = LEVELS.map(|l| Track::in_world(&tune, l, theme));
            for t in [&easy, &expert] {
                let had = [t.gates(), t.flying(), t.ribbons(), t.series()];
                for (k, n) in had.into_iter().enumerate() {
                    assert_eq!(n > 0, k == theme as usize, "style {style} {theme:?}: {had:?}");
                }
                assert_eq!(t.ravines.is_empty(), theme != Theme::Canyon);
                assert!(t.ravines.windows(2).all(|w| w[1].0 - w[0].0 >= RAVINES_APART));
                for i in &t.items {
                    let over = t.ravines.iter().any(|r| i.at >= r.0 && i.at < r.1);
                    assert_eq!(i.mark == Mark::Air, over && i.thing == Thing::Note);
                    assert!(!(over && i.thing == Thing::Block));
                }
            }
            assert!(expert.gates() >= easy.gates() && expert.ravines.len() >= easy.ravines.len() && expert.series() >= easy.series());
        }
    }
}

#[test]
fn gates_ravines_and_rings_pay_or_cost() {
    let note = |at, mark| Item { at, lane: 1, thing: Thing::Note, hold: 0.0, mark };
    let ring = |at, k| note(at, Mark::Ring { first: k == 0, last: k == 1 });
    let items = vec![
        note(1.0, Mark::Gate),
        note(2.0, Mark::Air),
        ring(3.0, 0),
        ring(4.0, 1),
        ring(5.0, 0),
        ring(6.0, 1),
        ring(7.0, 0),
        ring(8.0, 1),
        note(9.0, Mark::Gate),
    ];
    let track = Track::new(Theme::City, 10.0, vec![0.5; 100], items, vec![], vec![]);
    let mut run = Run::new(&track);
    run.advance(&track, 1.0);
    assert_eq!((run.score, run.gates), (10 + GATE, 1));
    run.advance(&track, 2.0);
    assert_eq!((run.score, run.flown), (40 + AIR * 10, 1));
    run.advance(&track, 4.0);
    assert_eq!((run.score, run.rolls, run.streak, run.rolled_at), (90 + ROLL, 1, 1, Some(4.0)));
    run.advance(&track, 6.0);
    assert_eq!((run.rolls, run.streak, run.score), (2, 2, 150 + 2 * ROLL));
    // a ring missed ends the streak, even if the last one is caught
    run.steer(&track, 6.5, 1);
    run.advance(&track, 7.2);
    run.steer(&track, 7.5, -1);
    run.advance(&track, 8.0);
    assert_eq!((run.rolls, run.streak, run.crashes), (2, 0, 0));
    run.steer(&track, 8.5, -1);
    run.advance(&track, 9.5);
    assert_eq!((run.gates, run.crashes, run.chain), (1, 1, 0));
}
