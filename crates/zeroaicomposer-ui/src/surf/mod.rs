// SPDX-License-Identifier: MIT
//! The surf as seen on the screen: a track hanging in the air, in the manner of anti-gravity racers. It bends, banks,
//! climbs while the music holds back and plunges when it breaks out, and throws the ship off its crests; lines and gates
//! cross it on the beats. The world around it is [`crate::scenery`].

mod hud;
mod props;
mod road;
#[cfg(test)]
mod tests;
mod world;

use hud::{centred, hud, menu, results};
pub use hud::{gesture, level_name};
use props::*;
pub(crate) use road::Pose;
pub use road::Road;
use world::*;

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

/// Something between 0 and 1 that never changes for the same `i` and `salt`.
pub(crate) fn chance(i: i32, salt: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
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
