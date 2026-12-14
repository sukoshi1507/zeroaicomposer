# Changelog

## 0.9.1 (2026-12-15)

- Saving and exporting no longer hold up the screen and the keys: "Preparing..." shows until the file is written, and
  leaving the app waits for it.
- When neither `pw-cat` nor `aplay` can be started, the app says that no audio player was found.
- A keyboard plugged in again while the app runs is picked up.
- Settings and best scores reach the card before they replace the old file.
- Command line: `--help` and `--version`; a mistyped or incomplete option is refused instead of opening the app.
- Screenshots no longer depend on the unmaintained `chrono` crate.
- Inside: code split into smaller modules, the CardputerZero side in a crate of its own (`zerostack-platform`), tests
  for damaged files, exports and the framebuffer, and checks of format, dependencies and oldest Rust in CI.

## 0.9.0 (2026-12-05)

- Surf: every world now asks something of its own, as the sea does with its ribbons. Night city: gates with one open
  door; missing it is a crash. Canyon: ravines where the road is gone; the notes caught in flight count triple. Space:
  series of four rings; a whole series throws the ship into a corkscrew and pays more each time in a row.
- Best scores start again: the scoring has changed.

## 0.8.0 (2026-12-05)

- Surf: each world now lays out its road its own way. Night city: sharp corners, flat streets, more blocks. Canyon:
  great climbs and many jumps. Ocean: long curves and a regular swell. Space: wide sweeps, leaning far over.
- A long piece is ridden in stages: a tunnel where the music empties out, a climb that ends on a great jump, golden
  arches for the last theme, a straight line to a chequered finish.
- Ocean only, for now: long notes are ribbons that pay as long as the ship stays on them.
- The world can be picked before the start (Up / Down), or left to the style.
- The ship changes lane in one smooth move, also when a second change comes before it has arrived.
- Best scores start again: the roads and the scoring have changed.

## 0.7.0 (2026-12-05)

- Surf (`G` in the player): ride the melody on a 3D track of three lanes. Its strongest notes are there to pick up,
  blocks to avoid; the track bends, banks, climbs in the calm parts and plunges in the loud ones. Up / Down set the
  picture against the sound.
- Jumps at the crests, a burst of speed when the multiplier goes up, shaking and light on the loud beats.
- Four worlds by family of styles: night city, sunset canyon, ocean isles, space rings.
- Three levels (easy, normal, expert) and the best score of each melody at each level.
- The player no longer shows an empty roll before and during the introduction of a long piece: the theme to come is
  there.
- Two more lengths: longer (69 bars) and epic (101 bars), each new movement with themes of its own. When a piece does
  not fit a NES or Game Boy cartridge as written, its repeated passages are stored once and called back.

## 0.6.1 (2026-12-04)

- Exports now go to `~/Music/ZeroAIComposer`. Files exported before stay where they are.

## 0.6.0 (2026-12-04)

- Each style has its colour: echoes in its own room, an arpeggio rippling in the introduction, the bridge and the last
  theme, a second voice joining the melody at the end, its own pads, and its own drums (claps, rim click, brushes,
  ride, long low kicks, the dust of a record under lo-fi).
- Fixed: echoes were cut to a third of a second and fell out of time in many pieces; they now follow the tempo.
- MIDI exports get a "Sparkle" track.

## 0.5.0 (2026-12-04)

Replaces 0.4.0, whose release was withdrawn.

- A new network: fine-tuned again, on MIDI transcriptions of Game Boy and NES music and on scores of the PDMX
  collection (see THIRD_PARTY.md). A new lead for the help tune.
- Six melodies are written for each one asked for, and the best is kept (strong notes on the chords, bars that come
  back).
- A conductor for the sixteen styles, each in its own temper: the band changes with the sections (introduction on pads, a first
  theme held back, a fuller variation, a bridge that empties and builds up, a last theme with everything), with rolls,
  crashes and swells between them. Pads, and in the electric styles swells, with Bontempi, Chip and FM; MIDI exports get a pad track.

## 0.4.0 (2026-12-04)

First public release.

- The network got a short fine-tuning on MIDI transcriptions of Game Boy music: a single pass over 598 stretches.
  (Corrected on 2026-12-04: this entry and the notes of the release first said Game Boy and NES, and more training.)
- Rewritten: the inference of the network (new weights file, new random numbers), the settings, the studio.
- The studio has other labels and another order; under the piano roll, a plan of the piece fills as it plays.
- The sound "Bontempi" is now a little reed organ.
- Settings of earlier versions start again from the defaults; saved melodies are kept.
- A seed no longer gives the piece it gave in 0.3.0.

## 0.3.0 (not released)

- A new network (160 units, 118,538 parameters), trained on pieces written by the rules of this project, over chords.
- Melodies are saved as MIDI files (with WAV); the `.fmf` files of earlier versions are still read.
- The first sound is called "Bontempi".
- Eight more styles: synthwave, techno, reggae, bossa, funk, lo-fi, rock, Celtic. Swing where the style has it.
- A new help tune.

## 0.2.0 (not released)

- Longer pieces: medium (A A') and long (intro, A, A', B, A, ending).
- A band: chords, bass, accompaniment and drums per style.
- Sounds: pulse, Chip, FM, and the emulated chips of the NES, Game Boy, Master System and Mega Drive.
- Player: change the sound or drop the band without losing the melody, loop, export.
- Exports: MIDI, `.nes`, `.nsf`, `.gb`, `.gbs`, Master System and Mega Drive `.vgm`.
- The sound is made on a thread of its own; long pieces are shown a section at a time.

## 0.1.0 (not released)

- First version for the CardputerZero: studio, piano-roll player, library of saved melodies, settings kept.
- Help as a demo with a dedicated tune, "Gradient Dreams", whose lead the network writes.
- French, English, Japanese, Simplified Chinese.
- Gh0st OS: shell link (pause, screen kept on while writing, playing and for a while during the help), SIGTERM, named screen and
  keyboard, no permission asked.
