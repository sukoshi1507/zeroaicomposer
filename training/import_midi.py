# SPDX-License-Identifier: MIT
"""Turns the owner's MIDI files into pieces the network can learn from: the tune of each file, one chord per bar,
brought to C, on the grid of sixteenths. Files that say the same thing twice are kept once; one file in ten is set
aside to measure with.

The files are somebody else's music unless the owner says otherwise: what comes out of here, and any network trained
on it, stays on the owner's machines (training/out/ and training/midi/ are not part of the sources).

usage: python -I import_midi.py FOLDER:STYLE_NUMBER... --out DIR
"""
import argparse
import multiprocessing
import os
import random
import statistics
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import network  # noqa: E402
import study_midi as sm  # noqa: E402
import teacher  # noqa: E402

BAR, LOW, HIGH = teacher.BAR, teacher.LOW, teacher.HIGH
WINDOW = teacher.BARS
MIDDLE = 6  # where the tunes of the teacher sit, in semitones above the tonic
GRAM = 8


def fold(p):
    while p < LOW:
        p += 12
    while p > HIGH:
        p -= 12
    return p


def windows_of(path):
    """Up to three stretches of 32 bars or less: (minor, notes, chords)."""
    found = sm.parts_of(path)
    if not found or not found[1]:
        return []
    _, parts = found
    top = sm.melody_of(parts)
    if not top:
        return []
    tonic, minor = sm.key_of(parts)
    notes = sm.tune_notes(top)
    first = min(top) // BAR
    chords = sm.chords_of(parts, tonic)[first:]
    around = statistics.median(p for _, _, p in notes if p is not None) - tonic
    octave = 12 * round((around - MIDDLE) / 12)
    total = (notes[-1][0] + notes[-1][1] + BAR - 1) // BAR
    out, last = [], (0, 1 if minor else 0)
    for begin in range(0, min(total, 3 * WINDOW), WINDOW):
        bars = min(WINDOW, total - begin, len(chords) - begin)
        if bars < 8:
            continue
        inside = [(s - begin * BAR, d, None if p is None else fold(p - tonic - octave))
                  for s, d, p in notes if begin <= s // BAR < begin + bars]
        line, at = [], 0
        for s, d, p in inside + [(bars * BAR, 0, None)]:
            while at < s:  # silence the file does not write
                length = max(v for v in teacher.DURATIONS if v <= min(s, (at // BAR + 1) * BAR) - at)
                line.append((None, length))
                at += length
            if d:
                line.append((p, d))
                at += d
        pitched = [p for p, _ in line if p is not None]
        resting = sum(d for p, d in line if p is None) / (bars * BAR)
        if not (1.5 <= len(pitched) / bars <= 12 and len(set(pitched)) >= 6 and resting < 0.6):
            continue
        under = []
        for c in chords[begin:begin + bars]:
            last = c or last
            under.append((last[0], "m" if last[1] else ""))
        out.append((minor, line, under))
    return out


def grams(line):
    """What a tune says, whatever its key: intervals and lengths, a few notes at a time."""
    pitched = [(p, d) for p, d in line if p is not None]
    steps = [(b[0] - a[0], b[1]) for a, b in zip(pitched, pitched[1:])]
    return {tuple(steps[i:i + GRAM]) for i in range(len(steps) - GRAM + 1)}


def safely(job):
    path, style = job
    try:
        return path, style, windows_of(path)
    except Exception as e:  # damaged files are common in old archives
        print(f"  {os.path.basename(path)}: {type(e).__name__}", file=sys.stderr)
        return path, style, []


def mode_of(style, line):
    """The mode of the style whose scale holds most of the tune."""
    held = lambda scale: sum(d for p, d in line if p is not None and p % 12 in scale)
    scales = [m.scale for m in teacher.STYLES[style].modes]
    return max(range(len(scales)), key=lambda i: held(scales[i]))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("sources", nargs="+", help="FOLDER:STYLE_NUMBER")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    jobs = []
    for source in a.sources:
        folder, style = source.rsplit(":", 1)
        jobs += sorted((os.path.join(root, f), int(style)) for root, _, files in os.walk(folder) for f in files if f.lower().endswith(".mid"))
    seen, kept, twice, unread = {}, [], 0, 0
    with multiprocessing.Pool(os.cpu_count()) as pool:
        for path, style, found in pool.imap(safely, jobs, chunksize=4):
            unread += not found
            mine = []
            for minor, line, chords in found:
                said = grams(line)
                if not said:
                    continue
                shared = {}
                for g in said:
                    for other in seen.get(g, ()):
                        shared[other] = shared.get(other, 0) + 1
                if shared and max(shared.values()) > 0.5 * len(said):
                    twice += 1
                    continue
                number = len(kept) + len(mine)
                for g in said:
                    seen.setdefault(g, []).append(number)
                mine.append((style, line, chords))
            kept.extend((path, *w) for w in mine)
    aside = set()
    for style in sorted({k[1] for k in kept}):
        files = sorted({k[0] for k in kept if k[1] == style})
        aside |= set(random.Random(7).sample(files, max(1, len(files) // 10)))
        print(f"style {style} {teacher.STYLES[style].name}: {len(files)} files used, {sum(k[1] == style for k in kept)} stretches")
    os.makedirs(a.out, exist_ok=True)
    for name, wanted in (("train", False), ("held", True)):
        rows, lengths = [], []
        for path, style, line, chords in kept:
            if (path in aside) != wanted:
                continue
            encoded = network.encode(Bare(style, line, chords), mode_of(style, line))
            rows.extend(r[:-1] + (1,) for r in encoded)  # nothing here is a copy to skip
            lengths.append(len(encoded))
        np.savez(os.path.join(a.out, f"midi_{name}.npz"), rows=np.array(rows, dtype=np.uint8), lengths=np.array(lengths, dtype=np.int32))
        print(f"{name}: {len(lengths)} stretches, {len(rows)} notes")
    print(f"{len(jobs)} files, {unread} with nothing usable, {twice} stretches already said")


class Bare:
    def __init__(self, style, notes, chords):
        self.style, self.notes, self.chords = style, notes, chords


if __name__ == "__main__":
    main()
