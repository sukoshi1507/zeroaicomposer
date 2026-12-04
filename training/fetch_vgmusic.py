# SPDX-License-Identifier: MIT
"""A modest sample of vgmusic.com to measure how game music is made: one file per game, slowly.

The files stay on this computer (training/midi is not part of the project): the music belongs to its owners.

usage: python -I fetch_vgmusic.py INDEX.html BASE_URL EMPTY_FOLDER COUNT [FOLDER_ALREADY_FETCHED...]
"""
import html
import os
import random
import re
import sys
import time
import urllib.parse
import urllib.request

index, base, folder, count = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
page = open(index, encoding="utf-8", errors="replace").read()
files = []
for row in re.split(r"(?i)<tr", page):
    m = re.search(r'<a href="([^"/]+\.mid)">(.*?)(?:</a>|<td).*?<td align="right">(\d+) bytes.*?<td align="center">([^<\n]*)', row, re.S)
    if m:
        files.append((html.unescape(m[1]), html.unescape(m[2].strip()), int(m[3]), html.unescape(m[4].strip())))
had = {n.lower() for folder_had in sys.argv[5:] for n in os.listdir(folder_had)}
files = [f for f in files if re.sub(r"[^A-Za-z0-9_.-]", "_", f[0]).lstrip(".").lower() not in had]
rng = random.Random(2026)
rng.shuffle(files)
games, chosen = set(), []
for f in files:
    game = re.split(r"[_\-.(]", f[0].lower())[0][:8]
    if 4000 <= f[2] <= 60000 and game not in games:
        games.add(game)
        chosen.append(f)
    if len(chosen) == count:
        break
print(len(files), "listed,", len(chosen), "chosen")
with open(os.path.join(folder, "SOURCES.tsv"), "x") as log:
    for name, title, size, by in chosen:
        url = base + urllib.parse.quote(urllib.parse.unquote(name))
        safe = re.sub(r"[^A-Za-z0-9_.-]", "_", name).lstrip(".")
        try:
            request = urllib.request.Request(url, headers={"User-Agent": "midi-study/0.1"})
            data = urllib.request.urlopen(request, timeout=30).read(200_000)
        except OSError as e:
            print(name, e)
            continue
        finally:
            time.sleep(1.5)
        if data[:4] != b"MThd":
            continue
        with open(os.path.join(folder, safe), "xb") as out:
            out.write(data)
        log.write(f"{safe}\t{url}\t{title}\t{by}\n")
