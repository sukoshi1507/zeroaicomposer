# SPDX-License-Identifier: MIT
"""The teacher: writes the pieces our network will learn from. Our own rules, nothing taken from elsewhere.

A piece is 32 bars in the form A A' B A'. The chords are chosen first, one per bar, and the melody is written over
them: a two-bar motif, an answer, the motif again over its new chords, and a cadence. Everything is in C (the app
transposes), on a grid of sixteenths; swing is a matter of playing, not of writing.

usage: python teacher.py [--out DIR] [--seed N] [--per-style N]    (writes pieces to listen to)
"""
import argparse
import math
import os
import random
from dataclasses import dataclass

BAR = 16
SECTION_BARS = 8
SECTIONS = ("A", "A2", "B", "A3")
BARS = SECTION_BARS * len(SECTIONS)
DURATIONS = (1, 2, 3, 4, 6, 8, 12, 16)
LOW, HIGH = -12, 24  # semitones around the tonic

# chord kinds, in the order the app knows them
KINDS = ("", "m", "7", "maj7", "m7", "dim", "sus4")
INTERVALS = {"": (0, 4, 7), "m": (0, 3, 7), "7": (0, 4, 7, 10), "maj7": (0, 4, 7, 11),
             "m7": (0, 3, 7, 10), "dim": (0, 3, 6), "sus4": (0, 5, 7)}
ROOTS = {"C": 0, "Db": 1, "D": 2, "Eb": 3, "E": 4, "F": 5, "Gb": 6, "F#": 6, "G": 7, "Ab": 8, "A": 9, "Bb": 10, "B": 11}

MAJOR = (0, 2, 4, 5, 7, 9, 11)
MINOR = (0, 2, 3, 5, 7, 8, 10)
HARMONIC = (0, 2, 3, 5, 7, 8, 11)
DORIAN = (0, 2, 3, 5, 7, 9, 10)
MIXOLYDIAN = (0, 2, 4, 5, 7, 9, 10)
PHRYGIAN = (0, 1, 3, 5, 7, 8, 10)
MAJOR_PENTA = (0, 2, 4, 7, 9)
MINOR_PENTA = (0, 3, 5, 7, 10)
BLUES = (0, 3, 5, 6, 7, 10)


def chord(symbol):
    """'Bbmaj7' -> (10, 'maj7')."""
    root = symbol[:2] if symbol[:2] in ROOTS else symbol[:1]
    kind = symbol[len(root):]
    assert kind in KINDS, symbol
    return ROOTS[root], kind


def tones(c):
    return {(c[0] + i) % 12 for i in INTERVALS[c[1]]}


@dataclass
class Mode:
    scale: tuple
    a: list  # 8-bar progressions
    b: list


@dataclass
class Style:
    name: str
    bpm: tuple
    modes: list
    cells: list  # rhythms of a bar: sixteenths, negative = rest
    bridge: list  # rhythms of the B section
    ends: list  # rhythms of a cadence bar
    swing: int = 50  # percent of the beat taken by its first half
    step: float = 0.65  # weak notes: move to the neighbour
    skip: float = 0.2  # move two steps
    repeat: float = 0.1  # stay
    leap: float = 0.08  # strong notes: jump to a far chord tone
    approach: float = 0.0  # a semitone below the next strong note
    centre: int = 5
    arch: int = 5  # height of the arc of a section
    echo: float = 0.75  # how faithfully the motif comes back
    twin: float = 0.0  # the second bar takes the rhythm of the first
    octave: float = 0.0  # weak notes: jump an octave


def bars(text):
    return [chord(s) for s in text.split()]


def progs(*texts):
    out = [bars(t) for t in texts]
    assert all(len(p) == SECTION_BARS for p in out), texts
    return out


def cells(*texts):
    out = [tuple(int(v) for v in t.split()) for t in texts]
    for c in out:
        assert sum(abs(v) for v in c) == BAR and all(abs(v) in DURATIONS for v in c), c
    return out


LONG_ENDS = cells("4 4 8", "8 8", "12 -4", "2 2 4 8", "6 2 8", "16")

STYLES = [
    Style("Chiptune", (138, 160), [
        Mode(MAJOR, progs("C C G G Am Am F G", "C G Am F C G F G", "C F C G C F G C"),
             progs("F F C C F F G G", "Am Am F F Dm Dm G G")),
        Mode(MINOR, progs("Cm Cm Ab Bb Cm Cm Ab G", "Cm Ab Eb Bb Cm Ab Bb G"), progs("Ab Bb Cm Cm Ab Bb G G")),
    ], cells("1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1", "2 2 2 2 2 2 2 2", "-2 2 2 2 2 2 2 2", "1 1 1 1 2 2 1 1 1 1 2 2",
             "2 1 1 2 2 2 1 1 2 2", "2 2 1 1 -2 2 2 1 1 2", "1 1 2 -2 2 1 1 2 -2 2", "-4 4 4 4", "8 -2 2 2 2", "6 6 4", "2 2 4 -2 2 4"),
       cells("4 4 4 4", "1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1", "12 2 2", "3 3 8 -2", "2 -2 2 -2 4 -4"),
       cells("16", "8 8", "8 -8", "12 -4", "2 2 4 -8", "1 1 1 1 4 -8"),
       step=0.45, skip=0.26, repeat=0.15, leap=0.2, centre=7, arch=7, twin=0.65, octave=0.07),
    Style("Blues", (82, 112), [
        Mode(BLUES, progs("C7 F7 C7 C7 F7 F7 C7 G7", "C7 C7 C7 C7 F7 F7 C7 G7"),
             progs("F7 F7 C7 C7 G7 F7 C7 G7", "G7 F7 C7 C7 G7 F7 C7 G7")),
    ], cells("-2 2 4 2 2 4", "6 2 4 -4", "-4 2 2 2 2 4", "2 2 2 2 8", "4 2 2 -8", "3 1 4 8"),
       cells("-2 2 2 2 6 2", "8 -2 2 2 2", "4 4 6 2"), cells("4 4 -8", "2 2 4 8", "12 -4"),
       swing=64, step=0.7, skip=0.15, repeat=0.15, leap=0.06, approach=0.12, centre=5),
    Style("Classical", (84, 126), [
        Mode(MAJOR, progs("C G C F C Dm G G", "C Am Dm G C F G G", "C C G G Am F G G"),
             progs("G D7 G G Am E7 Am G7", "F C F C Dm Am G G7")),
        Mode(HARMONIC, progs("Cm G Cm Fm Cm Ddim G G", "Cm Fm G Cm Ab Fm G G"), progs("Eb Bb Eb Eb Fm Cm G G7")),
    ], cells("4 4 4 4", "4 2 2 4 4", "2 2 2 2 4 4", "8 4 4", "6 2 4 4", "2 2 2 2 2 2 2 2", "4 4 8"),
       cells("2 2 2 2 2 2 4", "8 8", "4 2 2 2 2 4"), cells("8 8", "4 4 8", "12 -4", "16"),
       step=0.8, skip=0.12, repeat=0.04, leap=0.07, centre=7, arch=6, echo=0.9),
    Style("Folk", (96, 124), [
        Mode(MAJOR, progs("C C F C C Am F G", "C F C G C F G C", "Am F C G Am F G G"),
             progs("F C F C Am Em F G", "G G C C F F G G")),
    ], cells("2 2 2 2 2 2 2 2", "4 4 4 4", "4 4 4 2 2", "2 2 2 2 4 2 2", "4 2 2 2 2 2 2", "2 2 2 2 4 4", "4 4 2 2 2 2",
             "6 2 4 4", "8 4 4", "4 2 2 4 2 2"),
       cells("4 4 4 4", "2 2 2 2 4 4", "4 2 2 4 4", "4 4 6 2"), cells("8 8", "4 4 8", "12 4", "16", "4 4 4 4"),
       step=0.78, skip=0.14, repeat=0.07, leap=0.08, centre=4, echo=0.95),
    Style("Game", (118, 142), [
        Mode(MAJOR, progs("C C Bb Bb F F C G", "C G Am Em F C F G", "C F G C Ab Bb G G"),
             progs("Ab Bb C C Ab Bb G G", "F G Em Am F G Bb G")),
        Mode(DORIAN, progs("Cm Cm F F Cm Cm Bb G"), progs("Eb F Gm F Eb F G G")),
    ], cells("3 1 4 4 4", "2 2 2 2 2 2 2 2", "1 1 2 1 1 2 4 4", "6 2 2 2 -2 2", "2 1 1 4 2 2 4", "4 2 2 1 1 1 1 4",
             "-2 2 2 2 4 2 2", "8 2 2 2 2"),
       cells("8 8", "12 2 2", "1 1 1 1 1 1 1 1 4 4", "4 4 -4 4"), cells("2 1 1 12", "8 -8", "16", "12 -4"),
       step=0.5, skip=0.22, repeat=0.12, leap=0.22, centre=6, arch=8, twin=0.3, octave=0.05),
    Style("Phonk", (122, 140), [
        Mode(PHRYGIAN, progs("Cm Cm Db Db Cm Cm Db Bbm", "Cm Cm Cm Cm Ab Ab Db Db"),
             progs("Ab Ab Bbm Bbm Ab Ab Db Db")),
    ], cells("3 3 2 3 3 2", "3 3 4 2 2 2", "2 1 -1 2 -2 4 4", "3 3 3 3 4", "6 6 4"),
       cells("8 4 4", "6 6 4", "-8 3 3 2"), cells("3 3 2 8", "6 6 -4", "8 -8"),
       step=0.4, skip=0.1, repeat=0.45, leap=0.1, centre=7, arch=3, echo=0.97),
    Style("Hip-Hop", (78, 96), [
        Mode(MINOR_PENTA, progs("Cm7 Cm7 Fm7 Fm7 Cm7 Cm7 Abmaj7 G7", "Cm7 Fm7 Cm7 Fm7 Abmaj7 Gm7 Cm7 Cm7"),
             progs("Abmaj7 Abmaj7 Gm7 Gm7 Fm7 Fm7 G7 G7")),
    ], cells("-2 2 4 -4 4", "6 -2 2 2 4", "-4 3 3 6", "2 2 -4 2 2 4", "8 -4 4", "-8 2 2 4"),
       cells("12 -4", "-4 8 4", "6 6 4"), cells("4 -4 8", "8 -8", "2 2 12"),
       swing=58, step=0.5, skip=0.15, repeat=0.3, leap=0.07, centre=3, arch=3, echo=0.93),
    Style("Jazz", (112, 160), [
        Mode(MAJOR, progs("Cmaj7 A7 Dm7 G7 Em7 A7 Dm7 G7", "Cmaj7 Cmaj7 Fmaj7 Fmaj7 Em7 A7 Dm7 G7",
                          "Dm7 G7 Cmaj7 Am7 Dm7 G7 Cmaj7 G7"),
             progs("Gm7 C7 Fmaj7 Fmaj7 Am7 D7 Dm7 G7", "E7 E7 A7 A7 D7 D7 G7 G7")),
        Mode(HARMONIC, progs("Cm7 Fm7 Ddim G7 Cm7 Abmaj7 Ddim G7"), progs("Fm7 Bb7 Ebmaj7 Abmaj7 Ddim G7 Cm7 G7")),
    ], cells("2 2 2 2 2 2 2 2", "-2 2 2 2 2 2 2 2", "-8 2 2 2 2", "-4 2 2 2 2 2 2", "-6 2 2 2 2 2", "2 2 2 2 2 2 2 -2",
             "2 1 1 2 2 2 2 2 2", "1 1 1 1 1 1 1 1 2 2 -4", "6 2 2 2 -4", "-12 -2 2"),
       cells("2 2 2 2 2 2 2 2", "1 1 1 1 1 1 1 1 1 1 1 1 -4", "-2 6 2 6"), cells("2 2 -12", "6 2 -8", "2 2 4 -8", "4 -12"),
       swing=66, step=0.6, skip=0.28, repeat=0.04, leap=0.1, approach=0.3, centre=6, arch=6, echo=0.5),
    Style("Synthwave", (84, 112), [
        Mode(MINOR, progs("Cm Cm Ab Ab Eb Eb Bb Bb", "Cm Ab Eb Bb Cm Ab Bb Bb", "Fm Fm Ab Ab Cm Cm Bb Bb"),
             progs("Ab Bb Cm Cm Ab Bb Eb Bb", "Fm Cm Ab Eb Fm Cm Bb G")),
    ], cells("6 6 4", "8 4 4", "4 6 6", "12 2 2", "2 2 4 8", "6 2 8"), cells("16", "8 8", "4 4 4 4", "12 4"),
       cells("16", "12 -4", "4 12"), step=0.65, skip=0.2, repeat=0.12, leap=0.12, centre=7, arch=7, echo=0.9),
    Style("Techno", (126, 140), [
        Mode(MINOR, progs("Cm Cm Cm Cm Cm Cm Bb Bb", "Cm Cm Ab Ab Cm Cm Bb Bb"), progs("Fm Fm Cm Cm Ab Ab Bb Bb")),
    ], cells("-2 2 -2 2 -2 2 -2 2", "3 3 2 3 3 2", "2 -1 1 2 2 2 -2 4", "1 1 -2 1 1 -2 4 4", "3 -1 3 -1 4 4"),
       cells("8 -8", "-2 2 -4 8", "4 -4 4 -4"), cells("2 2 -4 8", "4 -12", "8 -8"),
       step=0.35, skip=0.2, repeat=0.4, leap=0.15, centre=3, arch=3, echo=0.98),
    Style("Reggae", (72, 92), [
        Mode(MAJOR, progs("C F C G C F G C", "C C F F C C G F"), progs("Am G Am G F G C G")),
        Mode(DORIAN, progs("Cm Bb Cm Bb Cm F Cm Bb"), progs("Eb Bb F Cm Eb Bb G G")),
    ], cells("-2 2 2 2 -2 2 4", "-4 3 1 4 4", "-2 6 -2 2 4", "4 2 2 -4 4", "-2 2 4 2 6"),
       cells("-4 4 -4 4", "8 -2 2 4", "-2 2 12"), cells("4 -4 8", "-2 6 8", "12 -4"),
       swing=56, step=0.65, skip=0.15, repeat=0.2, leap=0.07, centre=4, arch=4),
    Style("Bossa", (112, 134), [
        Mode(MAJOR, progs("Cmaj7 Cmaj7 D7 D7 Dm7 G7 Cmaj7 G7", "Cmaj7 A7 Dm7 G7 Em7 A7 Dm7 G7"),
             progs("Fmaj7 Fmaj7 Bb7 Bb7 Em7 A7 Dm7 G7")),
        Mode(DORIAN, progs("Cm7 Cm7 Fm7 Fm7 Ddim G7 Cm7 G7"), progs("Ebmaj7 Ebmaj7 Abmaj7 Abmaj7 Fm7 Bb7 Ddim G7")),
    ], cells("3 3 4 2 4", "-2 4 4 2 4", "6 4 2 4", "2 4 2 4 4", "3 3 2 8", "-2 2 4 6 2"),
       cells("8 -2 6", "12 4", "3 3 2 3 3 2"), cells("6 2 8", "3 3 6 -4", "16"),
       step=0.7, skip=0.2, repeat=0.1, leap=0.08, approach=0.1, centre=5, arch=4, echo=0.8),
    Style("Funk", (96, 114), [
        Mode(DORIAN, progs("Cm7 Cm7 F7 F7 Cm7 Cm7 F7 G7", "Cm7 F7 Cm7 F7 Cm7 F7 Bb G7"),
             progs("Abmaj7 G7 Cm7 F7 Abmaj7 G7 Cm7 G7")),
    ], cells("-1 1 2 -2 2 2 -1 1 4", "3 1 -2 2 -4 2 2", "2 -1 1 -2 2 1 1 2 4", "-2 2 1 1 -2 3 1 4", "4 -3 1 2 2 4"),
       cells("6 2 -4 4", "-2 6 3 1 4", "8 -4 1 1 2"), cells("1 1 2 4 -8", "3 1 12", "2 -2 4 -8"),
       swing=54, step=0.45, skip=0.2, repeat=0.3, leap=0.16, approach=0.12, centre=5, arch=4),
    Style("Lo-fi", (68, 86), [
        Mode(MAJOR_PENTA, progs("Fmaj7 Em7 Dm7 Cmaj7 Fmaj7 Em7 Dm7 G7", "Cmaj7 Am7 Dm7 G7 Cmaj7 Am7 Fmaj7 G7"),
             progs("Am7 Em7 Fmaj7 Cmaj7 Am7 Em7 Dm7 G7")),
    ], cells("-4 4 2 6", "6 2 -4 4", "8 -2 2 4", "-2 2 4 8", "4 6 -6", "2 2 12"),
       cells("-8 4 4", "12 -4", "16"), cells("8 -8", "-4 12", "16"),
       swing=60, step=0.65, skip=0.2, repeat=0.12, leap=0.06, centre=5, arch=3),
    Style("Rock", (112, 144), [
        Mode(MINOR_PENTA, progs("Cm Cm Eb F Cm Cm Bb F", "Cm Ab Bb Cm Cm Ab Bb Bb"), progs("Ab Ab Eb Eb F F G G")),
        Mode(MIXOLYDIAN, progs("C C Bb F C C Bb F", "C F C F Bb F G G"), progs("Am F C G Am F G G")),
    ], cells("4 2 2 4 4", "2 2 2 2 8", "6 2 4 4", "-2 2 2 2 2 6", "3 3 2 4 4", "8 4 2 2"),
       cells("8 8", "12 2 2", "4 4 6 2"), LONG_ENDS,
       step=0.55, skip=0.15, repeat=0.25, leap=0.12, centre=4, arch=6),
    Style("Celtic", (104, 128), [
        Mode(DORIAN, progs("Cm Cm Bb Bb Cm Cm Bb Cm", "Cm Eb Bb F Cm Eb Bb Cm"), progs("Eb Eb Bb Bb Eb F Bb Bb")),
        Mode(MIXOLYDIAN, progs("C C Bb Bb C F Bb C"), progs("F C Bb F F C Bb G")),
        Mode(MAJOR, progs("C F C G C F G C"), progs("Am F C G Am F G G")),
    ], cells("2 2 2 2 2 2 2 2", "4 2 2 2 2 2 2", "2 2 2 2 4 2 2", "3 1 2 2 3 1 2 2", "2 2 4 2 2 4",
             "1 1 2 2 2 2 2 2 2", "2 2 2 2 1 1 2 2 2", "1 1 2 2 2 1 1 2 2 2", "2 2 1 1 1 1 2 2 2 2"),
       cells("4 2 2 4 2 2", "6 2 2 2 2 2", "2 2 2 2 2 2 4"), cells("2 2 4 8", "4 4 8", "2 2 2 2 8"),
       step=0.7, skip=0.2, repeat=0.05, leap=0.1, centre=7, arch=7, echo=0.9),
]


class Writer:
    def __init__(self, style, mode, rng):
        self.s, self.m, self.rng = style, mode, rng
        self.ladder = [p for p in range(LOW, HIGH + 1) if p % 12 in mode.scale]

    def chord_ladder(self, c):
        return [p for p in range(LOW, HIGH + 1) if p % 12 in tones(c)]

    def nearest(self, ladder, p):
        return min(range(len(ladder)), key=lambda i: (abs(ladder[i] - p), self.rng.random()))

    def strong_note(self, c, previous, target):
        """A chord tone, near the last note and drawn towards the arc of the section."""
        options = self.chord_ladder(c)
        leap = self.rng.random() < self.s.leap
        aim = target if leap else 0.65 * previous + 0.35 * target
        weights = []
        for p in options:
            d = abs(p - aim)
            w = math.exp(-d / (4.5 if leap else 2.0))
            if p == previous:
                w *= 0.35 + self.s.repeat
            if abs(p - previous) > 9:
                w *= 0.15
            weights.append(w)
        return self.rng.choices(options, weights)[0]

    def weak_note(self, previous, direction):
        i = self.nearest(self.ladder, previous)
        r = self.rng.random()
        s = self.s
        if s.octave and self.rng.random() < s.octave:
            far = self.ladder[i] + 12 * (direction if LOW <= self.ladder[i] + 12 * direction <= HIGH else -direction)
            return far if LOW <= far <= HIGH else self.ladder[i]
        move = 0 if r < s.repeat else 1 if r < s.repeat + s.step else 2 if r < s.repeat + s.step + s.skip else 3
        j = min(max(i + move * direction, 0), len(self.ladder) - 1)
        return self.ladder[j]

    def bar(self, rhythm, c, previous, target):
        """Notes of one bar over chord c: [pitch or None, duration]."""
        out, at = [], 0
        direction = 1 if target >= previous else -1
        for v in rhythm:
            dur = abs(v)
            if v < 0:
                out.append([None, dur])
            else:
                strong = at % 8 == 0 or (at % 4 == 0 and dur >= 4) or dur >= 6
                if strong:
                    p = self.strong_note(c, previous, target)
                    # a step after a leap, the other way
                    direction = -1 if p - previous > 4 else 1 if previous - p > 4 else (1 if target >= p else -1)
                else:
                    if self.rng.random() < 0.22:
                        direction = -direction
                    p = self.weak_note(previous, direction)
                    if p in (self.ladder[0], self.ladder[-1]):
                        direction = -direction
                out.append([p, dur])
                previous = p
            at += dur
        return out, previous

    def approaches(self, notes):
        """Chromatic leading notes into the beats."""
        if not self.s.approach:
            return
        at = 0
        for a, b in zip(notes, notes[1:]):
            at += a[1]
            if a[0] is not None and b[0] is not None and at % 4 == 0 and a[1] <= 2 and self.rng.random() < self.s.approach:
                a[0] = max(LOW, b[0] - 1)

    def echo(self, bar_notes, was, now, previous):
        """The motif again over another chord: same rhythm and shape, the beats moved onto the chord."""
        shift = (now[0] - was[0] + 6) % 12 - 6
        if abs(shift) > 4:
            shift = 0
        steps = round(shift * len(self.m.scale) / 12)
        out, at = [], 0
        for p, dur in bar_notes:
            if p is not None:
                if steps:
                    i = self.nearest(self.ladder, p)
                    p = self.ladder[min(max(i + steps, 0), len(self.ladder) - 1)]
                strong = at % 8 == 0 or dur >= 6
                if strong and p % 12 not in tones(now):
                    options = self.chord_ladder(now)
                    p = options[self.nearest(options, p)]
                if self.rng.random() > self.s.echo and not strong:
                    p = self.weak_note(p, self.rng.choice((-1, 1)))
                previous = p
            out.append([p, dur])
            at += dur
        return out, previous

    def close(self, bar_notes, c, tonic):
        """Ends a phrase: the last sounding note rests on the tonic, or on the chord."""
        for note in reversed(bar_notes):
            if note[0] is not None:
                wanted = {0} if tonic else tones(c)
                options = [p for p in range(LOW, HIGH + 1) if p % 12 in wanted]
                note[0] = options[self.nearest(options, note[0])]
                return

    def section(self, chords, previous, centre, pool, final):
        rng, s = self.rng, self.s
        r1, r2 = rng.choice(pool), rng.choice(pool)
        if s.twin and rng.random() < s.twin:
            r2 = r1
        r3 = r1 if rng.random() < 0.5 else rng.choice(pool)
        rhythms = [r1, r2, r3, rng.choice(s.ends), r1, r2, rng.choice(pool), rng.choice(s.ends)]
        out = []
        for i in range(SECTION_BARS):
            target = centre + s.arch * math.sin(math.pi * (i + 0.5) / SECTION_BARS) - s.arch / 2
            if i in (4, 5):
                notes, previous = self.echo(out[i - 4], chords[i - 4], chords[i], previous)
            else:
                notes, previous = self.bar(rhythms[i], chords[i], previous, target + rng.uniform(-3, 3))
                self.approaches(notes)
            if i == 3:
                self.close(notes, chords[i], False)
            if i == 7:
                self.close(notes, chords[i], final)
            sounding = [p for p, _ in notes if p is not None]
            previous = sounding[-1] if sounding else previous
            out.append(notes)
        return out, previous


@dataclass
class Piece:
    style: int
    bpm: int
    swing: int
    chords: list  # one (root, kind) per bar
    notes: list  # [pitch or None, sixteenths], bar after bar, none across a bar line


def tonic_of(s, m):
    """The chord a piece of this style and mode comes home to."""
    major = 4 in m.scale
    # the blues scale and the minor pentatonic have no major third, yet the blues is in sevenths
    if s.name == "Blues":
        return chord("C7")
    if major and s.name in ("Jazz", "Bossa", "Lo-fi"):
        return chord("Cmaj7")
    if not major and s.name in ("Jazz", "Bossa", "Hip-Hop", "Funk"):
        return chord("Cm7")
    return chord("C" if major else "Cm")


def piece(style_index, rng):
    s = STYLES[style_index]
    m = rng.choice(s.modes)
    w = Writer(s, m, rng)
    tonic = tonic_of(s, m)

    a_chords = list(rng.choice(m.a))
    b_chords = list(rng.choice(m.b))
    home = a_chords[:6] + [a_chords[6] if a_chords[6] != tonic else a_chords[5], tonic]

    a, previous = w.section(a_chords, s.centre, s.centre, s.cells, False)

    # A': the first six bars again, and an ending that comes home
    def ending(previous):
        tail, p = [], previous
        for i, rhythm in ((6, rng.choice(s.cells)), (7, rng.choice(s.ends))):
            notes, p = w.bar(rhythm, home[i], p, s.centre - 2)
            w.approaches(notes)
            if i == 7:
                w.close(notes, home[i], True)
            sounding = [x for x, _ in notes if x is not None]
            p = sounding[-1] if sounding else p
            tail.append(notes)
        return tail, p

    def copy(section):
        return [[list(n) for n in bar_notes] for bar_notes in section]

    tail, previous = ending(previous)
    a2 = copy(a[:6]) + tail
    b, previous = w.section(b_chords, previous, s.centre + 4, s.bridge + s.cells[:2], False)
    tail, previous = ending(previous)
    a3 = copy(a[:6]) + tail
    chords = a_chords + home + b_chords + home
    notes = [n for section in (a, a2, b, a3) for bar_notes in section for n in bar_notes]
    return Piece(style_index, rng.randint(*s.bpm), s.swing, chords, notes)


def check(p):
    at = 0
    for pitch, dur in p.notes:
        assert dur in DURATIONS and (pitch is None or LOW <= pitch <= HIGH), (pitch, dur)
        assert at // BAR == (at + dur - 1) // BAR, "a note crosses a bar line"
        at += dur
    assert at == BARS * BAR and len(p.chords) == BARS


def text(p, key=0):
    """The exchange format read by the app's `pieces` example."""
    notes = " ".join(f"{'-' if n is None else n}:{d}" for n, d in p.notes)
    chords = " ".join(f"{r}:{KINDS.index(k)}" for r, k in p.chords)
    return f"style {p.style}\nbpm {p.bpm}\nswing {p.swing}\nkey {key}\nchords {chords}\nnotes {notes}\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(os.path.dirname(__file__), "out", "teacher"))
    ap.add_argument("--seed", type=int, default=2026)
    ap.add_argument("--per-style", type=int, default=1)
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    rng = random.Random(a.seed)
    for i, s in enumerate(STYLES):
        for n in range(a.per_style):
            p = piece(i, rng)
            check(p)
            name = f"{i:02d}_{s.name.lower().replace('-', '')}" + (f"_{n + 1}" if a.per_style > 1 else "")
            with open(os.path.join(a.out, name + ".piece"), "w") as f:
                f.write(text(p, key=rng.randrange(12)))
            print(f"{name:16s} {p.bpm} BPM  {len(p.notes)} notes")
    # every style, many times: the rules must always hold
    for i in range(len(STYLES)):
        for _ in range(300):
            check(piece(i, rng))
    print("checked", 300 * len(STYLES), "more pieces")


if __name__ == "__main__":
    main()
