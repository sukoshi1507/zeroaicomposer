# SPDX-License-Identifier: MIT
"""Does the network recite what it has heard? For each piece it wrote, the longest run of notes (steps in pitch, and
lengths) that also stands somewhere in the MIDI pieces it was shown. Compare with the same count for the network that
never heard them: short common runs turn up by chance.

usage: .venv/bin/python check_copy.py FOLDER_OF_PIECES... --own DIR [--style N]
"""
import argparse
import collections
import glob
import os
import statistics

import numpy as np

import network
import teacher
from compare import read



def spell(notes, letters, learn):
    """One letter per note after the first: the step from the note before, and the length."""
    out, previous = [], None
    for pitch, dur in notes:
        if pitch is None:
            continue
        if previous is not None:
            said = (pitch - previous, dur)
            if said not in letters and learn:
                letters[said] = chr(0x100 + len(letters))
            out.append(letters.get(said, "?"))
        previous = pitch
    return "".join(out)


def heard(own):
    letters, tunes = {}, []
    for name in ("train", "held"):
        data = np.load(os.path.join(own, f"midi_{name}.npz"))
        rows, at = data["rows"], 0
        for n in data["lengths"]:
            notes = [(None if t == 0 else int(t) + network.LOW - 1, teacher.DURATIONS[d]) for t, d in rows[at:at + n, 11:13]]
            tunes.append(spell(notes, letters, True))
            at += n
    return letters, "\n".join(tunes)


def longest(said, corpus):
    best = 0
    for i in range(len(said)):
        while i + best < len(said) and said[i:i + best + 1] in corpus:
            best += 1
    return best + 1 if best else 0  # a run of n steps is n + 1 notes


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("folders", nargs="+")
    ap.add_argument("--own", required=True, help="the folder import_midi.py wrote")
    ap.add_argument("--style", type=int, help="one style only; all of them without it")
    a = ap.parse_args()
    letters, corpus = heard(a.own)
    for folder in a.folders:
        runs = []
        for path in glob.glob(os.path.join(folder, "*.piece")):
            style, _, notes = read(path)
            if a.style is None or style == a.style:
                runs.append(longest(spell(notes, letters, False), corpus))
        runs.sort()
        count = collections.Counter("<=8" if r <= 8 else "9-12" if r <= 12 else "13-16" if r <= 16 else "17-24" if r <= 24 else ">24" for r in runs)
        print(f"{folder}: {len(runs)} pieces, longest run in notes: median {statistics.median(runs)}, 95% under {runs[int(len(runs) * 0.95)]}, "
              f"worst {runs[-1]}; {dict(count)}")


if __name__ == "__main__":
    main()
