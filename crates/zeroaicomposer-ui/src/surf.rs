// SPDX-License-Identifier: MIT
//! The surf as seen on the screen: a track hanging in the air, in the manner of anti-gravity racers. It bends, banks,
//! climbs while the music holds back and plunges when it breaks out, and throws the ship off its crests; lines and gates
//! cross it on the beats. The world around it is [`crate::scenery`].

use crate::i18n::{tr, Lang, Str};
use crate::raster::{blend, p3, Camera, Painter3d, P3};
use crate::scenery::{self, Looks};
use crate::screens::Phase;
use crate::style::*;
use crate::widgets::Painter;
use crate::{Canvas, Rgb, SCREEN_H, SCREEN_W};
use zeroaicomposer_core::surf::{Beat, Level, Mark, Run, Stage, Theme, Thing, Track, LANES, LEVELS, LONGEST};

/// Half the width of the track, and of a lane.
const HALF: f32 = 1.75;
const LANE: f32 = 2.0 * HALF / LANES as f32;
/// Units of track in sight.
const SIGHT: f32 = 58.0;
/// The camera follows this far behind the ship.
const BACK: f32 = 3.0;
/// The road is laid out from a little before the start, one cross-section a unit.
const BEFORE: i32 = 12;
/// The jump that opens the last theme: units of track flown over, and how high.
const GREAT: (f32, f32) = (18.0, 3.2);
/// The least from one jump to the next, in any world.
const APART: usize = 36;
const NIGHT: Rgb = 0x080714;
pub(crate) const CYAN: Rgb = 0x44ffe5;
pub(crate) const MAGENTA: Rgb = 0xfa66ff;
const LIME: Rgb = 0xd8ff70;

#[derive(Debug, Clone, Copy)]
struct Section {
    at: P3,
    yaw: f32,
    slope: f32,
    bank: f32,
    /// Level of the ground under it.
    floor: f32,
}

/// A place on the track: where, and its three directions.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pose {
    pub at: P3,
    ahead: P3,
    pub right: P3,
    up: P3,
    pub yaw: f32,
    bank: f32,
    pub floor: f32,
}

impl Pose {
    /// `x` to the right of the middle, `h` above, `z` further on.
    pub fn placed(&self, x: f32, h: f32, z: f32) -> P3 {
        self.at.plus(self.right, x).plus(self.up, h).plus(self.ahead, z)
    }

    /// The same place, `h` higher.
    fn raised(self, h: f32) -> Pose {
        Pose { at: self.at.plus(self.up, h), ..self }
    }
}

/// Something between 0 and 1 that never changes for the same `i` and `salt`.
pub(crate) fn chance(i: i32, salt: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// How a world lays out its road.
struct Shape {
    /// Strength of the turns, units each is held for (at least, and up to that much more), share of straights, and how
    /// fast a turn takes.
    turn: f32,
    held: (i32, f32),
    straight: f32,
    ease: f32,
    /// How much it leans into them.
    bank: f32,
    /// How much the music raises and drops it, and its own swell: height and pace.
    relief: f32,
    swell: (f32, f32),
    /// Crests: the least between two jumps, the climb that makes one, units flown over and how high.
    apart: usize,
    climb: f32,
    leap: f32,
    high: f32,
}

fn shape(theme: Theme) -> Shape {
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
struct Jump {
    /// Where the ship leaves the deck, in units of track.
    at: f32,
    leap: f32,
    high: f32,
    /// The road is missing under it.
    void: bool,
}

impl Jump {
    /// Whether the deck is missing at `distance`: all but a lip at each side.
    fn open(&self, distance: f32) -> bool {
        self.void && distance > self.at + 1.0 && distance < self.at + self.leap - 1.5
    }
}

/// The shape of a ride, drawn from its track.
#[derive(Debug, Clone)]
pub struct Road {
    sections: Vec<Section>,
    seed: u32,
    pub theme: Theme,
    /// In order.
    jumps: Vec<Jump>,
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

    fn pose(&self, distance: f32) -> Pose {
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
    fn lift(&self, distance: f32) -> f32 {
        self.jumps
            .iter()
            .find(|j| distance >= j.at && distance < j.at + j.leap)
            .map_or(0.0, |j| j.high * ((distance - j.at) / j.leap * std::f32::consts::PI).sin())
    }

    /// Whether there is no road at `distance`.
    fn missing(&self, distance: f32) -> bool {
        self.jumps.iter().any(|j| j.open(distance))
    }

    /// The edge of a ravine: a lit lip and the rock below it.
    fn cliff(&self, s: &mut Painter3d, distance: f32) {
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
    fn landed(&self, distance: f32) -> Option<f32> {
        self.jumps.iter().rev().find(|j| distance >= j.at + j.leap).map(|j| distance - j.at - j.leap)
    }
}

/// Blue when calm, pink, then gold when everything plays.
fn heat(energy: f32) -> Rgb {
    if energy < 0.55 {
        blend(0x4a5cff, 0xff4fae, (energy - 0.15) / 0.4)
    } else {
        blend(0xff4fae, 0xffb23c, (energy - 0.55) / 0.35)
    }
}

/// The deck from `a` to `b`: lanes, dividers, shoulders, glowing rails, walls outside the turns and a skirt below.
fn deck(s: &mut Painter3d, a: &Pose, b: &Pose, i: i32, tint: Rgb, pulse: f32) {
    let strip = |s: &mut Painter3d, from: f32, to: f32, h: f32, color: Rgb| {
        s.quad(a.placed(from, h, 0.0), a.placed(to, h, 0.0), b.placed(to, h, 0.0), b.placed(from, h, 0.0), color)
    };
    let stripe = (i >> 1) & 1 == 0;
    for lane in 0..LANES {
        let left = -HALF + f32::from(lane) * LANE;
        let base = if lane == 1 { 0x262341 } else { 0x1d1b33 };
        strip(s, left, left + LANE, 0.0, if stripe { base } else { blend(base, 0x3a3560, 0.45) });
    }
    for side in [-1.0f32, 1.0] {
        if stripe {
            strip(s, side * LANE / 2.0 - 0.035, side * LANE / 2.0 + 0.035, 0.015, 0x9aa0c8);
        }
        let neon = if side < 0.0 { CYAN } else { MAGENTA };
        let light = blend(neon, TEXT, pulse * 0.7);
        strip(s, side * (HALF - 0.45), side * HALF, 0.008, blend(0x1d1b33, neon, 0.28 + 0.25 * pulse));
        strip(s, side * HALF, side * (HALF + 0.17), 0.1, light);
        // the skirt, seen from the climbs and the banks
        s.quad(
            a.placed(side * (HALF + 0.17), 0.1, 0.0),
            b.placed(side * (HALF + 0.17), 0.1, 0.0),
            b.placed(side * (HALF - 0.2), -0.55, 0.0),
            a.placed(side * (HALF - 0.2), -0.55, 0.0),
            blend(0x2a1f45, neon, 0.12),
        );
        // a wall rises where a turn would throw the ship out
        let tall = |p: &Pose| 0.12 + 3.4 * (-side * p.bank - 0.05).max(0.0);
        let (ha, hb) = (tall(a), tall(b));
        if ha > 0.25 || hb > 0.25 {
            let foot = side * (HALF + 0.2);
            let mid = |p: &Pose, h: f32, f: f32| p.placed(foot + side * f * h * 0.35, h * f, 0.0);
            s.quad(mid(a, ha, 0.0), mid(b, hb, 0.0), mid(b, hb, 0.75), mid(a, ha, 0.75), if i & 3 == 0 { 0x8a5a86 } else { 0x4b3560 });
            s.quad(mid(a, ha, 0.75), mid(b, hb, 0.75), mid(b, hb, 1.0), mid(a, ha, 1.0), blend(neon, tint, 0.4));
        }
    }
}

/// Arrows painted on the deck before a jump.
fn ramp(s: &mut Painter3d, road: &Road, jump: f32, secs: f32) {
    for k in 0..4 {
        let p = road.pose(jump - 4.0 + k as f32);
        let lit = if (secs * 9.0) as i32 % 4 == k { TEXT } else { LIME };
        for side in [-1.0f32, 1.0] {
            s.quad(
                p.placed(0.0, 0.035, 0.55),
                p.placed(side * 1.3, 0.035, 0.0),
                p.placed(side * 1.3, 0.035, 0.22),
                p.placed(0.0, 0.035, 0.77),
                lit,
            );
        }
    }
}

/// An arch over the track.
fn gate(s: &mut Painter3d, p: &Pose, lamp: Rgb) {
    let shape = [(-2.45, 0.0), (-2.7, 1.9), (-1.7, 3.2), (1.7, 3.2), (2.7, 1.9), (2.45, 0.0)];
    for pair in shape.windows(2) {
        let ((x, h), (xx, hh)) = (pair[0], pair[1]);
        let thick = |x: f32, h: f32, k: f32, z: f32| p.placed(x * k, h * k, z);
        s.quad(thick(x, h, 1.0, 0.0), thick(xx, hh, 1.0, 0.0), thick(xx, hh, 1.09, 0.0), thick(x, h, 1.09, 0.0), lamp);
        s.quad(thick(x, h, 1.0, 0.0), thick(xx, hh, 1.0, 0.0), thick(xx, hh, 1.0, 0.45), thick(x, h, 1.0, 0.45), blend(lamp, NIGHT, 0.65));
    }
}

/// Walls and a roof from `a` to `b`: the passage where the music empties out.
fn tunnel(s: &mut Painter3d, a: &Pose, b: &Pose, i: i32, tint: Rgb, pulse: f32) {
    let dark = if (i >> 1) & 1 == 0 { 0x17122c } else { 0x221a3e };
    let lamp = blend(tint, TEXT, pulse * 0.6);
    let outline = [(2.5, -0.1), (3.1, 1.9), (2.2, 3.4), (0.0, 3.9)];
    for side in [-1.0f32, 1.0] {
        for (k, pair) in outline.windows(2).enumerate() {
            let ((x, h), (xx, hh)) = (pair[0], pair[1]);
            s.quad(
                a.placed(side * x, h, 0.0),
                b.placed(side * x, h, 0.0),
                b.placed(side * xx, hh, 0.0),
                a.placed(side * xx, hh, 0.0),
                blend(dark, 0x000000, k as f32 * 0.18),
            );
        }
        // a line of light along each wall, and a rib every few units
        s.quad(
            a.placed(side * 3.04, 1.75, 0.0),
            b.placed(side * 3.04, 1.75, 0.0),
            b.placed(side * 3.0, 1.95, 0.0),
            a.placed(side * 3.0, 1.95, 0.0),
            blend(tint, NIGHT, 0.2),
        );
        if i.rem_euclid(4) == 0 {
            for pair in outline.windows(2) {
                let ((x, h), (xx, hh)) = (pair[0], pair[1]);
                s.quad(
                    a.placed(side * x * 0.985, h * 0.985, 0.0),
                    a.placed(side * xx * 0.985, hh * 0.985, 0.0),
                    a.placed(side * xx * 0.985, hh * 0.985, 0.22),
                    a.placed(side * x * 0.985, h * 0.985, 0.22),
                    lamp,
                );
            }
        }
    }
}

/// A chequered banner across the end of the road.
fn finish(s: &mut Painter3d, p: &Pose) {
    gate(s, p, TEXT);
    for row in 0..2 {
        for k in 0..10 {
            let (x, h) = (-2.0 + k as f32 * 0.4, 2.35 + row as f32 * 0.32);
            let color = if (k + row) % 2 == 0 { TEXT } else { 0x0c0a14 };
            s.quad(p.placed(x, h, 0.0), p.placed(x + 0.4, h, 0.0), p.placed(x + 0.4, h + 0.32, 0.0), p.placed(x, h + 0.32, 0.0), color);
        }
    }
}

/// How a ribbon stands.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ribbon {
    Ahead,
    Held,
    Lost,
}

/// A ribbon of water light lying on its lane from `from` to `to`, in units of track.
fn ribbon(s: &mut Painter3d, road: &Road, x: f32, (from, to): (f32, f32), state: Ribbon, secs: f32) {
    let mut d = from;
    while d < to {
        let next = ((d * 2.0).floor() / 2.0 + 0.5).min(to);
        let (a, b) = (road.pose(d), road.pose(next));
        let (wide, base, foam) = match state {
            Ribbon::Ahead => (0.46, 0x1fb4e8, TEXT),
            Ribbon::Held => (0.52, 0x8ee83c, TEXT),
            Ribbon::Lost => (0.3, 0x35335a, 0x55527e),
        };
        // bars of foam run along it
        let wave = (d * 2.2 - secs * 10.0).sin();
        let color = if state != Ribbon::Lost && wave > 0.45 { blend(base, foam, 0.75) } else { base };
        let strip = |s: &mut Painter3d, from: f32, to: f32, h: f32, color: Rgb| {
            let (ha, hb) = (h + road.lift(d), h + road.lift(next));
            s.quad(a.placed(x + from, ha, 0.0), a.placed(x + to, ha, 0.0), b.placed(x + to, hb, 0.0), b.placed(x + from, hb, 0.0), color);
        };
        strip(s, -wide, wide, 0.06, color);
        for side in [-1.0f32, 1.0] {
            strip(s, side * wide, side * (wide - 0.1), 0.09, foam);
        }
        d = next;
    }
    // where it ends
    let end = road.pose(to).raised(road.lift(to));
    s.quad(
        end.placed(x - 0.45, 0.08, -0.07),
        end.placed(x + 0.45, 0.08, -0.07),
        end.placed(x + 0.45, 0.08, 0.07),
        end.placed(x - 0.45, 0.08, 0.07),
        if state == Ribbon::Lost { 0x4a4670 } else { TEXT },
    );
}

fn scenery_and_beats(s: &mut Painter3d, road: &Road, track: &Track, here: f32, secs: f32, tint: Rgb, pulse: f32) {
    let first = (here - BACK) as i32 - 1;
    for i in first..(here + SIGHT) as i32 {
        let pose = road.pose(i as f32);
        if track.stage(track.time_at(i as f32)).0 == Stage::Tunnel {
            tunnel(s, &pose, &road.pose(i as f32 + 1.0), i, tint, pulse);
        } else {
            scenery::around(s, road.theme, &pose, i, road.seed, tint, pulse, secs);
        }
    }
    for jump in road.jumps.iter().filter(|j| j.at > here - BACK && j.at < here + SIGHT) {
        ramp(s, road, jump.at, secs);
    }
    let end = track.distance(track.length);
    if end < here + SIGHT {
        finish(s, &road.pose(end));
    }
    let from = track.beats.partition_point(|b| b.0 < secs - 0.5);
    for (k, &(at, beat)) in track.beats.iter().enumerate().skip(from) {
        let d = track.distance(at);
        if d > here + SIGHT {
            break;
        }
        if road.missing(d) {
            continue;
        }
        let p = road.pose(d);
        match beat {
            // short lights on the rails
            Beat::Soft => {
                for side in [-1.0f32, 1.0] {
                    let x = side * (HALF + 0.45);
                    s.quad(
                        p.placed(x - 0.09, 0.0, 0.0),
                        p.placed(x + 0.09, 0.0, 0.0),
                        p.placed(x + 0.09, 0.55, 0.0),
                        p.placed(x - 0.09, 0.55, 0.0),
                        tint,
                    );
                }
            }
            // a line across the track: it reaches the ship as the drum is heard
            Beat::Strong | Beat::Door => {
                s.quad(
                    p.placed(-HALF, 0.025, -0.07),
                    p.placed(HALF, 0.025, -0.07),
                    p.placed(HALF, 0.025, 0.07),
                    p.placed(-HALF, 0.025, 0.07),
                    blend(tint, TEXT, 0.45),
                );
                if beat == Beat::Door {
                    gate(s, &p, TEXT);
                } else if track.stage(at).0 == Stage::Final {
                    // the last theme runs under golden arches
                    if k % 3 == 0 {
                        gate(s, &p, 0xffd25a);
                    }
                } else if k % 11 == 0 {
                    gate(s, &p, tint);
                }
            }
        }
    }
}

fn gem(s: &mut Painter3d, p: &Pose, x: f32, spin: f32, color: Rgb) {
    let (top, low) = (p.placed(x, 0.88, 0.0), p.placed(x, 0.12, 0.0));
    let ring: Vec<P3> = (0..4)
        .map(|k| (spin + k as f32 * std::f32::consts::FRAC_PI_2).sin_cos())
        .map(|(a, b)| p.placed(x + b * 0.34, 0.5, a * 0.34))
        .collect();
    for k in 0..4 {
        let (a, b) = (ring[k], ring[(k + 1) % 4]);
        let light = [0.0, 0.25, 0.5, 0.15][k];
        s.tri(a, b, top, blend(color, TEXT, 0.25 + light));
        s.tri(a, b, low, blend(color, NIGHT, light * 0.7));
    }
}

/// The light of a note on the deck below it.
fn glow(s: &mut Painter3d, p: &Pose, x: f32, color: Rgb) {
    s.quad(
        p.placed(x - 0.34, 0.02, 0.0),
        p.placed(x, 0.02, 0.3),
        p.placed(x + 0.34, 0.02, 0.0),
        p.placed(x, 0.02, -0.3),
        blend(color, 0x1d1b33, 0.55),
    );
}

fn block(s: &mut Painter3d, p: &Pose, x: f32, hit: bool) {
    let at = |dx: f32, h: f32, z: f32| p.placed(x + dx, h, z);
    let face = if hit { TEXT } else { 0xe0364c };
    s.quad(at(-0.48, 0.02, -0.2), at(0.48, 0.02, -0.2), at(0.38, 0.72, -0.2), at(-0.38, 0.72, -0.2), face);
    s.quad(at(-0.38, 0.72, -0.2), at(0.38, 0.72, -0.2), at(0.38, 0.72, 0.25), at(-0.38, 0.72, 0.25), 0xffb0a0);
    for side in [-1.0f32, 1.0] {
        s.quad(
            at(side * 0.48, 0.02, -0.2),
            at(side * 0.48, 0.02, 0.25),
            at(side * 0.38, 0.72, 0.25),
            at(side * 0.38, 0.72, -0.2),
            0x80203a,
        );
    }
    s.quad(at(-0.3, 0.3, -0.22), at(0.3, 0.3, -0.22), at(0.28, 0.43, -0.22), at(-0.28, 0.43, -0.22), 0x2a0812);
}

/// A gate across the track: walls over all the lanes but the open one.
fn portico(s: &mut Painter3d, p: &Pose, open: u8, pulse: f32) {
    for lane in 0..LANES {
        let x = (f32::from(lane) - f32::from(LANES - 1) / 2.0) * LANE;
        let at = |dx: f32, h: f32| p.placed(x + dx, h, 0.0);
        if lane == open {
            for side in [-1.0f32, 1.0] {
                s.quad(at(side * 0.56, 0.0), at(side * 0.45, 0.0), at(side * 0.45, 1.5), at(side * 0.56, 1.5), LIME);
            }
        } else {
            // slats, so that what comes behind stays in sight
            for k in 0..3 {
                let h = 0.12 + 0.36 * k as f32;
                s.quad(at(-0.54, h), at(0.54, h), at(0.54, h + 0.2), at(-0.54, h + 0.2), blend(0xe0364c, TEXT, pulse * 0.35));
            }
        }
    }
    let beam = |h: f32, thick: f32, color: Rgb, s: &mut Painter3d| {
        s.quad(
            p.placed(-HALF - 0.2, h, 0.0),
            p.placed(HALF + 0.2, h, 0.0),
            p.placed(HALF + 0.2, h + thick, 0.0),
            p.placed(-HALF - 0.2, h + thick, 0.0),
            color,
        )
    };
    beam(1.5, 0.28, 0x2a1f45, s);
    beam(1.78, 0.08, CYAN, s);
}

/// A ring around a note of a series.
fn hoop(s: &mut Painter3d, p: &Pose, x: f32, color: Rgb) {
    let rim = |k: i32, r: f32| {
        let (a, b) = (k as f32 * std::f32::consts::TAU / 10.0).sin_cos();
        p.placed(x + b * r, 0.6 + a * r, 0.0)
    };
    for k in 0..10 {
        s.quad(rim(k, 0.55), rim(k + 1, 0.55), rim(k + 1, 0.68), rim(k, 0.68), if k % 2 == 0 { color } else { blend(color, TEXT, 0.6) });
    }
}

/// Where the ship is across the track, and how much it leans into its move.
fn aside(run: &Run, secs: f32) -> (f32, f32) {
    let (lane, speed) = run.across(secs);
    ((lane - f32::from(LANES - 1) / 2.0) * LANE, (speed / 8.0).clamp(-1.2, 1.2))
}

/// How the ship flies at one instant.
struct Flight {
    x: f32,
    lean: f32,
    /// Turned around its long axis, in a corkscrew.
    roll: f32,
    /// Above the deck, on a jump.
    lift: f32,
    /// How far its jets reach, 0 at rest to 1 at the top multiplier.
    drive: f32,
    body: Rgb,
    /// There is a deck below to carry its shadow.
    grounded: bool,
}

fn ship(s: &mut Painter3d, p: &Pose, f: &Flight, secs: f32, tint: Rgb) {
    let (sn, cs) = (f.lean * 0.45 + f.roll).sin_cos();
    let hover = 0.27 + f.lift + (secs * 7.0).sin() * 0.015;
    // x across, h up, z along, leaning around the long axis
    const BIG: f32 = 1.2;
    let at = |dx: f32, h: f32, z: f32| p.placed(f.x + (dx * cs + h * sn) * BIG, hover + (h * cs - dx * sn) * BIG, z * BIG);
    let nose = at(0.0, 0.0, 0.82);
    let crest = at(0.0, 0.2, -0.22);
    // the hull under it all, a dark rim around the bright parts
    s.tri(at(0.0, -0.04, 0.98), at(-0.74, -0.06, -0.47), at(0.74, -0.06, -0.47), 0x141026);
    for side in [-1.0f32, 1.0] {
        let shade = if side < 0.0 { f.body } else { blend(f.body, 0x7a6aa8, 0.45) };
        s.tri(nose, at(side * 0.2, 0.06, -0.15), crest, shade);
        s.tri(at(side * 0.2, 0.06, -0.15), at(side * 0.23, 0.04, -0.46), crest, blend(shade, 0x4a3f70, 0.3));
        s.tri(at(side * 0.14, 0.04, 0.25), at(side * 0.62, -0.02, -0.38), at(side * 0.23, 0.04, -0.46), blend(shade, tint, 0.25));
        s.tri(at(side * 0.62, -0.02, -0.38), at(side * 0.66, 0.17, -0.5), at(side * 0.5, -0.01, -0.46), tint);
        // the jets, longer as the chain grows
        let reach = 0.18 + 0.1 * chance((secs * 30.0) as i32, side.to_bits()) + 0.55 * f.drive;
        s.tri(
            at(side * 0.08, 0.09, -0.47),
            at(side * 0.25, 0.04, -0.47),
            at(side * 0.17, 0.06, -0.47 - reach),
            blend(0x9afcff, LIME, f.drive),
        );
        // two ribbons trail from the wing tips once it flies
        if f.drive > 0.4 {
            s.tri(
                at(side * 0.6, 0.0, -0.42),
                at(side * 0.66, 0.04, -0.46),
                at(side * 0.66, 0.02, -0.46 - 2.6 * f.drive),
                if side < 0.0 { CYAN } else { MAGENTA },
            );
        }
    }
    s.tri(at(0.0, 0.2, -0.22), at(-0.23, 0.04, -0.46), at(0.23, 0.04, -0.46), 0x2a2442);
    s.tri(at(0.0, 0.1, 0.48), at(-0.1, 0.17, 0.0), at(0.1, 0.17, 0.0), 0x45c8e0);
    // its shadow stays on the deck, smaller the higher it flies
    let k = 1.0 - f.lift / (GREAT.1 * 1.6);
    if f.grounded {
        s.quad(
            p.placed(f.x, 0.018, 0.75 * k),
            p.placed(f.x + 0.5 * k, 0.018, -0.35 * k),
            p.placed(f.x, 0.018, -0.5 * k),
            p.placed(f.x - 0.5 * k, 0.018, -0.35 * k),
            0x0e0c1c,
        );
    }
}

/// 1 at `at`, fading to 0 over `last` seconds; 0 before.
fn fading(at: Option<f32>, secs: f32, last: f32) -> f32 {
    at.map_or(0.0, |at| if secs < at { 0.0 } else { (1.0 - (secs - at) / last).max(0.0) })
}

/// Streaks flying past the edges of the screen.
fn streaks(c: &mut Canvas, secs: f32, seed: u32, strength: f32, color: Rgb) {
    for k in 0..16 {
        let (along, angle) = ((secs * 2.3 + chance(k, seed)).fract(), chance(k, seed ^ 77) * std::f32::consts::TAU);
        for step in 0..(6.0 + 16.0 * along * strength) as i32 {
            let r = 70.0 + along * 130.0 + step as f32;
            c.blend(160 + (angle.cos() * r) as i32, 70 + (angle.sin() * r * 0.6) as i32, color, (150.0 * strength.min(1.0)) as u8);
        }
    }
}

/// A light at the edges of the screen, `strength` from 0 to 1; the middle, where one looks, stays as it is.
fn flash(c: &mut Canvas, color: Rgb, strength: f32) {
    const BAND: i32 = 22;
    if strength <= 0.02 {
        return;
    }
    for y in 0..SCREEN_H {
        for x in 0..SCREEN_W {
            let edge = x.min(SCREEN_W - 1 - x).min(y.min(SCREEN_H - 1 - y));
            if edge < BAND {
                c.blend(x, y, color, (strength.min(1.0) * 150.0 * (1.0 - edge as f32 / BAND as f32)) as u8);
            } else if x < SCREEN_W - BAND {
                break;
            }
        }
        for x in SCREEN_W - BAND..SCREEN_W {
            let edge = (SCREEN_W - 1 - x).min(y.min(SCREEN_H - 1 - y));
            if (BAND..SCREEN_H - BAND).contains(&y) {
                c.blend(x, y, color, (strength.min(1.0) * 150.0 * (1.0 - edge as f32 / BAND as f32)) as u8);
            }
        }
    }
}

fn world(c: &mut Canvas, road: &Road, track: &Track, run: &Run, secs: f32) {
    let here = track.distance(secs);
    let energy = track.energy(secs);
    let tint = heat(energy);
    let beats = &track.beats;
    let passed = &beats[..beats.partition_point(|b| b.0 <= secs)];
    let pulse = fading(passed.last().map(|b| b.0), secs, 0.2);
    let last_of = |kind: Beat| passed.iter().rev().take(24).find(|b| b.1 == kind).map(|b| b.0);
    // in the loud parts the heavy drums shake the picture, and a new part opens in a flash
    let loud = ((energy - 0.62) / 0.3).clamp(0.0, 1.0);
    let thump = fading(last_of(Beat::Strong), secs, 0.18) * loud;
    let door = fading(last_of(Beat::Door), secs, 0.45) * if energy > 0.5 { 1.0 } else { 0.35 };
    let boost = fading(run.boosted_at, secs, 0.8);
    let picked = fading(run.picked_at, secs, 0.22);
    let hurt = fading(run.crashed_at, secs, 0.35);
    let landing = road.landed(here).map_or(0.0, |units| (1.0 - units / 3.0).max(0.0));
    let (x, lean) = aside(run, secs);
    let drive = f32::from(run.multiplier() as u8 - 1) / 4.0;
    let lift = road.lift(here);

    let car = road.pose(here);
    let behind = road.pose(here - BACK);
    let target = road.pose(here + 6.0);
    let shake = (secs * 90.0).sin() * (0.13 * hurt + 0.07 * thump + 0.09 * landing);
    let bump = (secs * 71.0).sin() * (0.05 * thump + 0.11 * landing);
    let eye = behind.placed(x * 0.55 + shake, 1.6 + 0.8 * lift + bump, 0.0);
    // a corkscrew: the ship turns over once, and the eye sways with it
    let turned = run.rolled_at.map_or(1.0, |at| ((secs - at) / 0.8).clamp(0.0, 1.0));
    let roll = turned * turned * (3.0 - 2.0 * turned) * std::f32::consts::TAU;
    let sway = (turned * std::f32::consts::PI).sin() * 0.45;
    let up = p3(car.up.x, car.up.y + 0.7, car.up.z).unit().plus(car.right, sway).unit();
    // the faster, the wider the eye; and wider still in a burst
    let focal = 158.0 - 34.0 * energy - 12.0 * drive - 30.0 * boost - 5.0 * picked - 16.0 * door;
    let camera = Camera::looking(eye, target.placed(x * 0.4, 0.55 + 0.7 * lift, 0.0), up, focal.max(86.0), 160.0, 80.0);
    scenery::sky(c, &camera, road.theme, tint, pulse, road.seed, secs);

    let mut s = Painter3d::new(c, camera, blend(NIGHT, road.theme.glow(tint), 0.75), 20.0, SIGHT + 14.0);
    let mut d = (here - BACK).floor();
    while d < here + SIGHT {
        // finer near the eye
        let step = if d < here + 22.0 { 1.0 } else { 2.0 };
        if !road.missing(d + step / 2.0) {
            deck(&mut s, &road.pose(d), &road.pose(d + step), d as i32, tint, pulse);
        }
        d += step;
    }
    for jump in road.jumps.iter().filter(|j| j.void && j.at < here + SIGHT && j.at + j.leap > here - BACK) {
        for edge in [jump.at + 1.0, jump.at + jump.leap - 1.5] {
            if edge > here - BACK + 1.0 {
                road.cliff(&mut s, edge);
            }
        }
    }
    scenery_and_beats(&mut s, road, track, here, secs, tint, pulse);
    let first = track.items.partition_point(|i| i.at < secs - LONGEST - 0.3);
    for (i, item) in track.items.iter().enumerate().skip(first) {
        if item.at + item.hold < secs - 0.3 {
            continue;
        }
        let d = track.distance(item.at);
        if d > here + SIGHT {
            break;
        }
        let across = (f32::from(item.lane) - f32::from(LANES - 1) / 2.0) * LANE;
        let (ground, flown) = (road.pose(d), road.lift(d));
        if item.hold > 0.0 {
            let end = track.distance(item.at + item.hold).min(here + SIGHT);
            let held = run.holding.is_some_and(|h| h.0 == i);
            let state = if held {
                Ribbon::Held
            } else if secs > item.at + 0.15 {
                Ribbon::Lost
            } else {
                Ribbon::Ahead
            };
            // what has been ridden is gone; a finished ribbon leaves nothing
            let from = if held { here } else { d.max(here - BACK) };
            let finished = run.touched[i] && !held && run.ribbon_at.is_some_and(|at| at >= item.at + item.hold - 0.15);
            if end > from && !finished {
                ribbon(&mut s, road, across, (from, end), state, secs);
            }
        }
        if item.at < secs - 0.3 {
            continue;
        }
        match item.thing {
            Thing::Note if !run.touched[i] => {
                let color = match item.mark {
                    Mark::Air => 0xffc23c,
                    _ => blend(heat(track.energy(item.at) + 0.25), 0xc8ff5a, 0.55),
                };
                let high = ground.raised(flown);
                gem(&mut s, &high, across, secs * 3.0 + item.at, color);
                if !road.missing(d) {
                    glow(&mut s, &ground, across, color);
                }
                match item.mark {
                    Mark::Gate => portico(&mut s, &high, item.lane, pulse),
                    Mark::Ring { last, .. } => hoop(&mut s, &high, across, if last { 0xffd25a } else { 0x9a7cff }),
                    Mark::Plain | Mark::Air => {}
                }
            }
            Thing::Note => {}
            Thing::Block => block(&mut s, &ground.raised(flown), across, run.touched[i]),
        }
    }
    // the line under the ship: what crosses it is what is heard
    let mark = blend(0x8c88b8, LIME, picked);
    s.quad(
        car.placed(-HALF, 0.03, -0.04),
        car.placed(HALF, 0.03, -0.04),
        car.placed(HALF, 0.03, 0.04),
        car.placed(-HALF, 0.03, 0.04),
        mark,
    );
    if picked > 0.0 {
        // shards of the note, flung out around the ship
        let gone = 1.0 - picked;
        for k in 0..7 {
            let a = k as f32 * std::f32::consts::TAU / 7.0;
            let out = 0.35 + gone;
            let size = 0.13 * picked;
            let centre = car.placed(x + a.cos() * out, lift + 0.4 + a.sin() * out * 0.6, 0.2);
            s.tri(centre.plus(car.up, size), centre.plus(car.right, -size), centre.plus(car.right, size), LIME);
        }
    }
    if run.holding.is_some() {
        // spray on both sides while the ribbon is ridden
        for k in 0..10 {
            let along = (secs * 3.1 + k as f32 * 0.1).fract();
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let centre =
                car.placed(x + side * (0.35 + 0.8 * along), lift + 0.1 + (along * std::f32::consts::PI).sin() * 0.6, 0.3 - 1.4 * along);
            let size = 0.1 * (1.0 - along);
            s.tri(
                centre.plus(car.up, size),
                centre.plus(car.right, -size),
                centre.plus(car.right, size),
                if k % 3 == 0 { LIME } else { TEXT },
            );
        }
    }
    if boost > 0.0 {
        // a ring opens as the multiplier goes up
        let r = 0.5 + (1.0 - boost) * 3.2;
        for k in 0..16 {
            let turn = |k: i32| (k as f32 * std::f32::consts::TAU / 16.0).sin_cos();
            let ((a, b), (aa, bb)) = (turn(k), turn(k + 1));
            let at = |a: f32, b: f32, r: f32| car.placed(x + b * r, lift + 0.4 + a * r * 0.75, 0.4);
            s.quad(
                at(a, b, r),
                at(aa, bb, r),
                at(aa, bb, r * (1.0 + 0.14 * boost)),
                at(a, b, r * (1.0 + 0.14 * boost)),
                blend(LIME, TEXT, boost),
            );
        }
    }
    let body = if hurt > 0.0 {
        ERROR
    } else if picked > 0.55 {
        0xe8ffb0
    } else {
        CREAM
    };
    ship(&mut s, &car, &Flight { x, lean, roll, lift, drive, body, grounded: !road.missing(here) }, secs, tint);

    // streaks when it flies
    let speed = ((energy - 0.6) / 0.4).max(0.0) + drive * 0.5 + boost;
    if speed > 0.05 {
        streaks(c, secs, road.seed, speed.min(1.0), if boost > 0.2 { LIME } else { TEXT });
    }
    if hurt > 0.0 {
        flash(c, ERROR, hurt);
    } else if boost > 0.0 {
        flash(c, LIME, boost * 0.8);
    } else {
        flash(c, tint, (door * 0.9).max(thump * 0.35));
    }
}

fn shadowed(p: &mut Painter, s: &str, px: u32, color: Rgb, x: i32, y: i32) {
    p.text(s, px, true, 0x000000, x + 1, y + 1, None);
    p.text(s, px, true, color, x, y, None);
}

fn centred(p: &mut Painter, s: &str, px: u32, color: Rgb, y: i32) {
    let w = p.fonts.width(s, px, true);
    shadowed(p, s, px, color, (SCREEN_W - w) / 2, y);
}

fn hud(p: &mut Painter, l: Lang, scene: &Scene, secs: f32) {
    let (track, run) = (scene.track, scene.run);
    shadowed(p, &run.score.to_string(), 14, TEXT, 7, 3);
    if run.chain > 1 {
        shadowed(p, &format!("{} {}", tr(l, Str::SurfChain), run.chain), 9, DIM, 7, 21);
    }
    if run.multiplier() > 1 {
        let word = format!("x{}", run.multiplier());
        let w = p.fonts.width(&word, 16, true);
        shadowed(p, &word, 16, PRIMARY, SCREEN_W - 8 - w, 3);
    }
    let boost = fading(run.boosted_at, secs, 0.9);
    if boost > 0.0 {
        centred(p, &format!("x{}", run.multiplier()), 22 + (boost * 8.0) as u32, LIME, 20);
    }
    // the passage being entered is announced
    let (stage, since) = track.stage(secs);
    let word = match stage {
        Stage::Tunnel => Some(Str::SurfTunnel),
        Stage::Climb => Some(Str::SurfClimb),
        Stage::Final => Some(Str::SurfFinal),
        _ => None,
    };
    if let Some(word) = word.filter(|_| secs > since && secs - since < 1.6 && boost <= 0.0) {
        centred(p, tr(l, word), 15, if stage == Stage::Final { 0xffd25a } else { TEXT }, 22);
    }
    if run.rolled_at.is_some_and(|at| secs >= at && secs - at < 1.0) {
        let word =
            if run.streak > 1 { format!("{} x{}", tr(l, Str::SurfRoll), run.streak.min(4)) } else { tr(l, Str::SurfRoll).to_owned() };
        centred(p, &word, 15, 0xc9b4ff, 40);
    }
    if let Some(ms) = scene.shift {
        centred(p, &format!("{} {ms:+} ms", tr(l, Str::SurfShift)), 11, TEXT, 6);
    }
    let done = (secs / track.length.max(0.1)).clamp(0.0, 1.0);
    p.rect(0, 0, SCREEN_W, 2, 0x25203c);
    p.rect(0, 0, (done * SCREEN_W as f32) as i32, 2, PRIMARY);
}

/// What a world asks of the rider, said before the start.
pub fn gesture(theme: Theme) -> Str {
    [Str::SurfGateHow, Str::SurfAirHow, Str::SurfRibbonHow, Str::SurfRingHow][theme as usize]
}

pub fn level_name(level: Level) -> Str {
    [Str::SurfEasy, Str::SurfNormal, Str::SurfExpert][level as usize]
}

const PANEL: i32 = 28;

fn line(p: &mut Painter, s: &str, px: u32, bold: bool, color: Rgb, y: i32) {
    p.text_centered(s, px, bold, color, PANEL, y, SCREEN_W - 2 * PANEL, px as i32 + 5);
}

/// Before the start: the piece, its world, the level to choose and the best score at that level.
fn menu(p: &mut Painter, l: Lang, scene: &Scene) {
    p.canvas.bordered(PANEL, 10, SCREEN_W - 2 * PANEL, 150, SURFACE, 2, PRIMARY);
    line(p, scene.title, 12, true, PRIMARY, 13);
    // the world, with the arrows that change it
    let (left, width) = (PANEL + 12, SCREEN_W - 2 * PANEL - 24);
    p.canvas.bordered(left, 30, width, 16, SURFACE, 1, BORDER);
    let name = tr(l, scene.road.theme.name());
    let world = if scene.auto { format!("{name}  ({})", tr(l, Str::SurfAuto)) } else { name.to_owned() };
    p.text_centered(&world, 9, false, TEXT, left, 30, width, 16);
    for row in 0..4 {
        p.rect(left + 8 - row, 33 + row, 2 * row + 1, 1, PRIMARY);
        p.rect(left + 8 - row, 42 - row, 2 * row + 1, 1, PRIMARY);
    }
    let wide = (SCREEN_W - 2 * PANEL - 20) / LEVELS.len() as i32;
    for (i, &level) in LEVELS.iter().enumerate() {
        let x = PANEL + 10 + i as i32 * wide;
        let on = level == scene.level;
        p.canvas.bordered(x + 2, 49, wide - 4, 20, if on { SELECTED_ROW } else { SURFACE }, 1, if on { PRIMARY } else { BORDER });
        p.text_centered(tr(l, level_name(level)), 10, on, if on { TEXT } else { DIM }, x + 2, 49, wide - 4, 20);
    }
    let best = scene.best.map_or(tr(l, Str::SurfNoRecord).to_owned(), |best| format!("{} {best}", tr(l, Str::SurfRecord)));
    line(p, &best, 11, true, if scene.best.is_some() { TEXT } else { DIM }, 71);
    line(p, tr(l, gesture(scene.road.theme)), 9, false, LIME, 85);
    line(p, tr(l, Str::SurfPick), 9, false, TEXT, 98);
    line(p, tr(l, Str::SurfHow), 9, false, DIM, 112);
    line(p, tr(l, Str::SurfTune), 9, false, DIM, 126);
    line(p, tr(l, Str::SurfGo), 10, true, LIME, 140);
}

fn results(p: &mut Painter, l: Lang, scene: &Scene) {
    let (track, run) = (scene.track, scene.run);
    p.canvas.bordered(PANEL, 8, SCREEN_W - 2 * PANEL, 154, SURFACE, 2, PRIMARY);
    line(p, &format!("{}  ({})", tr(l, Str::SurfDone), tr(l, level_name(scene.level))), 11, true, PRIMARY, 12);
    line(p, &run.score.to_string(), 22, true, TEXT, 30);
    if scene.record {
        line(p, tr(l, Str::SurfNewRecord), 11, true, LIME, 61);
    } else if let Some(best) = scene.best {
        line(p, &format!("{} {best}", tr(l, Str::SurfRecord)), 10, false, DIM, 61);
    }
    let mut lines = vec![
        format!("{} {}%", tr(l, Str::SurfNotes), run.share(track)),
        format!("{} {}", tr(l, Str::SurfBest), run.best_chain),
        format!("{} {}", tr(l, Str::SurfBlocks), run.crashes),
    ];
    // what the world asked for
    let (word, done, all) = match track.theme {
        Theme::City => (Str::SurfGates, run.gates, track.gates()),
        Theme::Canyon => (Str::SurfAir, run.flown, track.flying()),
        Theme::Ocean => (Str::SurfRibbons, run.ribbons, track.ribbons()),
        Theme::Space => (Str::SurfRolls, run.rolls, track.series()),
    };
    if all > 0 {
        lines.insert(1, format!("{} {done}/{all}", tr(l, word)));
    }
    for (i, text) in lines.iter().enumerate() {
        line(p, text, 10, false, DIM, 78 + i as i32 * 15);
    }
    line(p, tr(l, Str::SurfAgain), 9, false, TEXT, 141);
}

/// What the screen of a ride shows.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub title: &'a str,
    pub track: &'a Track,
    pub road: &'a Road,
    pub run: &'a Run,
    /// `Done` with `menu` is before the start.
    pub phase: Phase,
    pub menu: bool,
    pub level: Level,
    /// The world is the one of the style, not one picked by hand.
    pub auto: bool,
    /// The best score of this melody at this level, and whether the ride that ended made it.
    pub best: Option<u32>,
    pub record: bool,
    /// The shift of the picture against the sound, while it is being set.
    pub shift: Option<i32>,
}

pub fn render(p: &mut Painter, l: Lang, scene: Scene) {
    let secs = match scene.phase {
        Phase::Playing { secs } => secs,
        Phase::Done if !scene.menu => scene.track.length,
        Phase::Done | Phase::Writing { .. } | Phase::Preparing => 0.0,
    };
    world(p.canvas, scene.road, scene.track, scene.run, secs);
    match scene.phase {
        Phase::Done if scene.menu => menu(p, l, &scene),
        Phase::Done => results(p, l, &scene),
        Phase::Preparing | Phase::Writing { .. } => {
            hud(p, l, &scene, secs);
            centred(p, tr(l, Str::SurfReady), 18, LIME, 34);
        }
        Phase::Playing { .. } => hud(p, l, &scene, secs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroaicomposer_core::music::Form;
    use zeroaicomposer_core::settings::Settings;
    use zeroaicomposer_core::song::compose;

    #[test]
    fn every_road_turns_both_ways_climbs_plunges_and_jumps() {
        for style in 0..16 {
            for form in [Form::Short, Form::Long] {
                let track = Track::from_tune(&compose(&Settings { style, form, ..Settings::default() }, 6), Level::Normal);
                let road = Road::new(&track);
                let all = &road.sections[BEFORE as usize..];
                let span =
                    |v: fn(&Section) -> f32| (all.iter().map(v).fold(f32::MAX, f32::min), all.iter().map(v).fold(f32::MIN, f32::max));
                let ((left, right), (down, up)) = (span(|s| s.bank), span(|s| s.slope));
                assert!(left < -0.15 && right > 0.15, "style {style} {form:?}: banks {left} {right}");
                assert!(down < -0.1 && up > 0.06, "style {style} {form:?}: slopes {down} {up}");
                assert!(all.iter().all(|s| s.yaw.abs() < 1.3 && s.floor < s.at.y - 3.0), "style {style}");
                let p = road.pose(20.5);
                assert!(p.right.dot(p.ahead).abs() < 1e-3 && p.up.dot(p.ahead).abs() < 1e-3 && p.up.y > 0.6);
                if form == Form::Long {
                    assert!(!road.jumps.is_empty(), "style {style}: no jump");
                }
                for j in &road.jumps {
                    assert!(
                        road.lift(j.at + j.leap / 2.0) > j.high * 0.9
                            && road.lift(j.at - 0.1) == 0.0
                            && road.lift(j.at + j.leap + 0.1) == 0.0
                    );
                    assert!(j.at + j.leap < track.distance(track.length));
                }
                assert!(road.jumps.windows(2).all(|w| w[1].at - w[0].at >= APART as f32), "style {style} {form:?}");
                assert_eq!(road.jumps.iter().filter(|j| j.void).count(), track.ravines.len(), "style {style} {form:?}");
                for j in road.jumps.iter().filter(|j| j.void) {
                    assert!(road.missing(j.at + j.leap / 2.0) && !road.missing(j.at) && !road.missing(j.at + j.leap));
                    assert!(road.lift(j.at + j.leap / 2.0) > 2.0);
                }
                if form == Form::Long {
                    assert_eq!(road.jumps.iter().filter(|j| j.leap == GREAT.0).count(), 1, "style {style}");
                }
            }
        }
    }

    #[test]
    fn the_flash_stays_at_the_edges() {
        let mut c = Canvas::new(SCREEN_W, SCREEN_H, 0);
        flash(&mut c, 0xffffff, 1.0);
        for (x, y) in [(0, 0), (319, 169), (0, 85), (319, 85), (160, 0), (160, 169)] {
            assert_ne!(c.get(x, y), Some(0), "{x} {y}");
        }
        for (x, y) in [(160, 85), (30, 30), (290, 140)] {
            assert_eq!(c.get(x, y), Some(0), "{x} {y}");
        }
    }
}
