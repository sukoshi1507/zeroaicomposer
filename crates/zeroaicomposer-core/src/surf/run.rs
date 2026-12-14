// SPDX-License-Identifier: MIT
//! A ride in progress: steering, what is picked up and hit, and the score.

use super::*;

/// One ride along a track.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub lane: u8,
    /// Where the ship was at the last move, how fast it was going (lanes and lanes a second), and when that was.
    pub(super) from: f32,
    pub(super) speed: f32,
    pub(super) moved: f32,
    /// The first item not yet decided.
    pub(super) next: usize,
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
    /// Gates passed, notes caught in flight, series of rings completed.
    pub gates: u32,
    pub flown: u32,
    pub rolls: u32,
    /// Whether no ring of the series under way is missed, the series completed in a row, and when the last one was.
    pub(super) whole: bool,
    pub streak: u32,
    pub rolled_at: Option<f32>,
}

/// Notes in a row for each step of the multiplier, and its top.
pub(super) const LINKS: u32 = 8;

pub(super) const TOP: u32 = 5;

pub(super) const POINTS: u32 = 10;

pub(super) const FINE: u32 = 50;

impl Run {
    pub fn new(track: &Track) -> Run {
        Run {
            lane: 1,
            from: 1.0,
            speed: 0.0,
            moved: -1.0,
            next: 0,
            touched: vec![false; track.items.len()],
            score: 0,
            chain: 0,
            best_chain: 0,
            picked: 0,
            crashes: 0,
            picked_at: None,
            crashed_at: None,
            boosted_at: None,
            holding: None,
            ribbons: 0,
            ribbon_at: None,
            gates: 0,
            flown: 0,
            rolls: 0,
            whole: false,
            streak: 0,
            rolled_at: None,
        }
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
    pub(super) fn ride_ribbon(&mut self, track: &Track, secs: f32) {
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

    /// Into a block, or the wall of a gate.
    pub(super) fn crash(&mut self, secs: f32) {
        self.crashes += 1;
        self.chain = 0;
        self.score = self.score.saturating_sub(FINE);
        self.crashed_at = Some(secs);
    }

    /// Follows a series of rings, one ring `caught` or not.
    pub(super) fn ring(&mut self, mark: Mark, caught: bool, secs: f32) {
        let Mark::Ring { first, last } = mark else { return };
        self.whole = caught && (first || self.whole);
        if !self.whole {
            self.streak = 0;
        } else if last {
            self.rolls += 1;
            self.streak += 1;
            self.score += ROLL * self.streak.min(4) * self.multiplier();
            self.rolled_at = Some(secs);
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
                    self.crash(secs);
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
                    let worth = if item.mark == Mark::Air { AIR } else { 1 };
                    self.score += POINTS * worth * self.multiplier();
                    self.picked_at = Some(secs);
                    match item.mark {
                        Mark::Gate => {
                            self.gates += 1;
                            self.score += GATE * self.multiplier();
                        }
                        Mark::Air => self.flown += 1,
                        mark => self.ring(mark, true, secs),
                    }
                    if item.hold > 0.0 {
                        self.holding = Some((self.next, 0));
                        self.ride_ribbon(track, secs);
                    }
                }
                // there is still time to get there
                Thing::Note if secs < item.at + GRACE => break,
                Thing::Note => {
                    self.chain = 0;
                    if item.mark == Mark::Gate {
                        self.crash(secs);
                    }
                    self.ring(item.mark, false, secs);
                }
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
