// SPDX-License-Identifier: MIT
//! The surf: a piece becomes a road to ride, with its notes to pick up.
//!
//! A [`Track`] holds only instants, lanes, an intensity over time, the world it belongs to and the stages it goes
//! through, and the game knows nothing else: here it is made from a composed [`Tune`]; the analysis of a sound file could
//! fill the same.

mod build;
mod run;
#[cfg(test)]
mod tests;

pub use run::Run;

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

/// Seconds over a ravine, and the least from one ravine to the next or to the great jump.
const FLIGHT: f32 = 1.4;

const RAVINES_APART: f32 = 8.0;

/// Rings in a series.
const SERIES: usize = 4;

/// What a gate passed adds, a note caught in flight is multiplied by, and a series of rings is worth (times the series
/// completed in a row, up to four).
const GATE: u32 = 30;

const AIR: u32 = 3;

const ROLL: u32 = 40;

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

/// What a world makes of some of its notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mark {
    #[default]
    Plain,
    /// City: the one open door of a gate; elsewhere is the wall.
    Gate,
    /// Canyon: over a ravine.
    Air,
    /// Space: a ring of a series.
    Ring { first: bool, last: bool },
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
    pub mark: Mark,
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
    /// Where the road is missing, from and to, in order.
    pub ravines: Vec<(f32, f32)>,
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
    /// A road from its intensity, sampled every `STEP` seconds: the louder, the faster.
    pub fn new(
        theme: Theme,
        length: f32,
        energy: Vec<f32>,
        mut items: Vec<Item>,
        beats: Vec<(f32, Beat)>,
        stages: Vec<(f32, Stage)>,
    ) -> Track {
        let energy = if energy.is_empty() { vec![0.5] } else { energy };
        let mut far = vec![0.0];
        for &e in &energy {
            far.push(far[far.len() - 1] + speed(e) * theme.pace() * STEP);
        }
        items.sort_by(|a, b| a.at.total_cmp(&b.at).then_with(|| (a.thing == Thing::Note).cmp(&(b.thing == Thing::Note))));
        Track { theme, stages, ravines: Vec::new(), length, items, beats, energy, far }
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

    pub fn gates(&self) -> usize {
        self.items.iter().filter(|i| i.mark == Mark::Gate).count()
    }

    pub fn flying(&self) -> usize {
        self.items.iter().filter(|i| i.mark == Mark::Air).count()
    }

    pub fn series(&self) -> usize {
        self.items.iter().filter(|i| matches!(i.mark, Mark::Ring { last: true, .. })).count()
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
}
