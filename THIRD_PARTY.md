# Third-party work

| What | Where | Licence |
|---|---|---|
| [zerostack-cardputer3d](https://github.com/sukoshi1507/zerostack-cardputer3d) | git dependency: 3D engine, demo effects, synthesiser voices, looping player | MIT |
| Rust crates `ab_glyph`, `memmap2`, `png`, `chrono`, `libc` and their dependencies | see `Cargo.lock` | MIT and/or Apache-2.0 (and compatible) |
| Noto Sans CJK | not shipped: the system package `fonts-noto-cjk` | OFL-1.1 |

## The network

`network.bin` was trained by `training/train.py` on pieces written by `training/teacher.py`, both part of this project
(MIT), then fine-tuned by `training/finetune.py` on what 1,968 of these files had to give:

- 1,409 MIDI transcriptions of Game Boy and NES game music gathered by the author, and
- 2,932 scores of **PDMX** (P. Long, Z. Novack, T. Berg-Kirkpatrick, J. McAuley, *PDMX: A Large-Scale Public Domain
  MusicXML Dataset for Symbolic Music Processing*, [arXiv:2409.10831](https://arxiv.org/abs/2409.10831);
  [Zenodo](https://zenodo.org/records/15571083), dataset under CC BY 4.0), picked by genre and tag labels from the
  subset without licence conflict.

The scores of PDMX carry "public domain" or "CC0" labels given by those who uploaded them. **Many of them, in the recent
styles above all, are covers of songs that are protected.** The game music belongs to its composers and publishers
(Nintendo and others), and the transcriptions to whoever made them. No file of any of these is in this repository or in
the package; the project claims no right over that music, and the MIT licence does not cover it. A check for runs of
notes copied from the files found none longer than 12 notes over 1,600 pieces, about what chance gives (see README).
Names of games, consoles, songs and artists are trademarks or property of their owners; this project is not affiliated
with them. The training uses PyTorch, NumPy and mido, which are not shipped.

## Measured for the teacher's rules

Counts taken from these collections (how long notes are, how bars repeat, where drums fall) guided the rules of our
own teacher (`training/teacher.py`). None of their files is in the app or in the sources, and these measures are all the teacher takes from them.

| Collection | Licence |
|---|---|
| [Nottingham dataset](https://github.com/jukedeck/nottingham-dataset), from the Nottingham Music Database | repository under GPL-3.0 |
| [Weimar Jazz Database](https://jazzomat.hfm-weimar.de), Jazzomat Research Project | ODbL |
| [Groove MIDI Dataset](https://magenta.tensorflow.org/datasets/groove), Google LLC | CC BY 4.0 |
| A sample of [VGMusic](https://www.vgmusic.com) and a few Celtic MIDI files | music owned by its authors; kept on the owner's computer only |
