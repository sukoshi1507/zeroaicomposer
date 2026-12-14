// SPDX-License-Identifier: MIT
//! The help, shown as a small demo: what the app is, the network at work (its real neurons while it writes the tune you
//! hear), the studio, the player, the library and the credits. Effects and timeline come from the family crate
//! `zerostack-cardputer3d`; the scene changes fall on bar lines of [`crate::tune`].

use crate::i18n::{tr, Lang, Str};
use crate::screens::Roll;
use crate::style::*;
use crate::tune::{self, STEP_SECS};
use crate::widgets::Painter;
use crate::{Canvas, Fonts, SCREEN_H, SCREEN_W};
use zeroaicomposer_core::music::{Form, Note, Timbre, Tune, BAR as BAR_STEPS};
use zerostack_cardputer3d::cardputer::Cardputer;
use zerostack_cardputer3d::demo::fx::{background, copper, fade, panel, wave_glyphs};
use zerostack_cardputer3d::demo::scope::scope;
use zerostack_cardputer3d::demo::starfield::Starfield;
use zerostack_cardputer3d::demo::tesseract::tesseract;
use zerostack_cardputer3d::demo::Timeline;
use zerostack_cardputer3d::synth::RATE;
use zerostack_cardputer3d::{hsv, smooth, v3, Camera, Scene, Surface, Xf, V3};

/// Bars of each scene (their total is the length of the tune).
const SCENE_BARS: [u32; 6] = [4, 6, 6, 6, 6, 4];
pub const TIMELINE: Timeline = Timeline::new(tune::BPM, &SCENE_BARS);
const TITLE: usize = 0;
const BRAIN: usize = 1;
const STUDIO: usize = 2;
const ROLL: usize = 3;
const KEEP: usize = 4;
const SCROLL_PX_PER_S: f32 = 55.0;

impl Surface for Canvas {
    fn width(&self) -> i32 {
        self.w
    }
    fn height(&self) -> i32 {
        self.h
    }
    fn set(&mut self, x: i32, y: i32, c: u32) {
        Canvas::set(self, x, y, c)
    }
    fn get(&self, x: i32, y: i32) -> Option<u32> {
        Canvas::get(self, x, y)
    }
    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        Canvas::fill_rect(self, x, y, w, h, c)
    }
}

fn centred(p: &mut Painter, s: &str, px: u32, bold: bool, color: u32, y: i32) {
    p.text_centered(s, px, bold, 0x000000, 1, y + 1, SCREEN_W, px as i32 + 4);
    p.text_centered(s, px, bold, color, 0, y, SCREEN_W, px as i32 + 4);
}

fn lines(p: &mut Painter, text: &str, y: i32, step: i32) {
    for (i, line) in text.lines().enumerate() {
        centred(p, line, 10, false, TEXT, y + i as i32 * step);
    }
}

/// The opening picture: the CardputerZero, with the notes of the tune leaping out of its screen.
fn device(canvas: &mut Canvas, t: f32, local: f32, kick: f32) {
    let cam = Camera { yaw: 0.0, pitch: -0.72, pivot: V3::default(), dist: 7.2, focal: 190.0, cx: 160.0, cy: 76.0 };
    let mut s = Scene::new(cam);
    // it drops into place, then sways
    let arrive = smooth(0.0, 1.6, local);
    let m = Xf { yaw: (t * 0.7).sin() * 0.45 + (1.0 - arrive) * 3.0, pitch: 0.0, roll: 0.0, pos: v3(0.0, (1.0 - arrive) * 2.5, 0.0) };
    let led = if kick > 0.4 { PRIMARY } else { 0x5a2a48 };
    Cardputer::new().led(led).with_back_edge().with_front_edge().draw(&mut s, &m);
    let step = t / STEP_SECS;
    for n in &tune::score().lead {
        let Some(midi) = n.midi else { continue };
        let age = (step - n.start as f32) * STEP_SECS;
        if !(0.0..1.4).contains(&age) {
            continue;
        }
        let side = if n.start % 4 < 2 { -1.0 } else { 1.0 };
        let pos = v3(side * (0.6 + age * 2.4), 0.5 + age * (f32::from(midi) - 76.0) * 0.12 + (age * 2.2).sin() * 0.4, 0.1);
        let spin = Xf { yaw: age * 4.0, pitch: age * 3.0, roll: 0.0, pos };
        let size = 0.26 * (1.0 - age / 1.5);
        s.cuboid(V3::default(), v3(size, size, size), hsv(f32::from(midi % 12) / 12.0, 0.6, 1.0), &spin);
    }
    s.paint(canvas);
}

/// The network at work: what goes in, its 160 neurons as they were when it wrote the note now sounding, what comes out.
fn brain(canvas: &mut Canvas, t: f32, kick: f32) {
    let Some(note) = tune::note_at(t) else { return };
    let (cols, cell) = (20, 8);
    let (x0, y0) = (SCREEN_W / 2 - cols * cell / 2, 53);
    // inputs on the left, the pitch head on the right
    for i in 0..4 {
        let y = y0 + 4 + i * 14;
        let pulse = ((t * 7.0 + i as f32 * 1.7).sin() * 0.5 + 0.5) * 0.6 + kick * 0.4;
        canvas.fill_circle(26.0, y as f32, 3.5, hsv(0.55, 0.7, 0.4 + pulse * 0.6));
        zerostack_cardputer3d::line(canvas, (31, y), (x0 - 4, y0 + 31), BORDER);
    }
    for (i, v) in note.neurons.iter().enumerate() {
        let (x, y) = (x0 + (i as i32 % cols) * cell, y0 + (i as i32 / cols) * cell);
        let level = f32::from(v.unsigned_abs()) / 127.0;
        // pink when positive, blue when negative
        let hue = if *v >= 0 { 0.91 } else { 0.54 };
        canvas.fill_rect(x, y, cell - 2, cell - 2, hsv(hue, 0.65, 0.12 + level * 0.88));
    }
    for i in 0..13 {
        let y = y0 + i * 5 - 3;
        let on = note.midi.is_some_and(|m| i32::from(m % 12) == (12 - i) % 12);
        zerostack_cardputer3d::line(canvas, (x0 + cols * cell + 2, y0 + 31), (282, y + 1), if on { PRIMARY } else { 0x261f2e });
        canvas.fill_rect(283, y, if on { 22 } else { 12 }, 4, if on { PRIMARY } else { BORDER });
    }
}

/// The section of the tune now playing, drawn as the player does, note after note.
fn live_roll(canvas: &mut Canvas, t: f32) {
    let first = (TIMELINE.starts()[ROLL] / STEP_SECS).round() as usize;
    let span = SCENE_BARS[ROLL] as usize * BAR_STEPS;
    let notes: Vec<Note> = tune::score()
        .lead
        .iter()
        .filter(|n| (first..first + span).contains(&n.start))
        .map(|n| Note { midi: n.midi, start: (n.start - first) as f32, len: n.len as f32 })
        .collect();
    let view = Tune {
        title: String::new(),
        key: None,
        bpm: tune::BPM as u16,
        notes,
        style: 0,
        form: Form::Short,
        band: false,
        timbre: Timbre::Bontempi,
        chords: Vec::new(),
        swing: 50,
    };
    let mut roll = Roll::fit(&view, 38, 35, 266, 61);
    let midis = || view.notes.iter().filter_map(|n| n.midi);
    roll.lo = midis().min().unwrap_or(69);
    roll.hi = midis().max().unwrap_or(93).max(roll.lo + 12);
    let at = (t / STEP_SECS - first as f32).max(0.0);
    let shown = view.notes.iter().filter(|n| n.start <= at).count();
    let lit = shown.checked_sub(1).filter(|i| at < view.notes[*i].start + view.notes[*i].len);
    roll.draw(canvas, &view.notes, shown, lit);
    roll.keyboard(canvas, 14, 20, lit.and_then(|i| view.notes[i].midi));
    canvas.fill_rect(roll.x_at(at.min(span as f32 - 1.0)), roll.y, 1, roll.h, TEXT);
}

pub fn render(canvas: &mut Canvas, fonts: &Fonts, lang: Lang, t: f32) {
    let t = t.rem_euclid(TIMELINE.length());
    let (scene, local) = TIMELINE.scene_at(t);
    let kick = TIMELINE.kick(t);
    match scene {
        TITLE => {
            background(canvas, t, 0.88, kick);
            device(canvas, t, local, kick);
        }
        BRAIN => {
            background(canvas, t, 0.62, kick);
            panel(canvas, 8, 14, SCREEN_W - 16, 108, SECOND);
            brain(canvas, t, kick);
        }
        STUDIO => {
            background(canvas, t, 0.8, kick);
            panel(canvas, 8, 14, SCREEN_W - 16, 108, PRIMARY);
        }
        ROLL => {
            background(canvas, t, 0.92, kick);
            panel(canvas, 8, 14, SCREEN_W - 16, 108, PRIMARY);
            live_roll(canvas, t);
        }
        KEEP => {
            background(canvas, t, 0.5, kick);
            panel(canvas, 8, 14, SCREEN_W - 16, 108, SECOND);
            scope(canvas, tune::pcm(), RATE, t, 18, 88, SCREEN_W - 36, 28, 0.9);
        }
        _ => {
            Starfield { count: 90, speed: 0.22, centre: (160, 66), sky: 0x07050c, star: 0xffd8ec }.draw(canvas, t);
            tesseract(canvas, t * 0.8, 160, 66, 62.0 + kick * 8.0, 0.9);
            fade(canvas, 0.55, 0x07050c); // behind the credits
        }
    }
    copper(canvas, 0, 9, t);
    Canvas::fill_rect(canvas, 0, 152, SCREEN_W, SCREEN_H - 152, BAR);
    // every scene comes out of the dark
    fade(canvas, 1.0 - local / 0.35, 0x000000);

    let s = |k: Str| tr(lang, k);
    let mut p = Painter { canvas, fonts };
    match scene {
        TITLE => {
            centred(&mut p, "ZERO AI COMPOSER", 19, true, PRIMARY, 13);
            centred(&mut p, s(Str::HelpTagline), 10, false, TEXT, 110);
        }
        BRAIN => {
            centred(&mut p, s(Str::HelpBrainTitle), 12, true, SECOND, 18);
            centred(&mut p, s(Str::HelpBrain), 9, false, TEXT, 36);
        }
        STUDIO => {
            centred(&mut p, s(Str::HelpStudioTitle), 12, true, PRIMARY, 18);
            lines(&mut p, s(Str::HelpStudio), 37, 16);
        }
        ROLL => {
            centred(&mut p, s(Str::HelpRollTitle), 12, true, PRIMARY, 18);
            for (i, line) in s(Str::HelpRoll).lines().enumerate() {
                centred(&mut p, line, 9, false, TEXT, 98 + i as i32 * 11);
            }
        }
        KEEP => {
            centred(&mut p, s(Str::HelpKeepTitle), 12, true, SECOND, 18);
            lines(&mut p, s(Str::HelpKeep), 38, 15);
        }
        _ => {
            centred(&mut p, s(Str::HelpCreditsTitle), 12, true, PRIMARY, 18);
            lines(&mut p, s(Str::HelpCredits), 60, 16);
        }
    }
    // the wavy scroller, in every scene
    let text = s(Str::HelpScroller);
    let advance = |c: &str| fonts.width(c, 11, true);
    let width: i32 = text.chars().map(|c| advance(&c.to_string()) + 1).sum();
    let x = SCREEN_W - ((t * SCROLL_PX_PER_S) as i32).rem_euclid(width + SCREEN_W);
    let (glyphs, _) = wave_glyphs(text, x, 130, t, 4.0, 0.8, advance);
    for g in glyphs.iter().filter(|g| g.x > -24 && g.x < SCREEN_W) {
        p.text(&g.ch, 11, true, 0x000000, g.x + 1, g.y + 1, None);
        p.text(&g.ch, 11, true, g.color, g.x, g.y, None);
    }
    centred(&mut p, s(Str::HelpKeys), 9, false, DIM, 154);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::LANGS;

    #[test]
    fn every_line_fits_the_screen_and_every_scene_renders() {
        for lang in LANGS {
            let Ok(fonts) = Fonts::load(lang) else { return }; // skipped without Noto CJK
            let texts = [
                (Str::HelpTagline, 10),
                (Str::HelpBrain, 9),
                (Str::HelpStudio, 10),
                (Str::HelpRoll, 9),
                (Str::HelpKeep, 10),
                (Str::HelpCredits, 10),
                (Str::HelpKeys, 9),
            ];
            for (k, px) in texts {
                for line in tr(lang, k).lines() {
                    assert!(fonts.width(line, px, false) <= SCREEN_W - 22, "{lang:?} {line}");
                }
            }
            let mut c = Canvas::new(SCREEN_W, SCREEN_H, 0);
            for start in TIMELINE.starts() {
                render(&mut c, &fonts, lang, start + 1.0);
            }
        }
    }
}
