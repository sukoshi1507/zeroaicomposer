// SPDX-License-Identifier: MIT
//! One picture of the ride: the road ahead, the ship, the flashes and the streaks.

use super::*;

/// Where the ship is across the track, and how much it leans into its move.
pub(super) fn aside(run: &Run, secs: f32) -> (f32, f32) {
    let (lane, speed) = run.across(secs);
    ((lane - f32::from(LANES - 1) / 2.0) * LANE, (speed / 8.0).clamp(-1.2, 1.2))
}

/// How the ship flies at one instant.
pub(super) struct Flight {
    pub(super) x: f32,
    pub(super) lean: f32,
    /// Turned around its long axis, in a corkscrew.
    pub(super) roll: f32,
    /// Above the deck, on a jump.
    pub(super) lift: f32,
    /// How far its jets reach, 0 at rest to 1 at the top multiplier.
    pub(super) drive: f32,
    pub(super) body: Rgb,
    /// There is a deck below to carry its shadow.
    pub(super) grounded: bool,
}

pub(super) fn ship(s: &mut Painter3d, p: &Pose, f: &Flight, secs: f32, tint: Rgb) {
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
pub(super) fn fading(at: Option<f32>, secs: f32, last: f32) -> f32 {
    at.map_or(0.0, |at| if secs < at { 0.0 } else { (1.0 - (secs - at) / last).max(0.0) })
}

/// Streaks flying past the edges of the screen.
pub(super) fn streaks(c: &mut Canvas, secs: f32, seed: u32, strength: f32, color: Rgb) {
    for k in 0..16 {
        let (along, angle) = ((secs * 2.3 + chance(k, seed)).fract(), chance(k, seed ^ 77) * std::f32::consts::TAU);
        for step in 0..(6.0 + 16.0 * along * strength) as i32 {
            let r = 70.0 + along * 130.0 + step as f32;
            c.blend(160 + (angle.cos() * r) as i32, 70 + (angle.sin() * r * 0.6) as i32, color, (150.0 * strength.min(1.0)) as u8);
        }
    }
}

/// A light at the edges of the screen, `strength` from 0 to 1; the middle, where one looks, stays as it is.
pub(super) fn flash(c: &mut Canvas, color: Rgb, strength: f32) {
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

pub(super) fn world(c: &mut Canvas, road: &Road, track: &Track, run: &Run, secs: f32) {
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
