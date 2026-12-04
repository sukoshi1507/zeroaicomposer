# SPDX-License-Identifier: MIT
"""Totals over three openly licensed collections (training/midi, not part of the project):

  nottingham  folk tunes, https://github.com/jukedeck/nottingham-dataset (repository under GPL-3.0)
  weimar      Weimar Jazz Database, https://jazzomat.hfm-weimar.de (ODbL)
  groove      Groove MIDI Dataset, https://magenta.tensorflow.org/datasets/groove (CC BY 4.0, Google LLC)

Nothing of them goes into the app or into the training: only counts that guide the teacher's rules.

usage: python -I study_more.py HERE
"""
import collections
import csv
import json
import os
import sqlite3
import sys

here = sys.argv[1]
sys.path.insert(0, here)
import mido  # noqa: E402

import study_midi as sm  # noqa: E402


def weimar(db):
    stats = sm.Stats()
    c = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
    for melid, bpm, key in c.execute("select melid, avgtempo, key from solo_info where signature = '4/4'").fetchall():
        top = {}
        rows = c.execute("select pitch, duration, bar, beat, tatum, division, beatdur from melody where melid = ? order by onset", (melid,))
        for pitch, duration, bar, beat, tatum, division, beatdur in rows:
            if bar < 0 or not beatdur or not division:
                continue
            # swung eighths are written as triplets: the last of three is the off-beat
            inside = {1: (0,), 2: (0, 2), 3: (0, 1, 2)}.get(division)
            step = inside[min(tatum, division) - 1] if inside else min(3, round((tatum - 1) * 4 / division))
            start = bar * 16 + (beat - 1) * 4 + step
            end = start + max(1, round(duration / beatdur * 4))
            top[start] = (round(pitch), end)
        if len(top) >= 40:
            stats.add(str(melid), round(bpm), sm.tune_notes(top), "min" in (key or ""), [])
    print(f"weimar: {stats.files} solos measured")
    return stats


KICK, SNARE, HAT = {35, 36}, {37, 38, 40}, {22, 26, 42, 44, 46, 51, 53, 59}


def groove(folder):
    info = [r for r in csv.DictReader(open(os.path.join(folder, "groove_info.csv"))) if r["time_signature"] == "4-4" and r["beat_type"] == "beat"]
    out = collections.defaultdict(list)
    for r in info:
        name = "groove_" + r["midi_filename"].replace("/", "_")
        path = os.path.join(folder, name)
        if not os.path.exists(path):
            continue
        m = mido.MidiFile(path, clip=True)
        unit = m.ticks_per_beat / 4
        hits, last = {k: collections.defaultdict(set) for k in ("kick", "snare", "hat")}, 0
        for track in m.tracks:
            now = 0
            for msg in track:
                now += msg.time
                if msg.type != "note_on" or not msg.velocity:
                    continue
                step = round(now / unit)
                last = max(last, step // 16)
                for kind, notes in (("kick", KICK), ("snare", SNARE), ("hat", HAT)):
                    if msg.note in notes and not (kind == "snare" and msg.velocity < 40):
                        hits[kind][step // 16].add(step % 16)
        bars = last  # the last bar is often cut short
        if bars >= 4:
            out[r["style"].split("/")[0]].append({k: [sum(s in v.get(b, ()) for b in range(bars)) / bars for s in range(16)] for k, v in hits.items()})
    result = {}
    for style, files in sorted(out.items()):
        if len(files) < 5:
            continue
        mean = {k: [round(sum(f[k][s] for f in files) / len(files), 2) for s in range(16)] for k in ("kick", "snare", "hat")}
        result[style] = {"files": len(files), **mean}
    return result


nott = sm.of_folder(os.path.join(here, "midi/nottingham/x"))
jazz = weimar(os.path.join(here, "midi/weimar/dl/wjazzd.db"))
drums = groove(os.path.join(here, "midi/groove/x"))
result = {"nottingham": nott.summary(), "weimar": jazz.summary(), "groove": drums}
json.dump(result, open(os.path.join(here, "out/study/more.json"), "w"), indent=1)
for name in ("nottingham", "weimar"):
    print("==", name)
    for k, v in result[name].items():
        if k == "common_bar_rhythms":
            print(k, " | ".join(f"{c} ({n})" for c, n, _ in v[:16]))
        elif k != "chord_changes":
            print(k, v)
for style, d in drums.items():
    print("==", style, d["files"], "files")
    for k in ("kick", "snare", "hat"):
        print(f"  {k:6s}", " ".join(f"{int(v * 100):3d}" for v in d[k]))
