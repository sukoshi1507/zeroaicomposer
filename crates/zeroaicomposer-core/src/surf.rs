// SPDX-License-Identifier: MIT
//! The surf: a piece becomes a road to ride, with its notes to pick up.
//!
//! A [`Track`] holds only instants, lanes, an intensity over time, the world it belongs to and the stages it goes
//! through, and the game knows nothing else: here it is made from a composed [`Tune`]; the analysis of a sound file could
//! fill the same.

use crate::arrange::{arrange, Drum};
use crate::conductor::{mood, Mood};
use crate::music::{Tune, BAR};
use crate::song::section_at;

pub const LANES: u8 = 3;
/// Seconds between two samples of the road.
const STEP: f32 = 0.1;
/// A note is still picked up by a move made this long after it.
pub const GRACE: f32 = 0.12;
/// No block before this.
const CALM_START: f32 = 2.0;
/// A ribbon lasts at least this long and at most that, and ends this long before the next note.
const SHORTEST: f32 = 0.45;
pub const LONGEST: f32 = 3.0;
const MOVE: f32 = 0.22;
/// A ribbon pays every so often while it is held.
const TICK: f32 = 0.2;
const HELD: u32 = 4;
/// How briskly the ship is drawn to its lane: most of the way in an eighth of a second, settled in a quarter.
const SPRING: f32 = 22.0;

/// The world of a ride: its scenery, the shape of its road and its own rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    City,
    Canyon,
    Ocean,
    Space,
}

pub const THEMES: [Theme; 4] = [Theme::City, Theme::Canyon, Theme::Ocean, Theme::Space];

impl Theme {
    /// Which world suits a style.
    pub fn of_style(style: u8) -> Theme {
        match style % 16 {
            // chiptune, phonk, hip-hop, techno
            0 | 5 | 6 | 9 => Theme::City,
            // blues, folk, rock, celtic
            1 | 3 | 14 | 15 => Theme::Canyon,
            // jazz, reggae, bossa, lo-fi
            7 | 10 | 11 | 13 => Theme::Ocean,
            // classical, game, synthwave, funk
            _ => Theme::Space,
        }
    }

    /// How fast its road goes by.
    fn pace(self) -> f32 {
        [1.12, 1.0, 0.9, 1.05][self as usize]
    }

    /// On the water, long notes are ribbons to stay on.
    pub fn ribbons(self) -> bool {
        self == Theme::Ocean
    }
}

/// A passage of the ride.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Open,
    Cruise,
    Lift,
    /// The music empties out.
    Tunnel,
    /// It gathers again: up to the great jump.
    Climb,
    /// Everything plays.
    Final,
    /// The last straight line.
    Finish,
}

/// How demanding a ride is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Level {
    Easy,
    #[default]
    Normal,
    Expert,
}

pub const LEVELS: [Level; 3] = [Level::Easy, Level::Normal, Level::Expert];

impl Level {
    /// The level `side` places away, staying within the three.
    pub fn turned(self, side: i32) -> Level {
        LEVELS[(self as i32 + side).clamp(0, LEVELS.len() as i32 - 1) as usize]
    }

    /// Two notes to pick up are never closer than this: a fast melody is ridden on its strongest notes.
    pub fn gap(self) -> f32 {
        [0.6, 0.36, 0.23][self as usize]
    }

    /// The loudness from which blocks stand, how many bars go from one to the next where it is loud and where it is
    /// not, and how many may share a bar.
    fn blocks(self, theme: Theme) -> (f32, usize, usize, u32) {
        let (from, loud, quiet, each) = [(0.6, 3, 4, 1), (0.4, 1, 2, 1), (0.2, 1, 1, 2)][self as usize];
        match theme {
            // the streets are crowded, the water is open
            Theme::City => (from - 0.05, loud, quiet, each),
            Theme::Ocean => (from, loud + 1, quiet + 1, each),
            Theme::Canyon | Theme::Space => (from, loud, quiet, each),
        }
    }
}

/// Two blocks of one bar are at least this far apart.
const BLOCK_GAP: f32 = 0.55;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    /// In the way: sorted before a note of the same instant.
    Block,
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Item {
    /// Seconds from the start of the sound.
    pub at: f32,
    /// 0 = left.
    pub lane: u8,
    pub thing: Thing,
    /// Seconds a note goes on as a ribbon to stay on; 0: it is picked up in passing.
    pub hold: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beat {
    Soft,
    Strong,
    /// A new part of the piece begins.
    Door,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub theme: Theme,
    /// When each passage begins, in order.
    pub stages: Vec<(f32, Stage)>,
    /// Seconds.
    pub length: f32,
    pub items: Vec<Item>,
    pub beats: Vec<(f32, Beat)>,
    /// Intensity (0 to 1) and distance travelled, every [`STEP`] seconds.
    energy: Vec<f32>,
    far: Vec<f32>,
}

/// Units of road per second.
fn speed(energy: f32) -> f32 {
    5.0 + 7.0 * energy
}

/// Value of `table` at the fractional index `i`.
fn between(table: &[f32], i: f32) -> f32 {
    let last = table.len() - 1;
    let i = i.clamp(0.0, last as f32);
    let below = (i as usize).min(last);
    let above = (below + 1).min(last);
    table[below] + (table[above] - table[below]) * (i - below as f32)
}

impl Track {
    /// A road from its intensity, sampled every [`STEP`] seconds: the louder, the faster.
    pub fn new(theme: Theme, length: f32, energy: Vec<f32>, mut items: Vec<Item>, beats: Vec<(f32, Beat)>, stages: Vec<(f32, Stage)>) -> Track {
        let energy = if energy.is_empty() { vec![0.5] } else { energy };
        let mut far = vec![0.0];
        for &e in &energy {
            far.push(far[far.len() - 1] + speed(e) * theme.pace() * STEP);
        }
        items.sort_by(|a, b| a.at.total_cmp(&b.at).then_with(|| (a.thing == Thing::Note).cmp(&(b.thing == Thing::Note))));
        Track { theme, stages, length, items, beats, energy, far }
    }

    pub fn energy(&self, secs: f32) -> f32 {
        between(&self.energy, secs / STEP)
    }

    /// The passage at `secs` and when it began.
    pub fn stage(&self, secs: f32) -> (Stage, f32) {
        let i = self.stages.partition_point(|s| s.0 <= secs);
        self.stages.get(i.saturating_sub(1)).map_or((Stage::Cruise, 0.0), |&(at, stage)| (stage, at))
    }

    pub fn ribbons(&self) -> usize {
        self.items.iter().filter(|i| i.hold > 0.0).count()
    }

    /// Units of road per second at `secs`.
    fn pace(&self, energy: f32) -> f32 {
        speed(energy) * self.theme.pace()
    }

    /// Units of road behind us at `secs`; before the start and past the end the road goes on.
    pub fn distance(&self, secs: f32) -> f32 {
        let end = (self.far.len() - 1) as f32 * STEP;
        if secs < 0.0 {
            secs * self.pace(self.energy[0])
        } else if secs > end {
            self.far[self.far.len() - 1] + (secs - end) * self.pace(self.energy[self.energy.len() - 1])
        } else {
            between(&self.far, secs / STEP)
        }
    }

    /// The instant `distance` units of road are behind: the reverse of [`Track::distance`].
    pub fn time_at(&self, distance: f32) -> f32 {
        let last = self.far.len() - 1;
        if distance < 0.0 {
            return distance / self.pace(self.energy[0]);
        }
        if distance > self.far[last] {
            return last as f32 * STEP + (distance - self.far[last]) / self.pace(self.energy[self.energy.len() - 1]);
        }
        let above = self.far.partition_point(|&f| f < distance).clamp(1, last);
        let (a, b) = (self.far[above - 1], self.far[above]);
        (above as f32 - 1.0 + ((distance - a) / (b - a).max(1e-3)).clamp(0.0, 1.0)) * STEP
    }

    pub fn notes(&self) -> usize {
        self.items.iter().filter(|i| i.thing == Thing::Note).count()
    }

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
        let energy = (0..samples).map(|i| (-5..=5).map(|k| flat(i as f32 * STEP + k as f32 * bar_secs / 10.0)).sum::<f32>() / 11.0).collect();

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
            notes.push(Item { at, lane, thing: Thing::Note, hold });
        }

        // blocks stand beside a note, off the lanes of that note and of its neighbours: following the notes is safe
        let (from, loud_bars, quiet_bars, each) = level.blocks(theme);
        let mut blocks: Vec<Item> = Vec::new();
        // the bar of the last block, how many it holds, and the first bar free after it
        let (mut held, mut count, mut free_from) = (usize::MAX, 0, 0);
        for (i, n) in notes.iter().enumerate() {
            let bar = (n.at / bar_secs) as usize;
            let force = flat(n.at);
            let room = if bar == held { count < each && blocks.last().is_none_or(|b| n.at - b.at >= BLOCK_GAP) } else { bar >= free_from };
            if !room || n.at < CALM_START || force < from {
                continue;
            }
            let near = [i.checked_sub(1).map(|j| notes[j].lane), Some(n.lane), notes.get(i + 1).map(|next| next.lane)];
            let open: Vec<u8> = (0..LANES).filter(|l| !near.contains(&Some(*l))).collect();
            if let Some(&beside) = open.get(bar % open.len().max(1)) {
                blocks.push(Item { at: n.at, lane: beside, thing: Thing::Block, hold: 0.0 });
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
            beats = (0..score.steps).step_by(4).map(|s| (secs(s as f32), if (s as usize).is_multiple_of(BAR) { Beat::Strong } else { Beat::Soft })).collect();
        }
        beats.sort_by(|a, b| a.0.total_cmp(&b.0));

        notes.extend(blocks);
        Track::new(theme, length, energy, notes, beats, stages)
    }
}

/// One ride along a track.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub lane: u8,
    /// Where the ship was at the last move, how fast it was going (lanes and lanes a second), and when that was.
    from: f32,
    speed: f32,
    moved: f32,
    /// The first item not yet decided.
    next: usize,
    /// Which items have been touched.
    pub touched: Vec<bool>,
    pub score: u32,
    pub chain: u32,
    pub best_chain: u32,
    pub picked: u32,
    pub crashes: u32,
    /// When the last note was picked up and the last block run into.
    pub picked_at: Option<f32>,
    pub crashed_at: Option<f32>,
    /// When the multiplier last went up.
    pub boosted_at: Option<f32>,
    /// The ribbon being ridden, and the times it has paid.
    pub holding: Option<(usize, u32)>,
    /// Ribbons ridden to their end, and when the last one was.
    pub ribbons: u32,
    pub ribbon_at: Option<f32>,
}

/// Notes in a row for each step of the multiplier, and its top.
const LINKS: u32 = 8;
const TOP: u32 = 5;
const POINTS: u32 = 10;
const FINE: u32 = 50;

impl Run {
    pub fn new(track: &Track) -> Run {
        Run { lane: 1, from: 1.0, speed: 0.0, moved: -1.0, next: 0, touched: vec![false; track.items.len()], score: 0, chain: 0, best_chain: 0, picked: 0, crashes: 0, picked_at: None, crashed_at: None, boosted_at: None, holding: None, ribbons: 0, ribbon_at: None }
    }

    /// Where the ship is seen across the lanes (0 = left) and how fast it crosses them, at `secs`. The game counts it in
    /// its new lane at once; the picture follows without a jolt, from wherever it was and however it was going.
    pub fn across(&self, secs: f32) -> (f32, f32) {
        let t = (secs - self.moved).max(0.0);
        let lane = f32::from(self.lane);
        let off = self.from - lane;
        let pull = self.speed + SPRING * off;
        let (left, fade) = (off + pull * t, (-SPRING * t).exp());
        (lane + left * fade, (pull - SPRING * left) * fade)
    }

    pub fn multiplier(&self) -> u32 {
        (1 + self.chain / LINKS).min(TOP)
    }

    /// Share of the notes picked up, in percent.
    pub fn share(&self, track: &Track) -> u32 {
        self.picked * 100 / (track.notes() as u32).max(1)
    }

    /// Pays the ribbon being ridden up to `secs`; leaving its lane loses the rest.
    fn ride_ribbon(&mut self, track: &Track, secs: f32) {
        let Some((i, paid)) = self.holding else { return };
        let item = track.items[i];
        let end = item.at + item.hold;
        let done = if item.lane == self.lane {
            let ticks = ((secs.min(end) - item.at).max(0.0) / TICK) as u32;
            self.score += ticks.saturating_sub(paid) * HELD * self.multiplier();
            self.holding = Some((i, ticks.max(paid)));
            secs >= end
        } else if end - secs <= GRACE {
            // gone just before the end: it counts
            true
        } else {
            self.holding = None;
            false
        };
        if done {
            self.holding = None;
            self.ribbons += 1;
            self.ribbon_at = Some(secs);
        }
    }

    /// Decides everything met up to `secs`, in the lane held since the last call.
    pub fn advance(&mut self, track: &Track, secs: f32) {
        self.ride_ribbon(track, secs);
        while let Some(item) = track.items.get(self.next).filter(|i| i.at <= secs) {
            let here = item.lane == self.lane;
            match item.thing {
                Thing::Block if here => {
                    self.touched[self.next] = true;
                    self.crashes += 1;
                    self.chain = 0;
                    self.score = self.score.saturating_sub(FINE);
                    self.crashed_at = Some(secs);
                }
                Thing::Block => {}
                Thing::Note if here => {
                    self.touched[self.next] = true;
                    self.picked += 1;
                    let before = self.multiplier();
                    self.chain += 1;
                    if self.multiplier() > before {
                        self.boosted_at = Some(secs);
                    }
                    self.best_chain = self.best_chain.max(self.chain);
                    self.score += POINTS * self.multiplier();
                    self.picked_at = Some(secs);
                    if item.hold > 0.0 {
                        self.holding = Some((self.next, 0));
                        self.ride_ribbon(track, secs);
                    }
                }
                // there is still time to get there
                Thing::Note if secs < item.at + GRACE => break,
                Thing::Note => self.chain = 0,
            }
            self.next += 1;
        }
    }

    /// One lane to the left (-1) or to the right (1), at `secs`.
    pub fn steer(&mut self, track: &Track, secs: f32, side: i32) {
        self.advance(track, secs);
        let lane = (i32::from(self.lane) + side).clamp(0, i32::from(LANES) - 1) as u8;
        if lane != self.lane {
            (self.from, self.speed) = self.across(secs);
            (self.lane, self.moved) = (lane, secs);
            self.advance(track, secs);
        }
    }
}

#[cfg(test)]
mod tests {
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
        assert!(blocks(&easy) < blocks(&normal) && blocks(&normal) < blocks(&expert), "{} {} {}", blocks(&easy), blocks(&normal), blocks(&expert));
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
        let note = |at, lane| Item { at, lane, thing: Thing::Note, hold: 0.0 };
        let track = Track::new(Theme::City, 5.0, vec![0.5; 50], vec![note(1.0, 1), note(2.0, 2), note(3.0, 0), Item { at: 3.0, lane: 2, thing: Thing::Block, hold: 0.0 }], vec![], vec![]);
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
        let ribbon = |at, hold| Item { at, lane: 1, thing: Thing::Note, hold };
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
            assert_eq!(order, [Stage::Open, Stage::Cruise, Stage::Lift, Stage::Tunnel, Stage::Climb, Stage::Final, Stage::Finish], "style {style}");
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
}
