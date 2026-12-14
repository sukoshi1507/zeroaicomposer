// SPDX-License-Identifier: MIT
//! From a composed piece to its road: intensity, stages, notes, blocks and gestures.

use super::*;

impl Track {
    /// The road of a composed piece, ridden at `level`.
    pub fn from_tune(tune: &Tune, level: Level) -> Track {
        Track::in_world(tune, level, Theme::of_style(tune.style))
    }

    /// The same, in another world than the one of its style.
    pub fn in_world(tune: &Tune, level: Level, theme: Theme) -> Track {
        let score = arrange(tune);
        let secs = |step: f32| tune.swung(step) * tune.sixteenth_secs();
        let length = tune.seconds();

        // how loud each bar is: mostly its place in the form, a little how busy the melody is
        let bars = (tune.length() / BAR as f32).ceil().max(1.0) as usize;
        let moods: Vec<Mood> = (0..bars)
            .map(|bar| {
                let (section, first, len) = section_at(tune.form, bar);
                mood(tune.form, section, first, bar.saturating_sub(first), len)
            })
            .collect();
        let loud: Vec<f32> = moods
            .iter()
            .enumerate()
            .map(|(bar, mood)| {
                let place = match mood {
                    Mood::Air => 0.2,
                    Mood::Rise => 0.35,
                    Mood::Theme => 0.5,
                    Mood::Lift => 0.75,
                    Mood::Break => 0.1,
                    Mood::Build => 0.35,
                    Mood::Peak => 1.0,
                    Mood::Ending => 0.3,
                };
                let busy = score.lead.iter().filter(|n| n.start as usize / BAR == bar).count();
                0.8 * place + 0.2 * (busy as f32 / 8.0).min(1.0)
            })
            .collect();
        let bar_secs = BAR as f32 * tune.sixteenth_secs();
        let mut stages: Vec<(f32, Stage)> = Vec::new();
        for (bar, mood) in moods.iter().enumerate() {
            let stage = match mood {
                _ if bar + 1 == bars => Stage::Finish,
                Mood::Air | Mood::Rise => Stage::Open,
                Mood::Theme => Stage::Cruise,
                Mood::Lift => Stage::Lift,
                Mood::Break => Stage::Tunnel,
                Mood::Build => Stage::Climb,
                Mood::Peak => Stage::Final,
                Mood::Ending => Stage::Finish,
            };
            if stages.last().is_none_or(|s| s.1 != stage) {
                stages.push((bar as f32 * bar_secs, stage));
            }
        }
        let flat = |t: f32| loud[((t.max(0.0) / bar_secs) as usize).min(bars - 1)];
        let samples = (length / STEP).ceil() as usize + 1;
        // smoothed over a bar, so that the road bends rather than breaks
        let energy =
            (0..samples).map(|i| (-5..=5).map(|k| flat(i as f32 * STEP + k as f32 * bar_secs / 10.0)).sum::<f32>() / 11.0).collect();

        // the strongest notes first: on the bar, on the beat, long; each keeps the others at a distance
        let mut ranked: Vec<(u32, f32, u8, f32)> = score
            .lead
            .iter()
            .map(|n| {
                let place = match n.start {
                    s if (s as usize).is_multiple_of(BAR) => 6,
                    s if s.is_multiple_of(4) => 4,
                    s if s.is_multiple_of(2) => 2,
                    _ => 0,
                };
                (place + u32::from(n.len >= 4), secs(n.start as f32), n.midi, secs((n.start + n.len) as f32) - secs(n.start as f32))
            })
            .collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
        let mut kept: Vec<(f32, u8, f32)> = Vec::new();
        for (_, at, midi, long) in ranked {
            let i = kept.partition_point(|k| k.0 < at);
            if (i == 0 || at - kept[i - 1].0 >= level.gap()) && kept.get(i).is_none_or(|next| next.0 - at >= level.gap()) {
                kept.insert(i, (at, midi, long));
            }
        }
        // they follow the line of the melody: up goes right, down goes left
        let (mut lane, mut pitch) = (1u8, None);
        let mut notes: Vec<Item> = Vec::new();
        for (k, &(at, midi, long)) in kept.iter().enumerate() {
            match pitch {
                Some(before) if midi > before => lane = (lane + 1).min(LANES - 1),
                Some(before) if midi < before => lane = lane.saturating_sub(1),
                _ => {}
            }
            pitch = Some(midi);
            // a ribbon leaves the time to go to the next note
            let room = kept.get(k + 1).map_or(length, |next| next.0) - MOVE;
            let hold = long.min(room - at).min(LONGEST);
            let hold = if theme.ribbons() && hold >= SHORTEST { hold } else { 0.0 };
            notes.push(Item { at, lane, thing: Thing::Note, hold, mark: Mark::Plain });
        }

        // what the world makes of some notes, bar by bar where the music plays
        let (gate_bars, ravine_bars, ring_bars) = [(4, 8, 8), (3, 6, 6), (2, 4, 4)][level as usize];
        let stage_at = |t: f32| stages[stages.partition_point(|s| s.0 <= t).saturating_sub(1)].1;
        let finals: Vec<f32> = stages.windows(2).filter(|w| w[0].1 == Stage::Climb && w[1].1 == Stage::Final).map(|w| w[1].0).collect();
        let mut ravines: Vec<(f32, f32)> = Vec::new();
        let (mut free, mut i) = (0, 0);
        while i < notes.len() {
            let at = notes[i].at;
            let bar = (at / bar_secs) as usize;
            let opens = i == 0 || ((notes[i - 1].at / bar_secs) as usize) < bar;
            if !opens || bar < free || at < CALM_START || flat(at) < 0.35 || matches!(stage_at(at), Stage::Tunnel | Stage::Finish) {
                i += 1;
                continue;
            }
            match theme {
                Theme::City => {
                    notes[i].mark = Mark::Gate;
                    free = bar + gate_bars;
                }
                Theme::Canyon => {
                    // the take-off is just before its first note, and after the one before
                    let from = i.checked_sub(1).map_or(at - 0.25, |j| (at - 0.25).max(notes[j].at + 0.02));
                    let to = from + FLIGHT;
                    let over = notes[i..].iter().take_while(|n| n.at < to).count();
                    let clear = ravines.last().is_none_or(|r| from - r.0 >= RAVINES_APART)
                        && finals.iter().all(|f| (from - f).abs() >= RAVINES_APART);
                    if over >= 2 && clear && to < length - 1.0 {
                        notes[i..i + over].iter_mut().for_each(|n| n.mark = Mark::Air);
                        ravines.push((from, to));
                        free = bar + ravine_bars;
                    }
                }
                Theme::Space => {
                    if i + SERIES <= notes.len() && notes[i + SERIES - 1].at - at < 2.0 * bar_secs {
                        for (k, n) in notes[i..i + SERIES].iter_mut().enumerate() {
                            n.mark = Mark::Ring { first: k == 0, last: k + 1 == SERIES };
                        }
                        free = bar + ring_bars;
                        i += SERIES - 1;
                    }
                }
                Theme::Ocean => {}
            }
            i += 1;
        }
        // nothing stands in a ravine or at its edges
        let void = |t: f32| ravines.iter().any(|r| t > r.0 - 0.3 && t < r.1 + 0.5);

        // blocks stand beside a note, off the lanes of that note and of its neighbours: following the notes is safe
        let (from, loud_bars, quiet_bars, each) = level.blocks(theme);
        let mut blocks: Vec<Item> = Vec::new();
        // the bar of the last block, how many it holds, and the first bar free after it
        let (mut held, mut count, mut free_from) = (usize::MAX, 0, 0);
        for (i, n) in notes.iter().enumerate() {
            let bar = (n.at / bar_secs) as usize;
            let force = flat(n.at);
            let room = if bar == held { count < each && blocks.last().is_none_or(|b| n.at - b.at >= BLOCK_GAP) } else { bar >= free_from };
            if !room || n.at < CALM_START || force < from || n.mark == Mark::Gate || void(n.at) {
                continue;
            }
            let near = [i.checked_sub(1).map(|j| notes[j].lane), Some(n.lane), notes.get(i + 1).map(|next| next.lane)];
            let open: Vec<u8> = (0..LANES).filter(|l| !near.contains(&Some(*l))).collect();
            if let Some(&beside) = open.get(bar % open.len().max(1)) {
                blocks.push(Item { at: n.at, lane: beside, thing: Thing::Block, hold: 0.0, mark: Mark::Plain });
                count = if bar == held { count + 1 } else { 1 };
                held = bar;
                free_from = bar + if force >= 0.65 { loud_bars } else { quiet_bars };
            }
        }

        let mut beats: Vec<(f32, Beat)> = if tune.band {
            score
                .drums
                .iter()
                .filter_map(|&(step, drum)| {
                    let beat = match drum {
                        Drum::Kick => Beat::Soft,
                        Drum::Snare => Beat::Strong,
                        Drum::Crash => Beat::Door,
                        Drum::Hat => return None,
                    };
                    Some((secs(step as f32), beat))
                })
                .collect()
        } else {
            Vec::new()
        };
        // without drums the bars still go by
        if beats.is_empty() {
            beats = (0..score.steps)
                .step_by(4)
                .map(|s| (secs(s as f32), if (s as usize).is_multiple_of(BAR) { Beat::Strong } else { Beat::Soft }))
                .collect();
        }
        beats.sort_by(|a, b| a.0.total_cmp(&b.0));

        notes.extend(blocks);
        Track { ravines, ..Track::new(theme, length, energy, notes, beats, stages) }
    }
}
