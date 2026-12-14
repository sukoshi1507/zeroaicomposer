// SPDX-License-Identifier: MIT
//! What is written over the road: score, menu and results.

use super::*;

pub(super) fn shadowed(p: &mut Painter, s: &str, px: u32, color: Rgb, x: i32, y: i32) {
    p.text(s, px, true, 0x000000, x + 1, y + 1, None);
    p.text(s, px, true, color, x, y, None);
}

pub(super) fn centred(p: &mut Painter, s: &str, px: u32, color: Rgb, y: i32) {
    let w = p.fonts.width(s, px, true);
    shadowed(p, s, px, color, (SCREEN_W - w) / 2, y);
}

pub(super) fn hud(p: &mut Painter, l: Lang, scene: &Scene, secs: f32) {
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

pub(super) const PANEL: i32 = 28;

pub(super) fn line(p: &mut Painter, s: &str, px: u32, bold: bool, color: Rgb, y: i32) {
    p.text_centered(s, px, bold, color, PANEL, y, SCREEN_W - 2 * PANEL, px as i32 + 5);
}

/// Before the start: the piece, its world, the level to choose and the best score at that level.
pub(super) fn menu(p: &mut Painter, l: Lang, scene: &Scene) {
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

pub(super) fn results(p: &mut Painter, l: Lang, scene: &Scene) {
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
