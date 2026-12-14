# ZeroAIComposer

A tiny neural network that writes **new melodies** on the **M5Stack CardputerZero**, puts a band behind them and
plays them, also through the emulated sound chips of four consoles. Export them as MIDI, music files or ROMs that run
on an emulator. Everything happens on the device, offline, and every sound is computed: there is no recording in it.

The melodies come from a network of its own (a GRU of 160 units, 118,538 parameters, 124 KB) over sixteen styles,
trained on pieces written by rules of this project, then fine-tuned on MIDI transcriptions of game music and on scores
of the PDMX collection, many of which cover protected songs. Credits and rights are in `THIRD_PARTY.md`.

![studio](screenshot/studio-en.png) ![player](screenshot/player-en.png)
![export](screenshot/export-en.png) ![help](screenshot/help-brain-en.png)
![help title](screenshot/help-title-en.png)

## Features

- Sixteen styles, from jazz to techno: bossa, blues, Celtic, chiptune, classical, folk, funk, game, hip-hop, lo-fi,
  phonk, reggae, rock, synthwave among them.
- A second style can be mixed in (10 to 90 %); boldness in five steps, any key or a random one, four volumes.
- Five lengths: short (8 bars), medium (16, A A'), long (intro, A, A', B, A, ending: 37 bars), longer (69: a second
  movement with new themes C, C' and a bridge D before A comes back) and epic (101: a third one with E, E', then B and
  A). At 135 bpm that is about 1, 2 and 3 minutes for the last three.
- Six melodies are written for each one asked for, and the best is kept.
- Solo, or with a band: bass, accompaniment and drums in the manner of the style, on the chords the melody was
  written over (found under the melody for files brought from elsewhere). The band follows the sections: pads in the
  introduction, a first theme held back, a fuller variation, a bridge that empties and builds up, a last theme with
  everything. Each style has its temper: swells in the electronic ones, soft hands in jazz or bossa, no drums in
  classical.
- Each style has its colour too (Bontempi, Chip and FM): its drums (claps, rim click, brushes and ride, long low
  kicks), its pads, a rippling arpeggio or a second voice in some, the dust of a record under lo-fi, and with Chip and
  FM echoes in time with the music.
- Seven sounds: Bontempi (a little reed organ), Chip, FM, NES, Game Boy, Master System, Mega Drive.
- The same melody can be heard otherwise while the player is open (sound, band), and looped.
- The notes appear on a piano roll as they are written, then play with a playhead over a plan of the piece, section by section.
- Keep the melodies you like; play or delete them in the library.
- Export: MIDI, NES (`.nes`, `.nsf`), Game Boy (`.gb`, `.gbs`), Master System and Mega Drive (`.vgm`).
- Surf (`G`): ride the melody on a 3D track of three lanes, in the manner of music racing and anti-gravity games. Pick
  up its strongest notes, avoid the blocks. The track bends and banks, climbs while the music holds back, plunges and
  speeds up when it breaks out, and throws the ship off its crests; lines and gates cross it on the beats. Chains of
  notes raise the multiplier in a burst of speed, loud parts shake the picture. Each family of styles has its world: a
  city at night, a canyon at dusk, a sea with its islands, rings in space, each with its own shape of road. A long
  piece goes through stages (tunnel, climb and great jump, final stretch), and each world asks something of its own:
  gates to take in the city, notes to catch over the ravines of the canyon, long notes to stay on as ribbons on the sea,
  series of rings in space that end in a corkscrew. Three levels, and the best score of each melody is kept at each.
- Help (`H`): a demoscene show with its own tune, "Gradient Dreams" (32 bars, 135 bpm). Its lead is written by the
  network, and one scene shows its 160 neurons as they were for each note you hear.
- French, English, Japanese and Simplified Chinese (`F2`).

## Keys

| Screen | Key | Action |
|---|---|---|
| Studio | Up / Down, Left / Right | pick a setting, change it |
| | Enter | compose |
| | L | library |
| Player | Enter | another melody |
| | S or Left | keep it |
| | R or Right | play it again |
| | T or Down, Up | next sound, previous sound |
| | A | with or without the band |
| | O | loop |
| | E | export (keeps the melody first) |
| | G | surf the melody |
| | L / Esc | library / back |
| Surf | Left / Right | before the start: level (kept), Up / Down: world (kept); riding: change lane; at the end: back to the levels |
| | Up / Down | make the picture later / earlier than the sound, by 20 ms (kept) |
| | Enter / Esc or G | start, or again from the top / back to the player |
| Library | Enter / D | play / delete |
| Help | Left / Right, M, Esc | scene, music, close |
| Everywhere | H, F2, PrintScreen | help, language, screenshot |

`F` `X` `Z` `C` work as the arrows (up, down, left, right) without the Fn key.

## Files

| What | Where |
|---|---|
| Melodies: `melody_001.mid` and `melody_001.wav`, ... | `~/.local/share/zeroaicomposer/melodies/` |
| Exports: `melody_001.mid`, `.nes`, ... | `~/Music/ZeroAIComposer/` (up to 0.6.0: `~/.local/share/zeroaicomposer/exports/`) |
| Settings and language | `~/.config/zeroaicomposer/` |

A saved melody is a standard MIDI file that opens in any player, with the piece itself in a text event at its start:
key, style, length, arrangement, sound, swing and chords, so the library plays it as it was; the `.wav` holds what you
heard. Only MIDI files written by this app show up in the library. The `.fmf` files of versions up to 0.3.0 are still
listed. Settings of earlier versions start again from the defaults. Nothing is ever overwritten: a different export of the same name gets a number.

## Exports

| Choice | Files | What is inside |
|---|---|---|
| MIDI | `.mid` | type 1: melody, chords, bass, drums (channel 10), pad, sparkle |
| NES | `.nes`, `.nsf` | a 32 KB cartridge (mapper 0) and the music file: two pulses, triangle, noise |
| Game Boy | `.gb`, `.gbs` | a 32 KB cartridge and the music file: two squares, wave, noise |
| Master System | `.sms.vgm` | register log of the SN76489 |
| Mega Drive | `.vgm` | register log of the YM2612 (FM) and the SN76489 |

The ROMs show a plain screen and play the piece in a loop. The players are a few dozen bytes of 6502 and SM83,
assembled by the app (`export/chips/`). An epic piece does not fit as written: its repeated passages are then stored
once, and a slightly longer player calls them back.

## The console sounds

NES, Game Boy, Master System and Mega Drive are small emulations of their sound chips (`core/src/emu/`), fed the very
register writes the exports hold. They model what these pieces use, not whole machines. The consoles leave out the pads,
swells, arpeggios, second voices and drum colours of the other sounds. On 2026-12-04 they were
compared on a 16-bar piece, spectrum by spectrum (cosine similarity over time, 1 = alike):

| Console | Compared with | Similarity |
|---|---|---|
| NES | Nestopia, Mesen (running the `.nes`); libgme (the `.nsf`) | 0.99; 0.97 |
| Game Boy | SameBoy, Gambatte (running the `.gb`); libgme (the `.gbs`) | 0.97 to 0.99; 0.96 |
| Master System | libgme (playing the `.vgm`) | 0.98 |
| Mega Drive | libgme (playing the `.vgm`) | 0.98 |

Nothing was compared with real hardware.

## Build

    mise x rust@stable -- cargo test --release
    mise x rust@stable -- packaging/build-deb.sh      # dist/ZeroAIComposer_<version>_rev1_arm64.deb

Cross building needs the `aarch64-unknown-linux-gnu` Rust target and `aarch64-linux-gnu-gcc`.
On the device: `sudo apt install ./ZeroAIComposer_*_arm64.deb`.

Sample pieces in every format: `cargo run --release -p zeroaicomposer-core --example samples -- DIR`.

The code is mapped in `docs/ARCHITECTURE.md`.

## Command line

The app takes no option on the device. These are for captures and measures, on any Linux with the Noto CJK fonts:

| Option | What it does |
|---|---|
| `--png OUT.png` | draw one screen into a file and leave |
| `--scene studio\|writing\|player\|library\|surf` | which one (with `--png`, as are the next three) |
| `--menu`, `--at SECONDS`, `--help-at SECONDS` | the export menu, this far into the melody, or into the help |
| `--style 0-15`, `--form 0-4`, `--lang fr\|en\|ja\|zh`, `--seed N` | what is composed, and in which language |
| `--demo-wav OUT.wav` | write the tune of the help |
| `--bench` | measure composing, sound, saving, exporting and drawing |
| `-h`, `-V` | help, version |

## The network

`training/teacher.py` writes pieces by rules of our own: 32 bars in the form A A' B A', chords chosen first, the melody
over them. `training/network.py` learns to write them one note at a time, given the style, the place in the form, and
the chord of the bar and of the next one. Trained on 320,000 pieces (1 h 40 on a four-core laptop CPU), weights rounded
to int8.

It was then fine-tuned (`training/finetune.py`) on 2,416 stretches of 32 bars or less, half of every batch still coming
from the teacher. The files gathered were 1,409 MIDI transcriptions of Game Boy and NES game music and 2,932 scores of
the [PDMX](https://zenodo.org/records/15571083) collection picked by their genre and tag labels; 1,968 of them gave
something to learn from or to check on. Very unequal: no
phonk, one synthwave stretch (kept aside), a few lo-fi, bossa, blues or techno ones; those styles change mostly because
the network is shared. None of these files is in this repository, so the weights cannot be rebuilt from it alone.

On 253 stretches set aside, the loss (mean over styles) went from 10.22 to 3.45; on the teacher's own pieces it rose
from 1.41 to 1.63. On 100 pieces per style, chosen as the app chooses them (teacher in brackets): 4.3 notes per bar
(4.2), 97.4 % of the strong notes on the chord (100 %; chiptune 87.4 %, game 90.9 %), 13.8 % of rests (14.1 %), a bar's
rhythm back two bars later 17.7 % of the time (18.8 %). The longest run of notes (same steps in pitch and same lengths)
shared with the files was 12 notes, median 6, over 1,600 pieces; a network that never heard them shares up to 11
(`training/check_copy.py`). That check does not find tunes that are merely alike.

    cd training                                   # a venv with torch (CPU), numpy, mido
    .venv/bin/python train.py --pieces 320000 --epochs 12
    # optional, with files of your own: one FOLDER:STYLE_NUMBER per style (pick_pdmx.py makes such folders)
    .venv/bin/python -I import_midi.py FOLDER:0 --out out/own && cp out/net/held.npz out/own/
    .venv/bin/python finetune.py --own out/own
    .venv/bin/python export.py --net out/own      # -> network.bin, network_data.rs, tests/network.txt
    cargo run --release -p zeroaicomposer-core --example ours -- out/gen 100 0.95 chosen
    .venv/bin/python compare.py out/gen           # network against teacher
    .venv/bin/python check_copy.py out/gen --own out/own

`tests/network.rs` checks the Rust inference against PyTorch (logits within 0.02).

## Licence

MIT, see `LICENSE` and `THIRD_PARTY.md`.
