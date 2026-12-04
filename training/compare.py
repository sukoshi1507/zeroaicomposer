# SPDX-License-Identifier: MIT
"""Does the network write like its teacher? Counts the same things in both, style by style.

usage: .venv/bin/python compare.py FOLDER_OF_NETWORK_PIECES [--teacher N]
"""
import argparse
import collections
import glob
import os
import random

import teacher


def read(path):
    fields = dict(line.split(" ", 1) for line in open(path).read().splitlines())
    chords = [(int(r), teacher.KINDS[int(k)]) for r, k in (c.split(":") for c in fields["chords"].split())]
    notes = [[None if n == "-" else int(n), int(d)] for n, d in (v.split(":") for v in fields["notes"].split())]
    return int(fields["style"]), chords, notes


def measure(pieces):
    c = collections.Counter()
    for chords, notes in pieces:
        at, previous, bars = 0, None, collections.defaultdict(list)
        for pitch, dur in notes:
            bar = at // teacher.BAR
            bars[bar].append(-dur if pitch is None else dur)
            c["all"] += dur
            if pitch is None:
                c["rest"] += dur
            else:
                c["notes"] += 1
                c["short"] += dur <= 2
                if at % 8 == 0 or dur >= 6:
                    c["strong"] += 1
                    c["held"] += pitch % 12 in teacher.tones(chords[bar])
                if previous is not None:
                    c["moves"] += 1
                    c["far"] += abs(pitch - previous) > 7
                    c["near"] += abs(pitch - previous) <= 2
                previous = pitch
            at += dur
        for b in range(len(bars) - 2):
            c["pairs"] += 1
            c["back"] += bars[b] == bars[b + 2]
        c["bars"] += len(bars)
        c["pieces"] += 1
    return (c["notes"] / c["bars"], 100 * c["short"] / c["notes"], 100 * c["rest"] / c["all"], 100 * c["held"] / c["strong"],
            100 * c["near"] / c["moves"], 100 * c["far"] / c["moves"], 100 * c["back"] / c["pairs"])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("folder")
    ap.add_argument("--teacher", type=int, default=300)
    a = ap.parse_args()
    ours = collections.defaultdict(list)
    for path in glob.glob(os.path.join(a.folder, "*.piece")):
        style, chords, notes = read(path)
        ours[style].append((chords, notes))
    rng = random.Random(9)
    print("network / teacher    notes/bar    short %     rest %    on chord %    steps %      far %    bar again %")
    totals = [[0.0] * 7, [0.0] * 7]
    for style in sorted(ours):
        taught = [teacher.piece(style, rng) for _ in range(a.teacher)]
        both = measure(ours[style]), measure([(p.chords, p.notes) for p in taught])
        for i in range(2):
            totals[i] = [t + v / len(ours) for t, v in zip(totals[i], both[i])]
        print(f"{teacher.STYLES[style].name:16s}", "".join(f"{x:6.1f}/{y:<5.1f}" for x, y in zip(*both)))
    print(f"{'ALL':16s}", "".join(f"{x:6.1f}/{y:<5.1f}" for x, y in zip(*totals)))


if __name__ == "__main__":
    main()
