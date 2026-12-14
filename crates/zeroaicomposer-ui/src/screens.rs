// SPDX-License-Identifier: MIT
//! The three screens: the studio (settings), the player (piano roll, export menu) and the library of saved melodies.
//! The help demo covers them.

use crate::i18n::{sound_name, style_name, tr, Lang, Str};
use crate::style::*;
use crate::widgets::Painter;
use crate::{Canvas, Fonts, Rgb, SCREEN_H, SCREEN_W};
use zeroaicomposer_core::export::{Format, FORMATS};
use zeroaicomposer_core::library::Entry;
use zeroaicomposer_core::music::{midi_name, Form, Note, Tune, BAR as BAR_STEPS, NOTE_NAMES, PHRASE};
use zeroaicomposer_core::settings::{Row, Settings, BOLDNESS, ROWS, VOLUMES};
use zeroaicomposer_core::song::{section_at, sections, Section};

/// How many lines of the studio are seen at once.
pub const VISIBLE_ROWS: usize = 6;
pub const ROW_H: i32 = 20;
pub const LIST_ROWS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// The notes appear one by one.
    Writing {
        shown: usize,
    },
    /// The sound is being made.
    Preparing,
    /// Seconds into the melody.
    Playing {
        secs: f32,
    },
    Done,
}

pub enum Screen<'a> {
    Studio {
        settings: &'a Settings,
        row: usize,
    },
    /// `menu`: the line of the export menu, when it is open.
    Player {
        tune: &'a Tune,
        phase: Phase,
        repeat: bool,
        menu: Option<usize>,
    },
    Library {
        entries: &'a [Entry],
        selected: usize,
        confirm: bool,
    },
    Surf(crate::surf::Scene<'a>),
    /// Seconds since the start of the demo. It covers everything.
    Help {
        t: f32,
    },
}

pub struct View<'a> {
    pub lang: Lang,
    pub screen: Screen<'a>,
    /// A message and whether it is an error.
    pub banner: Option<(&'a str, bool)>,
}

/// First visible row of a list so that `selected` stays on screen.
pub fn first_visible(selected: usize, count: usize, rows: usize) -> usize {
    selected.saturating_sub(rows - 1).min(count.saturating_sub(rows))
}

pub fn render(canvas: &mut Canvas, fonts: &Fonts, v: &View) {
    if let Screen::Help { t } = v.screen {
        return crate::demo::render(canvas, fonts, v.lang, t);
    }
    if let Screen::Surf(scene) = v.screen {
        return crate::surf::render(&mut Painter { canvas, fonts }, v.lang, scene);
    }
    canvas.fill_rect(0, 0, SCREEN_W, SCREEN_H, BACKGROUND);
    let mut p = Painter { canvas, fonts };
    p.frame();
    match &v.screen {
        Screen::Studio { settings, row } => studio(&mut p, v, settings, *row),
        Screen::Player { tune, phase, repeat, menu } => {
            player(&mut p, v, tune, *phase, *repeat);
            if let Some(selected) = menu {
                export_menu(&mut p, v.lang, *selected);
            }
        }
        Screen::Library { entries, selected, confirm } => library(&mut p, v, entries, *selected, *confirm),
        Screen::Surf(_) | Screen::Help { .. } => {}
    }
}

/// The key hints of each screen.
pub fn hints(lang: Lang, screen: &Screen) -> Vec<(&'static str, &'static str)> {
    let s = |k| tr(lang, k);
    match screen {
        Screen::Studio { .. } => {
            vec![("Ent", s(Str::KeyCompose)), ("L", s(Str::KeyLibrary)), ("H", s(Str::KeyHelp)), ("Esc", s(Str::KeyQuit))]
        }
        Screen::Player { menu: Some(_), .. } => vec![("Ent", s(Str::KeyExport)), ("Esc", s(Str::KeyBack))],
        Screen::Player { .. } => vec![
            ("Ent", s(Str::KeyNew)),
            ("S", s(Str::KeySave)),
            ("E", s(Str::KeyExport)),
            ("G", s(Str::KeySurf)),
            ("Esc", s(Str::KeyBack)),
        ],
        Screen::Library { confirm: true, .. } => vec![("Ent", s(Str::KeyYes)), ("Esc", s(Str::KeyNo))],
        Screen::Library { entries: [], .. } => vec![("Esc", s(Str::KeyBack))],
        Screen::Library { .. } => vec![("Ent", s(Str::KeyPlay)), ("D", s(Str::KeyDelete)), ("Esc", s(Str::KeyBack))],
        Screen::Surf(_) | Screen::Help { .. } => Vec::new(),
    }
}

fn footer(p: &mut Painter, v: &View) {
    p.footer(&hints(v.lang, &v.screen), v.banner);
}

/// A segmented meter, right-aligned at `right`.
fn meter(p: &mut Painter, right: i32, y: i32, value: u8, steps: u8, color: Rgb) {
    let (w, gap) = (16, 3);
    let mut x = right - i32::from(steps) * (w + gap) + gap;
    for i in 0..steps {
        if i < value {
            p.rect(x, y, w, 9, color);
        } else {
            p.canvas.bordered(x, y, w, 9, SURFACE, 1, BORDER);
        }
        x += w + gap;
    }
}

fn studio(p: &mut Painter, v: &View, s: &Settings, row: usize) {
    let l = v.lang;
    p.bar("ZeroAIComposer", "", tr(l, Str::Badge), true);
    p.lang_key(tr(l, Str::Badge), l.code());
    let first = first_visible(row, ROWS.len(), VISIBLE_ROWS);
    for (line, (i, &what)) in ROWS.iter().enumerate().skip(first).take(VISIBLE_ROWS).enumerate() {
        let y = CONTENT_TOP + 3 + line as i32 * ROW_H;
        let selected = i == row;
        if selected {
            p.rect(INSET + 2, y, INNER_W - 8, ROW_H - 2, SELECTED_ROW);
            p.cursor(INSET + 7, y + 5);
        }
        let disabled = !s.enabled(what);
        p.text(tr(l, row_label(what)), 11, selected, if disabled { BORDER } else { TEXT }, INSET + 20, y + 1, Some(112));
        let right = SCREEN_W - INSET - 24;
        let word = |p: &mut Painter, text: &str| {
            let w = p.fonts.width(text, 11, true);
            p.text(text, 11, true, if disabled { BORDER } else { PRIMARY }, right - w, y + 1, None);
        };
        match what {
            Row::Style => word(p, style_name(l, s.style)),
            Row::Length => word(
                p,
                tr(l, [Str::LengthShort, Str::LengthMedium, Str::LengthLong, Str::LengthVeryLong, Str::LengthEpic][s.form as usize]),
            ),
            Row::Band => word(p, tr(l, if s.band { Str::Band } else { Str::Solo })),
            Row::Sound => word(p, sound_name(s.sound)),
            Row::Key => word(p, s.key.map_or(tr(l, Str::Random), |k| NOTE_NAMES[usize::from(k % 12)])),
            Row::Boldness => meter(p, right, y + 5, s.boldness + 1, BOLDNESS, PRIMARY),
            Row::Second => word(p, s.second.map_or(tr(l, Str::Off), |second| style_name(l, second))),
            Row::Share if disabled => word(p, "-"),
            Row::Share => {
                // how much of each of the two styles
                word(p, &format!("{}%", s.share));
                let x = right - 164;
                let theirs = 120 * i32::from(s.share) / 100;
                p.rect(x, y + 5, 120 - theirs, 8, PRIMARY);
                p.rect(x + 120 - theirs, y + 5, theirs, 8, SECOND);
            }
            Row::Volume => meter(p, right, y + 5, s.volume, VOLUMES, OK),
        }
        if selected && !disabled {
            p.text("<", 11, true, DIM, INSET + 134, y + 1, None);
            p.text(">", 11, true, DIM, SCREEN_W - INSET - 18, y + 1, None);
        }
    }
    // where the visible rows are among all of them
    let track = VISIBLE_ROWS as i32 * ROW_H - 2;
    let x = SCREEN_W - INSET - 5;
    let all = ROWS.len() as i32;
    p.rect(x, CONTENT_TOP + 3, 2, track, BORDER);
    p.rect(x, CONTENT_TOP + 3 + track * first as i32 / all, 2, track * VISIBLE_ROWS as i32 / all, PRIMARY);
    footer(p, v);
}

fn row_label(row: Row) -> Str {
    match row {
        Row::Style => Str::RowStyle,
        Row::Length => Str::RowLength,
        Row::Band => Str::RowBand,
        Row::Sound => Str::RowSound,
        Row::Key => Str::RowKey,
        Row::Boldness => Str::RowBoldness,
        Row::Second => Str::RowSecond,
        Row::Share => Str::RowShare,
        Row::Volume => Str::RowVolume,
    }
}

/// The plan of a piece under the roll: a box per section, as wide as it is long, filling as it is heard.
fn plan(p: &mut Painter, l: Lang, tune: &Tune, at: Option<f32>, y: i32) {
    let bar = BAR_STEPS as f32;
    let parts: Vec<(&str, f32)> = if tune.form == Form::Short {
        vec![("A", (tune.length() / bar).max(1.0))]
    } else {
        sections(tune.form)
            .iter()
            .map(|&(s, bars)| (if s == Section::Ending { tr(l, Str::SectionEnd) } else { s.label() }, bars as f32))
            .collect()
    };
    // with many sections, the intro and the last bar get a box as wide as the others, or their names would not fit
    let many = parts.len() > 6;
    let wide = |bars: f32| if many { bars.max(8.0) } else { bars };
    let whole: f32 = parts.iter().map(|part| wide(part.1)).sum();
    let x_of = |bars: f32| 40 + (272.0 * bars / whole).round() as i32;
    // in widths, and in bars heard
    let (mut before, mut played) = (0.0, 0.0);
    for (i, &(name, bars)) in parts.iter().enumerate() {
        let (left, mut right) = (x_of(before), x_of(before + wide(bars)));
        // the last box is a single bar: wide enough for its name, taken from the one before
        let left = if i + 1 == parts.len() && parts.len() > 1 && !many { left.min(right - 22) } else { left };
        if i + 2 == parts.len() && !many {
            right = right.min(x_of(whole) - 22);
        }
        let heard = at.map(|a| a / bar - played);
        let here = heard.is_some_and(|h| h >= 0.0 && h < bars);
        p.canvas.bordered(left, y, right - left - 1, 13, SURFACE, 1, if here { PRIMARY } else { BORDER });
        if let Some(h) = heard.filter(|h| *h > 0.0) {
            let filled = ((right - left - 3) as f32 * (h / bars).min(1.0)) as i32;
            p.rect(left + 1, y + 1, filled, 11, if here { ACCENT } else { SELECTED_ROW });
        }
        let short: String = name.chars().take(2).collect();
        let name = if p.fonts.width(name, 9, here) < right - left - 1 { name } else { &short };
        p.text_centered(name, 9, here, if here { TEXT } else { DIM }, left, y + 1, right - left - 1, 11);
        before += wide(bars);
        played += bars;
    }
}

/// Where the piano roll sits.
#[derive(Clone, Copy)]
pub struct Roll {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Lowest and highest MIDI note shown.
    pub lo: u8,
    pub hi: u8,
    /// First sixteenth shown, and how many fit across the width.
    pub start: f32,
    pub span: f32,
}

/// The part of a piece worth showing at `at`: a section of a long form, else 8 bars at a time. The lead is silent in
/// an introduction, so the theme it leads to is shown with it.
pub fn window(tune: &Tune, at: f32) -> (f32, f32) {
    let page = PHRASE as f32;
    if tune.form != Form::Short {
        let (section, first, len) = section_at(tune.form, (at.max(0.0) as usize) / BAR_STEPS);
        let len = match section {
            Section::Intro => len + section_at(tune.form, first + len).2,
            Section::Ending => 8,
            _ => len,
        };
        return ((first * BAR_STEPS) as f32, (len * BAR_STEPS) as f32);
    }
    if tune.length() <= page {
        return (0.0, tune.length().max(1.0));
    }
    (((at.clamp(0.0, tune.length() - 1.0) / page) as u32) as f32 * page, page)
}

impl Roll {
    /// Every note of the tune, and never less than two octaves and a note: a narrow melody sits in the middle.
    pub fn fit(tune: &Tune, x: i32, y: i32, w: i32, h: i32) -> Roll {
        let midis = || tune.notes.iter().filter_map(|n| n.midi);
        let (low, high) = (midis().min().unwrap_or(72), midis().max().unwrap_or(72));
        let lo = low.saturating_sub(24u8.saturating_sub(high - low) / 2);
        let hi = high.max(lo.saturating_add(24));
        Roll { x, y, w, h, lo, hi, start: 0.0, span: tune.length().max(1.0) }
    }

    pub fn x_at(&self, sixteenth: f32) -> i32 {
        self.x + ((sixteenth - self.start).clamp(0.0, self.span) / self.span * self.w as f32) as i32
    }

    fn row(&self) -> f32 {
        self.h as f32 / f32::from(self.hi - self.lo + 1)
    }

    /// Top of the row of `midi`.
    pub fn y_at(&self, midi: u8) -> i32 {
        self.y + (f32::from(self.hi - midi.clamp(self.lo, self.hi)) * self.row()) as i32
    }

    fn note(&self, c: &mut Canvas, n: &Note, color: Rgb, lit: bool) {
        let Some(m) = n.midi else { return };
        if n.start + n.len <= self.start || n.start >= self.start + self.span {
            return;
        }
        let x = self.x_at(n.start);
        let w = (self.x_at(n.start + n.len) - x - 1).max(1);
        let h = (self.row() as i32).max(2);
        if lit {
            c.fill_rect(x - 1, self.y_at(m) - 2, w + 2, h + 4, TEXT);
        } else {
            c.fill_rect(x, self.y_at(m), w, h, color);
        }
    }

    /// Grid, then the first `shown` notes, the one at index `lit` standing out.
    pub fn draw(&self, c: &mut Canvas, notes: &[Note], shown: usize, lit: Option<usize>) {
        c.fill_rect(self.x, self.y, self.w, self.h, BAR);
        for m in self.lo..=self.hi {
            if matches!(m % 12, 1 | 3 | 6 | 8 | 10) {
                c.fill_rect(self.x, self.y_at(m), self.w, (self.row() as i32).max(1), 0x131019);
            }
        }
        // long files would be solid bar lines
        if self.span <= 512.0 {
            let mut at = self.start;
            while at <= self.start + self.span {
                c.fill_rect(self.x_at(at).min(self.x + self.w - 1), self.y, 1, self.h, BORDER);
                at += BAR_STEPS as f32;
            }
        }
        for (i, n) in notes.iter().take(shown).enumerate() {
            let on_beat = (n.start as usize).is_multiple_of(4);
            self.note(c, n, if on_beat { PRIMARY } else { SECOND }, lit == Some(i));
        }
    }

    /// The keys of a piano along the left side, the sounding one lit.
    pub fn keyboard(&self, c: &mut Canvas, x: i32, w: i32, sounding: Option<u8>) {
        for m in self.lo..=self.hi {
            let black = matches!(m % 12, 1 | 3 | 6 | 8 | 10);
            let y = self.y_at(m);
            let h = (self.row() as i32).max(2);
            c.fill_rect(x, y, w, h, CREAM);
            if black {
                c.fill_rect(x, y, w * 3 / 5, h, 0x241e2a);
            }
            if matches!(m % 12, 0 | 5) {
                c.fill_rect(x, y + h - 1, w, 1, 0x6a6258);
            }
            if sounding == Some(m) {
                c.fill_rect(x, y - 1, w, h + 2, ACCENT);
            }
        }
    }
}

fn player(p: &mut Painter, v: &View, tune: &Tune, phase: Phase, repeat: bool) {
    let l = v.lang;
    let state = tr(
        l,
        match phase {
            Phase::Writing { .. } => Str::Composing,
            Phase::Preparing => Str::Preparing,
            Phase::Playing { .. } => Str::Playing,
            Phase::Done => Str::Done,
        },
    );
    let key = tune.key.map_or(String::new(), |k| format!("{}  ", NOTE_NAMES[usize::from(k % 12)]));
    p.bar(&tune.title, &format!("{key}{} BPM", tune.bpm), state, true);

    let (shown, lit, secs) = match phase {
        Phase::Writing { shown } => (shown, shown.checked_sub(1), None),
        Phase::Playing { secs } => (tune.notes.len(), tune.note_at(secs), Some(secs)),
        Phase::Preparing | Phase::Done => (tune.notes.len(), None, None),
    };
    // where we are, in sixteenths
    let at = match phase {
        Phase::Writing { shown } => tune.notes.get(shown).map(|n| n.start),
        _ => secs.map(|s| tune.unswung(s / tune.sixteenth_secs())),
    };
    let at = at.filter(|a| *a < tune.length());
    let mut roll = Roll::fit(tune, 40, CONTENT_TOP + 3, 272, 86);
    let last_written = lit.and_then(|i| tune.notes.get(i)).map(|n| n.start);
    (roll.start, roll.span) = window(tune, at.or(last_written).unwrap_or(0.0));
    roll.draw(p.canvas, &tune.notes, shown, lit);
    let sounding = lit.and_then(|i| tune.notes.get(i)).and_then(|n| n.midi);
    roll.keyboard(p.canvas, 8, 28, sounding);
    if let Some(at) = at {
        p.rect(roll.x_at(at), roll.y, 1, roll.h, TEXT);
    }

    // under the roll: the note being heard, and where it is in the piece
    let y = CONTENT_TOP + 90;
    if let Some(m) = sounding {
        p.text(&midi_name(m), 11, true, PRIMARY, 9, y, None);
    }
    plan(p, l, tune, at, y + 1);

    // how it is played, with the keys that change it
    let y = CONTENT_TOP + 107;
    let mut x = 9;
    let band = tr(l, if tune.band { Str::Band } else { Str::Solo });
    for (key, text, on) in [("T", sound_name(tune.timbre), true), ("A", band, tune.band), ("O", tr(l, Str::Loop), repeat)] {
        p.canvas.bordered(x, y, 13, 13, SURFACE, 2, if on { CREAM } else { BORDER });
        p.text_centered(key, 9, false, TEXT, x + 2, y + 2, 9, 9);
        p.text(text, 10, on, if on { PRIMARY } else { DIM }, x + 17, y, None);
        x += 17 + p.fonts.width(text, 10, on) + 12;
    }
    footer(p, v);
}

/// The names of the choices of the export menu.
fn format_name(lang: Lang, f: Format) -> (&'static str, &'static str) {
    match f {
        Format::Midi => ("MIDI", ".mid"),
        Format::Nes => ("NES", ".nes  .nsf"),
        Format::GameBoy => ("Game Boy", ".gb  .gbs"),
        Format::MasterSystem => ("Master System", ".sms.vgm"),
        Format::MegaDrive => ("Mega Drive", ".vgm"),
        Format::All => (tr(lang, Str::ExportAll), ""),
    }
}

fn export_menu(p: &mut Painter, l: Lang, selected: usize) {
    p.canvas.bordered(34, CONTENT_TOP + 1, SCREEN_W - 68, 123, SURFACE, 2, PRIMARY);
    p.text(tr(l, Str::ExportTitle), 11, true, TEXT, 44, CONTENT_TOP + 4, None);
    for (i, f) in FORMATS.iter().enumerate() {
        let y = CONTENT_TOP + 22 + i as i32 * 16;
        let on = i == selected;
        if on {
            p.rect(38, y, SCREEN_W - 76, 15, SELECTED_ROW);
            p.cursor(43, y + 4);
        }
        let (name, files) = format_name(l, *f);
        p.text(name, 10, on, if on { PRIMARY } else { TEXT }, 56, y, None);
        p.text_right(files, 9, false, DIM, 44, y + 1);
    }
}

fn library(p: &mut Painter, v: &View, entries: &[Entry], selected: usize, confirm: bool) {
    let l = v.lang;
    p.bar(tr(l, Str::LibraryTitle), "", &entries.len().to_string(), true);
    if entries.is_empty() {
        p.text_centered(tr(l, Str::LibraryEmpty), 12, true, TEXT, 0, 62, SCREEN_W, 16);
        p.text_centered(tr(l, Str::LibraryHint), 10, false, DIM, 0, 88, SCREEN_W, 14);
    }
    let first = first_visible(selected, entries.len(), LIST_ROWS);
    for (row, (i, e)) in entries.iter().enumerate().skip(first).take(LIST_ROWS).enumerate() {
        let y = CONTENT_TOP + 3 + row as i32 * 24;
        let on = i == selected;
        p.canvas.bordered(INSET + 3, y, INNER_W - 6, 22, if on { SELECTED_ROW } else { SURFACE }, 1, if on { PRIMARY } else { BORDER });
        p.text(&e.tune.title, 11, true, if on { PRIMARY } else { TEXT }, INSET + 10, y + 3, Some(150));
        let info = format!("{} BPM  {}s", e.tune.bpm, e.tune.seconds().round());
        p.text(&info, 9, false, DIM, 170, y + 5, Some(70));
        p.text_right(e.name.trim_start_matches("melody_"), 9, false, DIM, INSET + 10, y + 5);
    }
    if confirm {
        p.canvas.bordered(30, 56, SCREEN_W - 60, 58, SURFACE, 2, ERROR);
        p.text_centered(tr(l, Str::DeleteAsk), 12, true, TEXT, 30, 66, SCREEN_W - 60, 16);
        if let Some(e) = entries.get(selected) {
            p.text_centered(&format!("{}  {}", e.name, e.tune.title), 10, false, DIM, 30, 90, SCREEN_W - 60, 14);
        }
    }
    footer(p, v);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::LANGS;
    use zeroaicomposer_core::music::TIMBRES;
    use zeroaicomposer_core::song;

    #[test]
    fn the_list_follows_the_selection() {
        assert_eq!(
            (first_visible(0, 9, 5), first_visible(4, 9, 5), first_visible(5, 9, 5), first_visible(8, 9, 5), first_visible(1, 2, 5)),
            (0, 0, 1, 4, 0)
        );
    }

    #[test]
    fn long_pieces_are_shown_a_section_at_a_time() {
        let long = song::compose(&Settings { form: Form::Long, ..Settings::default() }, 5);
        assert_eq!(window(&long, 0.0), (0.0, 192.0), "the introduction and the theme to come");
        assert!(long.notes.iter().any(|n| n.midi.is_some() && n.start < 192.0));
        assert_eq!(window(&long, 70.0), (64.0, 128.0));
        assert_eq!(window(&long, 590.0), (576.0, 128.0));
        let mut file = long.clone();
        file.form = Form::Short;
        assert_eq!(window(&file, 300.0), (256.0, 128.0));
    }

    #[test]
    fn the_roll_holds_every_note() {
        for style in 0..16 {
            let t = song::compose(&Settings { style, key: Some(11), form: Form::Short, boldness: 4, ..Settings::default() }, 3);
            let r = Roll::fit(&t, 40, 26, 272, 100);
            assert!(r.hi >= r.lo + 24 && t.notes.iter().filter_map(|n| n.midi).all(|m| (r.lo..=r.hi).contains(&m)), "style {style}");
            assert!(r.y_at(r.hi) == 26 && r.y_at(r.lo) + 2 <= 126 && r.x_at(128.0) == 312, "style {style}");
        }
    }

    #[test]
    fn the_surf_renders_at_every_moment_in_every_language() {
        use crate::scenery::Theme;
        use crate::surf::{level_name, Road, Scene};
        use zeroaicomposer_core::surf::{Level, Run, Track, LEVELS};
        let tune = song::compose(&Settings { style: 8, form: Form::Long, ..Settings::default() }, 4);
        let track = Track::from_tune(&tune, Level::Expert);
        let worlds = [Theme::City, Theme::Canyon, Theme::Ocean, Theme::Space].map(|theme| {
            let mut track = track.clone();
            track.theme = theme;
            Road::new(&track)
        });
        for lang in LANGS {
            let Ok(fonts) = Fonts::load(lang) else { return };
            // everything written on the panels fits in them
            for word in [
                Str::SurfHow,
                Str::SurfTune,
                Str::SurfPick,
                Str::SurfGo,
                Str::SurfAgain,
                Str::SurfNoRecord,
                Str::SurfCity,
                Str::SurfCanyon,
                Str::SurfOcean,
                Str::SurfSpace,
                Str::SurfRibbonHow,
                Str::SurfGateHow,
                Str::SurfAirHow,
                Str::SurfRingHow,
                Str::SurfAuto,
                Str::SurfTunnel,
                Str::SurfClimb,
                Str::SurfFinal,
            ] {
                assert!(fonts.width(tr(lang, word), 10, true) <= SCREEN_W - 64, "{lang:?} {word:?}");
            }
            for level in LEVELS {
                assert!(fonts.width(tr(lang, level_name(level)), 10, true) <= 80, "{lang:?}");
            }
            let mut c = Canvas::new(SCREEN_W, SCREEN_H, 0);
            for road in &worlds {
                let mut run = Run::new(&track);
                let mut show = |run: &Run, phase, menu, best, record| {
                    let scene = Scene {
                        title: &tune.title,
                        track: &track,
                        road,
                        run,
                        phase,
                        menu,
                        level: Level::Expert,
                        auto: menu,
                        best,
                        record,
                        shift: Some(-40),
                    };
                    render(&mut c, &fonts, &View { lang, screen: Screen::Surf(scene), banner: None })
                };
                show(&run, Phase::Done, true, None, false);
                show(&run, Phase::Done, true, Some(1230), false);
                show(&run, Phase::Preparing, false, None, false);
                for i in 0..40 {
                    let secs = track.length * i as f32 / 39.0;
                    run.steer(&track, secs, if i % 5 < 2 { -1 } else { 1 });
                    run.boosted_at = (i % 7 == 0).then_some(secs - 0.1);
                    show(&run, Phase::Playing { secs }, false, Some(900), false);
                }
                show(&run, Phase::Done, false, Some(2000), true);
                show(&run, Phase::Done, false, Some(2000), false);
            }
        }
    }

    #[test]
    fn every_screen_renders_and_the_hints_fit_in_every_language() {
        let tune = song::compose(&Settings { second: Some(1), form: Form::Short, ..Settings::default() }, 9);
        let entries = vec![Entry { name: "melody_001".into(), path: "x.mid".into(), tune: tune.clone() }; 7];
        for lang in LANGS {
            let Ok(fonts) = Fonts::load(lang) else { return }; // skipped without Noto CJK
            let settings = Settings { second: Some(4), form: Form::Long, sound: TIMBRES[5], ..Settings::default() };
            let mut long = song::compose(&settings, 5);
            long.timbre = TIMBRES[5];
            let player = |tune, phase| Screen::Player { tune, phase, repeat: true, menu: None };
            let screens = || {
                [
                    Screen::Studio { settings: &settings, row: 2 },
                    Screen::Studio { settings: &settings, row: 8 },
                    player(&tune, Phase::Writing { shown: 5 }),
                    player(&tune, Phase::Playing { secs: 3.0 }),
                    player(&tune, Phase::Preparing),
                    player(&long, Phase::Playing { secs: 50.0 }),
                    player(&long, Phase::Done),
                    Screen::Player { tune: &long, phase: Phase::Done, repeat: false, menu: Some(5) },
                    Screen::Library { entries: &entries, selected: 6, confirm: false },
                    Screen::Library { entries: &entries, selected: 0, confirm: true },
                    Screen::Library { entries: &[], selected: 0, confirm: false },
                ]
            };
            for screen in screens() {
                let width: i32 =
                    hints(lang, &screen).iter().map(|(k, l)| fonts.width(k, 9, false) + 8 + 3 + fonts.width(l, 9, false) + 7).sum();
                assert!(width - 7 <= INNER_W - 12, "{lang:?} hints are {width} px");
                let mut c = Canvas::new(SCREEN_W, SCREEN_H, 0);
                render(&mut c, &fonts, &View { lang, screen, banner: None });
            }
            for style in 0..16 {
                assert!(fonts.width(style_name(lang, style), 11, true) <= 110);
            }
            // the status line of the player fits with the longest sound name
            let words = [sound_name(TIMBRES[5]), tr(lang, Str::Band), tr(lang, Str::Loop)];
            assert!(words.iter().map(|w| fonts.width(w, 10, true) + 29).sum::<i32>() <= 268, "{lang:?}");
        }
    }
}
