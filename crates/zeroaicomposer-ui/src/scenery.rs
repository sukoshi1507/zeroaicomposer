// SPDX-License-Identifier: MIT
//! The worlds a ride goes through, one for each family of styles: a city at night, a canyon at dusk, a sea with its
//! islands, and open space with rings around the track. Each has its sky (painted flat) and what stands around the
//! track (in 3D).

use crate::i18n::Str;
use crate::raster::{blend, p3, Camera, Painter3d, P3};
use crate::style::CREAM;
use crate::surf::{chance, Pose, CYAN, MAGENTA};
use crate::{Canvas, Rgb, SCREEN_H, SCREEN_W};

pub use zeroaicomposer_core::surf::Theme;

/// How a world looks.
pub(crate) trait Looks: Copy {
    fn name(self) -> Str;
    fn zenith(self) -> Rgb;
    /// The colour along the horizon, warmed by what the music is doing.
    fn glow(self, tint: Rgb) -> Rgb;
    fn ground(self) -> Rgb;
}

impl Looks for Theme {
    fn name(self) -> Str {
        match self {
            Theme::City => Str::SurfCity,
            Theme::Canyon => Str::SurfCanyon,
            Theme::Ocean => Str::SurfOcean,
            Theme::Space => Str::SurfSpace,
        }
    }

    fn zenith(self) -> Rgb {
        match self {
            Theme::City => 0x080714,
            Theme::Canyon => 0x1c0d30,
            Theme::Ocean => 0x04122c,
            Theme::Space => 0x010106,
        }
    }

    fn glow(self, tint: Rgb) -> Rgb {
        match self {
            Theme::City => blend(0x3a1a5e, tint, 0.45),
            Theme::Canyon => blend(0xd8602c, tint, 0.3),
            Theme::Ocean => blend(0x34a6b4, tint, 0.3),
            Theme::Space => blend(0x0c0a26, tint, 0.2),
        }
    }

    fn ground(self) -> Rgb {
        match self {
            Theme::City => 0x0b0916,
            Theme::Canyon => 0x35140f,
            Theme::Ocean => 0x05283c,
            Theme::Space => 0x010106,
        }
    }
}

fn heading(camera: &Camera) -> f32 {
    camera.ahead.x.atan2(camera.ahead.z)
}

/// Where something far off at `bearing` shows across the screen.
fn across(camera: &Camera, bearing: f32) -> f32 {
    160.0 + (bearing - heading(camera)).clamp(-1.35, 1.35).tan() * camera.focal
}

fn sun(c: &mut Canvas, x: f32, y: f32, r: f32, halo: Rgb, face: Rgb, slits: Rgb) {
    c.fill_circle(x, y, r + 5.0, halo);
    c.fill_circle(x, y, r, face);
    for k in 0..4 {
        let line = (y + 1.0) as i32 + k * 5;
        let half = (r * r - (line as f32 - y).powi(2)).max(0.0).sqrt() as i32;
        c.fill_rect(x as i32 - half, line, half * 2 + 1, 1 + k / 2, slits);
    }
}

fn stars(c: &mut Canvas, camera: &Camera, count: i32, spread: i32, pulse: f32) {
    let turn = heading(camera) * 220.0;
    for i in 0..count {
        let x = ((i * 73 + 11) as f32 - turn).rem_euclid(480.0) as i32;
        let y = (i * 37 + 5) % spread + (camera.horizon(x as f32) - 80.0) as i32;
        let bright = 0.3 + 0.55 * pulse * f32::from(u8::from(i % 3 == 0)) + 0.3 * f32::from(u8::from(i % 11 == 0));
        c.set(x, y, blend(0x080714, CREAM, bright));
    }
}

/// A line of shapes on the horizon: `height` gives how tall it stands at a bearing.
fn skyline(c: &mut Canvas, camera: &Camera, step: i32, color: Rgb, height: impl Fn(f32) -> f32) {
    for x in (0..SCREEN_W).step_by(step as usize) {
        let bearing = heading(camera) + ((x as f32 - 160.0) / camera.focal).atan();
        let tall = height(bearing).max(0.0) as i32;
        let base = camera.horizon(x as f32).round() as i32;
        c.fill_rect(x, base - tall, step, tall + 1, color);
    }
}

/// Everything far away, turning and tilting with the eye.
pub fn sky(c: &mut Canvas, camera: &Camera, theme: Theme, tint: Rgb, pulse: f32, seed: u32, secs: f32) {
    let (zenith, low, ground) = (theme.zenith(), theme.glow(tint), theme.ground());
    for x in (0..SCREEN_W).step_by(4) {
        let line = camera.horizon(x as f32 + 2.0).round() as i32;
        for y in (0..SCREEN_H).step_by(3) {
            let color = if y < line {
                blend(low, zenith, ((line - y) as f32 / 95.0).powf(0.8))
            } else {
                blend(low, ground, ((y - line) as f32 / if theme == Theme::Space { 80.0 } else { 40.0 }).sqrt())
            };
            c.fill_rect(x, y, 4, 3, color);
        }
    }
    let phase = chance(1, seed) * 6.0;
    match theme {
        Theme::City => {
            stars(c, camera, 30, 46, pulse);
            let mx = across(camera, -0.35);
            let my = camera.horizon(mx.clamp(0.0, 320.0)) - 44.0;
            c.fill_circle(mx, my, 11.0, 0xdfe8ff);
            c.fill_circle(mx + 5.0, my - 3.0, 10.0, blend(low, zenith, 0.5));
            let blocks = |bearing: f32, fine: f32, salt: u32| chance((bearing * fine).floor() as i32, seed ^ salt);
            skyline(c, camera, 3, blend(0x1d1440, tint, 0.2), |b| 5.0 + 19.0 * blocks(b, 17.0, 3));
            skyline(c, camera, 3, 0x120e26, |b| 3.0 + 11.0 * blocks(b, 26.0, 4));
            // lit windows
            for x in (0..SCREEN_W).step_by(6) {
                let bearing = heading(camera) + ((x as f32 - 160.0) / camera.focal).atan();
                let k = (bearing * 41.0).floor() as i32;
                if chance(k, seed ^ 5) < 0.55 {
                    let y = camera.horizon(x as f32) as i32 - 2 - (chance(k, seed ^ 6) * 8.0) as i32;
                    c.fill_rect(x, y, 2, 1, if k & 1 == 0 { 0x8fd8e8 } else { 0xf0b8d8 });
                }
            }
        }
        Theme::Canyon => {
            stars(c, camera, 14, 24, pulse);
            let sx = across(camera, 0.0);
            let sy = camera.horizon(sx.clamp(0.0, 320.0)) - 20.0;
            sun(c, sx, sy, 22.0 + 3.0 * pulse, blend(low, 0xffd070, 0.4), 0xffdf9a, blend(low, 0xff9040, 0.5));
            // flat-topped rocks in steps, two rows of them
            let mesa = |b: f32, fine: f32, salt: u32| {
                let cell = (b * fine).floor() as i32;
                let h = chance(cell, seed ^ salt);
                if h < 0.4 {
                    3.0
                } else {
                    (h * 4.0).floor() * 6.0
                }
            };
            skyline(c, camera, 2, blend(0x8a3550, tint, 0.18), |b| mesa(b, 9.0, 11) + 3.0);
            skyline(c, camera, 2, 0x521d2c, |b| mesa(b, 15.0, 12) * 0.55);
        }
        Theme::Ocean => {
            stars(c, camera, 22, 40, pulse);
            let sx = across(camera, 0.12);
            let sy = camera.horizon(sx.clamp(0.0, 320.0)) - 15.0;
            sun(c, sx, sy, 20.0 + 3.0 * pulse, blend(low, 0xfff0c0, 0.35), 0xfff2cc, blend(low, 0xffc890, 0.4));
            skyline(c, camera, 2, blend(0x0d4a62, tint, 0.15), |b| {
                ((b * 6.0 + phase).sin() * 14.0 - 6.0).max(0.0) + ((b * 23.0).sin() * 2.0).max(0.0)
            });
            // the sun on the water, and the swell
            for k in 0..70 {
                let depth = chance(k, seed ^ 21);
                let y = 3.0 + depth * depth * 70.0;
                let shine = k < 28;
                let drift = (secs * (3.0 + 9.0 * chance(k, seed ^ 23)) + 480.0 * chance(k, seed ^ 22) - heading(camera) * 200.0)
                    .rem_euclid(400.0)
                    - 40.0;
                let x = if shine { sx + (chance(k, seed ^ 22) - 0.5) * (16.0 + y) + (secs * 5.0 + k as f32).sin() * 3.0 } else { drift };
                let wide = 2 + (y / 6.0) as i32;
                let color = if shine { blend(0xfff2cc, low, y / 90.0) } else { blend(low, 0x9ae8f0, 0.4) };
                c.fill_rect(x as i32 - wide / 2, (camera.horizon(x.clamp(0.0, 320.0)) + y) as i32, wide, 1, color);
            }
        }
        Theme::Space => {
            // clouds of gas
            for k in 0..3 {
                let x = across(camera, -0.8 + 0.8 * k as f32 + chance(k, seed) * 0.4);
                let y = camera.horizon(x.clamp(0.0, 320.0)) - 40.0 + 50.0 * chance(k, seed ^ 31);
                let color = [0x6a2c9a, 0x1f5c96, 0x92306a][k as usize];
                for ring in 0..4 {
                    let r = 46.0 - ring as f32 * 10.0;
                    soft(c, x, y, r, color, 20 + ring * 6);
                }
            }
            stars(c, camera, 150, 190, pulse);
            let x = across(camera, 0.3);
            let y = camera.horizon(x.clamp(0.0, 320.0)) - 28.0;
            c.fill_circle(x, y, 24.0 + pulse, blend(tint, 0x1a1030, 0.35));
            c.fill_circle(x - 5.0, y - 5.0, 17.0, blend(tint, CREAM, 0.25));
            c.fill_circle(x + 3.0, y + 3.0, 16.0, blend(tint, 0x1a1030, 0.2));
            // its ring, seen almost from the side
            for k in -44..=44 {
                let along = k as f32 / 44.0;
                let dip = (1.0 - along * along).sqrt() * 8.0;
                for side in [dip, -dip] {
                    if side > 0.0 || along.abs() > 0.55 {
                        c.fill_rect((x + k as f32) as i32, (y + side + along * 7.0) as i32, 1, 2, blend(CREAM, tint, 0.45));
                    }
                }
            }
        }
    }
}

/// A faint disc.
fn soft(c: &mut Canvas, x: f32, y: f32, r: f32, color: Rgb, alpha: u8) {
    let r2 = r * r;
    for dy in (-(r as i32)..=r as i32).step_by(1) {
        let half = (r2 - (dy * dy) as f32).max(0.0).sqrt() as i32;
        for dx in -half..=half {
            c.blend(x as i32 + dx, y as i32 + dy, color, alpha);
        }
    }
}

/// Directions level with the ground at a place of the track: across it and along it.
fn level(p: &Pose) -> (P3, P3) {
    (p3(p.yaw.cos(), 0.0, -p.yaw.sin()), p3(p.yaw.sin(), 0.0, p.yaw.cos()))
}

/// A spot beside the track, on the ground: returns what places points around it (across, up, along).
fn beside(p: &Pose, out: f32) -> impl Fn(f32, f32, f32) -> P3 {
    let (side, forth) = level(p);
    let mut foot = p.at.plus(side, out);
    foot.y = p.floor;
    move |x, h, z| p3(foot.x + side.x * x + forth.x * z, foot.y + h, foot.z + side.z * x + forth.z * z)
}

/// A box without its back: the face towards us, the face towards the track, the top.
#[allow(clippy::too_many_arguments)] // a position, a size and a style
fn slab(s: &mut Painter3d, at: &impl Fn(f32, f32, f32) -> P3, near: f32, w: f32, d: f32, from: f32, to: f32, front: Rgb, flank: Rgb) {
    s.quad(at(-w, from, -d), at(w, from, -d), at(w, to, -d), at(-w, to, -d), front);
    s.quad(at(near, from, -d), at(near, from, d), at(near, to, d), at(near, to, -d), flank);
}

fn tower(s: &mut Painter3d, p: &Pose, side: f32, pick: &impl Fn(u32) -> f32) {
    let (w, d) = (0.8 + 1.8 * pick(2), 0.8 + 1.6 * pick(3));
    let at = beside(p, side * (4.4 + w + 13.0 * pick(1)));
    let top = (p.at.y - p.floor) - 1.5 + 9.0 * pick(4) * pick(4);
    let near = -side * w;
    slab(s, &at, near, w, d, 0.0, top, 0x17162e, 0x272347);
    let lamp = if pick(5) < 0.5 { CYAN } else { MAGENTA };
    s.quad(at(-w, top, -d - 0.02), at(w, top, -d - 0.02), at(w, top + 0.16, -d - 0.02), at(-w, top + 0.16, -d - 0.02), lamp);
    let out = near - side * 0.03;
    for floor in 1..4 {
        let h = top - floor as f32 * 1.1;
        if h > 0.5 && pick(10 + floor) < 0.7 {
            s.quad(
                at(out, h, -d * 0.8),
                at(out, h, d * 0.8),
                at(out, h + 0.22, d * 0.8),
                at(out, h + 0.22, -d * 0.8),
                blend(lamp, 0x272347, 0.35),
            );
        }
    }
}

/// A rock with a flat top, its layers showing.
fn mesa(s: &mut Painter3d, p: &Pose, side: f32, pick: &impl Fn(u32) -> f32) {
    let (w, d) = (1.6 + 2.6 * pick(2), 1.4 + 2.0 * pick(3));
    let at = beside(p, side * (4.8 + w + 12.0 * pick(1)));
    let top = (p.at.y - p.floor) - 3.0 + 9.0 * pick(4) * pick(4);
    let near = -side * w;
    let layers = [
        (0.0, 0.45, 0x5e2224, 0x833428),
        (0.45, 0.68, 0x8c3d2a, 0xb85a32),
        (0.68, 0.76, 0x6a2a2a, 0x8c3d2a),
        (0.76, 1.0, 0xa84e2e, 0xdc7a3c),
    ];
    for (i, &(from, to, front, flank)) in layers.iter().enumerate() {
        // each layer a little narrower than the one below
        let slim = 1.0 - 0.07 * i as f32;
        slab(s, &at, near * slim, w * slim, d * slim, top * from, top * to, front, flank);
    }
    let slim = 0.79;
    s.quad(
        at(-w * slim, top, -d * slim),
        at(w * slim, top, -d * slim),
        at(w * slim, top, d * slim),
        at(-w * slim, top, d * slim),
        0xf09a52,
    );
}

/// A natural arch of rock over the track.
fn rock_arch(s: &mut Painter3d, p: &Pose) {
    let shape = [(-3.9, -1.5), (-3.7, 2.3), (-2.0, 3.9), (0.4, 4.3), (2.6, 3.6), (3.8, 1.8), (3.9, -1.5)];
    for pair in shape.windows(2) {
        let ((x, h), (xx, hh)) = (pair[0], pair[1]);
        let (k, kk) = (1.28, 1.22);
        s.quad(p.placed(x, h, 0.0), p.placed(xx, hh, 0.0), p.placed(xx * kk, hh * kk, 0.0), p.placed(x * k, h * k, 0.0), 0x9a452c);
        s.quad(p.placed(x, h, 0.0), p.placed(xx, hh, 0.0), p.placed(xx, hh, 1.4), p.placed(x, h, 1.4), 0x4c1c20);
    }
}

/// An island with its palm, or now and then a lighthouse.
fn island(s: &mut Painter3d, p: &Pose, side: f32, pick: &impl Fn(u32) -> f32, secs: f32) {
    let r = 1.4 + 2.2 * pick(2);
    let at = beside(p, side * (5.0 + r + 13.0 * pick(1)));
    let rise = 0.5 + 1.3 * pick(3);
    let corners = [(-1.0, -0.3), (-0.4, -1.0), (0.6, -0.8), (1.0, 0.2), (0.3, 1.0), (-0.7, 0.7)];
    for (i, &(x, z)) in corners.iter().enumerate() {
        let (xx, zz): (f32, f32) = corners[(i + 1) % corners.len()];
        s.quad(
            at(x * r * 1.2, 0.02, z * r * 1.2),
            at(xx * r * 1.2, 0.02, zz * r * 1.2),
            at(xx * r, 0.25, zz * r),
            at(x * r, 0.25, z * r),
            0xdcbc7c,
        );
        s.tri(at(x * r, 0.25, z * r), at(xx * r, 0.25, zz * r), at(0.0, rise, 0.0), if i % 2 == 0 { 0x1f7a58 } else { 0x2a9468 });
    }
    // up to the level of the track and about, so that the palms are seen
    let tall = (p.at.y - p.floor) - 2.5 + 4.0 * pick(4);
    if pick(5) < 0.12 {
        slab(s, &at, -side * 0.45, 0.45, 0.45, 0.0, tall, 0xe8e0d0, 0xc4b8b0);
        slab(s, &at, -side * 0.47, 0.47, 0.47, tall * 0.55, tall * 0.7, 0xd84a4a, 0xb03a42);
        let blink = if (secs * 2.0 + pick(6) * 6.0).sin() > 0.2 { 0xfff6a0 } else { 0x8a7a40 };
        slab(s, &at, -side * 0.65, 0.65, 0.65, tall, tall + 0.8, blink, blink);
        return;
    }
    let lean = (pick(6) - 0.5) * 1.6 + (secs * 1.3 + pick(7) * 6.0).sin() * 0.12;
    s.quad(at(-0.16, rise, 0.0), at(0.16, rise, 0.0), at(lean + 0.11, tall, 0.0), at(lean - 0.11, tall, 0.0), 0x8a5a3c);
    for (i, &(x, h, z)) in [(-1.8, -0.5, 0.2), (1.8, -0.4, -0.2), (-1.1, 0.5, -0.9), (1.2, 0.6, 0.8), (0.1, -0.2, -1.6)].iter().enumerate()
    {
        let tip = at(lean + x, tall + h, z);
        s.tri(at(lean - 0.15, tall + 0.1, 0.0), at(lean + 0.15, tall - 0.25, 0.0), tip, if i % 2 == 0 { 0x3ec27a } else { 0x2c9c66 });
    }
}

/// A tumbling stone, drifting anywhere around.
fn asteroid(s: &mut Painter3d, p: &Pose, side: f32, pick: &impl Fn(u32) -> f32, secs: f32, tint: Rgb) {
    let r = 0.35 + 1.5 * pick(2) * pick(2);
    let centre = p.at.plus(level(p).0, side * (5.0 + 14.0 * pick(1))).plus(p3(0.0, 1.0, 0.0), -7.0 + 15.0 * pick(3));
    let (a, b) = (secs * (0.3 + pick(4)) + pick(5) * 6.0).sin_cos();
    let axes = [p3(b, a * 0.4, a), p3(-a * 0.4, 1.0, 0.2), p3(-a, 0.2, b)];
    let tips: Vec<(P3, P3)> = axes
        .iter()
        .enumerate()
        .map(|(i, &v)| (centre.plus(v, r * (0.7 + 0.6 * pick(6 + i as u32))), centre.plus(v, -r * (0.7 + 0.6 * pick(9 + i as u32)))))
        .collect();
    for k in 0..8 {
        let face = [
            if k & 1 == 0 { tips[0].0 } else { tips[0].1 },
            if k & 2 == 0 { tips[1].0 } else { tips[1].1 },
            if k & 4 == 0 { tips[2].0 } else { tips[2].1 },
        ];
        let light = if k & 2 == 0 { 0.35 } else { 0.05 } + if k & 1 == 0 { 0.2 } else { 0.0 };
        s.tri(face[0], face[1], face[2], blend(blend(0x2a2340, tint, 0.25), CREAM, light));
    }
}

/// A great ring around the track, all the colours of a prism, turning slowly.
fn prism_ring(s: &mut Painter3d, p: &Pose, secs: f32, pulse: f32) {
    const INKS: [Rgb; 6] = [0x6bceff, 0x82a2ff, 0xbd8dff, 0xff99ce, 0xffe3b7, 0x6af1f1];
    const PARTS: i32 = 30;
    let turn = secs * 0.25;
    let point = |a: f32, r: f32, z: f32| p.placed(a.cos() * r, 1.2 + a.sin() * r, z);
    for k in 0..PARTS {
        let a = turn + k as f32 / PARTS as f32 * std::f32::consts::TAU;
        let b = turn + (k + 1) as f32 / PARTS as f32 * std::f32::consts::TAU;
        let ink = blend(INKS[(k / 5) as usize % 6], INKS[(k / 5 + 1) as usize % 6], (k % 5) as f32 / 5.0);
        let ink = blend(ink, CREAM, pulse * 0.5);
        s.quad(point(a, 6.6, 0.0), point(b, 6.6, 0.0), point(b, 7.5, 0.5), point(a, 7.5, 0.5), ink);
        s.quad(point(a, 7.5, 0.5), point(b, 7.5, 0.5), point(b, 8.0, 0.0), point(a, 8.0, 0.0), blend(ink, 0x100a28, 0.55));
        // shards around it
        if k % 3 == 0 {
            s.tri(point(a, 8.8, -0.4), point(a + 0.07, 10.4, 0.0), point(a + 0.14, 8.9, 0.4), blend(ink, 0x100a28, 0.25));
        }
    }
}

/// Legs from the deck down to the ground.
fn legs(s: &mut Painter3d, p: &Pose, color: Rgb) {
    for side in [-1.0f32, 1.0] {
        let top = p.placed(side * 1.1, -0.5, 0.0);
        let foot = p3(top.x, p.floor, top.z);
        s.quad(top.plus(p.right, -0.13), top.plus(p.right, 0.13), foot.plus(p.right, 0.13), foot.plus(p.right, -0.13), color);
    }
}

/// A thin line across the ground, `from` and `to` units from the middle.
fn on_ground(s: &mut Painter3d, p: &Pose, from: f32, to: f32, color: Rgb) {
    let at = beside(p, 0.0);
    s.quad(at(from, 0.02, 0.0), at(to, 0.02, 0.0), at(to, 0.02, 0.16), at(from, 0.02, 0.16), color);
}

/// What stands around the cross-section `i` of the track.
#[allow(clippy::too_many_arguments)] // a position, a size and a style
pub(crate) fn around(s: &mut Painter3d, theme: Theme, p: &Pose, i: i32, seed: u32, tint: Rgb, pulse: f32, secs: f32) {
    let pick = |side: f32| move |salt: u32| chance(i * 2 + i32::from(side > 0.0), seed ^ salt);
    let every = |n: i32| i.rem_euclid(n) == 0;
    match theme {
        Theme::City => {
            if every(4) {
                for side in [-1.0f32, 1.0] {
                    if pick(side)(0) < 0.75 {
                        tower(s, p, side, &pick(side));
                    }
                }
            }
            if every(7) {
                legs(s, p, 0x33254f);
                on_ground(s, p, -30.0, 30.0, blend(0x080714, tint, 0.45));
            }
        }
        Theme::Canyon => {
            if every(6) {
                for side in [-1.0f32, 1.0] {
                    if pick(side)(0) < 0.75 {
                        mesa(s, p, side, &pick(side));
                    }
                }
            }
            if every(53) {
                rock_arch(s, p);
            }
            if every(8) {
                legs(s, p, 0x4c1c20);
                // ripples in the sand
                on_ground(s, p, -26.0 + 9.0 * pick(1.0)(7), -7.0, 0x6e2e20);
                on_ground(s, p, 7.0, 26.0 - 9.0 * pick(1.0)(8), 0x6e2e20);
            }
        }
        Theme::Ocean => {
            if every(7) {
                for side in [-1.0f32, 1.0] {
                    if pick(side)(0) < 0.62 {
                        island(s, p, side, &pick(side), secs);
                    }
                }
            }
            if every(9) {
                legs(s, p, 0x1c4a66);
            }
            if every(3) {
                let x = (pick(1.0)(9) - 0.5) * 44.0;
                on_ground(s, p, x, x + 1.5 + 2.0 * pulse, blend(0x2f8ca0, tint, 0.25));
            }
        }
        Theme::Space => {
            if every(3) {
                let side = if chance(i, seed ^ 41) < 0.5 { -1.0 } else { 1.0 };
                asteroid(s, p, side, &pick(side), secs, tint);
            }
            if every(46) && i > 20 {
                prism_ring(s, p, secs, pulse);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_world_has_its_styles() {
        for world in [Theme::City, Theme::Canyon, Theme::Ocean, Theme::Space] {
            assert_eq!((0..16).filter(|&s| Theme::of_style(s) == world).count(), 4, "{world:?}");
        }
    }
}
