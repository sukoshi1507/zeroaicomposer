# SPDX-License-Identifier: MIT
"""Takes the MIDI, CSV and licence files out of a downloaded archive, nothing else, under safe names.

usage: python -I unzip_midi.py ARCHIVE EMPTY_FOLDER
"""
import re
import sys
import zipfile

archive, folder = sys.argv[1], sys.argv[2]
kept = total = 0
with zipfile.ZipFile(archive) as z:
    for info in z.infolist():
        name = info.filename
        if info.is_dir() or not re.search(r"(?i)(\.midi?|\.csv|license(\.md|\.txt)?|readme(\.md|\.txt)?)$", name):
            continue
        total += info.file_size
        assert total < 200_000_000 and info.file_size < 5_000_000, "larger than expected"
        safe = re.sub(r"[^A-Za-z0-9_.-]+", "_", name).lstrip(".")[-180:]
        with z.open(info) as source, open(f"{folder}/{safe}", "xb") as out:
            out.write(source.read(5_000_000))
        kept += 1
print(kept, "files,", total // 1000, "kB")
