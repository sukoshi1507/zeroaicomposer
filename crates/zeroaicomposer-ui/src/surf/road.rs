// SPDX-License-Identifier: MIT
//! The shape of the road: how each world lays it out, its jumps and ravines, and the place of the camera on it.

use super::*;

#[derive(Debug, Clone, Copy)]
pub(super) struct Section {
    pub(super) at: P3,
    pub(super) yaw: f32,
    pub(super) slope: f32,
    pub(super) bank: f32,
    /// Level of the ground under it.
    pub(super) floor: f32,
}

/// A place on the track: where, and its three directions.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pose {
    pub at: P3,
    pub(super) ahead: P3,
    pub right: P3,
    pub(super) up: P3,
    pub yaw: f32,
    pub(super) bank: f32,
    pub floor: f32,
}

impl Pose {
    /// `x` to the right of the middle, `h` above, `z` further on.
    pub fn placed(&self, x: f32, h: f32, z: f32) -> P3 {
        self.at.plus(self.right, x).plus(self.up, h).plus(self.ahead, z)
    }

    /// The same place, `h` higher.
    pub(super) fn raised(self, h: f32) -> Pose {
        Pose { at: self.at.plus(self.up, h), ..self }
    }
}

/// How a world lays out its road.
pub(super) struct Shape {
    /// Strength of the turns, units each is held for (at least, and up to that much more), share of straights, and how
    /// fast a turn takes.
    pub(super) turn: f32,
    pub(super) held: (i32, f32),
    pub(super) straight: f32,
    pub(super) ease: f32,
    /// How much it leans into them.
    pub(super) bank: f32,
    /// How much the music raises and drops it, and its own swell: height and pace.
    pub(super) relief: f32,
    pub(super) swell: (f32, f32),
    /// Crests: the least between two jumps, the climb that makes one, units flown over and how high.
    pub(super) apart: usize,
    pub(super) climb: f32,
    pub(super) leap: f32,
    pub(super) high: f32,
}

pub(super) fn shape(theme: Theme) -> Shape {
    match theme {
        // sharp corners between straights, flat streets
        Theme::City => Shape {
            turn: 1.35,
            held: (10, 12.0),
            straight: 0.3,
            ease: 0.28,
            bank: 9.0,
            relief: 0.7,
            swell: (0.14, 0.12),
            apart: 60,
            climb: 0.08,
            leap: 8.0,
            high: 1.2,
        },
        // great climbs and drops, and many jumps
        Theme::Canyon => Shape {
            turn: 1.0,
            held: (16, 20.0),
            straight: 0.12,
            ease: 0.16,
            bank: 11.0,
            relief: 1.35,
            swell: (0.3, 0.12),
            apart: APART,
            climb: 0.08,
            leap: 12.0,
            high: 2.3,
        },
        // long curves and a regular swell
        Theme::Ocean => Shape {
            turn: 0.75,
            held: (26, 20.0),
            straight: 0.05,
            ease: 0.09,
            bank: 13.0,
            relief: 0.7,
            swell: (0.27, 0.21),
            apart: 55,
            climb: 0.09,
            leap: 10.0,
            high: 1.5,
        },
        // wide sweeps, leaning far over
        Theme::Space => Shape {
            turn: 1.15,
            held: (22, 22.0),
            straight: 0.08,
            ease: 0.12,
            bank: 17.0,
            relief: 1.1,
            swell: (0.22, 0.07),
            apart: 45,
            climb: 0.09,
            leap: 14.0,
            high: 2.0,
        },
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Jump {
    /// Where the ship leaves the deck, in units of track.
    pub(super) at: f32,
    pub(super) leap: f32,
    pub(super) high: f32,
    /// The road is missing under it.
    pub(super) void: bool,
}

impl Jump {
    /// Whether the deck is missing at `distance`: all but a lip at each side.
    pub(super) fn open(&self, distance: f32) -> bool {
        self.void && distance > self.at + 1.0 && distance < self.at + self.leap - 1.5
    }
}

/// The shape of a ride, drawn from its track.
#[derive(Debug, Clone)]
pub struct Road {
    pub(super) sections: Vec<Section>,
    pub(super) seed: u32,
    pub theme: Theme,
    /// In order.
    pub(super) jumps: Vec<Jump>,
}

impl Road {
    pub fn new(track: &Track) -> Road {
        let theme = track.theme;
        let form = shape(theme);
        let seed = track.items.iter().fold(2166136261u32, |h, i| (h ^ (i.at * 1000.0) as u32 ^ u32::from(i.lane)).wrapping_mul(16777619));
        let finish = track.distance(track.length);
        let end = (finish + SIGHT) as i32 + 8;
        let mut sections = Vec::with_capacity((end + BEFORE) as usize);
        let (mut at, mut yaw, mut curve, mut slope) = (p3(0.0, 0.0, -(BEFORE as f32)), 0.0f32, 0.0f32, 0.0f32);
        // turns follow one another, each held for a while
        let (mut turn, mut left, mut turns) = (0.0f32, 14, 0);
        for s in -BEFORE..end {
            let t = track.time_at(s as f32);
            let energy = track.energy(t);
            let rise = track.energy(t + 0.7) - track.energy(t - 0.7);
            let stage = track.stage(t).0;
            // the last line runs straight and level to the finish
            let home = stage == Stage::Finish;
            left -= 1;
            if left <= 0 {
                turns += 1;
                left = form.held.0 + (chance(turns, seed) * form.held.1) as i32;
                // one way then the other, unless the track has strayed too far to one side
                let side = if yaw > 0.45 || (yaw >= -0.45 && turns % 2 != 0) { -1.0 } else { 1.0 };
                // now and then a straight
                turn = if chance(turns, seed ^ 7) < form.straight {
                    0.0
                } else {
                    side * form.turn * (0.024 + 0.036 * energy) * (0.7 + 0.3 * chance(turns, seed ^ 9))
                };
            }
            curve += (if home { 0.0 } else { turn } - curve) * form.ease;
            if (yaw > 0.8 && curve > 0.0) || (yaw < -0.8 && curve < 0.0) {
                curve *= 0.7;
            }
            yaw += curve;
            // up while it holds back, down when it plays, a plunge when it breaks out, and never quite flat
            let swell = form.swell.0 * (s as f32 * form.swell.1 + chance(0, seed) * 6.0).sin() * (0.5 + energy);
            let wanted = match stage {
                Stage::Finish => 0.0,
                // the long way up to the great jump
                Stage::Climb => 0.26 + 0.4 * swell,
                _ => ((0.5 - energy) * 0.34 - rise * 1.1) * form.relief + swell,
            };
            slope += (wanted.clamp(-0.6, 0.42) - slope) * 0.13;
            let flat = 1.0 / (1.0 + slope * slope).sqrt();
            at = at.plus(p3(yaw.sin() * flat, slope * flat, yaw.cos() * flat), 1.0);
            sections.push(Section { at, yaw, slope, bank: (curve * form.bank).clamp(-0.72, 0.72), floor: 0.0 });
        }
        let floors: Vec<f32> = (0..sections.len())
            .map(|i| sections[i.saturating_sub(24)..(i + 48).min(sections.len())].iter().map(|s| s.at.y).fold(f32::MAX, f32::min) - 9.0)
            .collect();
        for (i, s) in sections.iter_mut().enumerate() {
            let near = &floors[i.saturating_sub(10)..(i + 10).min(floors.len())];
            s.floor = near.iter().sum::<f32>() / near.len() as f32;
        }
        // the great jump, where the climb gives way to the last theme
        let great: Vec<Jump> = track
            .stages
            .windows(2)
            .filter(|w| w[0].1 == Stage::Climb && w[1].1 == Stage::Final)
            .map(|w| Jump { at: track.distance(w[1].0), leap: GREAT.0, high: GREAT.1, void: false })
            .filter(|j| j.at + j.leap < finish)
            .collect();
        // the ravines
        let mut set = great;
        set.extend(track.ravines.iter().map(|&(from, to)| Jump {
            at: track.distance(from),
            leap: track.distance(to) - track.distance(from),
            high: 2.4,
            void: true,
        }));
        // and a jump wherever a real climb tips over, away from those
        let mut jumps = set.clone();
        let mut last = 0;
        for i in 28..sections.len() {
            let crest = sections[i - 1].slope > 0.0 && sections[i].slope <= 0.0;
            let distance = (i as i32 - BEFORE) as f32;
            let clear = set.iter().all(|j| (j.at - distance).abs() >= form.apart as f32);
            if crest
                && clear
                && i - last >= form.apart
                && distance + form.leap < finish
                && sections[i - 14..i].iter().any(|s| s.slope > form.climb)
            {
                jumps.push(Jump { at: distance, leap: form.leap, high: form.high, void: false });
                last = i;
            }
        }
        jumps.sort_by(|a, b| a.at.total_cmp(&b.at));
        Road { sections, seed, theme, jumps }
    }

    pub(super) fn pose(&self, distance: f32) -> Pose {
        let last = self.sections.len() - 2;
        let i = (distance + BEFORE as f32 - 1.0).clamp(0.0, last as f32);
        let (a, b, f) = (self.sections[i as usize], self.sections[i as usize + 1], i.fract());
        let mix = |x: f32, y: f32| x + (y - x) * f;
        let (yaw, slope, bank) = (mix(a.yaw, b.yaw), mix(a.slope, b.slope), mix(a.bank, b.bank));
        let flat = 1.0 / (1.0 + slope * slope).sqrt();
        let ahead = p3(yaw.sin() * flat, slope * flat, yaw.cos() * flat);
        let level = p3(yaw.cos(), 0.0, -yaw.sin());
        let above = ahead.cross(level).unit();
        // the outer side of a turn is the higher one
        let (c, s) = (bank.cos(), bank.sin());
        let right = p3(level.x * c, level.y * c, level.z * c).plus(above, -s);
        let up = p3(above.x * c, above.y * c, above.z * c).plus(level, s);
        Pose { at: a.at.plus(b.at.minus(a.at), f), ahead, right, up, yaw, bank, floor: mix(a.floor, b.floor) }
    }

    /// How high above the deck the ship flies at `distance`; what is there to pick up flies with it.
    pub(super) fn lift(&self, distance: f32) -> f32 {
        self.jumps
            .iter()
            .find(|j| distance >= j.at && distance < j.at + j.leap)
            .map_or(0.0, |j| j.high * ((distance - j.at) / j.leap * std::f32::consts::PI).sin())
    }

    /// Whether there is no road at `distance`.
    pub(super) fn missing(&self, distance: f32) -> bool {
        self.jumps.iter().any(|j| j.open(distance))
    }

    /// The edge of a ravine: a lit lip and the rock below it.
    pub(super) fn cliff(&self, s: &mut Painter3d, distance: f32) {
        let p = self.pose(distance);
        let wide = HALF + 0.2;
        s.quad(
            p.placed(-wide, 0.0, 0.0),
            p.placed(wide, 0.0, 0.0),
            p.placed(wide * 0.5, -3.2, 0.0),
            p.placed(-wide * 0.6, -2.6, 0.0),
            0x7a3320,
        );
        s.quad(p.placed(-wide, 0.09, 0.0), p.placed(wide, 0.09, 0.0), p.placed(wide, -0.12, 0.0), p.placed(-wide, -0.12, 0.0), 0xffc23c);
    }

    /// Units of track since the last landing.
    pub(super) fn landed(&self, distance: f32) -> Option<f32> {
        self.jumps.iter().rev().find(|j| distance >= j.at + j.leap).map(|j| distance - j.at - j.leap)
    }
}
