// SPDX-License-Identifier: MIT
//! What stands on the road and beside it.

use super::*;

/// Blue when calm, pink, then gold when everything plays.
pub(super) fn heat(energy: f32) -> Rgb {
    if energy < 0.55 {
        blend(0x4a5cff, 0xff4fae, (energy - 0.15) / 0.4)
    } else {
        blend(0xff4fae, 0xffb23c, (energy - 0.55) / 0.35)
    }
}

/// The deck from `a` to `b`: lanes, dividers, shoulders, glowing rails, walls outside the turns and a skirt below.
pub(super) fn deck(s: &mut Painter3d, a: &Pose, b: &Pose, i: i32, tint: Rgb, pulse: f32) {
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
pub(super) fn ramp(s: &mut Painter3d, road: &Road, jump: f32, secs: f32) {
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
pub(super) fn gate(s: &mut Painter3d, p: &Pose, lamp: Rgb) {
    let shape = [(-2.45, 0.0), (-2.7, 1.9), (-1.7, 3.2), (1.7, 3.2), (2.7, 1.9), (2.45, 0.0)];
    for pair in shape.windows(2) {
        let ((x, h), (xx, hh)) = (pair[0], pair[1]);
        let thick = |x: f32, h: f32, k: f32, z: f32| p.placed(x * k, h * k, z);
        s.quad(thick(x, h, 1.0, 0.0), thick(xx, hh, 1.0, 0.0), thick(xx, hh, 1.09, 0.0), thick(x, h, 1.09, 0.0), lamp);
        s.quad(thick(x, h, 1.0, 0.0), thick(xx, hh, 1.0, 0.0), thick(xx, hh, 1.0, 0.45), thick(x, h, 1.0, 0.45), blend(lamp, NIGHT, 0.65));
    }
}

/// Walls and a roof from `a` to `b`: the passage where the music empties out.
pub(super) fn tunnel(s: &mut Painter3d, a: &Pose, b: &Pose, i: i32, tint: Rgb, pulse: f32) {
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
pub(super) fn finish(s: &mut Painter3d, p: &Pose) {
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
pub(super) enum Ribbon {
    Ahead,
    Held,
    Lost,
}

/// A ribbon of water light lying on its lane from `from` to `to`, in units of track.
pub(super) fn ribbon(s: &mut Painter3d, road: &Road, x: f32, (from, to): (f32, f32), state: Ribbon, secs: f32) {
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

pub(super) fn scenery_and_beats(s: &mut Painter3d, road: &Road, track: &Track, here: f32, secs: f32, tint: Rgb, pulse: f32) {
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

pub(super) fn gem(s: &mut Painter3d, p: &Pose, x: f32, spin: f32, color: Rgb) {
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
pub(super) fn glow(s: &mut Painter3d, p: &Pose, x: f32, color: Rgb) {
    s.quad(
        p.placed(x - 0.34, 0.02, 0.0),
        p.placed(x, 0.02, 0.3),
        p.placed(x + 0.34, 0.02, 0.0),
        p.placed(x, 0.02, -0.3),
        blend(color, 0x1d1b33, 0.55),
    );
}

pub(super) fn block(s: &mut Painter3d, p: &Pose, x: f32, hit: bool) {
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
pub(super) fn portico(s: &mut Painter3d, p: &Pose, open: u8, pulse: f32) {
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
pub(super) fn hoop(s: &mut Painter3d, p: &Pose, x: f32, color: Rgb) {
    let rim = |k: i32, r: f32| {
        let (a, b) = (k as f32 * std::f32::consts::TAU / 10.0).sin_cos();
        p.placed(x + b * r, 0.6 + a * r, 0.0)
    };
    for k in 0..10 {
        s.quad(rim(k, 0.55), rim(k + 1, 0.55), rim(k + 1, 0.68), rim(k, 0.68), if k % 2 == 0 { color } else { blend(color, TEXT, 0.6) });
    }
}
