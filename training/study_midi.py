# SPDX-License-Identifier: MIT
"""Measures how a folder of MIDI files makes melodies, and nothing else: only totals over many files come out, never
a tune. The same measures are taken on the teacher's pieces, to compare.

usage: python -I study_midi.py FOLDER... [--teacher DIR] [--out stats.json]
"""
import argparse
import collections
import json
import os
import statistics
import sys

import mido

BAR = 16
DURATIONS = (1, 2, 3, 4, 6, 8, 12, 16)
MAJOR_PROFILE = (6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88)
MINOR_PROFILE = (6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17)


def parts_of(path):
    """(bpm, parts): each part a list of (start, end, pitch) in sixteenths; None if not a 4/4 file on a grid."""
    m = mido.MidiFile(path, clip=True)
    if m.type == 2 or m.ticks_per_beat <= 0:
        return None
    parts, tempo, offsets = collections.defaultdict(list), None, []
    unit = m.ticks_per_beat / 4
    for number, track in enumerate(m.tracks):
        now, down = 0, {}
        for msg in track:
            now += msg.time
            if msg.type == "set_tempo" and tempo is None:
                tempo = msg.tempo
            elif msg.type == "time_signature" and (msg.numerator, msg.denominator) not in ((4, 4), (2, 4), (2, 2)):
                return None
            elif msg.type in ("note_on", "note_off") and msg.channel != 9:
                key = (msg.channel, msg.note)
                if key in down:
                    start = down.pop(key)
                    parts[(number, msg.channel)].append((start / unit, now / unit, msg.note))
                if msg.type == "note_on" and msg.velocity:
                    down[key] = now
                    offsets.append(abs(now / unit - round(now / unit)))
    if len(offsets) < 64 or sum(o < 0.2 for o in offsets) < 0.8 * len(offsets):
        return None  # triplets, free playing, or too little
    return round(mido.tempo2bpm(tempo or 500000)), [sorted(p) for p in parts.values() if p]


def line(part):
    """The top voice on the grid: {start: (pitch, end)}."""
    top = {}
    for start, end, pitch in part:
        s, e = round(start), max(round(end), round(start) + 1)
        if s not in top or pitch > top[s][0]:
            top[s] = (pitch, e)
    return top


def melody_of(parts):
    """The part most likely to be the tune: high, busy, one note at a time, moving."""
    best, score = None, -1e9
    longest = max(max(e for _, e, _ in p) for p in parts)
    for p in parts:
        top = line(p)
        if len(top) < 40 or len({v[0] for v in top.values()}) < 6:
            continue
        alone = len(top) / len(p)
        covered = len({int(s) // BAR for s in top}) / max(1, longest // BAR)
        value = statistics.mean(v[0] for v in top.values()) + 24 * alone + 24 * min(covered, 1)
        if alone > 0.7 and value > score:
            best, score = top, value
    return best


def tune_notes(top):
    """[(start, duration or rest as negative, pitch)] with our durations, cut at bar lines."""
    starts = sorted(top)
    out = []
    first = starts[0] // BAR * BAR
    at = first
    for i, s in enumerate(starts):
        nxt = starts[i + 1] if i + 1 < len(starts) else top[s][1]
        end = min(top[s][1], nxt)
        if nxt - end <= 1:
            end = nxt  # a short breath is how the note is played, not a rest
        for a, b, pitch in ((at, s, None), (s, end, top[s][0])):
            while a < b:
                stop = min(b, (a // BAR + 1) * BAR)
                length = max(d for d in DURATIONS if d <= stop - a)
                out.append((a - first, length, pitch))
                a += length
                pitch = None  # what is left of a long note is written as silence
        at = max(end, at)
    return out


def key_of(parts):
    weight = [0.0] * 12
    for p in parts:
        for s, e, n in p:
            weight[n % 12] += min(e - s, 8)

    def fit(profile, tonic):
        return statistics.correlation([weight[(tonic + i) % 12] for i in range(12)], profile)

    _, tonic, minor = max((fit(pr, t), t, mi) for t in range(12) for mi, pr in enumerate((MAJOR_PROFILE, MINOR_PROFILE)))
    return tonic, bool(minor)


def chords_of(parts, tonic):
    """One triad per bar, from everything that sounds."""
    bars = collections.defaultdict(lambda: [0.0] * 12)
    lowest = min(parts, key=lambda p: statistics.mean(n for _, _, n in p))
    for p in parts:
        for s, e, n in p:
            bars[int(s) // BAR][(n - tonic) % 12] += min(e - s, 8) * (2.5 if p is lowest else 1)
    out = []
    for b in range(max(bars) + 1):
        w = bars.get(b)
        if not w or not any(w):
            out.append(None)
            continue
        score = {(r, m): w[r] * 1.3 + w[(r + (3 if m else 4)) % 12] + w[(r + 7) % 12] for r in range(12) for m in (0, 1)}
        out.append(max(score, key=score.get))
    return out


class Stats:
    def __init__(self):
        self.files = 0
        self.bpm = []
        self.durations = collections.Counter()
        self.rests = [0, 0]
        self.cells = collections.Counter()
        self.cell_files = collections.defaultdict(set)
        self.moves = collections.Counter()
        self.again = {1: [0, 0], 2: [0, 0], 4: [0, 0], 8: [0, 0]}
        self.per_bar = []
        self.span = []
        self.minor = 0
        self.changes = collections.Counter()

    def add(self, name, bpm, notes, minor, chords):
        self.files += 1
        self.bpm.append(bpm)
        self.minor += minor
        bars = collections.defaultdict(list)
        pitched = []
        for start, length, pitch in notes:
            bars[start // BAR].append(length if pitch is not None else -length)
            self.rests[0] += length if pitch is None else 0
            self.rests[1] += length
            if pitch is not None:
                self.durations[length] += 1
                pitched.append(pitch)
        for a, b in zip(pitched, pitched[1:]):
            d = abs(a - b)
            self.moves["repeat" if d == 0 else "step" if d <= 2 else "skip" if d <= 4 else "leap" if d <= 9 else "far"] += 1
        full = {b: tuple(c) for b, c in bars.items() if sum(map(abs, c)) == BAR}
        for b, c in full.items():
            if any(v > 0 for v in c):
                self.cells[c] += 1
                self.cell_files[c].add(name)
                self.per_bar.append(sum(v > 0 for v in c))
                for back, count in self.again.items():
                    if b - back in full:
                        count[0] += full[b - back] == c
                        count[1] += 1
        if pitched:
            ordered = sorted(pitched)
            self.span.append(ordered[int(len(ordered) * 0.95)] - ordered[int(len(ordered) * 0.05)])
        for a, b in zip(chords, chords[1:]):
            if a and b and a != b:
                self.changes[(a, b)] += 1

    def summary(self):
        total = lambda c: max(1, sum(c.values()))
        # a rhythm of a bar counts as common idiom only when many unrelated files have it
        common = [(c, n) for c, n in self.cells.most_common() if len(self.cell_files[c]) >= max(4, self.files // 20)]
        names = ("", "m")
        pitch = "C C# D Eb E F F# G Ab A Bb B".split()
        return {
            "files": self.files,
            "bpm_quartiles": [round(v) for v in statistics.quantiles(self.bpm, n=4)] if len(self.bpm) > 3 else self.bpm,
            "minor_share": round(self.minor / max(1, self.files), 2),
            "durations": {d: round(self.durations[d] / total(self.durations), 3) for d in DURATIONS},
            "rest_share": round(self.rests[0] / max(1, self.rests[1]), 3),
            "moves": {k: round(self.moves[k] / total(self.moves), 3) for k in ("repeat", "step", "skip", "leap", "far")},
            "bar_rhythm_comes_back_after": {k: round(v[0] / max(1, v[1]), 2) for k, v in self.again.items()},
            "notes_per_bar": round(statistics.mean(self.per_bar), 1) if self.per_bar else 0,
            "span_semitones": round(statistics.median(self.span)) if self.span else 0,
            "common_bar_rhythms": [[" ".join(map(str, c)), n, len(self.cell_files[c])] for c, n in common[:40]],
            "chord_changes": [[f"{pitch[a[0]]}{names[a[1]]}>{pitch[b[0]]}{names[b[1]]}", n] for (a, b), n in self.changes.most_common(24)],
        }


def of_folder(folder):
    stats, read = Stats(), 0
    for root, _, files in os.walk(folder):
        for f in sorted(files):
            if not f.lower().endswith(".mid"):
                continue
            read += 1
            try:
                found = parts_of(os.path.join(root, f))
                if not found or not found[1]:
                    continue
                bpm, parts = found
                top = melody_of(parts)
                if not top:
                    continue
                tonic, minor = key_of(parts)
                if 50 <= bpm <= 240:
                    stats.add(f, bpm, tune_notes(top), minor, chords_of(parts, tonic))
            except Exception as e:  # damaged files are common in old archives
                print(f"  {f}: {type(e).__name__}", file=sys.stderr)
    print(f"{folder}: {stats.files} of {read} files measured")
    return stats


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("folders", nargs="+")
    ap.add_argument("--out")
    a = ap.parse_args()
    result = {os.path.basename(os.path.normpath(f)): of_folder(f).summary() for f in a.folders}
    if a.out:
        with open(a.out, "w") as f:
            json.dump(result, f, indent=1)
    for name, s in result.items():
        print(f"\n== {name}")
        for k, v in s.items():
            if k == "common_bar_rhythms":
                print(k, " | ".join(f"{c} ({n}, {m} files)" for c, n, m in v[:30]))
            else:
                print(k, v)


if __name__ == "__main__":
    main()
