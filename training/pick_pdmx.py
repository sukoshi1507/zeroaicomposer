# SPDX-License-Identifier: MIT
"""Takes from the PDMX collection (https://zenodo.org/records/15571083) the scores its table files under each of our
styles, and writes their MIDI files, one folder per style. The labels are those of the people who uploaded the scores:
many "public domain" ones of recent styles are covers of protected songs. Nothing of this goes into the sources.

usage: python -I pick_pdmx.py PDMX.csv mid.tar.gz OUT [--cap N]
"""
import argparse
import csv
import os
import re
import tarfile

# the rarest styles first: a score goes to one style only
STYLES = (("synthwave", 8, r"synthwave|retrowave"), ("chiptune", 0, r"chiptune|8.?bit"), ("lofi", 13, r"lo.?fi"),
          ("bossa", 11, r"bossa"), ("techno", 9, r"techno|trance|\bhouse\b"), ("reggae", 10, r"reggae|\bska\b"),
          ("blues", 1, r"\bblues\b"), ("funk", 12, r"\bfunk"), ("celtic", 15, r"celtic|irish|scottish|\bjig\b|\breel\b"),
          ("hiphop", 6, r"hip.?hop|\brap\b"), ("game", 4, r"video ?game|\bgame\b"), ("jazz", 7, r"\bjazz"),
          ("rock", 14, r"\brock\b|metal"), ("folk", 3, r"\bfolk"), ("classical", 2, r"classical"))


def number(v):
    try:
        return float(v)
    except ValueError:
        return 0.0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("table")
    ap.add_argument("archive")
    ap.add_argument("out")
    ap.add_argument("--cap", type=int, default=500)
    a = ap.parse_args()
    csv.field_size_limit(10**9)
    yes = lambda r, k: r[k].strip().lower() == "true"
    with open(a.table, newline="") as f:
        rows = [r for r in csv.DictReader(f)
                if yes(r, "subset:no_license_conflict") and yes(r, "subset:deduplicated") and yes(r, "subset:all_valid")
                and number(r["song_length.bars"]) >= 8 and number(r["n_notes"]) >= 40]
    taken, wanted = set(), {}
    for name, style, pattern in STYLES:
        rx = re.compile(pattern, re.I)
        found = [r for r in rows if r["mid"] not in taken and (rx.search(r["genres"]) or rx.search(r["tags"]))]
        # few tracks first (the tune is easier to find), then what people rated and looked at
        found.sort(key=lambda r: (number(r["n_tracks"]) > 4, -number(r["n_ratings"]), -number(r["n_views"])))
        for i, r in enumerate(found[:a.cap]):
            taken.add(r["mid"])
            wanted[os.path.normpath(r["mid"])] = os.path.join(a.out, f"{style:02d}_{name}", f"{i:04d}.mid")
        print(f"{name}: {min(len(found), a.cap)} of {len(found)}", flush=True)
    written = 0
    with tarfile.open(a.archive, "r|gz") as tar:
        for member in tar:
            target = wanted.get(os.path.normpath(member.name))
            # only the content is taken, under a name of our own: nothing the archive says decides where it goes
            if target and member.isfile() and member.size < 300_000:
                os.makedirs(os.path.dirname(target), exist_ok=True)
                with open(target, "wb") as out:
                    out.write(tar.extractfile(member).read())
                written += 1
    print(f"{written} of {len(wanted)} files written")


if __name__ == "__main__":
    main()
